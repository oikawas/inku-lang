"""Server description edges match the shared core without changing identity."""

import json
from pathlib import Path

import pytest
from fastapi import HTTPException
from pydantic import ValidationError

from inku_server import composition_theses, mora, pipeline_api, syllables
from inku_server.api_core.models import HistoryPostBody
from inku_server.api_core.routers.history import _derived_sketch_state
from inku_server.api_core.routers.render import InterpretRequest, PaintRequest
from inku_server.description_whitespace import trim_description_whitespace


def test_edge_whitespace_matches_shared_core_fixture():
    fixture = Path(__file__).resolve().parents[2] / "core/crates/inku-pipeline/tests/fixtures/batch-lines.json"
    cases = json.loads(fixture.read_text(encoding="utf-8"))["cases"]
    example = next(case for case in cases if case["id"] == "whitespace-set-and-non-whitespace")
    lines = example["request"]["text"].split("\n")
    assert [trim_description_whitespace(line) for line in lines] == [
        line["text"] for line in example["result"]["lines"]
    ]
    assert trim_description_whitespace("\u0085\u2028\u2029\ufeff雪\ufeff\u000a\u000d") == "雪"
    assert trim_description_whitespace("\u001c\u001d\u001e\u001f") == "\u001c\u001d\u001e\u001f"


@pytest.mark.parametrize("request_type", [InterpretRequest, PaintRequest])
def test_paint_and_interpret_validate_core_whitespace(request_type):
    with pytest.raises(ValidationError):
        request_type(description="\ufeff\u0085")
    assert request_type(description="\u001c").description == "\u001c"


def test_label_only_refusal_uses_core_whitespace(monkeypatch):
    monkeypatch.setattr(pipeline_api, "pipeline_description", lambda _: "\ufeff\u0085")
    with pytest.raises(HTTPException) as refusal:
        pipeline_api._drawn_description("[label]\ufeff")
    assert refusal.value.status_code == 400
    monkeypatch.setattr(pipeline_api, "pipeline_description", lambda _: "\u001c")
    assert pipeline_api._drawn_description("[label]\u001c") == "\u001c"


def test_saved_sketch_state_uses_description_whitespace():
    def state(description):
        return _derived_sketch_state(HistoryPostBody(input=description, score={"instructions": []}, at=1))

    assert state("\ufeff\u0085") == "not_applicable"
    assert state("\u001c") == "off"


def test_meters_trim_whitespace_and_leave_non_whitespace(monkeypatch):
    monkeypatch.setattr(mora, "pipeline_description", lambda text: text or "")
    monkeypatch.setattr(syllables, "pipeline_description", lambda text: text or "")
    seen = []
    monkeypatch.setattr(mora, "_phrase_mora", lambda phrase, _: seen.append(phrase) or 1)
    assert mora.count_mora("\ufeff雪\ufeff").phrases == [1]
    assert seen == ["雪"]
    monkeypatch.setattr(syllables, "_line_syllables", lambda line, _: len(line))
    assert syllables.count_syllables("one\n\ufeff\n\u001c\ntwo").lines == [3, 1, 3]


def test_empty_thesis_description_refused_after_core_trim(monkeypatch):
    monkeypatch.setattr(composition_theses, "pipeline_description", lambda text: text)
    with pytest.raises(composition_theses.ThesesRefused) as refusal:
        composition_theses.propose_theses("owner", {"source_text": "\ufeff\u0085", "description_ddl": {"reading": {}}}, "model")
    assert refusal.value.code == "not_a_read_and_draw_work"
