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


def _compose(
    svg: str,
    *,
    headnote: str,
    seal: bool,
    title: str = "",
    date: str = "",
    model: str = "",
) -> tuple[str, int, int]:
    payload: dict[str, object] = {
        "action": "card_svg",
        "work_svg": svg,
        "headnote": headnote or "",
        "seal": seal,
    }
    if title:
        payload["title"] = title
    if date:
        payload["date"] = date
    if model:
        payload["model"] = model
    answer = saved_work(payload)
    if answer.get("outcome") != "ok":
        raise ValueError(f"card core refused: {answer.get('code')}: {answer.get('reason')}")
    return answer["svg"], answer["width"], answer["height"]


def compose_card_svg(
    svg: str,
    *,
    headnote: str = "",
    seal: bool = True,
    title: str = "",
    date: str = "",
    model: str = "",
) -> str:
    """Lay the work out as a card and return the composed SVG document."""
    document, _, _ = _compose(svg, headnote=headnote, seal=seal, title=title, date=date, model=model)
    return document


def card_size(
    svg: str,
    *,
    headnote: str = "",
    seal: bool = True,
    title: str = "",
    date: str = "",
    model: str = "",
) -> tuple[int, int]:
    """The card's width and height in its own units."""
    _, width, height = _compose(svg, headnote=headnote, seal=seal, title=title, date=date, model=model)
    return width, height


_MAX_CARD_RASTER_DIM = 8192
_MAX_CARD_RASTER_PIXELS = 16_777_216


def build_card(
    svg: str,
    *,
    headnote: str = "",
    seal: bool = True,
    pixel_height: int | None = None,
    title: str = "",
    date: str = "",
    model: str = "",
) -> bytes:
    """Compose the card and rasterize it at its own or a chosen height."""
    document, width, height = _compose(svg, headnote=headnote, seal=seal, title=title, date=date, model=model)
    if pixel_height is not None:
        derived_width = max(1, round(width * pixel_height / height))
        if derived_width > _MAX_CARD_RASTER_DIM or derived_width * pixel_height > _MAX_CARD_RASTER_PIXELS:
            raise ValueError(f"card raster size {derived_width}x{pixel_height} exceeds limit")
        return svg_to_png(document, width=None, height=pixel_height, font_files=[str(FONT_PATH)])
    return svg_to_png(document, width=width, height=height, font_files=[str(FONT_PATH)])
