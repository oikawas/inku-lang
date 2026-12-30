"""Both auxiliary endpoints classify provider failures without making real sends."""

import httpx
import pytest
from fastapi import HTTPException
from sqlalchemy import create_engine

from inku_server import db, text_provider, vision_client
from inku_server.api_core.routers import lineage, public
from inku_server.chatgpt_store import ChatGPTError
from inku_server.persistence.schema import AppSettingRow
from inku_server.provider_rate_limits import RateAccountingUnavailable, RateLimitUnavailable
from inku_server.provider_wire import ProviderWireRefused
from inku_server.text_provider import ProviderFailure


@pytest.fixture
def route(monkeypatch, tmp_path):
    engine = create_engine(f"sqlite:///{tmp_path / 'rate.db'}")
    AppSettingRow.__table__.create(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(public._db, "get_model_settings", lambda: {})
    monkeypatch.setattr(public, "provider_for_model", lambda *args, **kwargs: ("gemini", "m"))
    monkeypatch.setattr(public, "_model_offered_to", lambda *args, **kwargs: True)
    monkeypatch.setattr(lineage._db, "get_lineage_branch", lambda *args: {"nodes": []})
    monkeypatch.setattr(lineage, "_resolved_vision_model", lambda *args: "gemini:m")
    monkeypatch.setattr(lineage, "prepare_vision_settings", lambda *args: {})
    conn = {"id": "gemini", "kind": "gemini", "base_url": "https://provider.invalid", "api_key": "test",
            "requires_api_key": True, "rate_limits": None}
    monkeypatch.setattr(public, "connection_for", lambda *args: conn)
    monkeypatch.setattr(lineage, "generate_okugaki", lambda *args, **kwargs: vision_client.vision_text(
        conn, "m", system="s", text="t", images=[], temperature=0, max_tokens=100))

    def invoke(endpoint):
        if endpoint == "demo":
            return public.api_demo_instruction(public.DemoInstructionBody(seed_phrase="pond", ui_lang="en"), {"id": "owner"})
        return lineage.api_okugaki_generate("node", lineage.OkugakiGenerateBody(save=False), None, {"id": "owner"})

    yield invoke, conn
    engine.dispose()


@pytest.mark.parametrize("status", [400, 403, 422, 429, 500])
def test_colophon_reports_only_non_rate_limited_client_refusals(route, monkeypatch, status):
    invoke, _ = route
    transport = httpx.MockTransport(lambda request: httpx.Response(status, json={"error": "private"}))
    monkeypatch.setattr(vision_client, "send_text", lambda *args, **kwargs: text_provider.send_text(
        *args, **{**kwargs, "transport": transport}))
    with pytest.raises(HTTPException) as raised:
        invoke("colophon")
    assert raised.value.status_code == 502
    assert raised.value.detail == ({"code": "provider_rejected"} if status < 429 else "okugaki generation failed")


@pytest.mark.parametrize("endpoint", ["demo", "colophon"])
@pytest.mark.parametrize("failure,status", [
    (ProviderFailure("upstream secret"), 502),
    (TimeoutError("timeout"), 504),
    (RateLimitUnavailable("limit"), 503),
    (RateAccountingUnavailable("private database path"), 503),
    (ValueError("invalid setting"), 422),
    (KeyError("private error"), 500),
    (ChatGPTError("fixture", failure="provider_rejected", action="edit"), 403),
    (ChatGPTError("fixture", failure="transport_unavailable", action="retry"), 503),
])
def test_endpoint_error_table(route, monkeypatch, endpoint, failure, status):
    invoke, _ = route
    def fail(*args, **kwargs):
        raise failure
    monkeypatch.setattr(public if endpoint == "demo" else lineage,
                        "_generate_demo_instruction" if endpoint == "demo" else "generate_okugaki", fail)
    with pytest.raises(HTTPException) as raised:
        invoke(endpoint)
    assert raised.value.status_code == status
    if status in (500, 502):
        assert raised.value.detail == ("demo instruction failed" if endpoint == "demo" else "okugaki generation failed")
    if isinstance(failure, (RateLimitUnavailable, RateAccountingUnavailable)):
        assert raised.value.detail == "Please try again later."


@pytest.mark.parametrize("language,detail", [
    ("ja", "お手本の文の生成がタイムアウトしました。もう一度お試しください。"),
    ("en", "The demo instruction timed out. Please try again."),
])
def test_demo_timeout_uses_the_requested_ui_language(route, monkeypatch, language, detail):
    def fail(*args, **kwargs):
        raise TimeoutError("timeout")
    monkeypatch.setattr(public, "_generate_demo_instruction", fail)
    with pytest.raises(HTTPException) as raised:
        public.api_demo_instruction(public.DemoInstructionBody(seed_phrase="pond", ui_lang=language), {"id": "owner"})
    assert raised.value.status_code == 504
    assert raised.value.detail == detail


@pytest.mark.parametrize("endpoint,case", [(endpoint, case) for endpoint in ("demo", "colophon")
                                          for case in ("http500", "not_json", "wrong_shape", "timeout", "missing_key", "network", "oversize", "wire_refused")]
                                         + [("demo", "empty")])
def test_upstream_response_and_configuration_at_both_endpoints(route, monkeypatch, endpoint, case):
    invoke, conn = route
    if case == "missing_key":
        conn["api_key"] = ""
    if case == "oversize":
        monkeypatch.setattr(text_provider, "MAX_RESPONSE_BYTES", 16)
    if case == "wire_refused":
        def refused(*args, **kwargs):
            raise ProviderWireRefused("provider_rejected", "invalid request")
        monkeypatch.setattr(text_provider.provider_wire, "text_request_with_count", refused)
    def respond(request):
        if case == "http500":
            return httpx.Response(500, json={"error": "private"})
        if case == "not_json":
            return httpx.Response(200, content=b"not json")
        if case == "wrong_shape":
            return httpx.Response(200, json={"candidates": []})
        if case == "empty":
            return httpx.Response(200, json={"candidates": [{"content": {"parts": [{"text": ""}]}}]})
        if case == "timeout":
            raise httpx.ReadTimeout("too slow", request=request)
        if case == "network":
            raise httpx.ConnectError("unavailable", request=request)
        if case == "oversize":
            return httpx.Response(200, content=b"x" * 17)
        pytest.fail("missing key must be rejected before sending")
    transport = httpx.MockTransport(respond)
    original = text_provider.send_text
    def send(*args, **kwargs):
        kwargs["transport"] = transport
        return original(*args, **kwargs)
    monkeypatch.setattr(public, "send_text", send)
    monkeypatch.setattr(vision_client, "send_text", send)
    with pytest.raises(HTTPException) as raised:
        invoke(endpoint)
    assert raised.value.status_code == (504 if case == "timeout" else 422 if case in ("missing_key", "wire_refused") else 502)


@pytest.mark.parametrize("endpoint", ["demo", "colophon"])
@pytest.mark.parametrize("case", ["too_large", "http500", "not_json", "wrong_shape"])
def test_count_response_failures_are_502_at_both_endpoints(route, monkeypatch, endpoint, case):
    invoke, conn = route
    conn["rate_limits"] = {"rpm": 0, "tpm": 16000, "rpd": 10}
    calls = []
    def respond(request):
        calls.append(request.url.path)
        assert request.url.path.endswith(":countTokens")
        if case == "too_large":
            return httpx.Response(200, content=b"x" * 16385)
        if case == "http500":
            return httpx.Response(500, json={})
        if case == "not_json":
            return httpx.Response(200, content=b"not json")
        return httpx.Response(200, json=[])
    original = text_provider.send_text
    def send(*args, **kwargs):
        kwargs["transport"] = httpx.MockTransport(respond)
        return original(*args, **kwargs)
    monkeypatch.setattr(public, "send_text", send)
    monkeypatch.setattr(vision_client, "send_text", send)
    with pytest.raises(HTTPException) as raised:
        invoke(endpoint)
    assert raised.value.status_code == 502
    assert len(calls) == 1


@pytest.mark.parametrize("failure,status", [(RuntimeError("private database detail"), 500), (ValueError("invalid"), 422)])
def test_colophon_save_failures_are_not_provider_failures(route, monkeypatch, failure, status):
    monkeypatch.setattr(lineage, "generate_okugaki", lambda *args, **kwargs: {"body": "ok"})
    def fail(*args, **kwargs):
        raise failure
    monkeypatch.setattr(lineage._db, "add_okugaki", fail)
    with pytest.raises(HTTPException) as raised:
        lineage.api_okugaki_generate("node", lineage.OkugakiGenerateBody(save=True), None, {"id": "owner"})
    assert raised.value.status_code == status
    if status == 500:
        assert raised.value.detail == "okugaki generation failed"
