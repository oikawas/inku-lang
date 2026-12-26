"""Concrete SIWC boundary failures, with isolated storage and fixed HTTP mocks."""

import asyncio
import json
import threading
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager
from types import SimpleNamespace
from urllib.parse import parse_qs, urlsplit

import httpx
import jwt
import pytest
from cryptography.hazmat.primitives.asymmetric import rsa

from inku_server import chatgpt_auth as auth
from inku_server.verified_model_catalog import sign_in
from inku_server import chatgpt_runtime as runtime
from inku_server import chatgpt_transfer as transfer
from inku_server.chatgpt_store import ChatGPTError, CredentialStore, canonical


@pytest.fixture
def isolated(tmp_path, monkeypatch):
    monkeypatch.setenv("INKU_CHATGPT_AUTH_DIR", str(tmp_path / "auth"))
    monkeypatch.setenv("INKU_DB_URL", "sqlite:///" + str(tmp_path / "fixture.db"))
    monkeypatch.setenv("INKU_CHATGPT_PLAN_ENABLED", "1")
    monkeypatch.setenv("INKU_DEVELOPER_MODE", "1")
    from inku_server import db
    monkeypatch.setattr(db, "get_user", lambda owner, **kwargs: {"id": owner, "username": "owner"} if owner == "owner" else None)
    monkeypatch.setattr(db, "single_user_mode_enabled", lambda: False)
    runtime.configure_startup("127.0.0.1", 8100, self_hosted=False)
    return CredentialStore()


def profile(**changes):
    return {"id": str(uuid.uuid4()), "issuer": auth.ISSUER, "sub": "subject", "client_id": "oaiapp_fixture",
            "email": "owner@example.test", "label": "owner", "state": "connected", "generation": 1,
            "refresh_owner": "runtime", "scopes": ["chatgpt.tokens.use.direct"], "expires_at": time.time() + 3600,
            "access_token": "fixture-access", "refresh_token": "fixture-refresh", "id_token": "fixture-id", "oidc_nonce": "nonce", "earliest_refresh_at": 0, **changes}


def seed(store, value):
    """Put a registration in the store and choose it (the test's setup; the core keeps the store's rules)."""
    with store.lock("owner"), store.lock("edit:owner", time.monotonic() + 5):
        saved = store.read("owner")
        saved["profiles"][value["id"]] = value
        saved["active"] = value["id"]
        store.write("owner", saved)


@contextmanager
def every_send_taken(store, value):
    """All the places a registration has for its requests, held by other drawings."""
    from inku_server.chatgpt_provider import SENDS_AT_ONCE

    with ExitStack() as held:
        for _ in range(SENDS_AT_ONCE):
            held.enter_context(store.slot("send:owner:" + value["id"], SENDS_AT_ONCE, time.monotonic() + 5))
        yield


@pytest.mark.parametrize("cache_lifetime", [300, -1], ids=["fresh", "expired"])
def test_cached_model_admission_ignores_busy_wire_without_allowing_another_send(isolated, monkeypatch, cache_lifetime):
    from inku_server import chatgpt_provider as provider, chatgpt_store

    value = profile(published_models=["gpt-6-luna"], catalog={
        "expires_at": time.time() + cache_lifetime, "models": [{"id": "gpt-6-luna"}],
    })
    seed(isolated, value)
    original_catalog = provider.catalog

    async def bounded_catalog(owner, profile_id, generation, deadline, *args, **kwargs):
        return await original_catalog(owner, profile_id, generation,
                                      min(deadline, time.monotonic() + 0.15), *args, **kwargs)

    monkeypatch.setattr(provider, "catalog", bounded_catalog)
    monkeypatch.setattr(httpx, "AsyncClient", lambda **_kwargs: pytest.fail("unexpected provider communication"))
    with isolated.lock("wire:owner:" + value["id"], time.monotonic() + 5):
        with monkeypatch.context() as patch:
            patch.setattr(chatgpt_store, "time", SimpleNamespace(
                monotonic=time.monotonic, sleep=lambda _: pytest.fail("admission waited for the wire lock"),
            ))
            with ThreadPoolExecutor(max_workers=4) as pool:
                checks = [pool.submit(provider.offered, "owner", "gpt-6-luna") for _ in range(4)]
                assert [check.result(timeout=2) for check in checks] == [True] * 4
            assert not provider.offered("owner", "not-published")
            with pytest.raises(ChatGPTError, match="chatgpt_session_changed"):
                provider.offered("owner", "gpt-6-luna", profile_id=value["id"], generation=2)
        # A refresh still needs the occupied lock; the core names a lock not had
        # by the deadline as a time limit.
        with pytest.raises(ChatGPTError, match="chatgpt_transport_timeout"):
            asyncio.run(provider.catalog("owner", value["id"], 1, time.monotonic() + 0.05, force=True))
    with every_send_taken(isolated, value), pytest.raises(TimeoutError):
        asyncio.run(provider.request("owner", value["id"], 1, "gpt-6-luna",
                                     {"tag": "generate_normalized_ddl", "payload": {"prompt": {}}}, time.monotonic() + 0.05, 1024))


SEND = {"tag": "generate_normalized_ddl", "payload": {"prompt": {"system": "Rust", "message": "Rust",
                                                                 "response_schema": {"type": "object"}}}}


def test_four_requests_of_one_registration_are_in_flight_at_once_and_a_fifth_waits(isolated):
    from inku_server.chatgpt_provider import SENDS_AT_ONCE, request

    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model"}]})
    seed(isolated, value)
    wire, arguments = stream_bytes()
    lock, let_go, full = threading.Lock(), threading.Event(), threading.Event()
    flying, most, arrived = 0, 0, 0

    async def answer(_request):
        nonlocal flying, most, arrived
        with lock:
            flying, arrived = flying + 1, arrived + 1
            most = max(most, flying)
            if flying == SENDS_AT_ONCE:
                full.set()
        while not let_go.is_set():
            await asyncio.sleep(0.01)
        with lock:
            flying -= 1
        return httpx.Response(200, content=wire)

    def send():
        return asyncio.run(request("owner", value["id"], 1, "model", SEND, time.monotonic() + 10, 4096,
                                   transport=httpx.MockTransport(answer)))

    assert SENDS_AT_ONCE == 4
    with ThreadPoolExecutor(SENDS_AT_ONCE + 1) as pool:
        sends = [pool.submit(send) for _ in range(SENDS_AT_ONCE + 1)]
        try:
            assert full.wait(5)
            time.sleep(0.3)
            assert arrived == SENDS_AT_ONCE
        finally:
            let_go.set()
        assert [each.result(timeout=5) for each in sends] == [arguments] * (SENDS_AT_ONCE + 1)
    assert (most, arrived) == (SENDS_AT_ONCE, SENDS_AT_ONCE + 1)


def test_a_usage_limit_stops_new_requests_and_lets_those_already_sent_finish(isolated):
    from inku_server.chatgpt_provider import request

    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model"}]})
    seed(isolated, value)
    wire, arguments = stream_bytes()
    refused, _ = stream_bytes(failed=True)
    sent, let_go = threading.Event(), threading.Event()

    async def slow(_request):
        sent.set()
        while not let_go.is_set():
            await asyncio.sleep(0.01)
        return httpx.Response(200, content=wire)

    def send(transport):
        return asyncio.run(request("owner", value["id"], 1, "model", SEND, time.monotonic() + 10, 4096, transport=transport))

    with ThreadPoolExecutor(1) as pool:
        earlier = pool.submit(send, httpx.MockTransport(slow))
        try:
            assert sent.wait(5)
            with pytest.raises(ChatGPTError) as limit:
                send(httpx.MockTransport(lambda _: httpx.Response(200, content=refused)))
            assert limit.value.code == "subscription_sharing_usage_limit_exceeded"
            assert isolated.profile("owner")["state"] == "quota"
            with pytest.raises(ChatGPTError, match="chatgpt_quota"):
                send(httpx.MockTransport(lambda _: pytest.fail("a new request after the usage limit")))
            # Longer than the second for which a send trusts its last look at the registration.
            time.sleep(1.2)
            assert not earlier.done()
        finally:
            let_go.set()
        assert earlier.result(timeout=5) == arguments


@pytest.mark.parametrize("seconds", [0, 1.2], ids=["at-once", "after-a-second"])
@pytest.mark.parametrize("list_due", [False, True], ids=["token-due", "list-and-token-due"])
def test_a_usage_limit_met_during_a_token_refresh_keeps_the_new_tokens_and_the_pause(isolated, monkeypatch, list_due, seconds):
    from inku_server.chatgpt_provider import pause_quota, request

    value = profile(published_models=["model"], expires_at=time.time() + 30, catalog={
        "expires_at": time.time() + (-1 if list_due else 300), "models": [{"id": "model"}]})
    seed(isolated, value)

    async def refresh(asked):
        assert asked.url.path.endswith("/oauth/token")
        # Another request, already sent, meets the limit once the old refresh token is spent.
        await asyncio.to_thread(pause_quota, "owner", value["id"], 1, time.monotonic() + 5)
        assert isolated.profile("owner")["state"] == "quota"
        await asyncio.sleep(seconds)
        return httpx.Response(200, json={"token_type": "Bearer", "expires_in": 3600,
                                         "access_token": "rotated", "refresh_token": "rotated-refresh"})

    real_client = httpx.AsyncClient
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(**{"transport": httpx.MockTransport(refresh), **kwargs}))
    with pytest.raises(ChatGPTError, match="chatgpt_quota"):
        asyncio.run(request("owner", value["id"], 1, "model", SEND, time.monotonic() + 10, 4096,
                            transport=httpx.MockTransport(lambda _: pytest.fail("a request after the usage limit"))))
    kept = isolated.profile("owner")
    assert (kept["state"], kept["access_token"], kept["refresh_token"]) == ("quota", "rotated", "rotated-refresh")
    assert "catalog" not in kept


def test_a_usage_limit_met_just_before_a_request_goes_stops_it(isolated):
    from inku_server.chatgpt_provider import pause_quota, request

    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model"}]})
    seed(isolated, value)

    def limit_met(_thinking):
        with ThreadPoolExecutor(1) as other:
            other.submit(pause_quota, "owner", value["id"], 1, time.monotonic() + 5).result(timeout=5)

    with pytest.raises(ChatGPTError, match="chatgpt_quota"):
        asyncio.run(request("owner", value["id"], 1, "model", SEND, time.monotonic() + 10, 4096, on_thinking_sent=limit_met,
                            transport=httpx.MockTransport(lambda _: pytest.fail("a request after the usage limit"))))


@pytest.mark.parametrize("case, status, code", [
    ("missing-cache", 503, "chatgpt_transport_unavailable"),
    ("transport", 503, "chatgpt_transport_unavailable"),
    ("catalog-unavailable", 503, "chatgpt_transport_unavailable"),
    ("not-offered", 403, "model_not_offered"),
    ("quota", 403, "chatgpt_quota"),
])
def test_pipeline_admission_distinguishes_catalog_failure_from_refusal(isolated, monkeypatch, tmp_path, case, status, code):
    from contextlib import nullcontext
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from sqlalchemy import create_engine
    from sqlalchemy.orm import sessionmaker
    from inku_server import chatgpt_provider as provider, db
    from inku_server.persistence.schema import Base
    from inku_server.pipeline_api import PipelineService, pipeline_router, register_pipeline_errors
    from inku_server.pipeline_candidate import PipelineBinding
    from inku_server.pipeline_defaults import default_manifest
    from inku_server.pipeline_product import ProductPipelineEffects

    value = profile(published_models=["gpt-6-luna"])
    if case != "missing-cache":
        value["catalog"] = {"expires_at": time.time() + (-1 if case in {"transport", "catalog-unavailable"} else 300),
                            "models": [{"id": "gpt-6-luna"}]}
    if case == "quota":
        value["state"] = "quota"
    seed(isolated, value)
    engine = create_engine(f"sqlite:///{tmp_path / 'admission.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    original_catalog = provider.catalog
    catalog_durations = []

    async def bounded_catalog(owner, profile_id, generation, deadline, *args, **kwargs):
        started = time.monotonic()
        try:
            return await original_catalog(owner, profile_id, generation,
                                          min(deadline, started + 0.15), *args, **kwargs)
        finally:
            catalog_durations.append(time.monotonic() - started)

    monkeypatch.setattr(provider, "catalog", bounded_catalog)
    requests = []

    def unavailable(request):
        requests.append(request)
        assert request.method == "GET" and request.url.path.endswith("/models")
        if case == "catalog-unavailable":
            return httpx.Response(503, json={"error": {"code": "subscription_sharing_usage_unavailable"}})
        raise httpx.ConnectError("fixture transport failure")

    real_client = httpx.AsyncClient
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(unavailable), **kwargs))
    binding = PipelineBinding()
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    service = PipelineService(binding, None, config_for=lambda *_: {},
                              provider_for=lambda *_: pytest.fail("unexpected inference"), render_for=None,
                              prepare_for=effects.prepare, max_workers=1, max_effect_steps=1, max_retained_runs=2)
    app = FastAPI()
    register_pipeline_errors(app)
    app.include_router(pipeline_router(service, lambda: {"id": "owner"}))
    slot = isolated.lock("wire:owner:" + value["id"], time.monotonic() + 5) if case == "missing-cache" else nullcontext()
    try:
        with TestClient(app) as client, slot:
            response = client.post("/api/pipeline/variations", json={
                "kind": "description", "text": "One quiet blue circle", "options": {
                    "stage1_model": "chatgpt:not-published" if case == "not-offered" else "chatgpt:gpt-6-luna",
                    "catalog_id": "default", "render_seed": "1",
                },
            })
        if case == "missing-cache":
            assert len(catalog_durations) == 1
            assert catalog_durations[0] >= 0.14
        assert response.status_code == status, response.text
        assert response.json()["detail"]["code"] == code
        assert len(requests) == (1 if case in {"transport", "catalog-unavailable"} else 0)
    finally:
        service.close()
        engine.dispose()


def test_cli_opens_only_the_selected_brave_and_passes_japanese_to_callback(monkeypatch, capsys, tmp_path):
    from inku_server import chatgpt_cli as cli
    from unittest.mock import Mock
    request = {"owner_id": "owner", "owner_label": "Fixture", "host_id": "fixture-host"}
    start = {"profile_id": "profile", "attempt_id": "attempt", "authorization_url": sign_in("auth_constants")["authorize"] + "?state=fixture"}
    # Never the author's own store.
    monkeypatch.setenv("INKU_CHATGPT_AUTH_DIR", str(tmp_path / "auth"))
    tidied = []
    monkeypatch.setattr(cli, "tidy", tidied.append)
    monkeypatch.setattr(cli, "protected_read", lambda _: json.dumps(request))
    monkeypatch.setattr(cli, "_local_gate", lambda _: None)
    monkeypatch.setattr(cli.sys, "platform", "darwin")
    begin = Mock(return_value=start)
    monkeypatch.setattr(cli.attempts, "begin", begin)
    monkeypatch.setattr(cli.attempts, "public", lambda *_: {"status": "completed"})
    monkeypatch.setattr(cli.attempts, "cancel", lambda *_: None)
    opened = Mock()
    monkeypatch.setattr(cli.subprocess, "run", opened)
    monkeypatch.setattr(cli.sys, "argv", ["inku-chatgpt", "authorize", "--recipient", "fixture.json", "--browser", "brave", "--language", "ja"])
    cli.main()
    assert begin.call_args.kwargs["language"] == "ja"
    assert begin.call_args.kwargs["new_registration"] is False and tidied == ["owner"]
    opened.assert_called_once_with(["/usr/bin/open", "-b", "com.brave.Browser", start["authorization_url"]], check=True, capture_output=True, timeout=30)
    assert "ChatGPTで続ける" in capsys.readouterr().err
    monkeypatch.setattr(cli.sys, "argv", ["inku-chatgpt", "authorize", "--recipient", "fixture.json", "--browser", "/fixture/app"])
    with pytest.raises(SystemExit):
        cli.main()
    assert opened.call_count == 1


def signing_server(monkeypatch):
    """The sign-in server, answering with an id token signed for `nonce["value"]`."""
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    jwk = {**json.loads(jwt.algorithms.RSAAlgorithm.to_jwk(key.public_key())), "kid": "fixture", "use": "sig"}
    issued_calls = []
    nonce = {"value": ""}
    def handle(request):
        assert request.url.host == "auth.openai.com"
        if request.url.path.endswith("openid-configuration"):
            return httpx.Response(200, json={"issuer": auth.ISSUER, "jwks_uri": auth.ISSUER + "/jwks", "id_token_signing_alg_values_supported": ["RS256"]})
        if request.url.path == "/jwks":
            return httpx.Response(200, json={"keys": [jwk]})
        issued_calls.append(parse_qs(request.content.decode()))
        token = jwt.encode({"iss": auth.ISSUER, "aud": "oaiapp_fixture", "sub": "subject", "exp": time.time() + 300,
                            "nonce": nonce["value"], "email": "owner@example.test"}, key, algorithm="RS256", headers={"kid": "fixture"})
        return httpx.Response(200, json={"token_type": "Bearer", "expires_in": 3600, "scope": "openid chatgpt.tokens.use.direct",
                                        "access_token": "fixture-access", "refresh_token": "fixture-refresh", "id_token": token})
    real_client = httpx.AsyncClient
    monkeypatch.setattr(auth.httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    return nonce, issued_calls


def test_japanese_callback_explains_success_and_failure_without_echoing_code(isolated, monkeypatch):
    nonce, _calls = signing_server(monkeypatch)
    coordinator = auth.AuthorizationAttempts()
    started = coordinator.begin("owner", False,lambda: runtime.check_owner("owner"), language="ja")
    params = parse_qs(urlsplit(started["authorization_url"]).query)
    nonce["value"] = params["nonce"][0]
    with httpx.Client() as client:
        rejected = client.get(params["redirect_uri"][0], params={"state": "wrong", "code": "private-code"})
        assert rejected.status_code == 400
        assert "認証は完了していません" in rejected.text
        assert "private-code" not in rejected.text
        completed = client.get(params["redirect_uri"][0], params={"state": params["state"][0], "code": "private-code", "client_id": "oaiapp_fixture"})
        assert completed.status_code == 200
        assert 'lang="ja"' in completed.text
        assert "認証が完了しました" in completed.text
        # No "Check connection" button any more (the core's page, 2026-11-14).
        assert "inkuへ戻ってください" in completed.text and "接続状態を確認" not in completed.text
        assert "private-code" not in completed.text
        assert completed.headers["cache-control"] == "no-store"
        assert completed.headers["connection"] == "close"
    assert coordinator.public("owner", started["attempt_id"])["status"] == "completed"


def test_sealed_handoff_rejects_changed_owner_and_is_one_time(isolated, tmp_path, monkeypatch):
    remote_host = isolated.host_id()
    request = transfer.recipient("owner")
    monkeypatch.setenv("INKU_CHATGPT_AUTH_DIR", str(tmp_path / "mac"))
    mac = CredentialStore()
    mac_host = mac.host_id()
    value = profile()
    seed(mac, value)
    envelope = transfer.export_profile(request, value["id"])
    assert mac.profile("owner")["state"] == "exported"
    assert "refresh_token" not in mac.profile("owner")
    assert b"fixture-refresh" not in canonical(envelope)
    assert b"fixture-access" not in mac._path("owner").read_bytes()
    assert mac._path("owner").stat().st_mode & 0o077 == 0
    monkeypatch.setenv("INKU_CHATGPT_AUTH_DIR", str(isolated.root))
    async def verified(*_args):
        return {"sub": "subject"}
    monkeypatch.setattr(transfer, "validate_identity", verified)
    with pytest.raises(ChatGPTError):
        asyncio.run(transfer.import_profile({**envelope, "owner_id": "other"}))
    seed(isolated, {**value, "published_models": ["local-model"],
                    "model_purposes": {"local-model": ["vision"]},
                    "model_metadata": {"local-model": {"recommendation_stage1": 4, "comment_ja": "本人の評価"}}})
    result = asyncio.run(transfer.import_profile(envelope))
    assert result["host_id"] == remote_host != mac_host
    assert isolated.profile("owner")["refresh_owner"] == "runtime"
    assert isolated.profile("owner")["refresh_token"] == "fixture-refresh"
    assert isolated.profile("owner")["published_models"] == ["local-model"]
    assert isolated.profile("owner")["model_purposes"] == {"local-model": ["vision"]}
    assert isolated.profile("owner")["model_metadata"] == {"local-model": {"recommendation_stage1": 4, "comment_ja": "本人の評価"}}
    assert asyncio.run(transfer.import_profile(envelope))["replayed"]
    with pytest.raises(ChatGPTError):
        asyncio.run(transfer.import_profile({**envelope, "ciphertext": envelope["ciphertext"] + "A"}))
    path = isolated._path("owner")
    path.write_text('{"refresh_token":"plaintext"}')
    with pytest.raises(ChatGPTError, match="credentials_unavailable"):
        isolated.profile("owner")
    path.unlink()
    path.symlink_to(mac._path("owner"))
    with pytest.raises(ChatGPTError, match="storage_unsafe"):
        isolated.profile("owner")


def test_callback_wrong_state_does_not_consume_and_oidc_nonce_is_checked(isolated, monkeypatch):
    nonce, issued_calls = signing_server(monkeypatch)
    coordinator = auth.AuthorizationAttempts()
    started = coordinator.begin("owner", False,lambda: runtime.check_owner("owner"))
    params = parse_qs(urlsplit(started["authorization_url"]).query)
    nonce["value"] = params["nonce"][0]
    callback = params["redirect_uri"][0]
    with httpx.Client() as client:
        assert client.get(callback, params={"state": "wrong", "code": "fixture-code", "client_id": "oaiapp_fixture"}).status_code == 400
        assert coordinator.public("owner", started["attempt_id"])["status"] == "pending"
        assert issued_calls == []
        assert client.get(callback, params={"state": params["state"][0], "code": "fixture-code", "client_id": "oaiapp_fixture"}).status_code == 200
    assert issued_calls[0]["client_id"] == ["oaiapp_fixture"]
    assert issued_calls[0]["redirect_uri"] == [callback]
    assert "id_token_hint" not in params
    assert isolated.profile("owner")["sub"] == "subject"
    token = isolated.profile("owner")["id_token"]
    with pytest.raises(ChatGPTError, match="identity_invalid"):
        asyncio.run(auth.validate_identity(token, "oaiapp_fixture", "different", lambda: None, time.monotonic() + 5))


def test_signed_identity_claims_are_checked_after_signature(isolated, monkeypatch):
    key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    other = rsa.generate_private_key(public_exponent=65537, key_size=2048)
    jwk = {**json.loads(jwt.algorithms.RSAAlgorithm.to_jwk(key.public_key())), "kid": "fixture", "use": "sig"}
    def handle(request):
        if request.url.path.endswith("openid-configuration"):
            return httpx.Response(200, json={"issuer": auth.ISSUER, "jwks_uri": auth.ISSUER + "/jwks"})
        return httpx.Response(200, json={"keys": [jwk]})
    real_client = httpx.AsyncClient
    monkeypatch.setattr(auth.httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    async def verify(claims, signer=key):
        token = jwt.encode(claims, signer, algorithm="RS256", headers={"kid": "fixture"})
        return await auth.validate_identity(token, "client", "nonce", lambda: None, time.monotonic() + 5)
    good = {"iss": auth.ISSUER, "aud": ["client", "other"], "azp": "client",
            "sub": "subject", "exp": time.time() + 300, "nonce": "nonce"}
    assert asyncio.run(verify(good))["sub"] == "subject"
    for changes in ({"iss": "https://evil.invalid"}, {"aud": "other"}, {"azp": "other"},
                    {"exp": time.time() - 1}, {"sub": ""}, {"nonce": "wrong"}):
        with pytest.raises(ChatGPTError, match="identity_invalid"):
            asyncio.run(verify({**good, **changes}))
    with pytest.raises(ChatGPTError, match="identity_invalid"):
        asyncio.run(verify(good, other))


def test_naive_refresh_date_uses_host_local_timezone():
    from datetime import datetime
    value = {"token_type": "Bearer", "access_token": "fixture", "refresh_token": "fixture",
             "expires_in": 60, "earliest_refresh_at": "2026-10-28T00:00:00"}
    # The core asks the host for the local offset of a time without one (`offset`).
    tokens = asyncio.run(auth.run_flow("tokens", {"value": value}, None))["tokens"]
    assert tokens["earliest_refresh_at"] == datetime.fromisoformat(value["earliest_refresh_at"]).timestamp()


def test_refresh_serializes_across_threads_and_signout_invalidates_late_result(isolated, monkeypatch):
    value = profile(expires_at=0)
    seed(isolated, value)
    other = profile(sub="another-subject")
    seed(isolated, other)
    calls = []
    real_client = httpx.AsyncClient
    def handle(request):
        calls.append(request)
        body = parse_qs(request.content.decode())
        assert "scope" not in body and body["client_id"] == ["oaiapp_fixture"]
        time.sleep(0.05)
        return httpx.Response(200, json={"token_type": "Bearer", "expires_in": 3600, "access_token": "rotated", "refresh_token": "rotated-refresh"})
    monkeypatch.setattr(auth.httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    def refresh():
        return asyncio.run(auth.access_token("owner", value["id"], 1, time.monotonic() + 5))
    with ThreadPoolExecutor(2) as pool:
        results = [future.result() for future in [pool.submit(refresh), pool.submit(refresh)]]
    assert results == ["rotated", "rotated"] and len(calls) == 1
    assert isolated.profile("owner")["scopes"] == value["scopes"]
    assert isolated.read("owner")["active"] == other["id"]
    started = threading.Event()
    async def late(request):
        if request.url.path.endswith("openid-configuration"):
            return httpx.Response(200, json={"issuer": auth.ISSUER, "jwks_uri": auth.ISSUER + "/jwks", "revocation_endpoint": auth.ISSUER + "/revoke"})
        if request.url.path == "/revoke":
            return httpx.Response(200)
        started.set()
        await asyncio.sleep(1)
        return httpx.Response(200, json={"token_type": "Bearer", "expires_in": 3600, "access_token": "late", "refresh_token": "late-refresh"})
    expired = isolated.profile("owner", value["id"])
    expired["expires_at"] = 0
    seed(isolated, expired)
    monkeypatch.setattr(auth.httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(late), **kwargs))
    with ThreadPoolExecutor(1) as pool:
        future = pool.submit(refresh)
        assert started.wait(2)
        result = asyncio.run(auth.sign_out("owner", value["id"]))
        assert result["revocation_confirmed"]
        with pytest.raises(ChatGPTError):
            future.result(timeout=2)
    assert isolated.profile("owner")["state"] == "signed_out"
    assert "access_token" not in isolated.profile("owner")



def test_the_first_read_after_a_start_keeps_the_one_chosen_registration(isolated, monkeypatch):
    # The host keeps one registration (the author, 2026-11-14): the chosen one stays.
    connected, other = profile(), profile(client_id="oaiapp_other", sub="other")
    seed(isolated, other)
    seed(isolated, connected)
    with isolated.lock("edit:owner"):
        value = isolated.read("owner")
        value.setdefault("registrations_pending", {})[str(uuid.uuid4())] = {"client_id": "oaiapp_pending"}
        isolated.write("owner", value)
    monkeypatch.setattr(auth, "_tidied", set())
    from fastapi.testclient import TestClient
    from inku_server.api import app
    from inku_server.api_core.deps import _current_user
    app.dependency_overrides[_current_user] = lambda: {"id": "owner"}
    try:
        with TestClient(app) as client:
            state = client.get("/api/me/chatgpt").json()
    finally:
        app.dependency_overrides.clear()
    assert [entry["id"] for entry in state["profiles"]] == [connected["id"]]
    assert state["active_profile_id"] == connected["id"] and state["pending_registrations"] == []
    # Once per start: a later registration is not tidied away by the next read.
    seed(isolated, other)
    auth.tidy("owner")
    assert len(isolated.read("owner")["profiles"]) == 2


def test_sign_out_keeps_the_registration_for_the_next_sign_in(isolated, monkeypatch):
    value = profile()
    seed(isolated, value)
    revoked = []
    real_client = httpx.AsyncClient
    def handle(request):
        if request.url.path.endswith("openid-configuration"):
            return httpx.Response(200, json={"issuer": auth.ISSUER, "jwks_uri": auth.ISSUER + "/jwks", "revocation_endpoint": auth.ISSUER + "/revoke"})
        revoked.append(parse_qs(request.content.decode())["token"])
        return httpx.Response(200)
    monkeypatch.setattr(auth.httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    assert asyncio.run(auth.sign_out("owner", value["id"])) == {"status": "signed_out", "revocation_confirmed": True}
    assert revoked == [["fixture-refresh"]]
    kept = isolated.profile("owner", value["id"])
    assert kept["state"] == "signed_out" and kept["client_id"] == value["client_id"]
    assert "refresh_token" not in kept and kept["retained_id_token"] == "fixture-id"


def stream_bytes(*, failed=False):
    arguments = json.dumps({"ddl": "赤い円を置く。"}, ensure_ascii=False)
    item = {"type": "function_call", "id": "fc_fixture", "call_id": "call_fixture", "name": "submit_pipeline_response", "namespace": "inku"}
    events = [{"type": "response.output_item.added", "item": {**item, "arguments": ""}},
              {"type": "response.function_call_arguments.delta", "item_id": item["id"], "delta": arguments},
              {"type": "response.function_call_arguments.done", "item_id": item["id"], "arguments": arguments}]
    events.append({"type": "response.failed", "response": {"error": {"code": "subscription_sharing_usage_limit_exceeded"}}} if failed else
                  {"type": "response.completed", "response": {"status": "completed", "output": [{**item, "arguments": arguments}], "usage": {"input_tokens": 3}}})
    return b"".join(b"data: " + canonical(event) + b"\r\n\r\n" for event in events), arguments


@pytest.fixture
def observed_chatgpt_attempt(isolated, tmp_path, monkeypatch):
    from sqlalchemy import create_engine
    from inku_server.model_settings import default_model_settings
    from inku_server.persistence.schema import ProviderObservationRow
    from inku_server.pipeline_provider import ProviderOptions, SingleAttemptProvider
    from inku_server.provider_observation import ProviderObservationStore

    value = profile(published_models=["model"], catalog={
        "expires_at": time.time() + 300, "models": [{"id": "model"}],
    })
    seed(isolated, value)
    waiting = threading.Event()
    original_slot = CredentialStore.slot
    monkeypatch.setattr(CredentialStore, "slot", lambda *args, **kwargs: original_slot(*args, **{**kwargs, "on_busy": waiting.set}))
    engine = create_engine(f"sqlite:///{tmp_path / 'observed-attempt.db'}")
    ProviderObservationRow.__table__.create(engine)
    capture = ProviderObservationStore(engine, limit=16384)
    cancel = threading.Event()
    options = ProviderOptions(settings=default_model_settings(), stage1_model="chatgpt:model",
                              stage2_model="chatgpt:model", max_tokens=1, max_response_bytes=4096,
                              chatgpt_owner="owner", chatgpt_profile=value["id"], chatgpt_generation=1,
                              chatgpt_cancel=cancel)
    action = {"tag": "generate_normalized_ddl", "identity": {"action_id": "fixture", "attempt": "1"},
              "timeout_ms": "250", "payload": {"prompt": {"system": "Rust", "message": "Rust",
                                                          "response_schema": {"type": "object"}}}}
    try:
        yield SingleAttemptProvider(options, observation=(capture, "owner", "execution")), action, capture, value, waiting, cancel
    finally:
        engine.dispose()


def test_observed_chatgpt_timeout_before_request_preserves_transport_failure(observed_chatgpt_attempt, monkeypatch):
    from inku_server import chatgpt_provider

    attempt, action, capture, *_ = observed_chatgpt_attempt

    async def token_timeout(*args):
        raise TimeoutError

    monkeypatch.setattr(chatgpt_provider, "access_token", token_timeout)
    monkeypatch.setattr(capture, "outcome", lambda *args, **kwargs: pytest.fail("no request to finalize"))
    result = attempt(action)
    assert result["tag"] == "provider_failed"
    assert result["failure"] == "transport_timeout"
    assert attempt.chatgpt_failure_detail["code"] == "chatgpt_transport_timeout"
    assert attempt.chatgpt_failure_detail["action"] == "retry"
    assert capture.read_execution("owner", "execution") == []


def test_chatgpt_wire_wait_does_not_spend_attempt_budget(isolated, observed_chatgpt_attempt, caplog):
    attempt, action, capture, value, waiting, _ = observed_chatgpt_attempt
    wire, arguments = stream_bytes()
    attempt.transport = httpx.MockTransport(lambda _: httpx.Response(200, content=wire))

    with ThreadPoolExecutor(max_workers=1) as pool:
        with every_send_taken(isolated, value):
            future = pool.submit(attempt, action)
            assert waiting.wait(2)
            time.sleep(0.35)
            assert not future.done()
        result = future.result(timeout=2)

    assert result["tag"] == "normalized_ddl_generated" and result["response"] == arguments
    assert int(result["elapsed_ms"]) < int(action["timeout_ms"])
    saved, = capture.read_execution("owner", "execution")
    assert saved["elapsed_ms"] == int(result["elapsed_ms"]) and saved["capture_complete"]
    logged, = [record for record in caplog.records if record.getMessage().startswith("chatgpt_wire_wait ")]
    assert logged.args[:2] == ("fixture", "1")
    assert logged.args[2] >= 350


def test_chatgpt_wire_wait_can_be_cancelled(isolated, observed_chatgpt_attempt):
    attempt, action, capture, value, waiting, cancel = observed_chatgpt_attempt
    attempt.transport = httpx.MockTransport(lambda _: pytest.fail("unexpected provider communication"))

    with ThreadPoolExecutor(max_workers=1) as pool:
        with every_send_taken(isolated, value):
            future = pool.submit(attempt, action)
            assert waiting.wait(2)
            cancel.set()
            result = future.result(timeout=1)

    assert result["tag"] == "provider_failed"
    assert attempt.chatgpt_failure_detail["code"] == "chatgpt_cancelled"
    assert capture.read_execution("owner", "execution") == []


@pytest.mark.parametrize(("code", "failure", "action"), [
    ("subscription_sharing_usage_limit_exceeded", "provider_rejected", "usage"),
    ("subscription_sharing_usage_unavailable", "transport_unavailable", "retry"),
])
def test_a_stream_error_event_is_read_by_its_own_code(code, failure, action):
    # A stream's `error` event holds code and param at its top level, not under "error".
    from inku_server.chatgpt_provider import SSEDecoder
    event = {"type": "error", "code": code, "message": "plan usage", "param": None, "sequence_number": 3}
    decoder = SSEDecoder(1024)
    decoder.feed(b"data: " + canonical(event) + b"\r\n\r\n")
    with pytest.raises(ChatGPTError, match=code) as raised:
        decoder.finish()
    assert (raised.value.failure, raised.value.action) == (failure, action)


def test_sse_split_utf8_requires_completed_and_rejects_late_quota():
    from inku_server.chatgpt_provider import SSEDecoder
    wire, arguments = stream_bytes()
    decoder = SSEDecoder(len(arguments.encode()))
    for byte in wire:
        decoder.feed(bytes([byte]))
    assert decoder.finish() == arguments
    failed, _ = stream_bytes(failed=True)
    late = SSEDecoder(1024)
    late.feed(failed)
    with pytest.raises(ChatGPTError, match="subscription_sharing_usage_limit_exceeded"):
        late.finish()
    prefix = wire[:wire.rfind(b"data: ")]
    incomplete = SSEDecoder(1024)
    incomplete.feed(prefix)
    with pytest.raises(ChatGPTError, match="response_incomplete"):
        incomplete.finish()
    small = SSEDecoder(4)
    small.feed(wire)
    with pytest.raises(ChatGPTError, match="response_too_large"):
        small.finish()


@pytest.mark.parametrize("developer,single,allowed", [(False, False, False), (True, False, True), (False, True, True), (True, True, True)])
def test_mode_or_and_fixed_owner_precede_any_http(isolated, monkeypatch, developer, single, allowed):
    from inku_server import db
    monkeypatch.setenv("INKU_DEVELOPER_MODE", "1" if developer else "0")
    monkeypatch.setattr(db, "single_user_mode_enabled", lambda: single)
    monkeypatch.setattr(db, "single_user_account", lambda: {"id": "owner"})
    assert runtime.availability()[0] is allowed
    if allowed:
        runtime.check_owner("owner")
    else:
        with pytest.raises(ChatGPTError, match="mode_not_allowed"):
            runtime.check_owner("owner")
    monkeypatch.setattr(db, "get_user", lambda owner: {"id": owner})
    if single:
        with pytest.raises(ChatGPTError, match="owner_not_allowed"):
            runtime.check_owner("other")


def test_reserved_provider_and_admin_cannot_bypass_operation(isolated, monkeypatch):
    from inku_server import db, model_settings
    from inku_server.api_core.common import _model_offered_to
    settings = model_settings.default_model_settings()
    assert model_settings.provider_for_model("chatgpt:model", stage="stage1", settings=settings) == ("chatgpt", "model")
    assert model_settings.qualify_model_ref("nvidia", "chatgpt:model", settings) == "chatgpt:model"
    monkeypatch.setattr(db, "has_permission_group", lambda *_args: True)
    assert not _model_offered_to({"id": "owner"}, "chatgpt:model", stage="stage1", purpose="llm", settings=settings)
    assert _model_offered_to({"id": "owner"}, "openai:gpt-4.1", stage="stage1", purpose="llm", settings=settings)
    assert "chatgpt" not in model_settings.update_model_settings(settings, {"providers": {"chatgpt": {"base_url": "https://other.invalid"}}})["providers"]


def test_four_effect_tags_and_quota_blocks_fallback_http(isolated, monkeypatch):
    EFFECTS = frozenset(sign_in("auth_constants")["effects"])
    from inku_server.pipeline_provider import ProviderOptions, SingleAttemptProvider
    from inku_server.model_settings import default_model_settings
    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model", "label": "Model"}]})
    seed(isolated, value)
    calls = []
    quota = {"value": False}
    real_client = httpx.AsyncClient
    def handle(request):
        calls.append(request)
        assert str(request.url) == sign_in("auth_constants")["resource"] + "/responses"
        body = json.loads(request.content)
        assert set(body) == {"model", "store", "stream", "input", "tools", "tool_choice", "parallel_tool_calls",
                             "prompt_cache_key"}
        assert body["store"] is False and body["stream"] is True
        assert body["input"] == [{"role": "developer", "content": "Rust system"}, {"role": "user", "content": "Rust message"}]
        assert body["prompt_cache_key"].startswith("inku-")
        # The plan reads its cache only for a request that names its session (2026-12-10).
        assert request.headers["session-id"] == body["prompt_cache_key"]
        assert body["tools"][0]["tools"][0]["parameters"] == {"type": "object"}
        wire, _ = stream_bytes(failed=quota["value"])
        return httpx.Response(200, content=wire, headers={"content-type": "text/event-stream"})
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    transport = SingleAttemptProvider(ProviderOptions(settings=default_model_settings(), stage1_model="chatgpt:model", stage2_model="chatgpt:model",
                                      max_tokens=1, max_response_bytes=4096, chatgpt_owner="owner", chatgpt_profile=value["id"], chatgpt_generation=1))
    action = {"tag": "generate_normalized_ddl", "identity": {"action_id": "fixture", "attempt": "1"}, "timeout_ms": "5000",
              "payload": {"prompt": {"system": "Rust system", "message": "Rust message", "response_schema": {"type": "object"}}}}
    for tag in sorted(EFFECTS):
        result = transport({**action, "tag": tag})
        assert result["tag"] != "provider_failed" and result["identity"] == action["identity"]
    quota["value"] = True
    assert transport(action)["failure"] == "provider_rejected"
    before = len(calls)
    for tag in sorted(EFFECTS):
        assert transport({**action, "tag": tag})["failure"] == "provider_rejected"
        assert transport.chatgpt_failure_detail["action"] == "usage"
    assert len(calls) == before


@pytest.mark.parametrize("case, failure, code, status", [
    # Before step 4 an error body that was not JSON was a malformed payload; its status decides now.
    ("html-502", "transport_unavailable", "chatgpt_transport_unavailable", 502),
    # Before step 4 these two kept no code in the failure detail.
    ("read-timeout", "transport_timeout", "chatgpt_transport_timeout", None),
    ("connect-failure", "transport_unavailable", "chatgpt_transport_unavailable", None),
])
def test_a_send_that_fails_on_the_way_is_named_by_the_core(isolated, monkeypatch, case, failure, code, status):
    from inku_server.pipeline_provider import ProviderOptions, SingleAttemptProvider
    from inku_server.model_settings import default_model_settings
    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model", "label": "Model"}]})
    seed(isolated, value)
    sent = []
    real_client = httpx.AsyncClient

    def handle(request):
        sent.append(request)
        if case == "html-502":
            return httpx.Response(502, content=b"<html>Bad gateway</html>", headers={"content-type": "text/html"})
        if case == "read-timeout":
            raise httpx.ReadTimeout("fixture time limit", request=request)
        raise httpx.ConnectError("fixture transport failure", request=request)

    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    transport = SingleAttemptProvider(ProviderOptions(settings=default_model_settings(), stage1_model="chatgpt:model", stage2_model="chatgpt:model",
                                      max_tokens=1, max_response_bytes=4096, chatgpt_owner="owner", chatgpt_profile=value["id"], chatgpt_generation=1))
    action = {"tag": "generate_normalized_ddl", "identity": {"action_id": "fixture", "attempt": "1"}, "timeout_ms": "5000",
              "payload": {"prompt": {"system": "Rust system", "message": "Rust message", "response_schema": {"type": "object"}}}}
    assert transport(action)["failure"] == failure
    assert transport.chatgpt_failure_detail["code"] == code
    assert transport.chatgpt_failure_detail["status"] == status
    # Where it went and its headers are the core's: the ones sent before, and Accept (step 4).
    assert str(sent[0].url) == sign_in("auth_constants")["resource"] + "/responses" and sent[0].method == "POST"
    assert (sent[0].headers["accept"], sent[0].headers["content-type"], sent[0].headers["authorization"]) == (
        "text/event-stream", "application/json", "Bearer fixture-access")


def test_composition_effect_preserves_wire_and_separate_observation(isolated, tmp_path, monkeypatch):
    from sqlalchemy import create_engine
    from inku_server.model_settings import default_model_settings
    from inku_server.persistence.schema import ProviderObservationRow
    from inku_server.pipeline_provider import ProviderOptions, SingleAttemptProvider
    from inku_server.provider_observation import ProviderObservationStore

    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model", "label": "Model"}]})
    seed(isolated, value)
    schema = {"type": "object", "properties": {
        "relations": {"type": "array", "items": {"type": "string"}},
        "roles": {"type": "array", "items": {"type": "string"}},
        "thesis": {"type": "string"},
    }, "propertyOrdering": ["thesis", "roles", "relations"], "required": ["thesis", "roles", "relations"]}
    action = {"tag": "read_composition", "identity": {"action_id": "composition-1", "attempt": "1", "request_digest": "reading-1"},
              "timeout_ms": "5000", "payload": {"prompt": {
                  "action_name": "read_composition", "system": "Rust composition system", "message": "赤い円の下絵。",
                  "response_schema": schema,
              }}}
    arguments = json.dumps({"thesis": "赤い円が焦点。", "roles": ["focal"], "relations": []}, ensure_ascii=False)
    item = {"type": "function_call", "id": "fc_composition", "call_id": "call_composition",
            "name": "submit_pipeline_response", "namespace": "inku"}
    events = [{"type": "response.output_item.added", "item": {**item, "arguments": ""}},
              {"type": "response.function_call_arguments.delta", "item_id": item["id"], "delta": arguments},
              {"type": "response.function_call_arguments.done", "item_id": item["id"], "arguments": arguments},
              {"type": "response.completed", "response": {"status": "completed", "output": [{**item, "arguments": arguments}],
                  "usage": {"input_tokens": 3, "output_tokens": 2, "total_tokens": 5}}}]
    wire = b"".join(b"data: " + canonical(event) + b"\r\n\r\n" for event in events)
    sent = []
    real_client = httpx.AsyncClient

    def handle(request):
        assert str(request.url) == sign_in("auth_constants")["resource"] + "/responses"
        sent.append(json.loads(request.content))
        return httpx.Response(200, content=wire, headers={"content-type": "text/event-stream"})

    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    engine = create_engine(f"sqlite:///{tmp_path / 'composition-observation.db'}")
    ProviderObservationRow.__table__.create(engine)
    capture = ProviderObservationStore(engine, limit=16384)
    try:
        transport = SingleAttemptProvider(ProviderOptions(settings=default_model_settings(), stage1_model="chatgpt:model", stage2_model="chatgpt:model",
            max_tokens=1, max_response_bytes=4096, chatgpt_owner="owner", chatgpt_profile=value["id"], chatgpt_generation=1),
            observation=(capture, "owner", "composition-execution"))
        result = transport(action)
        assert result["tag"] == "composition_read"
        assert result["identity"] == action["identity"] and result["response"] == arguments
        assert len(sent) == 1
        assert sent[0]["model"] == "model" and "instructions" not in sent[0]
        assert sent[0]["input"] == [{"role": "developer", "content": action["payload"]["prompt"]["system"]},
                                    {"role": "user", "content": action["payload"]["prompt"]["message"]}]
        assert sent[0]["tools"][0]["tools"][0]["parameters"] == schema
        saved, = capture.read_execution("owner", "composition-execution")
        assert saved["stage"] == "composition" and saved["action_tag"] == "read_composition"
        assert saved["provider_id"] == "chatgpt" and saved["model"] == "model"
        assert saved["outcome"] == "completed" and saved["failure"] is None and saved["capture_complete"]
        assert saved["elapsed_ms"] == int(result["elapsed_ms"])
        assert json.loads(saved["usage_json"]) == {"input_tokens": 3, "output_tokens": 2, "total_tokens": 5}
        # The work's count reads the terminal response, with or without the capture.
        assert transport.usage == {"input_tokens": 3, "output_tokens": 2, "cached_input_tokens": None}
        assert transport.thinking_sent == {"fields": [], "default": "medium"}
        assert json.loads(saved["request_body"]) == sent[0] and saved["response_body"] == wire.decode()
        assert not saved["request_truncated"] and not saved["response_truncated"]
        assert "fixture-access" not in json.dumps(saved)
    finally:
        engine.dispose()


@pytest.mark.parametrize("capture_raw, before_send_timeout", [
    (False, False), (True, False), (True, True),
], ids=["capture-off", "capture-on", "timeout-without-transcript"])
def test_failed_chatgpt_send_keeps_diagnostic_with_or_without_transcript(isolated, tmp_path, monkeypatch, capture_raw, before_send_timeout):
    from types import SimpleNamespace

    from sqlalchemy import create_engine

    from inku_server import chatgpt_provider, db
    from inku_server.model_settings import default_model_settings
    from inku_server.persistence.schema import ProviderObservationRow
    from inku_server.pipeline_api import PipelineService
    from inku_server.pipeline_product import ProductPipelineEffects

    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model", "label": "Model"}]})
    seed(isolated, value)
    events = [
        {"type": "response.created"},
        {"type": "response.failed", "response": {"error": {"code": "server_error", "param": "tool.choice", "message": "private body"}}},
    ]
    wire = b"".join(b"data: " + canonical(event) + b"\n\n" for event in events)
    real_client = httpx.AsyncClient

    def handle(request):
        assert not before_send_timeout, "the timed-out attempt must not send"
        assert request.url.path.endswith("/responses")
        return httpx.Response(200, content=wire, headers={"x-request-id": "req_fixture"})

    async def token_timeout(*args):
        raise TimeoutError

    if before_send_timeout:
        monkeypatch.setattr(chatgpt_provider, "access_token", token_timeout)
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    action = {"tag": "generate_normalized_ddl", "identity": {"action_id": "fixture", "attempt": "1"}, "timeout_ms": "5000",
              "payload": {"prompt": {"system": "system", "message": "message", "response_schema": {"type": "object"},
                                     "prompt_id": "fixture", "prompt_digest": "fixture", "instruction_language": "en"}}}
    context = {"execution_id": "execution", "host_options": {
        "stage1_model": "chatgpt:model", "stage2_model": "chatgpt:model",
        "chatgpt_profile": value["id"], "chatgpt_generation": 1, "developer_capture_provider_io": capture_raw,
    }}
    effects = object.__new__(ProductPipelineEffects)
    effects.manifest = {"provider": {"stage1_model": "chatgpt:model", "stage2_model": "chatgpt:model", "max_tokens": 8},
                        "pipeline": {"prompt_limits": {"max_response_bytes": 4096}}}
    monkeypatch.setattr(db, "get_model_settings", default_model_settings)
    engine = create_engine(f"sqlite:///{tmp_path / 'failed-observation.db'}")
    monkeypatch.setattr(db, "engine", engine)
    ProviderObservationRow.__table__.create(engine)
    try:
        failure = "transport_timeout" if before_send_timeout else "provider_rejected"
        assert effects.provider_for("owner", context)(action)["failure"] == failure
        if before_send_timeout:
            expected = {"code": "chatgpt_transport_timeout", "action": "retry", "reported": None,
                        "status": None, "param": None, "request_id": None, "event_count": 0, "last_event": None}
            assert effects.provider_observations("owner", "execution") == []
        else:
            expected = {"code": "chatgpt_response_failed", "action": "diagnose", "reported": "server_error",
                        "status": 200, "param": "tool.choice", "request_id": "req_fixture",
                        "event_count": 2, "last_event": "response.failed"}
        assert context["provider_failure"]["chatgpt"] == expected
        # Read the persisted send independently of the latest failure: a later send may succeed.
        context.pop("provider_failure")
        saved = SimpleNamespace(state_bytes=json.dumps({"context": context}).encode())
        service = object.__new__(PipelineService)
        service.store = SimpleNamespace(read_execution=lambda owner, execution: saved if (owner, execution) == ("owner", "execution") else None)
        service.provider_observations = effects.provider_observations
        status = service.provider_capture_status("owner", "execution")
        assert status["capture_enabled"] is capture_raw
        row, = status["observations"]
        assert row["diagnostic"] == expected and row["failure"] == failure
        if capture_raw and not before_send_timeout:
            assert row["response_body"] == wire.decode()
        else:
            assert "request_body" not in row and "response_body" not in row
            assert row["capture_complete"] is False
    finally:
        engine.dispose()


def test_runtime_cancel_closes_blocked_stream_and_releases_slot(isolated, monkeypatch):
    from inku_server.chatgpt_provider import request
    value = profile(published_models=["model"], catalog={"expires_at": time.time() + 300, "models": [{"id": "model"}]})
    seed(isolated, value)
    runtime.begin_execution("owner", "execution")
    cancel = runtime.execution_cancel("owner", "execution")
    closed = threading.Event()
    class Slow(httpx.AsyncByteStream):
        async def __aiter__(self):
            cancel.set()
            await asyncio.sleep(3)
            yield b""
        async def aclose(self):
            closed.set()
    real_client = httpx.AsyncClient
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(lambda _request: httpx.Response(200, stream=Slow())), **kwargs))
    action = {"tag": "generate_normalized_ddl", "payload": {"prompt": {"system": "Rust", "message": "Rust", "response_schema": {"type": "object"}}}}
    with pytest.raises(ChatGPTError, match="cancelled"):
        asyncio.run(request("owner", value["id"], 1, "model", action, time.monotonic() + 5, 1024, cancel))
    assert closed.is_set()
    with every_send_taken(isolated, value):
        pass
    wire, _ = stream_bytes()
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(lambda _request: httpx.Response(200, content=wire)), **kwargs))
    from types import SimpleNamespace
    from inku_server.pipeline_api import PipelineService
    service = PipelineService.__new__(PipelineService)
    service._jobs = {}
    # _schedule's resume of a request that meets a finishing job reads these.
    service._rerun, service._runs, service._closed, service._lock = set(), {}, False, threading.RLock()
    service._drain = lambda _run: asyncio.run(request("owner", value["id"], 1, "model", action, time.monotonic() + 5, 1024,
                                                     runtime.execution_cancel("owner", "execution")))
    with ThreadPoolExecutor(max_workers=1) as pool:
        service._pool = pool
        run = SimpleNamespace(context={"host_options": {"chatgpt_profile": value["id"]}}, busy=True, login=None, view=lambda: {"busy": True})
        service._schedule(("owner", "execution"), run)
        assert json.loads(service._jobs[("owner", "execution")].result())
    assert cancel.is_set() and not runtime.execution_cancel("owner", "execution").is_set()
    runtime.retire_execution("owner", "execution")


def test_session_checker_caches_validation_but_not_cancellation(monkeypatch):
    calls = []
    now = [10.0]
    cancel = threading.Event()
    monkeypatch.setattr(runtime, "_stopping", threading.Event())
    monkeypatch.setattr(runtime.time, "monotonic", lambda: now[0])
    monkeypatch.setattr(runtime, "check_session", lambda *args: calls.append(args) or {"generation": 1})
    check = runtime.session_checker("owner", "profile", 1, cancel)
    assert check() == {"generation": 1}
    now[0] += 0.5
    assert check() == {"generation": 1}
    assert len(calls) == 1
    now[0] += 0.6
    check()
    assert len(calls) == 2
    cancel.set()
    with pytest.raises(ChatGPTError, match="cancelled"):
        check()
    assert len(calls) == 2


def test_failed_initial_exchange_retains_issued_client_for_explicit_retry(isolated, monkeypatch):
    real_client = httpx.AsyncClient
    calls = []
    def handle(request):
        calls.append(request)
        return httpx.Response(400, json={"error": "invalid_grant"})
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    coordinator = auth.AuthorizationAttempts()
    remote_host = "urn:uuid:" + str(uuid.uuid4())
    start = coordinator.begin("owner", False,lambda: runtime.check_owner("owner"), registration_host_id=remote_host)
    params = parse_qs(urlsplit(start["authorization_url"]).query)
    assert params["ext_agent_host_id"] == [remote_host]
    with httpx.Client() as client:
        assert client.get(params["redirect_uri"][0], params={"state": params["state"][0], "code": "expired", "client_id": "oaiapp_issued"}).status_code == 400
    assert len(calls) == 1
    pending = isolated.public_state("owner")["pending_registrations"]
    assert pending == [{"id": start["profile_id"], "client_id": "oaiapp_issued"}]
    # The core signs in the host's one (pending) registration again, with its issued client id.
    again = coordinator.begin("owner", False, lambda: runtime.check_owner("owner"), registration_host_id=remote_host)
    assert again["profile_id"] == start["profile_id"]
    assert parse_qs(urlsplit(again["authorization_url"]).query)["client_id"] == ["oaiapp_issued"]
    coordinator.stop("owner")


def test_identity_json_limit_closes_stream_before_reading_the_whole_body(isolated, monkeypatch):
    class Large(httpx.AsyncByteStream):
        read = 0
        closed = False
        async def __aiter__(self):
            for _ in range(100):
                self.read += 1
                yield b"x" * (16 * 1024)
        async def aclose(self):
            self.closed = True
    body = Large()
    real_client = httpx.AsyncClient
    monkeypatch.setattr(auth.httpx, "AsyncClient", lambda **kwargs: real_client(
        transport=httpx.MockTransport(lambda _request: httpx.Response(200, stream=body)), **kwargs))
    # The core's answer limit for the sign-in server is 1 MiB; the host stops reading there.
    with pytest.raises(ChatGPTError, match="too_large"):
        asyncio.run(auth.validate_identity("a.b.c", "client", None, lambda: None, time.monotonic() + 5))
    assert body.closed and body.read == 65


def test_catalog_quota_also_blocks_later_catalog_and_inference(isolated, monkeypatch):
    from inku_server.chatgpt_provider import catalog, request
    value = profile()
    seed(isolated, value)
    calls = []
    real_client = httpx.AsyncClient
    def handle(req):
        calls.append(req)
        return httpx.Response(429, json={"error": {"code": "subscription_sharing_usage_limit_exceeded"}})
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    with pytest.raises(ChatGPTError, match="usage_limit_exceeded"):
        asyncio.run(catalog("owner", value["id"], 1, time.monotonic() + 5))
    with pytest.raises(ChatGPTError, match="quota"):
        asyncio.run(catalog("owner", value["id"], 1, time.monotonic() + 5, force=True))
    with pytest.raises(ChatGPTError, match="quota"):
        asyncio.run(request("owner", value["id"], 1, "model", {"tag": "generate_sketch", "payload": {"prompt": {}}}, time.monotonic() + 5, 1024))
    assert len(calls) == 1


def test_self_hosted_http_state_has_no_secrets_and_authorize_returns_only_helper(isolated, monkeypatch):
    from fastapi import FastAPI
    from fastapi.testclient import TestClient
    from inku_server.api_core.routers import chatgpt
    value = profile()
    seed(isolated, value)
    runtime.configure_startup("0.0.0.0", 8100, self_hosted=True)
    app = FastAPI()
    app.include_router(chatgpt.router)
    app.dependency_overrides[chatgpt._current_user] = lambda: {"id": "owner"}
    with TestClient(app) as client:
        state = client.get("/api/me/chatgpt")
        assert state.status_code == 200 and state.json()["profiles"][0]["id"] == value["id"]
        # Without a fixed callback port, a self-hosted sign-in goes through the Mac helper.
        assert state.json()["self_hosted"] is True and state.json()["local_helper"] is True
        assert all(secret not in state.text for secret in ("fixture-access", "fixture-refresh", "fixture-id", "authorization_url"))
        assert client.post("/api/me/chatgpt/authorize", json={}).json() == {"status": "local_authorization_required", "action": "local_helper",
                                                                        "deadline_seconds": 300}
        assert client.post("/api/me/chatgpt/authorize", json={"token": "untrusted"}).status_code == 422
        monkeypatch.setenv("INKU_DEVELOPER_MODE", "0")
        assert client.get("/api/me/chatgpt").json()["profiles"] == []
        assert client.post("/api/me/chatgpt/authorize", json={}).status_code == 403


def test_pipeline_reprojection_keeps_safe_quota_only_for_the_same_action(isolated):
    from types import SimpleNamespace
    from inku_server.pipeline_candidate import CandidateExecution
    def step(snapshot, _input):
        saved = json.loads(snapshot)
        saved.update(sequence="1", action=None, phase={"tag": "failed", "reason": "stage1_failed"})
        return canonical({"kind": "output", "payload": {"render_invalidated": False, "result": {"snapshot": saved, "rendered": None,
                          "events": [{"tag": "failed", "payload": {"reason": "provider_rejected"}}]}}})
    snapshot = {"execution_id": "execution", "variation_id": "variation", "sequence": "0", "authority": {"revision": "0"},
                "document": None, "delivery": None, "action": {"tag": "generate_normalized_ddl", "identity": {"attempt": "1", "action_id": "current"}}}
    for source_id in ("current", "older"):
        run = CandidateExecution(SimpleNamespace(step=step), None, owner_id="owner", config={"envelope_limits": {
            "max_snapshot_bytes": 4096, "max_input_bytes": 4096, "max_output_bytes": 4096}}, provider=lambda _action: {},
            context={"provider_failure": {"failure": "provider_rejected", "stage": "stage1", "attempt": 1, "action_id": source_id,
                     "chatgpt": {"code": "subscription_sharing_usage_limit_exceeded", "action": "usage", "status": 429,
                                 "request_id": "req_fixture", "param": "raw secret text", "message": "never public"}}})
        run.restore(snapshot)
        run._advance({"tag": "effect_result", "result": {"elapsed_ms": "1"}})
        diagnostic = run.context["provider_failure"]
        if source_id == "older":
            assert "chatgpt" not in diagnostic
        else:
            assert diagnostic["chatgpt"]["action"] == "usage" and diagnostic["chatgpt"]["request_id"] == "req_fixture"
            assert diagnostic["chatgpt"]["param"] is None and "never public" not in str(diagnostic)


# Where the core's procedures (SIWC step 5, PLAN-STEP5 §2-1) changed what the Server did.

def test_the_model_list_is_kept_in_the_registration_read_again_under_the_lock(isolated, monkeypatch):
    # §2-1 10: a refresh token rotated while the list was asked for is not written back.
    from inku_server.chatgpt_provider import catalog
    value = profile()
    seed(isolated, value)
    real_client = httpx.AsyncClient
    def handle(request):
        with isolated.lock("edit:owner"):
            saved = isolated.read("owner")
            saved["profiles"][value["id"]]["refresh_token"] = "rotated-meanwhile"
            isolated.write("owner", saved)
        return httpx.Response(200, json={"models": [{"slug": "gpt-6-luna", "display_name": "Luna", "visibility": "list"}]})
    monkeypatch.setattr(httpx, "AsyncClient", lambda **kwargs: real_client(transport=httpx.MockTransport(handle), **kwargs))
    asyncio.run(catalog("owner", value["id"], 1, time.monotonic() + 5))
    kept = isolated.profile("owner", value["id"])
    assert kept["refresh_token"] == "rotated-meanwhile"
    assert kept["catalog"]["models"]


def test_signing_out_a_signed_out_registration_keeps_its_generation(isolated, monkeypatch):
    # §2-1 11.
    value = profile(state="signed_out", generation=4, refresh_owner="remote")
    seed(isolated, value)
    monkeypatch.setattr(httpx, "AsyncClient", lambda **_kwargs: pytest.fail("nothing to revoke"))
    assert asyncio.run(auth.sign_out("owner", value["id"])) == {"status": "signed_out", "revocation_confirmed": False}
    assert isolated.profile("owner", value["id"])["generation"] == 4


def test_an_unhashable_oauth_error_code_is_an_unavailable_sign_in_server(isolated, monkeypatch):
    # §2-1 13: no TypeError.
    real_client = httpx.AsyncClient
    monkeypatch.setattr(auth.httpx, "AsyncClient", lambda **kwargs: real_client(
        transport=httpx.MockTransport(lambda _request: httpx.Response(400, json={"error": ["unhashable"]})), **kwargs))
    with pytest.raises(ChatGPTError, match="chatgpt_auth_unavailable"):
        asyncio.run(auth.validate_identity("a.b.c", "client", None, lambda: None, time.monotonic() + 5))


def test_a_cancelled_sign_in_stops_listening_and_stays_cancelled(isolated, monkeypatch):
    signing_server(monkeypatch)
    closed = threading.Event()
    listeners = []
    listen, close = auth.Callback.listen, auth.Callback.close

    def record_socket(callback):
        result = listen(callback)
        listeners.append((callback, callback.server))
        return result

    def record_close(callback):
        close(callback)
        if listeners and callback is listeners[0][0]:
            closed.set()

    monkeypatch.setattr(auth.Callback, "listen", record_socket)
    monkeypatch.setattr(auth.Callback, "close", record_close)
    coordinator = auth.AuthorizationAttempts()
    started = coordinator.begin("owner", False, lambda: runtime.check_owner("owner"))
    assert len(listeners) == 1
    listener = listeners[0][1]
    # Another sign-in thread can finish while this attempt is still listening.
    auth.Callback(None).close()
    assert not closed.is_set()
    assert listener.fileno() >= 0
    assert coordinator.cancel("owner", started["attempt_id"])["status"] == "cancelled"
    assert closed.wait(timeout=2)
    assert listener.fileno() == -1
    assert coordinator.public("owner", started["attempt_id"]) == {
        "id": started["attempt_id"], "status": "cancelled", "code": "chatgpt_cancelled", "profile_id": started["profile_id"]}
