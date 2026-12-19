"""Keep Web's SVG export fixtures aligned with the Server implementation."""
import json
from pathlib import Path

import pytest
from inku_server.api_core.routers.history import _inject_svg_desc


CASES = json.loads((Path(__file__).resolve().parents[2] / "fixtures/svg-desc-injection.json").read_text(encoding="utf-8"))


@pytest.mark.parametrize("case", CASES)
def test_svg_description_matches_shared_fixture(case):
    assert _inject_svg_desc(case["svg"], case["description"]) == case["expected"]
