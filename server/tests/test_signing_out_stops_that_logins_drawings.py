"""Signing out stops the drawings that login started, and no other login's.

The real app, sessions and core, with a synthetic provider and store: nothing
is sent to a model.
"""

from __future__ import annotations

import json
import runpy
import threading
import time
import uuid
from pathlib import Path
from types import SimpleNamespace

from fastapi.routing import APIRoute, iter_route_contexts
from fastapi.testclient import TestClient
import pytest

from inku_server import db, pipeline_runtime, request_login
from inku_server.api import app
from inku_server.chatgpt_runtime import execution_cancel

_managed_pipeline = runpy.run_path(str(Path(__file__).with_name("test_pipeline_api.py")))["_managed_pipeline"]


@pytest.fixture
def host(tmp_path, monkeypatch):
    """The app over a service with one worker, whose sends wait for `answer`."""
    pipeline = _managed_pipeline(tmp_path)
    service = pipeline.service()
    sending, answer, saved = threading.Event(), threading.Event(), []
    provider = service.provider_for("")

    def held(action):
        sending.set()
        assert answer.wait(20)
        return provider(action)

    def save(_owner, snapshot, _context, rendered):
        saved.append(snapshot["variation_id"])
        return {"svg": rendered["svg"], "history_id": f"work-{len(saved)}"}

    service.provider_for = lambda _owner: held
    service.project_result = save
    monkeypatch.setattr(pipeline_runtime, "_service", service)

    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"sign-out-{suffix}")
    user = db.add_user(username=f"sign-out-{suffix}", email=f"sign-out-{suffix}@example.test",
                       password="password-123", permission_groups=["users"], group_id=group["id"])

    def login() -> TestClient:
        client = TestClient(app)
        answered = client.post("/api/auth/login", json={"username": user["username"], "password": "password-123"})
        assert answered.status_code == 200
        return client

    yield SimpleNamespace(service=service, login=login, user=user, sending=sending, answer=answer, saved=saved,
                          sent=pipeline.provider_calls)
    answer.set()
    service.close()
    pipeline.engine.dispose()
    db.delete_user(user["id"])
    db.delete_user_group(group["id"])


def _start(client: TestClient) -> dict:
    response = client.post("/api/pipeline/variations", json={"kind": "description", "text": "One quiet black circle"})
    assert response.status_code == 200, response.text
    return response.json()


def _until(client: TestClient, started: dict, phase: str) -> dict:
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        view = client.get(f"/api/pipeline/variations/{started['variation_id']}").json()
        if view["phase"]["tag"] == phase and not view["busy"]:
            return view
        time.sleep(0.01)
    raise AssertionError(f"did not reach {phase}: {view['phase']}")


def test_only_the_login_that_signed_out_is_stopped(host, caplog):
    leaving, staying = host.login(), host.login()
    stopped = _start(leaving)
    assert host.sending.wait(5)
    kept = _start(staying)
    run = host.service._runs[(host.user["id"], stopped["execution_id"])]

    # A drawing holds its run's lock until it ends; the answer comes without it,
    # and the send that is out is already told to stop.
    with run._lock:
        assert leaving.post("/api/auth/logout").json() == {"ok": True}
        assert execution_cancel(host.user["id"], stopped["execution_id"]).is_set()
        assert not execution_cancel(host.user["id"], kept["execution_id"]).is_set()
        assert run.view()["busy"]
    assert leaving.get("/api/auth/me").status_code == 401

    # Stopped while its send is still out, as a cancel command stops it.
    ended = _until(staying, stopped, "cancelled")
    assert ended["result"] is None and "provider_failure" not in ended
    host.answer.set()
    _until(staying, kept, "score_ready")
    drawn = staying.post(f"/api/pipeline/executions/{kept['execution_id']}/commands", json={"tag": "perform"})
    assert drawn.json()["phase"]["tag"] == "completed"
    assert host.saved == [kept["variation_id"]]
    assert [action["tag"] for action in host.sent] == ["generate_normalized_ddl"] * 2
    # What names the login stays out of the saved execution and the log.
    record = host.service.store.read_execution(host.user["id"], stopped["execution_id"])
    assert run.login and run.login not in bytes(record.state_bytes).decode()
    assert run.login not in caplog.text


@pytest.mark.parametrize("when", ["while_sending", "before_drawing"])
def test_a_stream_ends_without_a_work(host, monkeypatch, when):
    client = host.login()
    if when == "before_drawing":
        # Between two steps of one request nothing is running to be found.
        host.answer.set()
        command = host.service.command

        def signed_out_first(owner, execution_id, payload, *, reader_left=None):
            if payload["tag"] == "perform":
                assert client.post("/api/auth/logout").status_code == 200
            return command(owner, execution_id, payload, reader_left=reader_left)

        monkeypatch.setattr(host.service, "command", signed_out_first)
    else:
        def sign_out():
            assert host.sending.wait(5)
            client.post("/api/auth/logout")

        threading.Thread(target=sign_out, daemon=True).start()

    response = client.post("/api/paint/stream", json={"description": "One quiet black circle", "save_history": True})
    last = json.loads(response.text.splitlines()[-1])

    assert (last["event"], last["status"]) == ("error", 409)
    assert last["detail"]["current_view"]["phase"]["tag"] == "cancelled"
    assert host.saved == []


def test_a_start_still_preparing_when_its_login_signs_out_sends_nothing(host, monkeypatch):
    client = host.login()
    prepare = host.service.prepare_for

    def signed_out_meanwhile(*args):
        assert client.post("/api/auth/logout").status_code == 200
        return prepare(*args)

    monkeypatch.setattr(host.service, "prepare_for", signed_out_meanwhile)
    view = _start(client)

    assert view["phase"]["tag"] == "cancelled" and not view["busy"]
    assert not host.sending.is_set() and not host.service._jobs


def test_a_picture_is_let_go_when_its_start_is_stopped(host, monkeypatch):
    client = host.login()
    make = host.service._host

    def with_a_picture(*args):
        assert client.post("/api/auth/logout").status_code == 200
        run = make(*args)
        run.image_data["digest"] = "data:image/jpeg;base64,"
        return run

    monkeypatch.setattr(host.service, "_host", with_a_picture)
    view = _start(client)

    assert view["phase"]["tag"] == "cancelled"
    assert host.service._runs[(host.user["id"], view["execution_id"])].image_data == {}


def test_a_bearer_login_is_stopped_too(host):
    watching = host.login()
    client = TestClient(app, headers={"Authorization": f"Bearer {db.create_session(host.user['id'])}"})
    started = _start(client)
    assert host.sending.wait(5)

    assert client.post("/api/auth/logout").json() == {"ok": True}

    _until(watching, started, "cancelled")


def test_a_last_drawing_under_way_is_finished_and_saved(host):
    client = host.login()
    host.answer.set()
    started = _start(client)
    _until(client, started, "score_ready")
    save = host.service.project_result

    def signed_out_first(*args):
        assert client.post("/api/auth/logout").status_code == 200
        return save(*args)

    host.service.project_result = signed_out_first
    drawn = client.post(f"/api/pipeline/executions/{started['execution_id']}/commands", json={"tag": "perform"})

    assert drawn.json()["phase"]["tag"] == "completed"
    assert host.saved == [started["variation_id"]]


@pytest.mark.parametrize("asking", ["read_back", "edit"])
def test_a_run_waiting_for_its_author_is_left_for_another_login(host, monkeypatch, asking):
    leaving, staying = host.login(), host.login()
    host.answer.set()
    started = _start(leaving)
    revision = _until(leaving, started, "score_ready")["authority"]["revision"]
    key = (host.user["id"], started["execution_id"])
    commands = f"/api/pipeline/executions/{started['execution_id']}/commands"
    edit = {"tag": "commit_user_ddl", "expected_revision": revision, "source": "place one red circle."}
    # The sign-out lands inside the request, past its authentication.
    owner_of_the_step, step = host.service, "_reserve_run"
    if asking == "read_back":
        host.service._jobs.pop(key).result(5)
        del host.service._runs[key]
    else:
        owner_of_the_step, step = host.service._runs[key], "command"
    taken = getattr(owner_of_the_step, step)

    def signed_out_first(*args, **kwargs):
        monkeypatch.setattr(owner_of_the_step, step, taken)
        request_login.sign_out(db._hash_token(leaving.cookies["inku_session"]))
        return taken(*args, **kwargs)

    monkeypatch.setattr(owner_of_the_step, step, signed_out_first)
    assert leaving.post(commands, json=edit).status_code == 401
    assert leaving.post("/api/auth/logout").status_code == 200

    view = staying.get(f"/api/pipeline/variations/{started['variation_id']}").json()
    assert (view["phase"]["tag"], view["authority"]["revision"]) == ("score_ready", revision)
    assert staying.post(commands, json={"tag": "perform"}).json()["phase"]["tag"] == "completed"
    assert host.saved == [started["variation_id"]]


def test_a_stop_that_fails_does_not_fail_the_sign_out(host, monkeypatch):
    def broken(_login):
        raise RuntimeError("no stop")

    monkeypatch.setattr(host.service, "stop_login", broken)
    client = host.login()

    assert client.post("/api/auth/logout").json() == {"ok": True}
    assert client.get("/api/auth/me").status_code == 401


def test_one_run_that_cannot_be_read_does_not_keep_the_others_going(host):
    client, watching = host.login(), host.login()
    started = _start(client)
    assert host.sending.wait(5)

    class Unreadable:
        login = host.service._runs[(host.user["id"], started["execution_id"])].login

        @property
        def busy(self):
            raise RuntimeError("unreadable")

        def cancel_if_busy(self):
            raise RuntimeError("unreadable")

    key = (host.user["id"], "unreadable")
    host.service._runs[key] = Unreadable()
    host.service._runs.move_to_end(key, last=False)
    try:
        assert client.post("/api/auth/logout").json() == {"ok": True}
        _until(watching, started, "cancelled")
    finally:
        del host.service._runs[key]


def test_a_token_without_a_session_is_not_remembered():
    token = uuid.uuid4().hex

    assert TestClient(app).post("/api/auth/logout", headers={"Authorization": f"Bearer {token}"}).status_code == 200

    assert not request_login.signed_out(db._hash_token(token))


def test_every_route_that_starts_a_drawing_or_asks_a_model_knows_its_login():
    bound = {
        ctx.path: "_request_login_bound" in {dependency.call.__name__ for dependency in ctx.dependant.dependencies}
        for ctx in iter_route_contexts(app.routes) if isinstance(ctx.original_route, APIRoute)
    }
    pipeline = {path for path in bound if path.startswith("/api/pipeline/")}
    assert pipeline
    others = {"/api/paint", "/api/paint/stream", "/api/interpret", "/api/compose", "/api/composition/theses"}

    assert [path for path in sorted(pipeline | others) if not bound[path]] == []


def test_single_user_mode_has_no_login_to_end(host, monkeypatch):
    monkeypatch.setattr(db, "single_user_mode_enabled", lambda: True)
    monkeypatch.setattr(db, "single_user_account", lambda: db.get_user(host.user["id"]))
    client = TestClient(app)
    started = _start(client)
    assert host.sending.wait(5)

    assert client.post("/api/auth/logout").json() == {"ok": True}
    host.answer.set()

    _until(client, started, "score_ready")


def test_a_request_asking_a_model_is_told_when_its_login_signs_out():
    leaving, staying = threading.Event(), threading.Event()
    login = uuid.uuid4().hex
    try:
        request_login.bind(login)
        with request_login.stopped_by_sign_out(leaving):
            request_login.bind(uuid.uuid4().hex)
            with request_login.stopped_by_sign_out(staying):
                request_login.sign_out(login)
                assert leaving.is_set() and not staying.is_set()
    finally:
        request_login.bind(None)
