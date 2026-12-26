import json
import threading
import time
from contextlib import nullcontext

import httpx
import pytest
from fastapi import HTTPException

from inku_server import chatgpt_provider, chatgpt_runtime
from inku_server.api_core.routers import public
from inku_server.chatgpt_store import ChatGPTError


def _route(monkeypatch, provider, model):
    monkeypatch.setattr(public._db, "get_model_settings", lambda: {})
    monkeypatch.setattr(public, "provider_for_model", lambda *args, **kwargs: (provider, model))
    monkeypatch.setattr(public, "connection_for", lambda *args: {
        "id": provider, "kind": provider, "base_url": "https://provider.invalid", "api_key": "test-only",
    })


def _answering(sent: list, answer: dict) -> httpx.MockTransport:
    def respond(request):
        sent.append(request)
        return httpx.Response(200, json=answer)

    return httpx.MockTransport(respond)


def test_gemini_demo_takes_the_answer_not_gemmas_thoughts(monkeypatch):
    _route(monkeypatch, "gemini", "gemma-4-31b-it")
    sent = []
    transport = _answering(sent, {"candidates": [{"content": {"parts": [
        {"text": "The user wants a pond scene...", "thought": True}, {"text": "a pond at dusk"},
    ]}}]})
    assert public._generate_demo_instruction("pond", model=None, lang="en", transport=transport) == "a pond at dusk"
    assert json.loads(sent[0].content)["generationConfig"] == {
        "maxOutputTokens": 180 + 8192, "thinkingConfig": {"thinkingLevel": "minimal"}}
    # The key travels in a header, the model id as one quoted path segment.
    assert sent[0].headers["x-goog-api-key"] == "test-only"
    assert str(sent[0].url) == "https://provider.invalid/v1beta/models/gemma-4-31b-it:generateContent"


def test_claude_demo_sends_no_temperature_and_room_to_think(monkeypatch):
    _route(monkeypatch, "anthropic", "claude-sonnet-5")
    sent = []
    transport = _answering(sent, {"content": [{"type": "text", "text": "a pond at dusk"}]})
    assert public._generate_demo_instruction("pond", model=None, lang="en", transport=transport) == "a pond at dusk"
    body = json.loads(sent[0].content)
    assert "temperature" not in body and body["max_tokens"] == 180 + 8192
    assert body["messages"] == [{"role": "user", "content": "pond"}]


@pytest.fixture
def chatgpt_demo(monkeypatch):
    monkeypatch.setattr(public._db, "get_model_settings", lambda: {})
    # A TestClient lifespan that ended earlier in the run leaves the runtime's process-wide stop flag
    # set, which makes every send fail as chatgpt_startup_unverified; this test owns its own flag.
    monkeypatch.setattr(chatgpt_runtime, "_stopping", threading.Event())

    def pin(owner):
        assert owner == "viewer"
        return "registered-profile", 17

    class Store:
        def slot(self, key, count, deadline, check):
            assert (key, count) == ("send:viewer:registered-profile", chatgpt_provider.SENDS_AT_ONCE)
            return nullcontext()

    def check_session(owner, profile, generation, cancel=None):
        assert (owner, profile, generation) == ("viewer", "registered-profile", 17)
        return {}

    async def catalog(owner, profile, generation, deadline, *args, **kwargs):
        check_session(owner, profile, generation)
        return [{"id": "gpt-6.2-sol", "enabled": True, "purposes": ["llm"]}]

    async def access_token(owner, profile, generation, *args):
        check_session(owner, profile, generation)
        return "fixture-token"

    monkeypatch.setattr(chatgpt_provider, "pin", pin)
    monkeypatch.setattr(chatgpt_provider, "CredentialStore", Store)
    monkeypatch.setattr(chatgpt_provider, "check_session", check_session)
    monkeypatch.setattr(chatgpt_provider, "catalog", catalog)
    monkeypatch.setattr(chatgpt_provider, "access_token", access_token)


def test_chatgpt_demo_sends_text_with_pinned_registration_and_cleans_answer(monkeypatch, chatgpt_demo):
    sent = []
    call = {"id": "call", "type": "function_call", "namespace": "inku", "name": "submit_pipeline_response",
            "arguments": json.dumps({"instruction": "  “a pond at dusk”  "}), "status": "completed"}
    events = [{"type": "response.output_item.added", "item": call},
              {"type": "response.completed", "response": {"status": "completed", "output": [call]}}]

    def respond(req):
        sent.append(req)
        return httpx.Response(200, content="".join(f"data: {json.dumps(event)}\n\n" for event in events))

    request = chatgpt_provider.request
    started = time.monotonic()

    async def checked_request(owner, profile, generation, model, action, deadline, limit, **kwargs):
        assert (owner, profile, generation, model) == ("viewer", "registered-profile", 17, "gpt-6.2-sol")
        assert action["tag"] == "generate_sketch"
        assert kwargs["purpose"] == "llm" and kwargs["images"] == []
        assert started + 7 <= deadline <= time.monotonic() + 7
        return await request(owner, profile, generation, model, action, deadline, limit, **kwargs)

    monkeypatch.setattr(public, "request_timeout_seconds", lambda: 7)
    monkeypatch.setattr(chatgpt_provider, "request", checked_request)
    assert public._generate_demo_instruction(
        "pond", model="chatgpt:gpt-6.2-sol", lang="en", owner_id="viewer", transport=httpx.MockTransport(respond),
    ) == "a pond at dusk"
    assert len(sent) == 1
    body = json.loads(sent[0].content)
    assert body["model"] == "gpt-6.2-sol"
    assert "instructions" not in body
    assert body["input"] == [{"role": "developer", "content": public._demo_instruction_system("en")},
                             {"role": "user", "content": "pond"}]
    assert body["store"] is False and body["stream"] is True


@pytest.mark.parametrize("code", ["chatgpt_not_connected", "chatgpt_session_changed", "chatgpt_model_not_offered"])
def test_chatgpt_demo_returns_personal_admission_errors(monkeypatch, chatgpt_demo, code):
    model = "gpt-6.2-sol"
    if code == "chatgpt_model_not_offered":
        model = "unpublished"
    else:
        def refuse_pin(owner):
            assert owner == "viewer"
            raise ChatGPTError(code)

        monkeypatch.setattr(chatgpt_provider, "pin", refuse_pin)

    async def no_token(*args):
        pytest.fail("admission must fail before obtaining credentials or sending")

    monkeypatch.setattr(chatgpt_provider, "access_token", no_token)
    with pytest.raises(HTTPException) as refused:
        public.api_demo_instruction(public.DemoInstructionBody(
            seed_phrase="pond", model=f"chatgpt:{model}", instruction_lang="en",
        ), {"id": "viewer"})
    assert refused.value.status_code == 403
    assert refused.value.detail == {"code": code, "action": ChatGPTError(code).action}
