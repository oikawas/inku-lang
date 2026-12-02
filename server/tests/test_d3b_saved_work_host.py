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


@pytest.mark.parametrize("case", cases("d3b-render-hash-cases"), ids=lambda case: case["id"])
def test_backfill_writes_the_shared_row_identity(case):
    import logging
    from sqlalchemy import create_engine, text
    from inku_server.persistence.history import HistoryRenderHashBackfill

    engine = create_engine("sqlite:///:memory:")
    performance = case["performance"]
    options, metadata = performance["options"], performance["metadata"]
    with engine.begin() as conn:
        conn.execute(text("""CREATE TABLE history (
            id TEXT PRIMARY KEY, input TEXT, ddl TEXT, score TEXT, svg TEXT, catalog_id TEXT,
            render_build_number TEXT, render_engine_id TEXT, render_engine_version TEXT,
            render_color_catalog_id TEXT, render_color_catalog_name TEXT, render_color_catalog_sub TEXT,
            render_color_map TEXT, render_canvas_aspect TEXT, render_canvas_aspect_id TEXT,
            render_canvas_aspect_ratio REAL, render_seed TEXT, composition_seed TEXT, render_hash TEXT)
        """))
        conn.execute(text("""INSERT INTO history (id, score, render_seed, catalog_id, render_engine_id,
                            render_engine_version) VALUES ('work', :score, :seed, :catalog, :engine, :version)"""),
                     {"score": json.dumps(performance["score"]), "seed": options.get("render_seed"),
                      "catalog": options.get("catalog_id"), "engine": metadata.get("render_engine_id"),
                      "version": metadata.get("render_engine_version")})
        HistoryRenderHashBackfill(engine, text, logging.getLogger(__name__), db.render_hash_for_item).backfill(conn)
        assert conn.execute(text("SELECT render_hash FROM history WHERE id='work'")).scalar_one() == case["expected"]
    engine.dispose()


def test_saved_parent_inherit_uses_core_records_and_image_policy():
    from types import SimpleNamespace
    from inku_server.pipeline_api import linked_source_work
    from inku_server.persistence.variation_authority import LegacyHistoryRecord

    case = cases("d3b-inherit-cases")[0]
    request = case["request"]
    history = LegacyHistoryRecord(history_id="parent", description="words", source="ddl", score_json="{}",
                                  svg="", authority="ddl_authoritative", metadata=request["history"])
    linked = SimpleNamespace(history=history, usable_context_bytes=request["bytes"].encode(),
                             host_options={}, macro_catalog={})
    ddl_child = linked_source_work(linked, "ddl_edit")
    description_child = linked_source_work(linked, "description_edit")
    assert ddl_child["image_provenance"] == case["expected"]["image_provenance"]
    assert ddl_child["image_ddl"] == case["expected"]["image_ddl"]
    assert "image_provenance" not in description_child
    assert "image_ddl" not in description_child


def test_unsaved_execution_fork_keeps_snapshot_records_without_build(monkeypatch):
    from types import SimpleNamespace
    from inku_server.pipeline_api import AuthorDdlBody, PipelineService
    import inku_server.saved_work as saved_module

    calls = []
    actual = saved_module.saved_work
    def observe(request):
        calls.append(request["action"])
        return actual(request)
    monkeypatch.setattr(saved_module, "saved_work", observe)
    snapshot = {"completion_ranges": {"records": []}, "laws_layers": {"layers": []},
                "laws_basis": {"description": "record"}}
    run = SimpleNamespace(
        view=lambda: {"authority": {"revision": "1"}, "busy": False,
                      "document": {"source": "old"}, "variation_id": "parent"},
        snapshot=lambda: snapshot, config={}, context={"host_options": {"render_seed": "7"}})
    service = object.__new__(PipelineService)
    service.execution = lambda _owner, _id: run
    service.store = SimpleNamespace(read=lambda _owner, _id: {"authority": {"revision": "1"}})
    service.prepare_for = lambda *_args: ({}, {"host_options": {"render_seed": "8"}})
    selected = {}
    def start(_owner, _kind, _text, **kwargs):
        selected.update(kwargs)
        return {"execution_id": "new"}
    service.start = start
    assert service.author_ddl("owner", "execution", AuthorDdlBody(expected_revision="1", source="new")) == {
        "execution_id": "new"}
    assert calls == ["edit_decision", "edit_decision"]
    for key, value in snapshot.items():
        assert selected["source_work"][key] == value


def test_saved_row_plugin_diagnostics_keep_original_greek_name(monkeypatch):
    from inku_server import macro_catalog
    from inku_server.pipeline_candidate import PipelineBinding
    from inku_server.pipeline_product import ProductPipelineEffects

    case = cases("d3b-row-cases")[1]
    request = case["request"]
    data = request["row_input"]
    context = {**data, "host_options": dict(data["host_options"]),
               "performance_options": data["performance_options"], "macro_catalog": {}}
    monkeypatch.setattr(db, "require_background_write", lambda: None)
    monkeypatch.setattr(macro_catalog, "_installed_plugin_names", lambda: ([], []))
    monkeypatch.setattr(macro_catalog, "installed_plugin_name_entries", lambda: [])
    effects = object.__new__(ProductPipelineEffects)
    effects.binding = PipelineBinding()
    effects.manifest = {"render": {"clip": request["render"]["clip"]}}
    result = effects.save_result("owner", request["snapshot"], context,
                                 {"svg": "<svg/>", "metadata": data["render_metadata"]})
    assert case["expected_plugin_diagnostic"] in result["pipeline_diagnostics"]["plugin_diagnostics"]


def test_history_writer_copies_variation_facts_from_core(tmp_path, monkeypatch):
    from sqlalchemy import create_engine
    from sqlalchemy.orm import sessionmaker
    from inku_server.persistence.schema import Base, HistoryRow, UserAccountRow

    engine = create_engine(f"sqlite:///{tmp_path / 'facts.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    with engine.begin() as conn:
        conn.execute(UserAccountRow.__table__.insert().values(
            id="owner", username="owner", email="owner@example.test", password_hash="unused", role="user", at=1))
    facts = {"render_hash": "rh3:" + "a" * 64, "description_hash": "dh1:" + "b" * 64,
             "variation_amplitude": "high", "variation_seed": "42"}
    db.add_item({"id": "work", "user_id": "owner", "at": 1, "input": "text", "score": {}, "svg": ""},
                row_facts=facts)
    with db.SessionLocal() as session:
        row = session.get(HistoryRow, "work")
        assert (row.variation_amplitude, row.variation_seed) == ("high", "42")
        assert (row.render_hash, row.description_hash) == (facts["render_hash"], facts["description_hash"])
    engine.dispose()
