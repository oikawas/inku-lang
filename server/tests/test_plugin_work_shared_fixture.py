"""The Server boundary follows the shared plugin work cases."""
import json
from pathlib import Path

import pytest

from inku_server.ddl_export import build_ddl_export, import_ddl
from inku_server.saved_work import saved_work

FIXTURES = Path(__file__).resolve().parents[2] / "persistence" / "fixtures"
CASES = json.loads((FIXTURES / "plugin-work-cases.json").read_text())["cases"]


@pytest.mark.parametrize("case", CASES, ids=lambda case: case["id"])
def test_shared_work_cases(case):
    request = case["request"]
    action = request["action"]
    if action == "ddl_import":
        try:
            answer = import_ddl(request["text"], request.get("language"))
        except ValueError as error:
            answer = {"outcome": "refused", "reason": str(error)}
    elif action == "ddl_export":
        try:
            result = build_ddl_export(request["ddl"], request["language"], request.get("definitions", []),
                                      request.get("summaries", []), request.get("exported_from"),
                                      locks=request.get("locks", []), ddl_source_origin=request.get("ddl_source_origin"))
            answer = {"outcome": "ok", "file": result}
        except ValueError as error:
            answer = {"outcome": "refused", "reason": str(error)}
    else:
        # Opaque stored bytes are passed through the same Server binding boundary.
        answer = saved_work(request)
    for pointer, expected in case["at"].items():
        value = answer
        for key in pointer.lstrip("/").split("/"):
            value = value[key.replace("~1", "/").replace("~0", "~")]
        assert value == expected, (case["id"], pointer)


def test_shared_export_fixture():
    fixture = json.loads((FIXTURES / "plugin-work-host-export.json").read_text())
    for case in fixture["cases"]:
        request = case["request"]
        assert build_ddl_export(request["ddl"], request["language"], request["definitions"],
                                request["summaries"], request.get("exported_from"),
                                locks=request["locks"]) == case["expected_file"]


HOST_CONTEXT = json.loads((FIXTURES / "plugin-work-host-context.json").read_text())


@pytest.mark.parametrize("case", HOST_CONTEXT["cases"], ids=lambda case: case["id"])
def test_shared_host_context(case, monkeypatch):
    from copy import deepcopy
    from inku_server import macro_catalog

    base = HOST_CONTEXT["base"]
    saved = deepcopy(base["context"])
    if "lock_digest" in case:
        saved["document"]["macro_locks"][0]["digest"] = case["lock_digest"]
    kind = case["work_kind"]
    data = {"metadata": {}} if kind == "legacy" else saved
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "packages", lambda: ())
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "is_enabled",
                        lambda name: name not in case["disabled_packages"])
    answer = macro_catalog.work_plugin_context(work_kind=kind, language="ja",
        config={"definitions": [], "macro_summaries": [], "prompt_limits": {"max_catalog_entries": 64},
                "colors": {"render_seed": "42"}},
        stored_bytes=json.dumps(data, ensure_ascii=False).encode(), draw_kind=case.get("draw_kind"))
    expected = {**base["expected"], **case["expected_overrides"]}
    for key, value in expected.items():
        assert answer[key] == value, (case["id"], key)


HOST_CATALOG = json.loads((FIXTURES / "plugin-work-host-catalog.json").read_text())


@pytest.mark.parametrize("case", HOST_CATALOG["cases"], ids=lambda case: case["id"])
def test_shared_imported_catalog(case, monkeypatch):
    from copy import deepcopy
    from inku_server import macro_catalog

    package_file = FIXTURES.parents[1] / "core/crates/inku-ddl/assets/nature-leaves-v2/package.json"
    package = json.loads(package_file.read_text())
    definition = deepcopy(package["words"][case["input"]["word_index"]]["definition"])
    definition["version"] = case["input"]["version"]
    definition.update(case["input"].get("definition_changes", {}))
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "packages", lambda: ())
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "is_enabled", lambda _name: True)
    answer = macro_catalog.resolve_new_work_macro_catalog(None,
        {"language": case["input"]["language"], "definitions": [], "macro_summaries": [],
         "prompt_limits": {"max_catalog_entries": case["input"]["maximum_entries"]}},
        [{"definition": definition, "note": case["input"]["note"]}])
    assert answer["diagnostics"] == case["expected"]["diagnostics"]
    assert answer["macro_summaries"][0] == case["expected"]["summary"]
    assert answer["definition_locks"][0]["qualified_name"] == case["expected"]["qualified_name"]


def test_web_import_route_uses_core_and_refuses_invalid_definition():
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from inku_server.api_core.deps import _current_user
    from inku_server.api_core.routers.render import router

    app = FastAPI()
    app.include_router(router)
    app.dependency_overrides[_current_user] = lambda: {"id": "author"}
    with TestClient(app) as client:
        good = client.post("/api/ddl-export/import", json={"text": "draw a line.", "language": "en"})
        assert good.status_code == 200
        assert good.json()["ddl"] == "draw a line."
        bad_file = {"schema": "inku.ddl-export.v2", "saijiki": "inku.saijiki.v4", "ddl": "x",
                    "plugins": [{"definition": {}}]}
        bad = client.post("/api/ddl-export/import", json={"text": json.dumps(bad_file), "language": "en"})
        assert bad.status_code == 422
        assert bad.json()["detail"] == "ddl_export_invalid_plugin"
        for schema in ("inku.history_item", "inku.ddl-export.v2"):
            old_file = {"schema": schema, "saijiki": "inku.saijiki.v4", "expanded_ddl": "draw a line."}
            imported = client.post("/api/ddl-export/import", json={"text": json.dumps(old_file), "language": "en"})
            assert imported.status_code == 200
            assert imported.json()["ddl"] == "draw a line."
            assert imported.json()["ddl_source_origin"] == "legacy_expanded"


def test_saved_english_export_preserves_language_null_and_origin(monkeypatch):
    from types import SimpleNamespace
    from inku_server import macro_catalog
    from inku_server.pipeline_api import PipelineService

    manager = macro_catalog.PLUGIN_PACKAGE_MANAGER
    monkeypatch.setattr(manager, "packages", lambda: ())
    monkeypatch.setattr(manager, "is_enabled", lambda _name: False)
    history = SimpleNamespace(source=None, metadata={"ddl_source_origin": "legacy_expanded"})
    stored = {"config": {"language": "en", "definitions": [], "macro_summaries": [], "compiler": None},
              "document": {"macro_locks": []}}
    linked = SimpleNamespace(history=history, usable_context_bytes=json.dumps(stored).encode())
    service = PipelineService.__new__(PipelineService)
    service.store = SimpleNamespace(read_linked_history=lambda *_: linked)
    service.config_for = lambda *_: {"definitions": [], "macro_summaries": [],
                                    "prompt_limits": {"max_catalog_entries": 64}}
    exported = service.ddl_export("author", "old-work")
    assert exported["language"] == "en"
    assert exported["ddl"] is None
    assert exported["ddl_source_origin"] == "legacy_expanded"


def test_web_import_uses_file_language_for_ambiguous_ddl():
    package_file = FIXTURES.parents[1] / "core/crates/inku-ddl/assets/nature-leaves-v2/package.json"
    definition = json.loads(package_file.read_text())["words"][0]["definition"]
    file = {"schema": "inku.ddl-export.v2", "saijiki": "inku.saijiki.v4", "language": "en",
            "ddl": "123", "plugins": [{"definition": definition}]}
    answer = import_ddl(json.dumps(file, ensure_ascii=False), "ja")
    assert answer["names"] == ["{young leaves}"]


def test_manifest_refusal_reaches_the_server_with_its_code(monkeypatch):
    from inku_server import macro_catalog
    from inku_server.pipeline_candidate import CandidateHostError

    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "packages", lambda: ())
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "is_enabled", lambda _name: True)
    legacy = {"metadata": {"render_canvas_aspect_id": "not-real"}}
    with pytest.raises(CandidateHostError) as refused:
        macro_catalog.work_plugin_context(work_kind="legacy", language="ja",
            config={"definitions": [], "macro_summaries": [], "prompt_limits": {"max_catalog_entries": 64},
                    "colors": {"render_seed": "42"}},
            stored_bytes=json.dumps(legacy).encode())
    assert str(refused.value) == "unknown_canvas_format"
