"""Transport boundary only: exact prompt, no host retry, one whole-attempt deadline."""

import asyncio
import json
import threading
import time

import httpx
import pytest

from inku_server.pipeline_provider import ProviderOptions, SingleAttemptProvider


def _action() -> dict:
    return {
        "tag": "generate_normalized_ddl",
        "identity": {"action_id": "a", "attempt": 1, "request_digest": "b"},
        "timeout_ms": "1000",
        "payload": {
            "prompt": {
                "system": "exact bounded system",
                "message": "exact visible input",
                "action_name": "generate_normalized_ddl",
                "response_schema": {
                    "type": "object",
                    "required": ["normalized_ddl"],
                    "properties": {"normalized_ddl": {"type": "string"}},
                },
            }
        },
    }


def test_api_send_is_cancelled_without_waiting_for_provider(monkeypatch):
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", lambda *args, **kwargs: ("fixture", "fixture-model"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "fixture", "kind": "openai_compatible", "base_url": "https://provider.invalid/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    started = threading.Event()
    cancelled = threading.Event()
    async def request(_):
        started.set()
        await asyncio.sleep(10)
        return httpx.Response(200)
    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192, execution_cancel=cancelled),
                                     transport=httpx.MockTransport(request))
    result = []
    thread = threading.Thread(target=lambda: result.append(provider({**_action(), "timeout_ms": "10000"})))
    thread.start()
    try:
        assert started.wait(2)
        before = time.monotonic()
        cancelled.set()
        thread.join(1)
        assert not thread.is_alive()
        assert time.monotonic() - before < 1
        assert result == [None]
    finally:
        cancelled.set()
        thread.join(2)


def test_unexpected_provider_error_is_classified_for_core_retry(monkeypatch):
    def unexpected(*_args, **_kwargs):
        raise RuntimeError("unexpected detail")
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", unexpected)
    result = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192))(_action())
    assert result["failure"] == "transport_unavailable"


def test_single_attempt_preserves_core_prompt_and_reports_rate_limit_and_deadline(monkeypatch):
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", lambda *args, **kwargs: ("fixture", "fixture-model"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "fixture", "kind": "openai_compatible", "base_url": "https://provider.invalid/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    seen = []

    async def request(value):
        seen.append(value)
        if len(seen) == 2:
            return httpx.Response(429, json={"error": "fixture rate limit"})
        if len(seen) == 3:
            await asyncio.sleep(0.2)
        return httpx.Response(200, json={"choices": [{"message": {
            "content": None, "tool_calls": [{"type": "function", "function": {
                "name": "submit_pipeline_response", "arguments": ' {"normalized_ddl":"keep these bytes"} ',
            }}],
        }}]})

    provider = SingleAttemptProvider(
        ProviderOptions({}, "fixture-model", "fixture-model", 256, 8192),
        transport=httpx.MockTransport(request),
    )
    action = _action()
    result = provider(action)
    assert result["tag"] == "normalized_ddl_generated"
    assert result["identity"] == action["identity"]
    assert result["response"] == ' {"normalized_ddl":"keep these bytes"} '
    assert json.loads(seen[0].content)["messages"] == [
        {"role": "system", "content": "exact bounded system"}, {"role": "user", "content": "exact visible input"},
    ]
    request_body = json.loads(seen[0].content)
    assert request_body["tools"][0]["function"]["parameters"] == action["payload"]["prompt"]["response_schema"]
    assert request_body["tool_choice"]["function"]["name"] == "submit_pipeline_response"
    assert request_body["temperature"] == 0.3
    assert provider(action)["failure"] == "rate_limited"
    assert len(seen) == 2  # The host has not retried the rejected attempt.
    assert provider({**action, "timeout_ms": "20"})["failure"] == "transport_timeout"
    assert len(seen) == 3


def test_openai_draws_through_responses_and_a_refusal_says_why(monkeypatch, caplog):
    """Chat Completions takes no function tools from GPT-6 Astra and GPT-6.1 Sol,
    so OpenAI's own API draws through Responses. gpt-5.6 is still asked not to
    reason and sent only the default temperature (it refused function tools while
    reasoning, Pentala 2026-09-28). A refusal's own reason reaches the log, with
    anything shaped like a key masked."""
    target = {"model": "gpt-5.6-luna"}
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("openai", target["model"]))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "openai", "kind": "openai_compatible", "base_url": "https://api.openai.com/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    seen = []
    paths = []

    async def request(value):
        paths.append(value.url.path)
        seen.append(json.loads(value.content))
        if len(seen) == 1:
            return httpx.Response(200, json={"status": "completed", "output": [
                {"type": "reasoning", "id": "rs_1", "summary": []},
                {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "submit_pipeline_response",
                 "arguments": '{"normalized_ddl":"x"}', "status": "completed"},
            ], "usage": {"input_tokens": 12, "output_tokens": 7}})
        return httpx.Response(400, json={"error": {
            "message": "Incorrect API key provided: sk-proj-abcdef123456.", "type": "invalid_request_error",
            "param": "max_output_tokens", "code": "unsupported_parameter",
        }})

    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))
    action = _action()
    result = provider(action)
    assert result["tag"] == "normalized_ddl_generated"
    assert json.loads(result["response"]) == {"normalized_ddl": "x"}
    assert paths[0] == "/v1/responses"
    assert seen[0]["max_output_tokens"] == 256 and "temperature" not in seen[0]
    assert seen[0]["reasoning"] == {"effort": "none"}
    assert seen[0]["tools"] == [{
        "type": "function", "name": "submit_pipeline_response", "description": "Submit the requested pipeline response.",
        "parameters": action["payload"]["prompt"]["response_schema"], "strict": False,
    }]
    assert seen[0]["tool_choice"] == "required" and seen[0]["store"] is False

    target["model"] = "gpt-4.1"
    with caplog.at_level("WARNING", logger="inku_server.pipeline_provider"):
        assert provider(_action())["failure"] == "provider_rejected"
    assert seen[1]["temperature"] == 0.3 and seen[1]["max_output_tokens"] == 256
    assert "reasoning" not in seen[1]
    logged = json.loads(caplog.records[-1].getMessage().split(" ", 1)[1])
    assert logged["status"] == 400 and logged["param"] == "max_output_tokens" and logged["code"] == "unsupported_parameter"
    assert logged["provider"] == "openai" and logged["model"] == "gpt-4.1"


def test_openai_gpt_6_1_sol_reasons_low_with_room_and_a_cut_answer_is_not_used(monkeypatch, caplog):
    # GPT-6.1 Sol takes no "none" reasoning; reasoning counts toward
    # max_output_tokens, and OpenAI recommends reserving 25,000 for it.
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("openai", "gpt-6.1-sol"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "openai", "kind": "openai_compatible", "base_url": "https://api.openai.com/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    seen = []

    async def request(value):
        seen.append(json.loads(value.content))
        return httpx.Response(200, json={"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"},
                                         "output": [{"type": "reasoning", "id": "rs_1", "summary": []}],
                                         "usage": {"input_tokens": 12, "output_tokens": 25256,
                                                   "output_tokens_details": {"reasoning_tokens": 25256}}})

    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))
    with caplog.at_level("WARNING", logger="inku_server.pipeline_provider"):
        result = provider(_action())
    assert seen[0]["reasoning"] == {"effort": "low"} and seen[0]["max_output_tokens"] == 256 + 25000
    assert "temperature" not in seen[0]
    # The core's reading goes back to the core, which names the cut (2026-11-27).
    assert result["failure"] == "malformed_payload" and result["read"]["outcome"] == "cut"
    assert result["read"]["schema"] == "inku.provider-wire.v1" and provider.failure_detail is None
    line = next(r.getMessage() for r in caplog.records if r.getMessage().startswith("provider_output_limit "))
    assert json.loads(line.split(" ", 1)[1]) == {
        "action": "generate_normalized_ddl", "provider": "openai", "model": "gpt-6.1-sol",
        "max_tokens": 256 + 25000, "incomplete_reason": "max_output_tokens", "output_tokens": 25256,
        "reasoning_tokens": 25256, "has_text": False, "has_function_call": False,
    }


def test_mlx_profile_survives_settings_and_requests_core_schema_without_tools(monkeypatch, tmp_path):
    """Forced tools made Gemma 4 repeat thought markers up to max_tokens.
    A stored MLX profile must reach constrained JSON decoding, even under a
    custom provider ID, without changing the prompt or losing its credentials.
    """
    from inku_server.model_settings import connection_for, update_model_settings
    from inku_server import db
    from inku_server.persistence.schema import AppSettingRow
    from sqlalchemy import create_engine

    # This transport test runs without the API startup that initializes the DB.
    engine = create_engine(f"sqlite:///{tmp_path / 'provider-usage.db'}")
    AppSettingRow.__table__.create(engine)
    monkeypatch.setattr(db, "engine", engine)

    settings = update_model_settings({}, {"providers": {"mac-models": {
        "kind": "openai_compatible", "base_url": "http://mlx.invalid/v1",
        "api_key": "test-only", "requires_api_key": True,
        "models": [{"id": "fixture-model"}],
    }}})
    settings = update_model_settings(settings, {"providers": {"mac-models": {"kind": "mlx"}}})
    connection = connection_for("mac-models", settings)
    assert connection["kind"] == "openai_compatible"  # list and Vision endpoints
    assert connection["api_key"] == "test-only"
    assert connection["base_url"] == "http://mlx.invalid/v1"
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("mac-models", "fixture-model"))
    seen = []

    async def request(value):
        seen.append(json.loads(value.content))
        return httpx.Response(200, json={"choices": [{"message": {
            "content": '{"normalized_ddl":"keep these bytes"}',
        }, "finish_reason": "stop"}]})

    provider = SingleAttemptProvider(
        ProviderOptions(settings, "fixture-model", "fixture-model", 256, 8192),
        transport=httpx.MockTransport(request),
    )
    action = _action()
    result = provider(action)
    assert result["response"] == '{"normalized_ddl":"keep these bytes"}'
    assert len(seen) == 1
    body = seen[0]
    assert body["messages"] == [
        {"role": "system", "content": action["payload"]["prompt"]["system"]},
        {"role": "user", "content": action["payload"]["prompt"]["message"]},
    ]
    assert body["response_format"]["json_schema"]["schema"] == action["payload"]["prompt"]["response_schema"]
    assert body["enable_thinking"] is False
    assert body["max_tokens"] == 256
    assert "tools" not in body and "tool_choice" not in body


def test_mlx_gemma4_sampling_reaches_request_without_changing_core_contract(monkeypatch):
    """A supplied sketch made Gemma 4 repeat the same layer at temperature 0.3.
    Its recommended sampler must reach the wire only for the MLX Gemma 4 model.
    """
    target = {"model": "mlx-community/gemma-4-12B-it-4bit", "profile": "mlx"}
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("mac-models", target["model"]))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "mac-models", "kind": "openai_compatible", "api_profile": target["profile"],
        "base_url": "http://model.invalid/v1", "api_key": "test-only", "requires_api_key": True,
    })
    seen = []

    async def request(value):
        seen.append(json.loads(value.content))
        return httpx.Response(200, json={"choices": [{"message": {
            "content": '{"normalized_ddl":"keep these bytes"}',
        }, "finish_reason": "stop"}]})

    provider = SingleAttemptProvider(
        ProviderOptions({}, "fixture-model", "fixture-model", 256, 8192),
        transport=httpx.MockTransport(request),
    )
    action = _action()
    assert provider(action)["response"] == '{"normalized_ddl":"keep these bytes"}'
    body = seen[0]
    assert (body["temperature"], body["top_p"], body["top_k"]) == (1.0, 0.95, 64)
    assert body["max_tokens"] == 256 and body["enable_thinking"] is False
    assert body["messages"] == [
        {"role": "system", "content": action["payload"]["prompt"]["system"]},
        {"role": "user", "content": action["payload"]["prompt"]["message"]},
    ]
    assert body["response_format"]["json_schema"]["schema"] == action["payload"]["prompt"]["response_schema"]
    assert "tools" not in body and "tool_choice" not in body
    for model, profile in [
        ("mlx-community/Qwen3.6-35B-A3B-4bit", "mlx"),
        ("google/gemma-4-31b-it", "openai_compatible"),
    ]:
        target.update(model=model, profile=profile)
        assert provider(action)["tag"] == "normalized_ddl_generated"
        assert seen[-1]["temperature"] == 0.3
        assert "top_p" not in seen[-1] and "top_k" not in seen[-1]
    assert len(seen) == 3  # One send per call, with no transport retry.


def test_missing_credentials_keep_only_safe_failure_detail(monkeypatch):
    monkeypatch.setattr(
        "inku_server.pipeline_provider.provider_for_model",
        lambda *args, **kwargs: ("ollama-cloud", "gemma4:31b"),
    )
    monkeypatch.setattr(
        "inku_server.pipeline_provider.connection_for",
        lambda *args: {
            "id": "ollama-cloud",
            "kind": "openai_compatible",
            "base_url": "https://ollama.invalid/v1",
            "api_key": "",
            "requires_api_key": True,
        },
    )
    provider = SingleAttemptProvider(
        ProviderOptions({}, "ollama-cloud:gemma4:31b", "fixture", 256, 8192)
    )
    action = _action()
    action["payload"]["prompt"]["message"] = "raw secret marker"

    result = provider(action)

    assert result["failure"] == "provider_rejected"
    assert provider.failure_detail == "credentials_unavailable"
    assert "raw secret marker" not in repr(result)


def test_anthropic_offers_the_core_schema_tool_and_extracts_its_input(monkeypatch):
    monkeypatch.setattr(
        "inku_server.pipeline_provider.provider_for_model",
        lambda *args, **kwargs: ("anthropic", "claude-fixture"),
    )
    monkeypatch.setattr(
        "inku_server.pipeline_provider.connection_for",
        lambda *args: {
            "id": "anthropic",
            "kind": "anthropic",
            "base_url": "https://api.anthropic.invalid",
            "api_key": "test-only",
            "requires_api_key": True,
        },
    )
    seen = []

    async def request(value):
        seen.append(value)
        return httpx.Response(
            200,
            json={
                "content": [
                    {
                        "type": "tool_use",
                        "name": "submit_pipeline_response",
                        "input": {"normalized_ddl": "keep these bytes"},
                    }
                ]
            },
        )

    provider = SingleAttemptProvider(
        ProviderOptions({}, "fixture", "anthropic:claude-fixture", 256, 8192),
        transport=httpx.MockTransport(request),
    )
    action = _action()

    result = provider(action)

    assert result["tag"] == "normalized_ddl_generated"
    assert json.loads(result["response"]) == {"normalized_ddl": "keep these bytes"}
    request_body = json.loads(seen[0].content)
    assert request_body["tools"] == [
        {
            "name": "submit_pipeline_response",
            "description": "Submit the requested pipeline response.",
            "input_schema": action["payload"]["prompt"]["response_schema"],
        }
    ]
    # claude-opus-5-5 refuses a forced tool, so the choice is left to the model.
    assert request_body["tool_choice"] == {"type": "auto"}


def test_anthropic_drawing_leaves_room_for_thinking_and_a_cut_tool_input_is_not_an_answer(monkeypatch):
    # Sonnet 5 thought 2,047-2,048 of a 2,048 drawing budget (draw, 2026-10-12).
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("anthropic", "claude-sonnet-5"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "anthropic", "kind": "anthropic", "base_url": "https://api.anthropic.invalid",
        "api_key": "test-only", "requires_api_key": True,
    })
    seen = []

    async def request(value):
        seen.append(value)
        return httpx.Response(200, json={"stop_reason": "max_tokens", "usage": {"output_tokens": 8448}, "content": [
            {"type": "thinking", "thinking": "..."},
            {"type": "tool_use", "name": "submit_pipeline_response", "input": {"normalized_ddl": "cut he"}},
        ]})

    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))
    result = provider(_action())
    assert json.loads(seen[0].content)["max_tokens"] == 256 + 8192
    assert result["failure"] == "malformed_payload"
    assert result["read"]["outcome"] == "cut" and provider.failure_detail is None


def test_anthropic_answer_given_as_text_is_read_as_the_response_object(monkeypatch):
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("anthropic", "claude-opus-5-5"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "anthropic", "kind": "anthropic", "base_url": "https://api.anthropic.invalid",
        "api_key": "test-only", "requires_api_key": True,
    })
    answers = iter([
        {"content": [{"type": "thinking", "thinking": "..."},
                     {"type": "text", "text": 'Here it is:\n```json\n{"normalized_ddl": "keep"}\n```'}]},
        {"content": [{"type": "text", "text": "I cannot help with that."}]},
    ])

    async def request(_value):
        return httpx.Response(200, json=next(answers))

    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))
    assert json.loads(provider(_action())["response"]) == {"normalized_ddl": "keep"}
    assert provider(_action())["failure"] == "malformed_payload"


@pytest.mark.parametrize(("model", "level"), [("gemma-4-31b-it", "minimal"), ("gemini-3.8-flash", "low")])
def test_gemini_forces_one_schema_bound_function_call_with_lowest_thinking(monkeypatch, model, level):
    monkeypatch.setattr(
        "inku_server.pipeline_provider.provider_for_model",
        lambda *args, **kwargs: ("gemini", model),
    )
    monkeypatch.setattr(
        "inku_server.pipeline_provider.connection_for",
        lambda *args: {
            "id": "gemini",
            "kind": "gemini",
            "base_url": "https://generativelanguage.invalid",
            "api_key": "test-only",
            "requires_api_key": True,
        },
    )
    seen = []

    async def request(value):
        seen.append(value)
        return httpx.Response(
            200,
            json={
                "candidates": [{
                    "content": {"parts": [{"functionCall": {
                        "name": "submit_pipeline_response",
                        "args": {
                            "results": [
                                {
                                    "id": "h1",
                                    "status": "proposed",
                                    "replacement": "青い円を描く。",
                                },
                                {
                                    "id": "h2",
                                    "status": "unresolved",
                                    "reason": "ambiguous",
                                },
                            ],
                        },
                    }}]}
                }]
            },
        )

    provider = SingleAttemptProvider(
        ProviderOptions({}, "gemini:" + model, "fixture", 256, 8192),
        transport=httpx.MockTransport(request),
    )
    action = _action()
    action["tag"] = "complete_visible_ddl_holes"
    action["payload"]["prompt"]["action_name"] = "complete_visible_ddl_holes"
    action["payload"]["prompt"]["response_schema"] = {
        "type": "object",
        "additionalProperties": False,
        "required": ["results"],
        "properties": {
            "results": {
                "type": "array",
                "minItems": 2,
                "maxItems": 2,
                "items": {
                    "oneOf": [
                        {
                            "type": "object",
                            "required": ["id", "status", "replacement"],
                            "properties": {
                                "id": {"const": "h1"},
                                "status": {"const": "proposed"},
                                "replacement": {
                                    "type": "string",
                                    "minLength": 1,
                                    "maxLength": 4096,
                                },
                            },
                        },
                        {
                            "type": "object",
                            "required": ["id", "status", "reason"],
                            "properties": {
                                "id": {"const": "h2"},
                                "status": {"const": "unresolved"},
                                "reason": {"const": "ambiguous"},
                            },
                        },
                    ]
                },
            },
        },
    }

    result = provider(action)

    assert result["tag"] == "visible_ddl_hole_patch_generated"
    assert json.loads(result["response"]) == {
        "results": [
            {
                "id": "h1",
                "status": "proposed",
                "replacement": "青い円を描く。",
            },
            {
                "id": "h2",
                "status": "unresolved",
                "reason": "ambiguous",
            },
        ],
    }
    assert len(seen) == 1
    request_body = json.loads(seen[0].content)
    declaration = request_body["tools"][0]["functionDeclarations"][0]
    assert declaration["name"] == "submit_pipeline_response"
    projected = declaration["parametersJsonSchema"]
    projected_items = projected["properties"]["results"]["items"]
    assert "oneOf" not in projected_items
    assert projected_items["properties"]["id"] == {
        "enum": ["h1", "h2"]
    }
    assert projected_items["properties"]["status"] == {
        "enum": ["proposed", "unresolved"]
    }
    assert projected_items["properties"]["replacement"] == {
        "type": "string"
    }
    assert projected_items["properties"]["reason"] == {
        "enum": ["ambiguous"],
    }
    assert request_body["toolConfig"] == {
        "functionCallingConfig": {
            "mode": "ANY",
            "allowedFunctionNames": ["submit_pipeline_response"],
        }
    }
    assert request_body["generationConfig"]["thinkingConfig"] == {
        "thinkingLevel": level
    }


def test_gemini_drawing_leaves_room_for_thinking_and_a_cut_answer_is_not_an_answer(monkeypatch):
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("gemini", "gemini-3.1-pro-preview"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "gemini", "kind": "gemini", "base_url": "https://generativelanguage.invalid",
        "api_key": "test-only", "requires_api_key": True,
    })
    seen = []

    async def request(value):
        seen.append(value)
        return httpx.Response(200, json={"candidates": [{"finishReason": "MAX_TOKENS", "content": {"parts": [
            {"functionCall": {"name": "submit_pipeline_response", "args": {"normalized_ddl": "cut he"}}},
        ]}}], "usageMetadata": {"candidatesTokenCount": 40, "thoughtsTokenCount": 8400}})

    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))
    result = provider(_action())
    assert json.loads(seen[0].content)["generationConfig"]["maxOutputTokens"] == 256 + 8192
    assert result["failure"] == "malformed_payload"
    assert result["read"]["outcome"] == "cut" and provider.failure_detail is None


def test_ollama_cloud_gpt_oss_is_asked_for_low_and_a_reasoning_only_answer_is_cut(monkeypatch, caplog):
    # gpt-oss:20b on Ollama Cloud reasoned through 2,048 tokens with "none" and
    # returned no content and no tool call (draw, 2026-10-12, T000055).
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model",
                        lambda *args, **kwargs: ("ollama-cloud", "gpt-oss:20b"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "ollama-cloud", "kind": "openai_compatible", "base_url": "https://ollama.invalid/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    seen = []

    async def request(value):
        seen.append(json.loads(value.content))
        return httpx.Response(200, json={"choices": [{"finish_reason": "length", "message": {
            "role": "assistant", "content": "", "reasoning": "We need to produce...",
        }}], "usage": {"prompt_tokens": 3932, "completion_tokens": 8448, "total_tokens": 12380}})

    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))
    with caplog.at_level("WARNING", logger="inku_server.pipeline_provider"):
        result = provider(_action())
    assert seen[0]["reasoning_effort"] == "low" and seen[0]["max_tokens"] == 256 + 8192
    assert result["failure"] == "malformed_payload"
    assert result["read"]["outcome"] == "cut" and provider.failure_detail is None
    line = next(r.getMessage() for r in caplog.records if r.getMessage().startswith("provider_output_limit "))
    assert json.loads(line.split(" ", 1)[1]) == {
        "action": "generate_normalized_ddl", "provider": "ollama-cloud", "model": "gpt-oss:20b",
        "max_tokens": 256 + 8192, "finish_reason": "length", "output_tokens": 8448, "reasoning_tokens": None,
        "has_reasoning": True, "has_text": False, "has_tool_call": False,
    }


def _reading_action() -> dict:
    # Keys arrive in name order, as the core's JSON writes them; the order that
    # matters is named in propertyOrdering.
    schema = {
        "properties": {
            "relations": {"type": "array", "items": {
                "properties": {"layers": {"type": "array", "items": {"type": "integer"}},
                               "type": {"type": "string", "enum": ["near"]}},
                "propertyOrdering": ["type", "layers"],
                "required": ["type", "layers"],
                "type": "object",
            }},
            "roles": {"type": "array", "items": {"type": "string", "enum": ["focal"]}},
            "thesis": {"type": "string"},
        },
        "propertyOrdering": ["thesis", "roles", "relations"],
        "required": ["thesis", "roles", "relations"],
        "type": "object",
    }
    action = _action()
    action["tag"] = "read_composition"
    action["payload"]["prompt"]["action_name"] = "read_composition"
    action["payload"]["prompt"]["response_schema"] = schema
    return action


def test_the_composition_reading_is_sent_as_stage1_with_the_schema_order(monkeypatch):
    """The reading goes out as the prototype measured it: Stage 1's model and
    sampling, and the properties in the order the schema names (thesis first)."""
    models = []

    def provider_for_model(model_ref, **kwargs):
        models.append((model_ref, kwargs.get("stage")))
        return "gemini", "gemma-4-31b-it"

    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", provider_for_model)
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "gemini", "kind": "gemini", "base_url": "https://generativelanguage.invalid",
        "api_key": "test-only", "requires_api_key": True,
    })
    seen = []

    async def request(value):
        seen.append(value)
        return httpx.Response(200, json={"candidates": [{"content": {"parts": [{"functionCall": {
            "name": "submit_pipeline_response",
            "args": {"thesis": "t", "roles": ["focal"], "relations": []},
        }}]}}]})

    provider = SingleAttemptProvider(
        ProviderOptions({}, "gemini:stage1-model", "gemini:stage2-model", 256, 8192),
        transport=httpx.MockTransport(request),
    )
    action = _reading_action()
    result = provider(action)
    assert result["tag"] == "composition_read"
    assert json.loads(result["response"]) == {"thesis": "t", "roles": ["focal"], "relations": []}
    assert models == [("gemini:stage1-model", "stage1")]
    parameters = json.loads(seen[0].content)["tools"][0]["functionDeclarations"][0]["parametersJsonSchema"]
    assert list(parameters["properties"]) == ["thesis", "roles", "relations"]
    assert list(parameters["properties"]["relations"]["items"]["properties"]) == ["type", "layers"]

    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", lambda *args, **kwargs: ("fixture", "fixture-model"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "fixture", "kind": "openai_compatible", "base_url": "https://provider.invalid/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    sent = []

    async def openai_request(value):
        sent.append(value)
        return httpx.Response(200, json={"choices": [{"message": {"content": None, "tool_calls": [{
            "type": "function", "function": {"name": "submit_pipeline_response", "arguments": "{}"},
        }]}}]})

    openai = SingleAttemptProvider(
        ProviderOptions({}, "fixture-model", "fixture-model", 256, 8192),
        transport=httpx.MockTransport(openai_request),
    )
    assert openai(_reading_action())["tag"] == "composition_read"
    assert json.loads(sent[0].content)["temperature"] == 0.3


def _laws_action() -> dict:
    action = _action()
    action["tag"] = "choose_laws"
    action["payload"]["prompt"]["action_name"] = "choose_laws"
    return action


def test_the_laws_stage_is_sent_with_stage1_s_model_and_sampling(monkeypatch):
    """The laws stage (stage B-5) goes out as its prototype was answered: with
    Stage 1's model and the 0.3 the shared core gives Stage 1's sampled actions,
    and its answer comes back as `laws_chosen`."""
    models = []

    def provider_for_model(model_ref, **kwargs):
        models.append((model_ref, kwargs.get("stage")))
        return "fixture", "fixture-model"

    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", provider_for_model)
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "fixture", "kind": "openai_compatible", "base_url": "https://provider.invalid/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    sent = []

    async def request(value):
        sent.append(value)
        return httpx.Response(200, json={"choices": [{"message": {"content": None, "tool_calls": [{
            "type": "function", "function": {"name": "submit_pipeline_response", "arguments": "{}"},
        }]}}]})

    provider = SingleAttemptProvider(
        ProviderOptions({}, "fixture:stage1-model", "fixture:stage2-model", 256, 8192),
        transport=httpx.MockTransport(request),
    )
    assert provider(_laws_action())["tag"] == "laws_chosen"
    assert models == [("fixture:stage1-model", "stage1")]
    assert json.loads(sent[0].content)["temperature"] == 0.3


@pytest.mark.parametrize(("connection", "sent_schema"), [
    ({"id": "fixture", "kind": "openai_compatible", "base_url": "https://provider.invalid/v1"},
     lambda body: body["tools"][0]["function"]["parameters"]),
    ({"id": "ollama", "kind": "openai_compatible", "base_url": "http://ollama.invalid/v1"},
     lambda body: body["response_format"]["json_schema"]["schema"]),
    ({"id": "anthropic", "kind": "anthropic", "base_url": "https://api.anthropic.invalid"},
     lambda body: body["tools"][0]["input_schema"]),
    ({"id": "openai", "kind": "openai_compatible", "base_url": "https://api.openai.com/v1"},
     lambda body: body["tools"][0]["parameters"]),
], ids=["chat-completions-tool", "response-format", "anthropic-input-schema", "openai-responses"])
def test_every_sender_but_gemini_writes_the_reading_in_its_property_order(monkeypatch, connection, sent_schema):
    """The core's JSON arrives in name order (thesis last); a sender that is not
    Gemini now writes the properties in propertyOrdering, nested ones too, as the
    prototype and the C5 measurement sent them (the draw session's request, the
    author's choice of 2026-10-13). Every key and word stays."""
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", lambda *args, **kwargs: (connection["id"], "fixture-model"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        **connection, "api_key": "test-only", "requires_api_key": True})
    sent = []

    async def request(value):
        sent.append(json.loads(value.content))
        return httpx.Response(500, json={})

    action = _reading_action()
    original = action["payload"]["prompt"]["response_schema"]
    SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))(action)
    schema = sent_schema(sent[0])
    assert list(schema["properties"]) == ["thesis", "roles", "relations"]
    assert list(schema["properties"]["relations"]["items"]["properties"]) == ["type", "layers"]
    assert schema == original and schema["propertyOrdering"] == ["thesis", "roles", "relations"]


def test_the_chatgpt_plan_writes_the_reading_in_its_property_order_and_other_schemas_as_they_came():
    from inku_server import provider_wire

    def parameters(prompt):
        body = json.loads(provider_wire.chatgpt_request("gpt-6.1-sol", prompt, 8192)["body"])
        return body["tools"][0]["tools"][0]["parameters"]

    reading = parameters(_reading_action()["payload"]["prompt"])
    assert list(reading["properties"]) == ["thesis", "roles", "relations"]
    assert list(reading["properties"]["relations"]["items"]["properties"]) == ["type", "layers"]
    # A schema that names no order -- Stage 1's and the rest -- goes out byte for byte as it came.
    for schema in (_action()["payload"]["prompt"]["response_schema"],
                   {"type": "object", "properties": {"b": {"type": "object", "properties": {"z": {}, "a": {}}}, "a": {}}}):
        prompt = {**_action()["payload"]["prompt"], "response_schema": schema}
        assert json.dumps(parameters(prompt)) == json.dumps(schema)


def test_each_provider_action_is_recorded_under_its_stage():
    from inku_server.pipeline_provider import provider_stage_record

    assert provider_stage_record("generate_sketch") == "sketch"
    assert provider_stage_record("select_description_catalog") == "catalog"
    assert provider_stage_record("generate_normalized_ddl") == "stage1"
    assert provider_stage_record("read_composition") == "composition"
    assert provider_stage_record("choose_laws") == "laws"
    assert provider_stage_record("choose_colors") == "colors"
    assert provider_stage_record("complete_visible_ddl_holes") == "stage2"
    for tag in ("not_an_effect", "draw_image_review"):
        with pytest.raises(ValueError, match="unsupported provider effect"):
            provider_stage_record(tag)
        provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 1, 1))
        with pytest.raises(ValueError, match="unsupported provider effect"):
            provider({"tag": tag})


def test_stage1_elapsed_combines_old_and_new_stage_records():
    from inku_server.pipeline_product import _stage1_elapsed_ms

    assert _stage1_elapsed_ms({"stage1": 60, "stage2": 9}) == 60
    assert _stage1_elapsed_ms({"stage1": 30, "sketch": 10, "catalog": 20, "stage2": 9}) == 60


def _fixture_provider(monkeypatch, handler, api_key="fixture-secret-value"):
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", lambda *args, **kwargs: ("fixture", "fixture-model"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "fixture", "kind": "openai_compatible", "base_url": "https://provider.invalid/v1",
        "api_key": api_key, "requires_api_key": True,
    })
    return SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(handler))


def test_http_refusal_carries_status_and_sanitized_message_to_core(monkeypatch):
    async def request(_):
        return httpx.Response(400, json={"error": {"message": "Bad field. Key fixture-secret-value, sk-proj-abcdef123456 "
                                                              "and Bearer abc.def-ghi were echoed; ?key=AIzaXYZ1234567 too.",
                                                   "type": "invalid_request_error"}})
    result = _fixture_provider(monkeypatch, request)(_action())
    assert result["failure"] == "provider_rejected"
    assert result["http_status"] == 400
    message = result["http_message"]
    assert message.startswith("Bad field.")
    for leaked in ("fixture-secret-value", "sk-proj-abcdef123456", "abc.def-ghi", "AIzaXYZ1234567"):
        assert leaked not in message


def test_http_refusal_message_falls_back_to_body_text_and_is_cut(monkeypatch):
    async def request(_):
        return httpx.Response(503, text="upstream " + "あ" * 2000)
    result = _fixture_provider(monkeypatch, request)(_action())
    assert result["http_status"] == 503
    assert result["http_message"] == "upstream " + "あ" * 991


def test_http_message_is_not_carried_for_an_image_send(monkeypatch):
    async def request(_):
        return httpx.Response(400, json={"error": {"message": "echoed input"}})
    from inku_server import provider_wire
    image_tag = sorted(provider_wire.IMAGE_EFFECTS)[0]
    result = _fixture_provider(monkeypatch, request)({**_action(), "tag": image_tag})
    assert result.get("http_status") == 400
    assert "http_message" not in result


def test_success_and_transport_failures_carry_no_http_fields(monkeypatch):
    async def ok(_):
        return httpx.Response(200, json={"choices": [{"message": {"content": None, "tool_calls": [{"type": "function", "function": {
            "name": "submit_pipeline_response", "arguments": '{"normalized_ddl":"x"}'}}]}}]})
    done = _fixture_provider(monkeypatch, ok)(_action())
    assert "http_status" not in done and "http_message" not in done

    async def broken(_):
        raise httpx.ConnectError("down")
    failed = _fixture_provider(monkeypatch, broken)(_action())
    assert failed["tag"] == "provider_failed"
    assert "http_status" not in failed and "http_message" not in failed

    async def slow(_):
        await asyncio.sleep(0.3)
        return httpx.Response(200)
    late = _fixture_provider(monkeypatch, slow)({**_action(), "timeout_ms": "20"})
    assert late["failure"] == "transport_timeout"
    assert "http_status" not in late
