"""Compose a work into a single shareable sheet: picture, headnote, seal.

Typesetting happens here rather than in the browser because a card has to look
the same wherever it was made. A browser draws the headnote in whatever font the
viewer happens to have installed, so the same work would leave as a different
picture depending on the machine; here the bundled face travels with the server
and the CLI can produce the identical sheet.

The picture is nested rather than rasterized and pasted, so the whole card stays
one vector document until the single rasterization at the end.
"""

from __future__ import annotations

import re
from pathlib import Path
from xml.sax.saxutils import escape

from inku_analysis.rasterizer import svg_to_png

# The bundled face. resvg matches ``font-family`` against the font's typographic
# family name (name ID 16) -- name ID 1 of this variable font reads
# "Noto Serif JP ExtraLight" and matching against it draws nothing at all, so the
# two constants below have to stay in step with the file.
FONT_DIR = Path(__file__).parent / "fonts"
FONT_PATH = FONT_DIR / "NotoSerifJP-Variable.ttf"
FONT_FAMILY = "Noto Serif JP"

# The card takes its shape from the work (author, 2026-11-28): the picture at
# the card's width less a thin margin on every side, and under it a band for the
# headnote and the seal. The square and portrait page shapes were removed then.
CARD_WIDTH = 1080
MARGIN = 12
# The type is two thirds of the first card's 32 / 54 / 22 (author, 2026-11-28).
HEADNOTE_SIZE = 64 / 3
HEADNOTE_LINE_HEIGHT = 36
FOOTER_SIZE = 44 / 3
# Picture to headnote, and the row the seal sits in.
GAP = 24
FOOTER_ROW = 28
# A work taller than this many times its width is set no taller, so a sliver
# of a picture cannot make an endless card.
MAX_PICTURE_ASPECT = 3.0

# The headnote is the description the author typed, and it has no length limit.
# Past this many lines the text would crowd the picture out of its own card, so
# it is cut with an ellipsis; the picture keeps the majority of the sheet.
MAX_HEADNOTE_LINES = 6

INK = "#1b1a17"
SUBDUED = "#6b6558"
GROUND = "#fbfaf7"

_SVG_ROOT = re.compile(r"^\s*(?:<\?xml[^>]*\?>\s*)?<svg\b([^>]*)>", re.IGNORECASE)
_VIEWBOX = re.compile(r'\bviewBox\s*=\s*"([^"]*)"', re.IGNORECASE)
_WIDTH = re.compile(r'\bwidth\s*=\s*"([\d.]+)', re.IGNORECASE)
_HEIGHT = re.compile(r'\bheight\s*=\s*"([\d.]+)', re.IGNORECASE)


def _work_viewbox(svg: str) -> tuple[str, float]:
    """Return the work's viewBox and its aspect ratio (width / height)."""
    match = _SVG_ROOT.search(svg)
    attrs = match.group(1) if match else ""
    box = _VIEWBOX.search(attrs)
    if box:
        parts = box.group(1).replace(",", " ").split()
        if len(parts) == 4:
            try:
                _, _, w, h = (float(p) for p in parts)
                if w > 0 and h > 0:
                    return box.group(1), w / h
            except ValueError:
                pass
    width = _WIDTH.search(attrs)
    height = _HEIGHT.search(attrs)
    if width and height:
        w, h = float(width.group(1)), float(height.group(1))
        if w > 0 and h > 0:
            return f"0 0 {width.group(1)} {height.group(1)}", w / h
    return "0 0 1000 1000", 1.0


def _work_body(svg: str) -> str:
    """The work's markup with its own root element stripped off."""
    match = _SVG_ROOT.search(svg)
    if not match:
        return svg
    body = svg[match.end():]
    close = body.rfind("</svg>")
    return body[:close] if close >= 0 else body


def _char_width(char: str) -> float:
    """Advance in em. Full-width forms take a full em, everything else half."""
    code = ord(char)
    if (
        0x1100 <= code <= 0x115F
        or 0x2E80 <= code <= 0xA4CF
        or 0xAC00 <= code <= 0xD7A3
        or 0xF900 <= code <= 0xFAFF
        or 0xFE30 <= code <= 0xFE6F
        or 0xFF00 <= code <= 0xFF60
        or 0xFFE0 <= code <= 0xFFE6
    ):
        return 1.0
    return 0.5


def wrap_headnote(text: str, *, max_em: float) -> list[str]:
    """Break the headnote into lines that fit ``max_em`` ems.

    Japanese breaks between characters and Latin between words, so a run of
    non-full-width characters is kept together until it no longer fits.
    """
    lines: list[str] = []
    for paragraph in text.replace("\r\n", "\n").replace("\r", "\n").split("\n"):
        if not paragraph.strip():
            continue
        line, width = "", 0.0
        token, token_width = "", 0.0

        def flush_token(line: str, width: float, token: str, token_width: float):
            if not token:
                return line, width
            if width + token_width > max_em and line:
                lines.append(line)
                return token, token_width
            return line + token, width + token_width

        for char in paragraph:
            advance = _char_width(char)
            if advance == 1.0 or char.isspace():
                line, width = flush_token(line, width, token, token_width)
                token, token_width = "", 0.0
                if char.isspace() and not line:
                    continue
                if width + advance > max_em and line:
                    lines.append(line)
                    line, width = "", 0.0
                    if char.isspace():
                        continue
                line += char
                width += advance
            else:
                token += char
                token_width += advance
        line, width = flush_token(line, width, token, token_width)
        if line:
            lines.append(line)
    return lines


def compose_card_svg(
    svg: str,
    *,
    headnote: str = "",
    seal: bool = True,
) -> str:
    """Lay the work out as a card and return the composed SVG document."""
    document, _, _ = _compose(svg, headnote=headnote, seal=seal)
    return document


def card_size(svg: str, *, headnote: str = "", seal: bool = True) -> tuple[int, int]:
    """The card's width and height in its own units (the width is always 1080)."""
    _, width, height = _compose(svg, headnote=headnote, seal=seal)
    return width, height


def _compose(svg: str, *, headnote: str, seal: bool) -> tuple[str, int, int]:
    width = CARD_WIDTH
    content_width = width - MARGIN * 2

    lines = wrap_headnote(headnote or "", max_em=content_width / HEADNOTE_SIZE)
    truncated = len(lines) > MAX_HEADNOTE_LINES
    if truncated:
        lines = lines[:MAX_HEADNOTE_LINES]
        lines[-1] = lines[-1][:-1] + "…" if len(lines[-1]) > 1 else "…"

    viewbox, aspect = _work_viewbox(svg)
    fitted_width = float(content_width)
    fitted_height = content_width / max(aspect, 1 / MAX_PICTURE_ASPECT)
    work_x = MARGIN
    work_y = MARGIN

    # The band under the picture: the headnote, then the row the seal sits in.
    headnote_top = work_y + fitted_height + GAP
    headnote_block = len(lines) * HEADNOTE_LINE_HEIGHT
    has_footer = seal or bool(lines)
    footer_bottom = headnote_top + headnote_block + (FOOTER_ROW if seal else 0)
    footer_baseline = round(footer_bottom - 8)
    height = round(footer_bottom + MARGIN) if has_footer else round(work_y + fitted_height + MARGIN)

    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
        f'width="{width}" height="{height}" viewBox="0 0 {width} {height}">',
        f'<rect id="inku_card_ground" x="0" y="0" width="{width}" height="{height}" fill="{GROUND}"/>',
        f'<svg id="inku_card_work" x="{work_x:.2f}" y="{work_y:.2f}" '
        f'width="{fitted_width:.2f}" height="{fitted_height:.2f}" '
        f'viewBox="{viewbox}" preserveAspectRatio="xMidYMid meet">{_work_body(svg)}</svg>',
    ]

    if lines:
        parts.append('<g id="inku_card_headnote">')
        for index, line in enumerate(lines):
            baseline = headnote_top + HEADNOTE_LINE_HEIGHT * (index + 1) - 8
            parts.append(
                f'<text x="{MARGIN}" y="{baseline:.2f}" font-family="{FONT_FAMILY}" '
                f'font-size="{HEADNOTE_SIZE:.2f}" fill="{INK}">{escape(line)}</text>'
            )
        parts.append("</g>")

    if seal:
        parts.append(
            f'<text id="inku_card_seal" x="{width - MARGIN}" y="{footer_baseline}" '
            f'font-family="{FONT_FAMILY}" font-size="{FOOTER_SIZE:.2f}" fill="{SUBDUED}" '
            f'text-anchor="end" letter-spacing="2.67">inku</text>'
        )

    parts.append("</svg>")
    return "".join(parts), width, height


def build_card(
    svg: str,
    *,
    headnote: str = "",
    seal: bool = True,
    pixel_height: int | None = None,
) -> bytes:
    """Compose the card and rasterize it to PNG bytes.

    At the card's own size, or ``pixel_height`` pixels tall with the width
    following the card's shape (the clipboard copy asks for a chosen size).
    """
    document, width, height = _compose(svg, headnote=headnote, seal=seal)
    if pixel_height is not None:
        width, height = max(1, round(width * pixel_height / height)), pixel_height
    return svg_to_png(
        document,
        width=width,
        height=height,
        font_files=[str(FONT_PATH)],
    )
