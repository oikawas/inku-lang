"""A fixed sign-in callback port: the self-hosted Server receives the browser's return itself.

Docker Desktop publishes INKU_CHATGPT_CALLBACK_PORT on the PC's 127.0.0.1 with the
same number inside, so a browser on that PC comes back to the container's Server
(the author, 2026-12-10). No OAuth server is reached: the sign-in server is a fake.
"""

import socket
import threading
import time
from urllib.parse import parse_qs, urlsplit

import httpx
import pytest

from inku_server import chatgpt_auth as auth
from inku_server import chatgpt_runtime as runtime
from inku_server.chatgpt_store import ChatGPTError, CredentialStore

from test_boundaries import signing_server


def free_port() -> int:
    with socket.create_server(("127.0.0.1", 0)) as probe:
        return probe.getsockname()[1]


@pytest.fixture
def fixed(tmp_path, monkeypatch):
    """A self-hosted start with a fixed callback port on 127.0.0.1."""
    monkeypatch.setenv("INKU_CHATGPT_AUTH_DIR", str(tmp_path / "auth"))
    monkeypatch.setenv("INKU_DB_URL", "sqlite:///" + str(tmp_path / "fixture.db"))
    monkeypatch.setenv("INKU_CHATGPT_PLAN_ENABLED", "1")
    monkeypatch.setenv("INKU_CHATGPT_SELF_HOSTED", "1")
    monkeypatch.setenv("INKU_DEVELOPER_MODE", "0")
    from inku_server import db
    monkeypatch.setattr(db, "get_user", lambda owner, **kwargs: {"id": owner, "username": "owner"} if owner == "owner" else None)
    monkeypatch.setattr(db, "single_user_mode_enabled", lambda: False)
    port = free_port()
    monkeypatch.setenv("INKU_CHATGPT_CALLBACK_PORT", str(port))
    monkeypatch.delenv("INKU_CHATGPT_CALLBACK_BIND", raising=False)
    monkeypatch.setattr(runtime, "_startup", None)
    runtime.configure_startup("0.0.0.0", 8100, self_hosted=True)
    CredentialStore()
    return port


def client():
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from inku_server.api_core.routers import chatgpt
    app = FastAPI()
    app.include_router(chatgpt.router)
    app.dependency_overrides[chatgpt._current_user] = lambda: {"id": "owner"}
    return TestClient(app)


def refused(port: int) -> bool:
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=0.5):
            return False
    except OSError:
        return True


@pytest.mark.parametrize("port, bind, expected", [
    ("", "", (None, "127.0.0.1")),
    ("18455", "", (18455, "127.0.0.1")),
    (" 18455 ", "0.0.0.0", (18455, "0.0.0.0")),
    ("1", "::1", (1, "::1")),
    ("65535", "127.0.0.1", (65535, "127.0.0.1")),
])
def test_the_callback_address_is_read_from_the_environment(monkeypatch, port, bind, expected):
    monkeypatch.setenv("INKU_CHATGPT_CALLBACK_PORT", port)
    monkeypatch.setenv("INKU_CHATGPT_CALLBACK_BIND", bind)
    assert runtime.callback_address() == expected


@pytest.mark.parametrize("port, bind, named", [
    ("0", "", "INKU_CHATGPT_CALLBACK_PORT"),
    ("65536", "", "INKU_CHATGPT_CALLBACK_PORT"),
    ("-1", "", "INKU_CHATGPT_CALLBACK_PORT"),
    ("18455x", "", "INKU_CHATGPT_CALLBACK_PORT"),
    ("18455", "localhost", "INKU_CHATGPT_CALLBACK_BIND"),
    ("", "0.0.0.0", "INKU_CHATGPT_CALLBACK_BIND"),
])
def test_a_wrong_callback_setting_stops_the_start_naming_the_variable(monkeypatch, port, bind, named):
    monkeypatch.setenv("INKU_CHATGPT_CALLBACK_PORT", port)
    monkeypatch.setenv("INKU_CHATGPT_CALLBACK_BIND", bind)
    monkeypatch.setattr(runtime, "_startup", None)
    with pytest.raises(ValueError, match=named):
        runtime.configure_startup("0.0.0.0", 8100, self_hosted=True)
    assert runtime._startup is None


def test_a_fixed_callback_signs_in_on_the_server_itself(fixed, monkeypatch):
    nonce, issued_calls = signing_server(monkeypatch)
    with client() as http:
        state = http.get("/api/me/chatgpt").json()
        assert state["available"] is True
        assert state["self_hosted"] is True and state["local_helper"] is False
        started = http.post("/api/me/chatgpt/authorize", json={"language": "ja"}).json()
        assert "action" not in started
        url = urlsplit(started["authorization_url"])
        assert url.scheme + "://" + url.netloc + url.path == started["authorization_endpoint"]
        params = parse_qs(url.query)
        callback = params["redirect_uri"][0]
        # The same number the container publishes on the PC's 127.0.0.1.
        assert callback == f"http://127.0.0.1:{fixed}/auth/callback"
        nonce["value"] = params["nonce"][0]
        with httpx.Client() as browser:
            completed = browser.get(callback, params={"state": params["state"][0], "code": "fixture-code", "client_id": "oaiapp_fixture"})
        assert completed.status_code == 200 and "認証が完了しました" in completed.text
        assert issued_calls[-1]["redirect_uri"] == [callback]
        attempt = http.get("/api/me/chatgpt/attempts/" + started["attempt_id"]).json()
        assert attempt["status"] == "completed"
        assert http.get("/api/me/chatgpt").json()["profiles"][0]["state"] == "connected"
    deadline = time.monotonic() + 2
    while not refused(fixed) and time.monotonic() < deadline:
        time.sleep(0.05)
    assert refused(fixed)


def test_a_cancelled_fixed_callback_lets_go_of_its_port_for_the_next_sign_in(fixed, monkeypatch):
    signing_server(monkeypatch)
    with client() as http:
        first = http.post("/api/me/chatgpt/authorize", json={}).json()
        assert not refused(fixed)
        assert http.post(f"/api/me/chatgpt/attempts/{first['attempt_id']}/cancel", json={}).json()["status"] == "cancelled"
        # Started at once: the cancelled listener lets go within its accept wait.
        second = http.post("/api/me/chatgpt/authorize", json={})
        assert second.status_code == 200, second.text
        assert parse_qs(urlsplit(second.json()["authorization_url"]).query)["redirect_uri"] == [f"http://127.0.0.1:{fixed}/auth/callback"]
        http.post(f"/api/me/chatgpt/attempts/{second.json()['attempt_id']}/cancel", json={})
    deadline = time.monotonic() + 2
    while not refused(fixed) and time.monotonic() < deadline:
        time.sleep(0.05)
    assert refused(fixed)


def test_a_held_fixed_callback_is_a_busy_attempt_not_a_server_error(fixed, monkeypatch):
    signing_server(monkeypatch)
    monkeypatch.setattr(auth, "CALLBACK_RETRY_SECONDS", 0.05)
    holder = socket.create_server(("127.0.0.1", fixed))
    try:
        started = time.monotonic()
        with client() as http:
            answer = http.post("/api/me/chatgpt/authorize", json={})
        assert answer.status_code == 403
        assert answer.json()["detail"]["code"] == "chatgpt_attempt_busy"
        assert time.monotonic() - started < 2
    finally:
        holder.close()
    assert not any(value["status"] == "pending" for value in auth.attempts.attempts.values())


def test_a_fixed_callback_released_while_retrying_is_taken(fixed, monkeypatch):
    holder = socket.create_server(("127.0.0.1", fixed))
    threading.Timer(0.3, holder.close).start()
    callback = auth.Callback(None)
    try:
        assert callback.listen() == {"port": fixed}
    finally:
        callback.close()
        holder.close()


def test_without_a_fixed_port_the_callback_picks_a_loopback_port(fixed, monkeypatch):
    monkeypatch.delenv("INKU_CHATGPT_CALLBACK_PORT")
    monkeypatch.setattr(runtime, "_startup", None)
    runtime.configure_startup("127.0.0.1", 8100, self_hosted=False)
    callback = auth.Callback(None)
    try:
        port = callback.listen()["port"]
        assert port != fixed
        assert callback.server.getsockname()[0] == "127.0.0.1"
    finally:
        callback.close()


def test_the_bind_address_is_used_for_the_fixed_port(fixed, monkeypatch):
    monkeypatch.setenv("INKU_CHATGPT_CALLBACK_BIND", "0.0.0.0")
    monkeypatch.setattr(runtime, "_startup", None)
    runtime.configure_startup("0.0.0.0", 8100, self_hosted=True)
    callback = auth.Callback(None)
    try:
        assert callback.listen() == {"port": fixed}
        assert callback.server.getsockname()[0] == "0.0.0.0"
    finally:
        callback.close()
    with pytest.raises(ChatGPTError, match="chatgpt_attempt_busy"):
        holder = socket.create_server(("0.0.0.0", fixed))
        monkeypatch.setattr(auth, "CALLBACK_RETRY_SECONDS", 0.01)
        try:
            auth.Callback(None).listen()
        finally:
            holder.close()
