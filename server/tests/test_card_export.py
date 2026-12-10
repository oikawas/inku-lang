"""Acceptance for the shareable card: the bundled font, and what gets typeset.

The font tests rasterize for real rather than stubbing the rasterizer. A stub
would keep passing if the bundled face went missing, which is the one failure
the card cannot survive: the headnote is Japanese, and a machine with no font
draws it as nothing at all rather than as a substitute.
"""

from io import BytesIO
from xml.etree import ElementTree

import pytest
from PIL import Image

from inku_analysis.rasterizer import svg_to_png
from inku_server.card_export import (
    headnote_lines,
    FONT_FAMILY,
    FONT_PATH,
    build_card,
    card_size,
    compose_card_svg,
)

SVG_NS = "{http://www.w3.org/2000/svg}"
CARD_WIDTH, MARGIN = 1080, 32
WORK_TO_PLATE, PLATE_PAD_TOP, PLATE_PAD_BOTTOM = 28, 28, 28
HEADNOTE_LINE_HEIGHT, TEXT_TO_FOOTER_GAP, FOOTER_ROW = 32, 22, 24

WORK = (
    '<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="1000" '
    'viewBox="0 0 1000 1000">'
    '<rect id="the_work_ground" width="1000" height="1000" fill="#ffffff"/>'
    '<circle id="the_work_mark" cx="500" cy="500" r="120" fill="#23201b"/>'
    "</svg>"
)

HEADNOTE = "夕立のあと、濡れた石の匂いだけが残っている"


def _elements(document: str) -> dict[str, ElementTree.Element]:
    root = ElementTree.fromstring(document)
    found = {}
    for node in root.iter():
        ident = node.get("id")
        if ident:
            found[ident] = node
    return found


def _picture_side() -> int:
    """The square WORK fills the card's width less the margin on both sides."""
    return CARD_WIDTH - 2 * MARGIN


def _headnote_band(line_count: int) -> tuple[int, int]:
    """Rows the headnote occupies under the square WORK, from the module's constants."""
    top = MARGIN + _picture_side() + WORK_TO_PLATE + PLATE_PAD_TOP
    return top, top + line_count * HEADNOTE_LINE_HEIGHT


def _band_ink(png: bytes, band: tuple[int, int]) -> tuple[int, int]:
    """Pixels darker than the card ground inside ``band``, and their drawn width."""
    image = Image.open(BytesIO(png)).convert("L")
    crop = image.crop((0, band[0], image.width, band[1]))
    mask = crop.point(lambda value: 255 if value < 160 else 0)
    box = mask.getbbox()
    count = mask.histogram()[255]
    return count, (box[2] - box[0]) if box else 0


# --- T-1: the bundled font is doing the drawing ------------------------------


def test_t1_bundled_font_puts_ink_in_the_headnote_band():
    """Through `build_card`, so it is the product's own font wiring being measured."""
    png = build_card(WORK, headnote=HEADNOTE)
    ink, _ = _band_ink(png, _headnote_band(1))
    assert ink > 0


def test_t1_control_without_the_font_the_same_band_is_empty():
    """The control for the test above. It has no discriminating power alone."""
    document = compose_card_svg(WORK, headnote=HEADNOTE)
    width, height = card_size(WORK, headnote=HEADNOTE)
    png = svg_to_png(document, width=width, height=height)
    ink, _ = _band_ink(png, _headnote_band(1))
    assert ink == 0


def test_t1_a_longer_headnote_is_drawn_wider():
    """Rules out an implementation that draws a constant regardless of the text."""
    widths = []
    for text in ("石", "石の匂いだけが残っている"):
        png = build_card(WORK, headnote=text)
        _, drawn = _band_ink(png, _headnote_band(1))
        widths.append(drawn)
    assert widths[0] > 0
    assert widths[1] > widths[0] * 2


# --- T-2: three things are typeset, each matched against its source -----------


def test_t2_the_picture_is_the_work_itself():
    found = _elements(compose_card_svg(WORK, headnote=HEADNOTE))
    assert "inku_card_work" in found
    nested = found["inku_card_work"]
    assert nested.tag == f"{SVG_NS}svg"
    inner_ids = {node.get("id") for node in nested.iter()}
    assert {"the_work_ground", "the_work_mark"} <= inner_ids


def test_t2_the_headnote_is_the_source_text():
    found = _elements(compose_card_svg(WORK, headnote=HEADNOTE))
    lines = found["inku_card_headnote"].findall(f"{SVG_NS}text")
    assert "".join(line.text or "" for line in lines) == HEADNOTE


def test_t2_the_card_carries_no_seed():
    # The author took the seed line off the card (2026-11-28).
    document = compose_card_svg(WORK, headnote=HEADNOTE)
    assert "inku_card_seed" not in _elements(document)
    assert "seed" not in document


def test_t2_the_seal_reads_inku():
    found = _elements(compose_card_svg(WORK, headnote=HEADNOTE))
    seal = found["inku_card_seal"]
    texts = seal.findall(f"{SVG_NS}text")
    rects = seal.findall(f"{SVG_NS}rect")
    assert len(texts) == 1 and texts[0].text == "inku"
    assert len(rects) == 15


def test_t2_optional_title_date_and_model_render_when_requested():
    document = compose_card_svg(
        WORK,
        headnote=HEADNOTE,
        seal=True,
        title="夕立のあと",
        date="2026.12.09",
        model="claude-sonnet-4",
    )
    found = _elements(document)
    assert "inku_card_plate" in found
    assert "inku_card_title" in found
    assert "".join(t.text or "" for t in found["inku_card_title"].findall(f"{SVG_NS}text")) == "夕立のあと"
    assert found["inku_card_meta"].text == "2026.12.09  ·  claude-sonnet-4"


def test_t2_card_date_and_model_label_helpers():
    from inku_server.api_core.routers.history import _card_date_label, _card_model_label

    assert _card_date_label("2026-12-09T01:30:00+09:00") == "2026.12.08"
    assert _card_date_label("2026-12-09T12:00:00Z") == "2026.12.09"
    assert _card_date_label("abcd-ef-gh") == ""
    assert _card_date_label(0) == ""
    assert _card_date_label(-100) == ""
    assert _card_date_label(1796800000000) == "2026.12.09"
    assert _card_model_label({"stage2_model": "   ", "stage1_model": "openai:gpt-5"}) == "gpt-5"
    assert _card_model_label({"stage2_model": "llama3:8b"}) == "llama3:8b"
    assert _card_model_label({"stage2_model": "gemini:gemma-4-31b-it"}) == "gemma-4-31b-it"
    assert _card_model_label({"stage2_model": "openai:", "stage1_model": "claude-sonnet-4"}) == "openai:"
    assert _card_model_label({"stage2_model": "chatgpt:gpt-6.2-sol"}) == "gpt-6.2-sol"
    assert _card_model_label({"stage2_model": "ChatGPT:gpt-6.2-sol"}) == "gpt-6.2-sol"
    assert _card_model_label({"stage2_model": "ollama-cloud:gpt-oss:120b"}) == "gpt-oss:120b"
    assert _card_model_label({"stage2_model": "ovms:gemma3-4b-api"}) == "gemma3-4b-api"
    assert _card_model_label({"stage2_model": "anthropic:claude-opus-4-7"}) == "claude-opus-4-7"
    assert _card_model_label({"stage2_model": "deepseek:deepseek-chat"}) == "deepseek-chat"
    assert _card_model_label({"stage2_model": "chatgpt:"}) == "chatgpt:"


def test_t2_card_model_label_strips_every_catalog_provider():
    from inku_server.api_core.routers.history import _card_model_label
    from inku_server.model_settings import catalog_provider_ids

    ids = catalog_provider_ids()
    assert {"openai", "anthropic", "gemini", "nvidia", "ollama", "ollama-cloud", "ovms", "chatgpt"} <= ids
    for provider_id in ids:
        assert _card_model_label({"stage2_model": f"{provider_id}:some-model"}) == "some-model"


# --- T-3: the seal comes off -------------------------------------------------


def test_t3_seal_on_puts_exactly_one_seal_in():
    found = _elements(compose_card_svg(WORK, headnote=HEADNOTE, seal=True))
    assert sum(1 for key in found if key == "inku_card_seal") == 1


def test_t3_seal_off_puts_none_in():
    document = compose_card_svg(WORK, headnote=HEADNOTE, seal=False)
    assert "inku_card_seal" not in _elements(document)
    assert ">inku<" not in document


# --- T-4: the card takes the work's shape ----------------------------------

WIDE_WORK = WORK.replace('width="1000" height="1000" viewBox="0 0 1000 1000"',
                         'width="1600" height="1000" viewBox="0 0 1600 1000"')


def _expected_height(picture_height: float, lines: int, seal: bool = True) -> int:
    has_text = lines > 0
    if not has_text and not seal:
        return round(MARGIN + picture_height + MARGIN)
    y = MARGIN + picture_height + WORK_TO_PLATE + PLATE_PAD_TOP + lines * HEADNOTE_LINE_HEIGHT
    if seal:
        if has_text:
            y += TEXT_TO_FOOTER_GAP
        y += FOOTER_ROW
    return round(y + PLATE_PAD_BOTTOM)


@pytest.mark.parametrize(("work", "picture_height"), [(WORK, 1016), (WIDE_WORK, 1016 / 1.6)])
def test_t4_the_picture_spans_the_width_and_the_band_sits_under_it(work, picture_height):
    found = _elements(compose_card_svg(work, headnote=HEADNOTE))
    picture = found["inku_card_work"]
    assert float(picture.get("x")) == MARGIN
    assert float(picture.get("y")) == MARGIN
    assert float(picture.get("width")) == _picture_side()
    assert float(picture.get("height")) == pytest.approx(picture_height, abs=0.01)
    png = build_card(work, headnote=HEADNOTE)
    assert Image.open(BytesIO(png)).size == (1080, _expected_height(picture_height, 1))


def test_a_chosen_height_sizes_the_card_and_keeps_its_shape():
    # The clipboard copy asks for the bitmap's height; the width follows the card's shape.
    width, height = card_size(WORK, headnote=HEADNOTE)
    png = build_card(WORK, headnote=HEADNOTE, pixel_height=540)
    assert Image.open(BytesIO(png)).size == (round(width * 540 / height), 540)


# --- T-9: a work with no headnote -------------------------------------------


def test_t9_a_work_without_a_headnote_still_produces_a_card():
    document = compose_card_svg(WORK, headnote="")
    found = _elements(document)
    assert "inku_card_headnote" not in found
    assert "inku_card_work" in found
    png = build_card(WORK, headnote="")
    image = Image.open(BytesIO(png))
    assert image.size == (1080, _expected_height(_picture_side(), 0))


def test_the_family_written_into_the_svg_is_the_one_the_bundled_file_answers_to():
    """resvg matches on the typographic family name; a mismatch draws nothing."""
    assert FONT_PATH.exists()
    assert f'font-family="{FONT_FAMILY}"' in compose_card_svg( WORK, headnote=HEADNOTE)


def test_the_headnote_breaks_as_the_shared_fixture_says():
    """One fixture serves the core, the Server, Swift and Android."""
    import json
    from pathlib import Path

    fixture = json.loads((Path(__file__).resolve().parents[2] / "fixtures" / "card-headnote-wrap.json").read_text())
    for case in fixture["cases"]:
        if "max_lines" in case:
            continue
        assert headnote_lines(case["text"], max_em=case["max_em"]) == case["lines"], case["name"]


def test_the_card_uses_the_original_text_before_the_input():
    """The route sets ``source_text or input``; the card takes whatever it is given."""
    import inspect

    from inku_server.api_core.routers import history

    assert 'item.get("source_text") or item.get("input")' in inspect.getsource(history.api_history_export_card)
