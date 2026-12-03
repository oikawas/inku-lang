"""Compose a shared card with core and rasterize it with the bundled font."""

from __future__ import annotations

from pathlib import Path

from inku_analysis.rasterizer import svg_to_png

from .saved_work import saved_work

FONT_DIR = Path(__file__).parent / "fonts"
FONT_PATH = FONT_DIR / "NotoSerifJP-Variable.ttf"
FONT_FAMILY = "Noto Serif JP"


def headnote_lines(text: str, *, max_em: float) -> list[str]:
    """The core's headnote lines, up to its default of six."""
    answer = saved_work({"action": "card_headnote_lines", "text": text, "max_em": max_em})
    if answer.get("outcome") != "ok":
        raise ValueError(f"card headnote core refused: {answer.get('code')}: {answer.get('reason')}")
    return answer["lines"]


def _compose(svg: str, *, headnote: str, seal: bool) -> tuple[str, int, int]:
    answer = saved_work({"action": "card_svg", "work_svg": svg, "headnote": headnote or "", "seal": seal})
    if answer.get("outcome") != "ok":
        raise ValueError(f"card core refused: {answer.get('code')}: {answer.get('reason')}")
    return answer["svg"], answer["width"], answer["height"]


def compose_card_svg(svg: str, *, headnote: str = "", seal: bool = True) -> str:
    """Lay the work out as a card and return the composed SVG document."""
    document, _, _ = _compose(svg, headnote=headnote, seal=seal)
    return document


def card_size(svg: str, *, headnote: str = "", seal: bool = True) -> tuple[int, int]:
    """The card's width and height in its own units."""
    _, width, height = _compose(svg, headnote=headnote, seal=seal)
    return width, height


def build_card(svg: str, *, headnote: str = "", seal: bool = True, pixel_height: int | None = None) -> bytes:
    """Compose the card and rasterize it at its own or a chosen height."""
    document, width, height = _compose(svg, headnote=headnote, seal=seal)
    if pixel_height is not None:
        width, height = max(1, round(width * pixel_height / height)), pixel_height
    return svg_to_png(document, width=width, height=height, font_files=[str(FONT_PATH)])
