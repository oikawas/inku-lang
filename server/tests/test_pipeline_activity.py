"""Live activity must not disclose another owner's runs or claim batch idleness."""

import json
import runpy
import threading
from pathlib import Path

from fastapi import FastAPI, Header
from fastapi.testclient import TestClient
from sqlalchemy import create_engine

from inku_server import db
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.persistence.schema import AppSettingRow
from inku_server.pipeline_api import PipelineService, pipeline_router
from inku_server.pipeline_candidate import PipelineBinding


def test_activity_observes_running_batch_and_enforces_scope(tmp_path, monkeypatch):
    config = runpy.run_path(str(Path(__file__).with_name("test_pipeline_candidate.py")))["_fixture_config"]()
    engine = create_engine(f"sqlite:///{tmp_path / 'activity.db'}")
    store = VariationAuthorityStore(engine)
    store.install_schema()
    AppSettingRow.__table__.create(engine)
    started, release = threading.Event(), threading.Event()

    def provider(action):
        started.set()
        assert release.wait(5)
        return {"tag": "normalized_ddl_generated", "identity": action["identity"],
                "response": json.dumps({"normalized_ddl": "place one black circle at center."}), "elapsed_ms": "1"}

    service = PipelineService(PipelineBinding(), store, config_for=lambda *_: config,
        provider_for=lambda _: provider, render_for=None, max_workers=1, max_effect_steps=16,
        max_retained_runs=4, prepare_for=lambda _owner, _kind, _text, options, _source:
        (config, {"host_options": options}))
    app = FastAPI()
    def actor(x_owner: str = Header(...)):
        return {"id": x_owner}
    app.include_router(pipeline_router(service, actor))
    monkeypatch.setattr(db, "has_permission_group", lambda actor, group: actor["id"] == "admin" and group == "admins")
    try:
        with TestClient(app) as client:
            response = client.post("/api/pipeline/variations", headers={"X-Owner": "alice"}, json={
                "kind": "description", "text": "One quiet black circle",
                "options": {"batch_run_id": "batch-1", "batch_line_number": 2},
            })
            assert response.status_code == 200, response.text
            assert started.wait(5)
            mine = client.get("/api/pipeline/activity", headers={"X-Owner": "alice"}).json()
            assert mine["scope"] == "current_user" and mine["batch_waiting_known"] is False
            # The AI refinement's runs left with it (2026-11-13), and each execution's mark of one.
            assert "autonomous_runs" not in mine and "autonomous_run_id" not in mine["executions"][0]
            assert [(row["batch_run_id"], row["batch_line_number"], row["state"]) for row in mine["executions"]] == [("batch-1", 2, "running")]
            assert mine["render_slots_active"] is None
            assert client.get("/api/pipeline/activity", headers={"X-Owner": "bob"}).json()["executions"] == []
            assert client.get("/api/pipeline/activity?all_users=true", headers={"X-Owner": "bob"}).status_code == 403
            global_view = client.get("/api/pipeline/activity?all_users=true", headers={"X-Owner": "admin"}).json()
            assert len(global_view["executions"]) == 1
            assert isinstance(global_view["render_slots_active"], int)
            run = service.execution("alice", response.json()["execution_id"])
            release.set()
            service._jobs[("alice", response.json()["execution_id"])].result(timeout=5)
            assert client.get("/api/pipeline/activity", headers={"X-Owner": "alice"}).json()["executions"] == []
            with run._track_render():
                assert client.get("/api/pipeline/activity", headers={"X-Owner": "alice"}).json()["executions"][0]["state"] == "rendering"
            response = client.post("/api/pipeline/batches", headers={"X-Owner": "alice"}, json={
                "run_id": "tracked", "kind": "web", "total": 2, "prompt": "first\nsecond", "conditions": {},
            })
            assert response.status_code == 200
            lease = response.json()["lease"]
            status = client.get("/api/pipeline/activity", headers={"X-Owner": "alice"}).json()["batches"]
            assert status[0]["total"] == 2 and status[0]["state"] == "running"
            assert "prompt" not in status[0] and "lease" not in status[0]
            assert client.get("/api/pipeline/batches", headers={"X-Owner": "bob"}).json()["batches"] == []
            assert client.get("/api/pipeline/batches/tracked", headers={"X-Owner": "bob"}).status_code == 404
            assert client.get("/api/pipeline/batches/tracked", headers={"X-Owner": "alice"}).json()["prompt"] == "first\nsecond"
            over = client.post("/api/pipeline/batches", headers={"X-Owner": "alice"}, json={
                "run_id": "too-long", "kind": "web", "total": 1, "prompt": "🐈" * 20_001,
            })
            assert over.status_code == 422
            assert over.json()["detail"] == {"code": "batch_text_too_long", "limit": 20_000, "actual": 20_001, "line": None}
            assert "🐈" not in over.text
            heartbeat = client.post("/api/pipeline/batches/tracked/heartbeat", headers={"X-Owner": "alice"},
                                    json={"lease": lease, "completed": 1, "state": "running"})
            assert heartbeat.status_code == 200
            assert client.get("/api/pipeline/batches", headers={"X-Owner": "alice"}).json()["batches"][0]["completed"] == 1
            exact = client.post("/api/pipeline/batches", headers={"X-Owner": "alice"}, json={
                "run_id": "at-limit", "kind": "web", "total": 1, "prompt": "😀e\u0301\n\n" + " " * 19_995,
            })
            assert exact.status_code == 200
    finally:
        release.set()
        service.close()
        engine.dispose()


def test_batch_line_prepares_outside_the_lock_and_fences_a_resume(tmp_path, monkeypatch):
    """A batch line's start waits for its preparation without the service lock,
    and a resume during that wait still sees the line (11-28 review A1)."""
    from inku_server.persistence import batch_runs

    config = runpy.run_path(str(Path(__file__).with_name("test_pipeline_candidate.py")))["_fixture_config"]()
    engine = create_engine(f"sqlite:///{tmp_path / 'batch-line.db'}")
    store = VariationAuthorityStore(engine)
    store.install_schema()
    AppSettingRow.__table__.create(engine)
    clock = [1000.0]
    monkeypatch.setattr(batch_runs.time, "time", lambda: clock[0])
    preparing, release = threading.Event(), threading.Event()

    def prepare(_owner, _kind, _text, options, _source):
        preparing.set()
        assert release.wait(5)
        return config, {"host_options": options}

    def provider(action):
        return {"tag": "normalized_ddl_generated", "identity": action["identity"],
                "response": json.dumps({"normalized_ddl": "place one black circle at center."}), "elapsed_ms": "1"}

    service = PipelineService(PipelineBinding(), store, config_for=lambda *_: config,
        provider_for=lambda _: provider, render_for=None, max_workers=1, max_effect_steps=16,
        max_retained_runs=4, prepare_for=prepare)
    app = FastAPI()
    def actor(x_owner: str = Header(...)):
        return {"id": x_owner}
    app.include_router(pipeline_router(service, actor))
    alice = {"X-Owner": "alice"}
    plan = {"run_id": "batch-1", "kind": "web", "total": 2, "prompt": "first\nsecond", "conditions": {}}
    thread = None
    try:
        with TestClient(app) as client:
            lease = client.post("/api/pipeline/batches", headers=alice, json=plan).json()["lease"]
            answer = {}

            def start_line():
                answer["response"] = client.post("/api/pipeline/variations", headers=alice, json={
                    "kind": "description", "text": "One quiet black circle",
                    "options": {"batch_run_id": "batch-1", "batch_lease": lease, "batch_line_number": 1},
                })

            thread = threading.Thread(target=start_line)
            thread.start()
            assert preparing.wait(5)
            # Nobody else waits behind the line's preparation.
            assert service._lock.acquire(timeout=1)
            service._lock.release()
            assert client.get("/api/pipeline/activity", headers={"X-Owner": "bob"}).status_code == 200
            # The lease lapses while the line prepares; the line still fences a resume.
            clock[0] += 91
            assert service.active_batch_ids("alice") == {"batch-1"}
            assert service.active_batch_ids("bob") == set()
            resumed = client.post("/api/pipeline/batches", headers=alice, json=plan)
            assert (resumed.status_code, resumed.json()["detail"]) == (409, "batch_still_active")
            release.set()
            thread.join(5)
            assert answer["response"].status_code == 200, answer["response"].text
            assert service._starting_batches == {}
    finally:
        release.set()
        if thread is not None:
            thread.join(5)
        service.close()
        engine.dispose()


def test_a_save_keeps_the_drawing_once_and_a_restore_puts_it_back():
    """The result's SVG is the rendered one; the save keeps one copy (11-28 review D2)."""
    from inku_server.pipeline_api import _context_with_result_svg, _context_without_result_svg

    rendered = {"svg": "<svg>drawn</svg>", "metadata": {}}
    context = {"result": {"svg": rendered["svg"], "ddl": "circle"}, "parent": None}
    saved = json.loads(json.dumps(_context_without_result_svg(context, rendered)))
    assert "svg" not in saved["result"] and context["result"]["svg"] == "<svg>drawn</svg>"
    assert _context_with_result_svg(saved, rendered) == context
    # A result drawn from something else, or a save from before, is kept as it is.
    other = {"result": {"svg": "<svg>other</svg>"}}
    assert _context_without_result_svg(other, rendered) is other
    assert _context_with_result_svg(context, rendered) is context
    assert _context_without_result_svg({"parent": None}, None) == {"parent": None}
