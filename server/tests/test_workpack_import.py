import hashlib
import json
from pathlib import Path
from types import SimpleNamespace

import pytest
from fastapi import FastAPI, Header
from fastapi.testclient import TestClient
from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker

from inku_server.api_core.deps import _current_user
from inku_server.api_core.routers import history
from inku_server.persistence.history import HistoryPermanentDeleteWriter, HistoryTrashStateWriter
from inku_server.persistence.schema import (
    Base, HistoryRow, LineageEdgeRow, LineageNodeRow, OkugakiRow, PipelineHistoryLinkRow,
)
from inku_server.persistence import history_search_index
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.pipeline_api import PipelineService, pipeline_router
from inku_server.pipeline_candidate import PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.security import RequestBodyLimitMiddleware
from inku_server.workpack_export import export_workpack


FIXTURES = Path(__file__).resolve().parents[2] / "persistence" / "fixtures"
IMPORT = "/api/history/import-workpack"


def actor(x_owner: str = Header(...)):
    return {"id": x_owner, "permission_groups": []}


@pytest.fixture
def harness(tmp_path, monkeypatch):
    engine = create_engine(f"sqlite:///{tmp_path / 'works.db'}")
    Base.metadata.create_all(engine)
    factory = sessionmaker(bind=engine)
    with engine.begin() as connection:
        history_search_index.install_schema(connection)
    history_search_index.register_session_hooks(factory)
    store = VariationAuthorityStore(engine)
    service = PipelineService(
        SimpleNamespace(canvas_registry={"registry": {"formats": []}}), store,
        config_for=lambda _owner, work: work.get("saved_config", {}),
        provider_for=lambda _owner: pytest.fail("no provider calls"), render_for=None,
        max_workers=1, max_effect_steps=1, max_retained_runs=16,
    )
    starts = []

    class Run:
        busy = False

        def __init__(self, context):
            self.context = context

        def start_new(self, authoring):
            starts.append(authoring)

        def view(self):
            return {"execution_id": str(len(starts)), "variation_id": "test", "authority": {"revision": "1"},
                    "phase": {"tag": "score_ready"}, "document": {"source": starts[-1].get("source")}}

    monkeypatch.setattr(service, "_host", lambda _owner, _config, context: Run(context))
    monkeypatch.setattr(history._db, "SessionLocal", factory)
    thumbnails = []
    monkeypatch.setattr(history, "submit_thumbnail_build", thumbnails.append)
    app = FastAPI()
    app.add_middleware(RequestBodyLimitMiddleware, max_bytes=1024, upload_limits={
        IMPORT: 1024 * 1024, IMPORT + "/plan": 1024 * 1024,
    })
    app.include_router(history.router)
    app.include_router(pipeline_router(service, actor))
    app.dependency_overrides[_current_user] = actor
    with TestClient(app) as client:
        yield factory, store, client, starts, thumbnails
    engine.dispose()


def upload(client, payload, owner="owner", plan=False):
    return client.post(IMPORT + ("/plan" if plan else ""), headers={"x-owner": owner},
                       files={"file": ("works.inkupack", payload, "application/x-ndjson")})


def test_import_keeps_legacy_derivation_kinds(harness):
    factory, _, client, _, _ = harness
    rows = [json.loads(line) for line in (FIXTURES / "workpack-refinement.inkupack").read_bytes().splitlines()]
    edges = [row for row in rows if row.get("kind") == "lineage_edge"]
    assert len(edges) == 2
    for edge, kind in zip(edges, ("variation", "age_change"), strict=True):
        edge["derivation_kind"] = kind
    payload = b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"
    response = upload(client, payload)
    assert response.status_code == 200, response.text
    with factory() as session:
        assert {edge.derivation_kind for edge in session.query(LineageEdgeRow)} == {"variation", "age_change"}


def test_refinement_preview_and_import_preserve_records_and_legacy_fork(harness):
    factory, store, client, starts, thumbnails = harness
    data = (FIXTURES / "workpack-refinement.inkupack").read_bytes()
    preview = upload(client, data, plan=True)
    assert preview.status_code == 200, preview.text
    assert preview.json() == {"works": 3, "skipped": 0, "skipped_trashed": 0, "nodes": 3, "edges": 2,
                              "annotations": 1, "colophons": 1, "refinements": 1,
                              "titles": ["work 0", "work 1", "work 2"]}
    with factory() as session:
        assert session.query(HistoryRow).count() == 0
    answer = upload(client, data)
    assert answer.status_code == 200, answer.text
    assert answer.json() == {"ids": ["work-0", "work-1", "work-2"], "count": 3}
    with factory() as session:
        connection = session.connection()
        assert connection.exec_driver_sql("SELECT count(*) FROM history_search").scalar_one() == 3
        assert history_search_index.stale_ids(connection) == []
    assert [item["id"] for item in thumbnails] == answer.json()["ids"]
    record = next(row for row in map(json.loads, data.splitlines())
                  if row.get("kind") == "refinement" and row["history_id"] == "work-1")
    linked = store.read_linked_history("owner", "work-1")
    assert linked.history.source == 'place one diameter 0.12 blue circle at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).'
    assert linked.saved_config == record["config"]
    assert linked.history.metadata["image_ddl"] == record["image_ddl"]
    for key in ("completion_ranges", "laws_layers", "laws_basis", "description_ddl"):
        assert getattr(linked, key) == record[key]
    assert store.read("owner", linked.variation_id)["document"]["saijiki"] == "inku.saijiki.v5"
    for path in ("history/work-1/fork", "legacy/work-0/fork", "legacy/work-2/fork"):
        response = client.post(f"/api/pipeline/{path}", headers={"x-owner": "owner"},
                               json={"kind": "direct_ddl", "text": "中心に黒い円。"})
        assert response.status_code == 200, response.text
    assert starts[0]["completion_ranges"] == record["completion_ranges"]
    assert store.read_linked_history("owner", "work-0") is None
    assert store.read_linked_history("owner", "work-2") is None
    with factory.begin() as session:
        session.get(HistoryRow, "work-1").note = "keep this"
    assert upload(client, data, plan=True).json()["skipped"] == 3
    assert upload(client, data).json() == {"ids": [], "count": 0}
    with factory() as session:
        assert session.get(HistoryRow, "work-1").note == "keep this"


def test_exchange_between_owners_and_reject_a_broken_line(harness):
    factory, store, client, _, _ = harness
    minimal = (FIXTURES / "workpack-minimal.inkupack").read_bytes()
    broken = minimal + b'not JSON\n'
    assert upload(client, broken).status_code == 422
    newer = minimal.replace(b'"format_version":1', b'"format_version":2', 1)
    assert upload(client, newer).status_code == 422
    with factory() as session:
        assert session.query(HistoryRow).count() == 0
    assert upload(client, minimal, "legacy").status_code == 200
    assert store.read_linked_history("legacy", "work-0") is None
    assert store.read_legacy_history("legacy", "work-0") is not None
    legacy_fork = client.post("/api/pipeline/legacy/work-0/fork", headers={"x-owner": "legacy"},
                              json={"kind": "direct_ddl", "text": "中心に黒い円。"})
    assert legacy_fork.status_code == 200, legacy_fork.text
    data = (FIXTURES / "workpack-refinement.inkupack").read_bytes()
    ids = upload(client, data).json()["ids"]
    assert len(ids) == 3 and not set(ids) & {"work-0", "work-1", "work-2"}
    exported = export_workpack(factory, actor("owner"), ids, app_version="test", build=1)
    rows = [json.loads(line) for line in exported.splitlines()]
    refinements = [row for row in rows if row.get("kind") == "refinement"]
    assert rows[0]["counts"]["refinement"] == len(refinements) == 1
    assert refinements[0]["saijiki"] == "inku.saijiki.v5"
    assert all(set(item["authority"]) == {"authority", "origin"} for item in refinements)
    assert all(set(item["options"]) <= {"catalog_mode", "route", "ui_lang"} for item in refinements)
    copies = upload(client, exported, "copy").json()["ids"]
    assert len(copies) == 3 and set(copies).isdisjoint(ids)
    assert upload(client, exported, "copy").json()["count"] == 0
    original = store.read_linked_history("owner", ids[1])
    copied = store.read_linked_history("copy", copies[1])
    assert original.variation_id != copied.variation_id
    assert store.read("copy", copied.variation_id)["document"]["saijiki"] == "inku.saijiki.v5"
    for key in ("ddl_digest", "saved_config", "host_options", "macro_catalog", "completion_ranges",
                "laws_layers", "laws_basis", "description_ddl"):
        assert getattr(original, key) == getattr(copied, key)
    with factory() as session:
        assert session.query(HistoryRow).count() == 9
        assert session.query(PipelineHistoryLinkRow).count() == 2
        for row in session.query(LineageEdgeRow):
            assert session.get(LineageNodeRow, row.parent_node_id).user_id == row.user_id
            assert session.get(LineageNodeRow, row.child_node_id).user_id == row.user_id


def test_technical_pen_score_survives_export_and_import(harness):
    factory, _, client, _, _ = harness
    rows = [json.loads(line) for line in (FIXTURES / "workpack-minimal.inkupack").read_bytes().splitlines()]
    work = next(row for row in rows if row.get("kind") == "history")
    score = {"version": "0.27.0", "instructions": [
        {"primitive": "line", "from": [0.2, 0.5], "to": [0.8, 0.5], "weight": "technical_pen"}
    ]}
    work["score"] = json.dumps(score, ensure_ascii=False)
    payload = b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"
    imported = upload(client, payload)
    assert imported.status_code == 200, imported.text
    packed = export_workpack(factory, actor("owner"), imported.json()["ids"], app_version="test", build=1)
    copied = upload(client, packed, "copy")
    assert copied.status_code == 200, copied.text
    with factory() as session:
        works = session.query(HistoryRow).filter_by(user_id="copy").all()
        technical = next(item for item in works if json.loads(item.score) == score)
        technical_id = technical.id
    fork = client.post(f"/api/pipeline/legacy/{technical_id}/fork", headers={"x-owner": "copy"},
                       json={"kind": "direct_ddl", "text": "製図ペンの黒い線を引く。"})
    assert fork.status_code == 200, fork.text


def test_workpack_round_trip_preserves_unrecorded_models(harness):
    factory, _, client, _, _ = harness
    rows = [json.loads(line) for line in (FIXTURES / "workpack-minimal.inkupack").read_bytes().splitlines()]
    for row in rows:
        if row.get("kind") == "history":
            row.update(stage1_model=None, stage2_model=None)
        if row.get("kind") == "annotation":
            row["note"] = "test data"
    payload = b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"
    imported = upload(client, payload)
    assert imported.status_code == 200, imported.text
    packed = export_workpack(factory, actor("owner"), imported.json()["ids"], app_version="test", build=1)
    copied = upload(client, packed, "copy")
    assert copied.status_code == 200, copied.text
    with factory() as session:
        works = session.query(HistoryRow).filter_by(user_id="copy").all()
        assert len(works) == 3
        assert all(row.stage1_model is None and row.stage2_model is None for row in works)


def test_export_normalizes_locks_and_drops_host_only_options(harness):
    factory, store, client, _, _ = harness
    data = (FIXTURES / "workpack-refinement.inkupack").read_bytes()
    assert upload(client, data).status_code == 200
    with factory.begin() as session:
        link = session.get(PipelineHistoryLinkRow, ("owner", "work-1"))
        context = json.loads(link.fork_context_bytes)
        context["document"]["macro_locks"] = [{"qualified_name": "Nature.Example", "version": "1.0.0",
                                               "digest": "sha256:" + "a" * 64}]
        context["host"]["host_options"] = {"chatgpt_owner_id": "private", "count_generation": True}
        fit = "contain"
        context["config"]["compiler"]["host"]["canvas_fit"] = fit
        link.fork_context_bytes = json.dumps(context).encode()
        link.fork_context_digest = hashlib.sha256(link.fork_context_bytes).hexdigest()
    pack = export_workpack(factory, actor("owner"), ["work-1"], app_version="test", build=1)
    refinement = json.loads(pack.splitlines()[-1])
    assert refinement["definition_locks"][0]["digest"] == "sha256:" + "a" * 64
    assert set(refinement["options"]) == {"catalog_mode", "route", "ui_lang"}
    assert set(refinement["authority"]) == {"authority", "origin"}
    assert refinement["config"]["compiler"]["host"]["canvas_fit"] == fit
    response = upload(client, pack, "fit-copy")
    assert response.status_code == 200, response.text
    assert store.read_linked_history("fit-copy", response.json()["ids"][0]).saved_config["compiler"]["host"]["canvas_fit"] == fit


def test_v1_without_saved_ddl_imports_without_refinement(harness):
    factory, store, client, _, _ = harness
    data = (FIXTURES / "workpack-refinement.inkupack").read_bytes()
    rows = [json.loads(line) for line in data.splitlines()]
    old = next(row for row in rows if row.get("kind") == "refinement" and row["history_id"] == "work-2")
    old["saijiki"] = "inku.saijiki.v1"
    data = b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"
    response = upload(client, data)
    assert response.status_code == 200, response.text
    assert store.read_linked_history("owner", "work-2") is None
    exported = export_workpack(factory, actor("owner"), ["work-2"], app_version="test", build=1)
    assert all(json.loads(line).get("kind") != "refinement" for line in exported.splitlines())
    response = upload(client, exported, "copy")
    assert response.status_code == 200, response.text
    assert store.read_linked_history("copy", response.json()["ids"][0]) is None


def test_placement_record_survives_import_export_and_fork(harness):
    factory, store, client, starts, _ = harness
    rows = [json.loads(line) for line in (FIXTURES / "workpack-refinement.inkupack").read_bytes().splitlines()]
    refinement = next(r for r in rows if r.get("kind") == "refinement" and r["history_id"] == "work-1")
    record = {"schema": "inku.placement-record.v1", "future": "preserve", "placements": [
        {"kind": "point", "words": "moon", "numbers": ["1/2", "1/2"],
         "by": "author", "sentence": "place one small blue circle at \ufffc."}]}
    refinement["placement_record"] = record
    payload = b"".join(json.dumps(r, ensure_ascii=False).encode() + b"\n" for r in rows)
    response = upload(client, payload)
    assert response.status_code == 200, response.text
    assert store.read_linked_history("owner", "work-1").placement_record == record
    exported = export_workpack(factory, actor("owner"), ["work-1"], app_version="test", build=1)
    copied = upload(client, exported, "copy")
    assert copied.status_code == 200, copied.text
    work = copied.json()["ids"][0]
    assert store.read_linked_history("copy", work).placement_record == record
    response = client.post(f"/api/pipeline/history/{work}/fork", headers={"x-owner": "copy"},
                           json={"kind": "direct_ddl", "text": "place one red circle at center."})
    assert response.status_code == 200, response.text
    assert starts[0]["placement_record"] == record
    assert "completion_ranges" not in starts[0]
    assert store.read_linked_history("copy", work).completion_ranges is None


def test_v4_round_trip_can_fork_with_the_native_core(harness):
    factory, store, client, _, _ = harness
    binding = PipelineBinding()
    rows = [json.loads(line) for line in (FIXTURES / "workpack-refinement.inkupack").read_bytes().splitlines()]
    refinement = next(row for row in rows if row.get("kind") == "refinement" and row["history_id"] == "work-1")
    # The shared pack tests transport of opaque record shapes. Use the running
    # core's config and a simple saved document for the actual execution.
    for key in ("completion_ranges", "laws_layers", "laws_basis", "description_ddl", "definition_locks",
                "image_ddl", "image_provenance"):
        refinement.pop(key, None)
    refinement["config"] = default_manifest(binding)["pipeline"]
    source = "背景を黄で埋める。"
    work = next(row for row in rows if row.get("kind") == "history" and row["id"] == "work-1")
    work["ddl"] = source
    data = b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"
    response = upload(client, data)
    assert response.status_code == 200, response.text
    exported = export_workpack(factory, actor("owner"), ["work-1"], app_version="test", build=1)
    response = upload(client, exported, "copy")
    assert response.status_code == 200, response.text
    copied_id = response.json()["ids"][0]
    linked = store.read_linked_history("copy", copied_id)
    assert store.read("copy", linked.variation_id)["document"]["saijiki"] == "inku.saijiki.v5"

    native = PipelineService(
        binding, store, config_for=lambda _owner, work: work["saved_config"],
        provider_for=lambda _: pytest.fail("no provider calls"), render_for=None,
        max_workers=1, max_effect_steps=1, max_retained_runs=16,
    )
    native_app = FastAPI()
    native_app.include_router(pipeline_router(native, actor))
    try:
        with TestClient(native_app) as native_client:
            fork = native_client.post(f"/api/pipeline/history/{copied_id}/fork", headers={"x-owner": "copy"},
                                      json={"kind": "direct_ddl", "text": source})
        assert fork.status_code == 200, fork.text
        execution_id = fork.json()["execution_id"]
        # Starting a fork schedules its core effects asynchronously. Wait for
        # the scheduled work before checking the persisted document.
        job = native._jobs.get(("copy", execution_id))
        if job is not None:
            job.result(timeout=20)
        view = native.execution("copy", execution_id).view()
        assert view["phase"]["tag"] != "failed", view
        execution = store.read_execution("copy", execution_id)
        assert json.loads(execution.state_bytes)["snapshot"]["document"]["saijiki"] == "inku.saijiki.v5"
        assert store.read("copy", linked.variation_id)["document"]["saijiki"] == "inku.saijiki.v5"
    finally:
        native.close()


def test_a_work_keeps_the_device_and_build_it_was_drawn_on(harness):
    """2026-12-07: an imported work keeps the pack's device and build; the
    Server does not name itself on it. A work without them exports neither."""
    factory, _, client, _, _ = harness
    rows = [json.loads(line) for line in (FIXTURES / "workpack-minimal.inkupack").read_bytes().splitlines()]
    works = [row for row in rows if row.get("kind") == "history"]
    works[0]["render_platform"], works[0]["render_build_number"] = "android", "312"
    works[1]["render_platform"], works[1]["render_build_number"] = "apple-macos", "88"
    payload = b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"
    response = upload(client, payload)
    assert response.status_code == 200, response.text
    ids = response.json()["ids"]
    with factory() as session:
        stored = {row.input: (row.render_platform, row.render_build_number) for row in session.query(HistoryRow)}
    assert stored == {works[0]["input"]: ("android", "312"), works[1]["input"]: ("apple-macos", "88"),
                      works[2]["input"]: (None, None)}
    exported = [json.loads(line) for line in export_workpack(factory, actor("owner"), ids, app_version="test",
                                                              build=1).splitlines()]
    pairs = {row["input"]: (row.get("render_platform"), row.get("render_build_number"))
             for row in exported if row.get("kind") == "history"}
    assert pairs == stored
    blank = next(row for row in exported if row.get("kind") == "history" and row["input"] == works[2]["input"])
    assert "render_platform" not in blank and "render_build_number" not in blank


def test_import_fills_missing_languages_and_preserves_supplied_one(harness):
    factory, _, client, _, _ = harness
    rows = [json.loads(line) for line in (FIXTURES / "workpack-minimal.inkupack").read_bytes().splitlines()]
    works = [row for row in rows if row.get("kind") == "history"]
    for work, source, requested, resolved in zip(
        works, ("静かな湖", "quiet lake", "静かな湖"), (None, "auto", "ja"), (None, "", "en"), strict=True
    ):
        work.update(source_text=source, instruction_lang_requested=requested, instruction_lang_resolved=resolved)
    payload = b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"
    response = upload(client, payload)
    assert response.status_code == 200, response.text
    with factory() as session:
        stored = {row.id: row.instruction_lang_resolved for row in session.query(HistoryRow)}
    assert stored == {works[0]["id"]: "ja", works[1]["id"]: "en", works[2]["id"]: "en"}


def _pack_with_edge_metadata(change=lambda row: None):
    """The refinement fixture with metadata on its edges, so an emptied one shows."""
    rows = [json.loads(line) for line in (FIXTURES / "workpack-refinement.inkupack").read_bytes().splitlines()]
    for row in rows:
        if row.get("kind") == "lineage_edge":
            row["metadata_json"] = '{"fixture":1}'
        change(row)
    return b"\n".join(json.dumps(row, ensure_ascii=False).encode() for row in rows) + b"\n"


def _lineage(factory):
    with factory() as session:
        nodes = [(row.id, row.user_id, row.history_id, row.state, row.description_hash, row.render_hash, row.at,
                  row.deleted_at, row.root_node_id) for row in session.query(LineageNodeRow).order_by(LineageNodeRow.id)]
        edges = [(row.id, row.parent_node_id, row.child_node_id, row.derivation_kind, row.metadata_json, row.at)
                 for row in session.query(LineageEdgeRow).order_by(LineageEdgeRow.id)]
        colophons = [(row.id, row.target_node_id, row.body) for row in session.query(OkugakiRow)]
    return nodes, edges, colophons


def _writers(factory):
    actor_of = lambda user_id: {"id": user_id, "permission_groups": []}  # noqa: E731
    return (HistoryTrashStateWriter(factory, actor_of),
            HistoryPermanentDeleteWriter(factory, actor_of, lambda: 1796000000000, lambda _session, _ids: None))


def test_a_work_in_the_trash_is_skipped_and_counted_apart(harness):
    """2026-12-11: a work in the trash stays out of the import, and the plan
    says how many of the skipped works are in the trash."""
    factory, _, client, _, _ = harness
    data = (FIXTURES / "workpack-refinement.inkupack").read_bytes()
    assert upload(client, data).json()["count"] == 3
    trash, _ = _writers(factory)
    assert trash.trash_items("owner", ["work-1"]) == 1
    preview = upload(client, data, plan=True).json()
    assert (preview["works"], preview["skipped"], preview["skipped_trashed"]) == (0, 3, 1)
    assert upload(client, data).json() == {"ids": [], "count": 0}
    with factory() as session:
        assert session.get(HistoryRow, "work-1").trashed == 1


def test_a_permanently_deleted_work_comes_back_on_its_stored_lineage(harness):
    """2026-12-11: a permanent deletion keeps the work's node as a tombstone
    under the same ID. Importing the pack again brings the work back on that
    node, live, and the stored edges get their metadata back."""
    factory, _, client, _, _ = harness
    data = _pack_with_edge_metadata()
    assert upload(client, data).json()["count"] == 3
    original = _lineage(factory)
    _, delete = _writers(factory)

    # The middle work: its node is the child of one stored edge and the parent of another.
    assert delete.delete_items("owner", ["work-1"]) == 1
    nodes, edges, _ = _lineage(factory)
    assert nodes[1][3] == "tombstone" and nodes[1][2] is None
    assert [edge[4] for edge in edges] == ["{}", "{}"]
    preview = upload(client, data, plan=True).json()
    assert (preview["works"], preview["skipped"], preview["skipped_trashed"]) == (1, 2, 0)
    assert (preview["nodes"], preview["edges"]) == (1, 0)
    assert upload(client, data).json() == {"ids": ["work-1"], "count": 1}
    assert _lineage(factory) == original

    assert delete.delete_items("owner", ["work-0", "work-1", "work-2"]) == 3
    nodes, edges, colophons = _lineage(factory)
    assert [node[3] for node in nodes] == ["tombstone"] * 3
    assert [edge[4] for edge in edges] == ["{}", "{}"]
    assert colophons == original[2]
    preview = upload(client, data, plan=True).json()
    assert (preview["works"], preview["skipped"], preview["skipped_trashed"]) == (3, 0, 0)
    assert (preview["nodes"], preview["edges"], preview["colophons"]) == (3, 0, 1)
    assert upload(client, data).json() == {"ids": ["work-0", "work-1", "work-2"], "count": 3}
    assert _lineage(factory) == original
    with factory() as session:
        assert session.query(HistoryRow).count() == 3
        assert [link.history_id for link in session.query(PipelineHistoryLinkRow)] == ["work-1"]
    again = upload(client, data, plan=True).json()
    assert (again["works"], again["skipped"], again["skipped_trashed"]) == (0, 3, 0)


def test_a_kept_colophon_is_overwritten_only_on_its_own_node(harness):
    """A colophon outlives a permanent deletion. Brought back on the same node
    it is overwritten; the same ID on another node fails the whole import."""
    factory, _, client, _, _ = harness
    assert upload(client, _pack_with_edge_metadata()).json()["count"] == 3
    _, delete = _writers(factory)
    assert delete.delete_items("owner", ["work-0", "work-1", "work-2"]) == 3
    deleted = _lineage(factory)

    def elsewhere(row):
        if row.get("kind") == "colophon":
            row["target_node_id"], row["body"] = "node-1", "moved"
    response = upload(client, _pack_with_edge_metadata(elsewhere))
    assert response.status_code == 422, response.text
    assert _lineage(factory) == deleted
    with factory() as session:
        assert session.query(HistoryRow).count() == 0

    def rewritten(row):
        if row.get("kind") == "colophon":
            row["body"] = "rewritten"
    assert upload(client, _pack_with_edge_metadata(rewritten)).json()["count"] == 3
    assert _lineage(factory)[2] == [("colophon-1", "node-2", "rewritten")]

@pytest.mark.parametrize("place,words", [("corner", ["corner"]), ("bottom", [])])
def test_migration_placement_survives_pack_after_consumption(harness, place, words):
    factory, store, client, _, _ = harness
    rows = [json.loads(line) for line in (FIXTURES / "workpack-refinement.inkupack").read_bytes().splitlines()]
    record = next(r for r in rows if r.get("kind") == "refinement" and r["history_id"] == "work-1")
    record["saijiki"] = "inku.saijiki.v4"
    history = next(r for r in rows if r.get("kind") == "history" and r["id"] == "work-1")
    history["ddl"] = f"Place one blue circle at the {place}."
    data = b"\n".join(json.dumps(r, ensure_ascii=False).encode() for r in rows) + b"\n"
    assert upload(client, data).status_code == 200
    marker = store.migration_placement("owner", "work-1")
    assert marker == {"words": words, "consumed": False, "legacy_redraw": True}
    with factory.begin() as session:
        session.connection().exec_driver_sql("UPDATE saijiki_v5_placement SET consumed=1")
    exported = export_workpack(factory, actor("owner"), ["work-1"], app_version="test", build=1)
    answer = upload(client, exported, "copy")
    assert answer.status_code == 200
    assert store.migration_placement("copy", answer.json()["ids"][0]) == {**marker, "consumed": True}
