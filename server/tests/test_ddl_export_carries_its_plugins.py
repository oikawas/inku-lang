"""A v2 DDL export carries definitions selected by the work's saved locks."""

from __future__ import annotations

import pytest

from inku_server.ddl_export import DDL_EXPORT_SCHEMA, build_ddl_export
from inku_server.pipeline_candidate import CandidateHostError
from inku_server.pipeline_product import RunOptions


def _definition(heading: str, version: str = "1.0.0") -> dict:
    return {"schema": "inku.macro-definition.v1", "namespace": "Nature", "heading": heading,
            "version": version, "parameters": {}, "components": {}, "body": []}


def test_export_keeps_only_locked_definitions_with_notes_independent_of_spelling():
    exported = build_ddl_export(
        "背景を白で埋める。\n｛若葉｝。",
        "ja",
        [_definition("紅葉"), _definition("若葉"), _definition("若葉", "2.0.0")],
        ["紅葉の要約", "若葉の要約", "重複"],
        {"build_number": "1104"},
        locks=[{"qualified_name": "Nature.若葉", "version": "1.0.0", "digest": "saved"}],
    )
    assert exported["schema"] == DDL_EXPORT_SCHEMA
    assert exported["ddl"].endswith("｛若葉｝。")
    assert exported["plugins"] == [{"definition": _definition("若葉"), "note": "若葉の要約"}]
    assert build_ddl_export("中央に赤い円を置く。", "ja")["plugins"] == []


def test_imported_plugins_are_bounded_options_for_a_new_work_only():
    assert RunOptions.model_validate({"imported_plugins": [{"definition": _definition("若葉")}]}).imported_plugins
    with pytest.raises(ValueError):
        RunOptions.model_validate({"imported_plugins": [{"definition": {}, "extra": 1}]})
    assert CandidateHostError("imported_plugins_require_new_work")


def test_a_lock_carries_the_definition_even_when_ddl_does_not_name_it():
    definition = {**_definition("YoungLeaves", "2.0.0"), "aliases": ["若葉"]}
    exported = build_ddl_export("背景を白で埋める。", "ja", [definition], ["若葉の要約"],
                                locks=[{"qualified_name": "Nature.YoungLeaves", "version": "2.0.0", "digest": "saved"}])
    assert exported["plugins"] == [{"definition": definition, "note": "若葉の要約"}]
