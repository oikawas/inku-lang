"""Render admission after authoring, with a synthetic provider and a recording projector."""
import json
import runpy
import threading
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import SimpleNamespace

import pytest
from fastapi import FastAPI, HTTPException
from fastapi.testclient import TestClient

from inku_server import pipeline_compat, request_login
from inku_server.api_core import state
from inku_server.api_core.deps import _current_user
from inku_server.api_core.routers import render
from inku_server.persistence.batch_runs import BatchRuns
from inku_server.persistence.variation_authority import ExecutionSnapshotConflict
from inku_server.pipeline_api import AuthorDdlBody

_api = runpy.run_path(str(Path(__file__).with_name("test_pipeline_api.py")))
OWNER = "author-1"
PAINT = {"description": "One quiet black circle", "save_history": True}
PERFORM = {"tag": "perform"}


@pytest.fixture
def host(tmp_path, monkeypatch):
    pipeline = _api["_managed_pipeline"](tmp_path)
    service = pipeline.service()
    saved = []

    def project(owner, snapshot, context, rendered):
        saved.append(snapshot["variation_id"])
        return {"description": PAINT["description"], "ddl": "circle", "score": {}, "svg": rendered["svg"]}

    service.project_result = project
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    app = FastAPI()
    app.include_router(render.router)
    app.dependency_overrides[_current_user] = lambda: {"id": OWNER}
    monkeypatch.setattr(state, "_render_slots", state._RenderCapacity(1))
    monkeypatch.setattr(state, "_render_turns", state._RenderTurns())
    monkeypatch.setattr(state, "_RENDER_TURN_WAIT_SECONDS", .01)
    monkeypatch.setattr(state, "_FINISHED_RUN_RENDER_WAIT_SECONDS", 5)
    monkeypatch.setattr(state, "_RENDER_STOP_CHECK_SECONDS", .01)
    try:
        yield SimpleNamespace(s=service, p=pipeline, saved=saved, client=TestClient(app))
    finally:
        service.close()
        pipeline.engine.dispose()


def until(check):
    deadline = time.monotonic() + 4
    while not check():
        assert time.monotonic() < deadline
        time.sleep(.005)


def ready(host, **kwargs):
    view = host.s.start(OWNER, "description", PAINT["description"], **kwargs)
    view = pipeline_compat._wait(OWNER, view)
    until(lambda: not host.s.activity(OWNER))
    return view["execution_id"]


def waiting(service):
    rows = service.activity(OWNER)
    return len(rows) == 1 and rows[0]["state"] == "waiting" and rows[0]["action"] == "render"


def block(resource):
    if resource == "turn":
        assert state._render_turns.acquire(OWNER, 0)
        return lambda: state._render_turns.release(OWNER)
    assert state._render_slots.acquire()
    return state._render_slots.release


@pytest.mark.parametrize("resource", ["turn", "slot"])
def test_paint_waits_past_short_limit(host, resource):
    release = block(resource)
    with ThreadPoolExecutor(1) as pool:
        response = pool.submit(host.client.post, "/api/paint", json=PAINT)
        until(lambda: waiting(host.s))
        time.sleep(.04)
        assert not response.done()
        release()
        result = response.result(2)
    assert result.status_code == 200, result.text
    assert host.saved == [result.json()["pipeline_variation_id"]]
    assert len(host.p.provider_calls) == 1
    assert not host.s.activity(OWNER)


@pytest.mark.parametrize("resource,stream", [("turn", False), ("slot", True)])
def test_timeout_resumes_in_new_service(host, monkeypatch, resource, stream, caplog):
    release = block(resource)
    monkeypatch.setattr(state, "_FINISHED_RUN_RENDER_WAIT_SECONDS", .08)
    response = host.client.post("/api/paint/stream" if stream else "/api/paint", json=PAINT)
    release()
    if stream:
        last = json.loads(response.text.splitlines()[-1])
        assert last["event"] == "error" and last["status"] == 503
        detail = last["detail"]
    else:
        assert response.status_code == 503
        assert response.headers["Retry-After"]
        detail = response.json()["detail"]
    assert detail["code"] == "render_capacity_full"
    assert f"waited_for={resource}" in caplog.text
    assert not host.saved and not host.s.activity(OWNER)
    other = host.p.service()
    other.project_result = host.s.project_result
    try:
        result = other.command(OWNER, detail["pipeline_execution_id"], PERFORM)
        assert result["result"]["svg"]
        assert host.saved == [detail["pipeline_variation_id"]]
        assert len(host.p.provider_calls) == 1
    finally:
        other.close()


@pytest.mark.parametrize("reason", ["cancel", "sign_out", "disconnect", "duplicate", "evicted"])
def test_interrupted_perform(host, reason):
    service = host.s
    login = str(uuid.uuid4())
    left = threading.Event()
    release = block("slot")

    def perform():
        request_login.bind(login)
        return service.command(OWNER, eid, PERFORM, reader_left=left.is_set)

    request_login.bind(login)
    try:
        eid = ready(host)
    finally:
        request_login.bind(None)
    with ThreadPoolExecutor(2) as pool:
        first = pool.submit(perform)
        until(lambda: OWNER in state._render_turns._rendering)
        assert waiting(service)
        if reason == "duplicate":
            second = pool.submit(perform)
            until(lambda: OWNER in state._render_turns._waiting)
            assert waiting(service)
            release()
            second.result(2)
        elif reason == "evicted":
            service.max_retained_runs = 1
            with service._lock:
                service._reserve_run()
            assert (OWNER, eid) not in service._runs
            assert waiting(service)
            service.command(OWNER, eid, {"tag": "cancel"})
            release()
            with pytest.raises(ExecutionSnapshotConflict):
                first.result(2)
        elif reason == "cancel":
            service.command(OWNER, eid, {"tag": "cancel"})
        elif reason == "sign_out":
            request_login.sign_out(login)
        else:
            left.set()
        if reason != "evicted":
            first.result(2)
        if reason not in ("evicted", "duplicate"):
            release()
    assert not service.activity(OWNER)
    assert len(host.saved) == int(reason == "duplicate")
    if reason == "disconnect":
        assert service.command(OWNER, eid, PERFORM)["result"]["svg"]
        assert len(host.saved) == 1
    assert len(host.p.provider_calls) == 1


def test_activity_keeps_the_remaining_perform(host):
    eid = ready(host)
    release = block("slot")
    left = threading.Event()
    with ThreadPoolExecutor(2) as pool:
        first = pool.submit(host.s.command, OWNER, eid, PERFORM, reader_left=left.is_set)
        until(lambda: OWNER in state._render_turns._rendering)
        second = pool.submit(host.s.command, OWNER, eid, PERFORM)
        until(lambda: OWNER in state._render_turns._waiting)
        assert waiting(host.s)
        left.set()
        first.result(2)
        assert waiting(host.s) and not host.saved
        release()
        second.result(2)
    assert not host.s.activity(OWNER) and len(host.saved) == 1


def test_stream_wait_and_reader_departure(host, monkeypatch):
    release = block("slot")
    monkeypatch.setattr(pipeline_compat, "_WAIT_EVENT_SECONDS", .02)
    events = pipeline_compat.paint_events(OWNER, PAINT, None)
    for event in events:
        if event["event"] == "wait" and waiting(host.s):
            break
    else:
        pytest.fail("missing wait while drawing is queued")
    events.close()
    release()
    assert not host.s.activity(OWNER) and not host.saved


def test_batch_timeout(host, monkeypatch):
    lease = BatchRuns(host.p.engine).start(OWNER, {
        "run_id": "batch-1", "kind": "web", "total": 1, "prompt": "first", "conditions": {},
    }, set())["lease"]
    eid = ready(host, options={"batch_run_id": "batch-1"}, batch_lease=lease)
    release = block("turn")
    monkeypatch.setattr(state, "_FINISHED_RUN_RENDER_WAIT_SECONDS", .2)
    with ThreadPoolExecutor(1) as pool:
        pending = pool.submit(host.s.command, OWNER, eid, PERFORM)
        until(lambda: waiting(host.s))
        assert host.s.active_batch_ids(OWNER) == {"batch-1"}
        with pytest.raises(HTTPException) as error:
            pending.result(2)
    release()
    assert error.value.status_code == 503
    assert not {"pipeline_execution_id", "pipeline_variation_id"} & error.value.detail.keys()
    assert not host.s.active_batch_ids(OWNER)


def test_mixed_turns_are_fifo(monkeypatch):
    monkeypatch.setattr(state, "_RENDER_STOP_CHECK_SECONDS", .01)
    turns = state._RenderTurns()
    assert turns.acquire(OWNER, 0)
    order = []
    stop = threading.Event()

    def enter(i, check):
        assert turns.acquire(OWNER, 3, check)
        order.append(i)
        turns.release(OWNER)

    with ThreadPoolExecutor(4) as pool:
        jobs = []
        for i, check in enumerate([lambda: False, stop.is_set, None, lambda: False]):
            jobs.append(pool.submit(enter, i, check))
            until(lambda: len(turns._waiting.get(OWNER, ())) == i + 1)
        stop.set()
        with pytest.raises(state.RenderWaitStopped):
            jobs.pop(1).result(2)
        assert not turns.acquire(OWNER, .01)
        turns.release(OWNER)
        for job in jobs:
            job.result(2)
    assert order == [0, 2, 3]
    assert not turns._waiting


@pytest.mark.parametrize("shutdown", [False, True])
def test_background_render_wait(host, monkeypatch, shutdown):
    eid = ready(host)
    release = block("turn")
    monkeypatch.setattr(state, "_FINISHED_RUN_RENDER_WAIT_SECONDS", 10 if shutdown else .2)
    view = host.s.author_ddl(OWNER, eid, AuthorDdlBody.model_validate(_api["_DDL_EDIT"]))
    until(lambda: OWNER in state._render_turns._waiting)
    job = host.s._jobs[(OWNER, eid)]
    if shutdown:
        start = time.monotonic()
        host.s.close()
        assert job.done() and time.monotonic() - start < 5
    else:
        with pytest.raises(HTTPException) as error:
            pipeline_compat._settled(OWNER, view, perform=True)
        assert error.value.status_code == 503
        assert error.value.detail["code"] == "render_capacity_full"
        assert not {"pipeline_execution_id", "pipeline_variation_id"} & error.value.detail.keys()
    release()
    assert not host.saved
