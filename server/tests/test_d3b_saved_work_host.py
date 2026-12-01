"""The Server binding follows the shared D-3b contracts."""
import copy
import json
from pathlib import Path

import pytest

from inku_server import db
from inku_server.saved_work import saved_work

FIXTURES = Path(__file__).resolve().parents[2] / "persistence" / "fixtures"


def cases(name):
    return json.loads((FIXTURES / (name + ".json")).read_text())["cases"]


@pytest.mark.parametrize("case", cases("d3b-row-cases"), ids=lambda case: case["id"])
def test_row_facts(case):
    answer = saved_work(case["request"])
    assert answer["outcome"] == "ok", answer
    facts = answer["row_facts"]
    for key, expected in case.get("expected", {}).items():
        assert facts[key] == expected
    if "expected_plugin_diagnostic" in case:
        assert case["expected_plugin_diagnostic"] in facts["pipeline_diagnostics"]["plugin_diagnostics"]


@pytest.mark.parametrize("case", cases("d3b-inherit-cases"), ids=lambda case: case["id"])
def test_inherit(case):
    answer = saved_work(case["request"])
    assert answer["outcome"] == "ok", answer
    for key, expected in case["expected"].items():
        assert answer["inherit"][key] == expected
    if "expected_diagnostics" in case:
        assert answer["diagnostics"] == case["expected_diagnostics"]


@pytest.mark.parametrize("case", cases("edit-decision-cases"), ids=lambda case: case["id"])
def test_edit_decision(case):
    answer = saved_work(case["request"])
    assert answer["outcome"] == "ok", answer
    assert answer["decision"] == case["expected"]


@pytest.mark.parametrize("case", cases("d3b-render-hash-cases"), ids=lambda case: case["id"])
def test_backfill_and_row_hash_agree(case):
    rows = cases("d3b-row-cases")
    row = next(row for row in rows if row["id"] == {
        "real-image-performance": "actual-image-performance",
        "android-direct-ddl-projection": "android-direct-ddl-projection",
        "swift-direct-ddl-performance": "swift-direct-ddl-performance",
    }[case["id"]])
    facts = saved_work(copy.deepcopy(row["request"]))["row_facts"]
    performance = case["performance"]
    options, metadata = performance["options"], performance["metadata"]
    backfill_item = {"score": performance["score"], "render_seed": options.get("render_seed"),
                     "render_wild": options.get("wild"), "render_engine_id": metadata.get("render_engine_id"),
                     "render_engine_version": metadata.get("render_engine_version"),
                     "render_color_catalog_id": options.get("catalog_id"), "catalog_id": options.get("catalog_id")}
    assert facts["render_hash"] == db.render_hash_for_item(backfill_item) == case["expected"]


def test_server_edit_uses_core_runtime_keys_and_record_options():
    from inku_server.pipeline_api import _edit_decision
    before = {"render_seed": "7", "chatgpt_profile": "private", "history_input": "old"}
    after = {"render_seed": "7", "chatgpt_profile": "new", "history_input": "new"}
    assert _edit_decision({}, {}, before, after, "old", "changed") == "commit"
    assert _edit_decision({}, {}, before, after, "old", "old") == "fork"
    assert _edit_decision({}, {}, before, {**before, "render_seed": "8"}, "old", "changed") == "fork"
