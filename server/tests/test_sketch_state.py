"""Saved sketch metadata compatibility after the Stage 0.5 producer retirement."""

from __future__ import annotations

import pytest
from pydantic import ValidationError

from inku_server.api_core.models import HistoryPostBody, HistoryItem
from inku_server.api_core.routers.history import _derived_sketch_state
from inku_server.sketch import SKETCH_STATES, SketchDetail, sketch_state_of


DESCRIPTION = "ひさかたの光のどけき春の日にしづ心なく花の散るらむ"


def test_saved_sketch_state_vocabulary_and_derivation() -> None:
    assert SKETCH_STATES == ("fine", "coarse", "fallback", "off", "not_applicable", "not_needed", "supplemented")
    assert sketch_state_of(None, requested=False, has_description=True) == "off"
    assert sketch_state_of(None, requested=False, has_description=False) == "not_applicable"
    assert (
        sketch_state_of(
            SketchDetail(text="x", grain="fine", fallback_used=True),
            requested=True,
            has_description=True,
        )
        == "fallback"
    )


def test_client_saved_score_derives_sketch_state_when_omitted() -> None:
    base = {"input": DESCRIPTION, "score": {"instructions": []}, "at": 1}
    assert _derived_sketch_state(HistoryPostBody(**base)) == "off"
    assert (
        _derived_sketch_state(
            HistoryPostBody(**base, sketch_text="円がある。", sketch_grain="coarse")
        )
        == "coarse"
    )


def test_unknown_saved_sketch_state_is_refused() -> None:
    with pytest.raises(ValidationError):
        HistoryPostBody(
            input=DESCRIPTION,
            score={"instructions": []},
            at=1,
            sketch_state="sketched",
        )


def test_saved_sketch_state_survives_history_response_model() -> None:
    item = HistoryItem(
        id="sketch-state-read",
        at=1,
        input=DESCRIPTION,
        score={},
        svg="",
        elapsed_ms=0,
        sketch_text="円がある。",
        sketch_grain="fine",
        sketch_state="fine",
    )
    assert item.sketch_state == "fine"


def test_a_sketch_request_belongs_to_one_description_operation() -> None:
    from inku_server.pipeline_product import sketch_request_for

    assert sketch_request_for("description", {}) == {"mode": "off"}
    assert sketch_request_for("description", {"sketch": "on"}) == {"mode": "on"}
    assert sketch_request_for(
        "description", {"sketch": "on", "sketch_text": " 広い湿原。 "}
    ) == {"mode": "supplied", "text": "広い湿原。"}
    assert sketch_request_for("direct_ddl", {"sketch": "on"}) == {"mode": "off"}


def test_saved_columns_say_what_the_sketch_did() -> None:
    import copy
    import json
    from pathlib import Path
    from inku_server.saved_work import saved_work

    path = Path(__file__).resolve().parents[2] / "persistence/fixtures/d3b-row-cases.json"
    request = json.loads(path.read_text())["cases"][0]["request"]
    for sketch, state, text in [
        (None, "off", None),
        ({"state": "supplemented", "always": False, "text": "広い湿原。"}, "supplemented", "広い湿原。"),
        ({"state": "supplied", "always": False, "text": "葦の列。"}, "supplemented", "葦の列。"),
        ({"state": "not_needed", "always": False, "text": None}, "not_needed", None),
        ({"state": "fallback", "always": False, "text": None}, "fallback", None),
    ]:
        row = copy.deepcopy(request)
        row["snapshot"]["sketch"] = sketch
        facts = saved_work(row)["row_facts"]
        assert (facts["sketch_state"], facts["sketch_text"], facts["sketch_grain"]) == (state, text, None)
