"""Single-attempt provider transport for effects emitted by shared Rust.

The caller selects credentials/models; Rust owns prompts, response validation,
retries and fallback. No legacy interpreter/composer decisions run here.
"""

from __future__ import annotations

import asyncio
import json
import logging
import re
import time
from dataclasses import dataclass
from typing import Any

import httpx

from .api_core.common import _resolved_default_model
from .model_settings import chatgpt_routing_context, chatgpt_routing_error, connection_for, normalize_user_model_settings, provider_for_model, send_target
from .provider_limits import provider_slot
from . import provider_wire
from .provider_observation import ProviderObservationError, ProviderObservationStore
from .provider_rate_limits import ProviderRateBudget, RateAccountingUnavailable, RateLimitUnavailable, estimate_input_tokens, over_input_budget, retry_after_seconds
from .chatgpt_store import ChatGPTError

_logger = logging.getLogger(__name__)

_HTTP_MESSAGE_CHARS = 1000
_KEY_LIKE = re.compile(r"\b(?:sk|key|AIza)[-_A-Za-z0-9*]{6,}")
_KEY_QUERY = re.compile(r"([?&](?:key|api_key|apikey|access_token)=)[^\s&\"']+", re.IGNORECASE)
_BEARER = re.compile(r"\b(Bearer|Basic)\s+[-._~+/A-Za-z0-9=]+", re.IGNORECASE)


def http_failure_message(body: str, secrets: tuple[str, ...] = ()) -> str:
    """The provider's own reason for an HTTP refusal, safe to record.

    A JSON ``error.message`` (Google, OpenAI, Anthropic) is used when there is
    one, else the body text. The keys this send used, anything shaped like a
    key, a key in a query and an Authorization value are replaced by ``***``
    before the text is cut to 1,000 characters (the core's count).
    """
    text = body
    try:
        document = json.loads(body)
    except ValueError:
        document = None
    if isinstance(document, dict):
        error = document.get("error")
        message = error.get("message") if isinstance(error, dict) else (error if isinstance(error, str) else document.get("message"))
        if isinstance(message, str) and message.strip():
            text = message
    for secret in sorted({value for value in secrets if value}, key=len, reverse=True):
        text = text.replace(secret, "***")
    text = _BEARER.sub(r"\1 ***", text)
    text = _KEY_QUERY.sub(r"\1***", text)
    text = _KEY_LIKE.sub("***", text)
    return text.strip()[:_HTTP_MESSAGE_CHARS]


def provider_stage_record(tag: str) -> str:
    """The stage a provider action is timed and recorded under.

    Hole completion is Stage 2. The composition reading, the laws stage and the
    color stage are recorded apart from Stage 1, whose model they use, so no
    time hides another.
    """
    effect = provider_wire.provider_effect(tag)
    if effect is None:
        raise ValueError("unsupported provider effect")
    return effect["stage"]


@dataclass(frozen=True)
class ProviderOptions:
    settings: dict[str, Any]
    stage1_model: str
    stage2_model: str
    max_tokens: int
    max_response_bytes: int
    chatgpt_owner: str | None = None
    chatgpt_profile: str | None = None
    chatgpt_generation: int | None = None
    chatgpt_cancel: Any = None
    execution_cancel: Any = None
    settings_normalized: bool = False


def resolved_drawing_model(model: str | None, actor: dict | None, *, model_settings: dict | None = None) -> str:
    """Keep explicit references for the common provider resolver.

    One model draws both stages (2026-09-30), so this reads the Stage 1 keys; a
    stored Stage 2 choice that still differs is not consulted.
    """
    if model:
        return str(model).strip()
    return _resolved_default_model("stage1", actor, model_settings=model_settings)


class ProviderOutputCut(TypeError):
    """The core read the answer as cut at the output limit; ``read`` is its answer."""

    def __init__(self, read: dict):
        super().__init__("provider output reached its token limit")
        self.read = read


class _ExecutionCancelled(Exception):
    pass


class SingleAttemptProvider:
    def __init__(self, options: ProviderOptions, *, transport: httpx.AsyncBaseTransport | None = None,
                 observation: tuple[ProviderObservationStore, str, str] | None = None,
                 rate_budget: ProviderRateBudget | None = None, images: list[str] | None = None,
                 on_bytes=None):
        if options.max_tokens <= 0 or options.max_response_bytes <= 0:
            raise ValueError("positive provider limits required")
        self.options = options
        self.transport = transport
        self.observation = observation
        self.rate_budget = rate_budget
        self.images = list(images) if images is not None else None
        self.on_bytes = on_bytes
        self.failure_detail: str | None = None

    def __call__(self, action: dict) -> dict | None:
        self.failure_detail = None
        self.chatgpt_failure_detail = None
        self._observation_request_saved = False
        self._observation_truncated = False
        self._refusal: dict[str, Any] = {}
        self._response_format = "openai_chat"
        self._failure_body = ""
        self._secrets: tuple[str, ...] = ()
        self._target: tuple[str, str] = ("", "")
        # What this send used, as the response reported it; None when it reported nothing.
        self.usage: dict | None = None
        self.thinking_sent: dict | None = None
        chatgpt_usage: list = []
        cut_read: dict | None = None
        http_status: int | None = None
        http_message: str | None = None
        effect = provider_wire.provider_effect(action["tag"])
        if effect is None:
            raise ValueError("unsupported provider effect")
        started = time.monotonic()
        timeout = int(action["timeout_ms"]) / 1000
        identity = dict(action["identity"])
        failure = None
        response = None

        def wire_wait_finished(at: float) -> None:
            nonlocal started
            started = at

        try:
            if timeout <= 0:
                raise TimeoutError
            stage = "stage2" if action["tag"] == "complete_visible_ddl_holes" else "stage1"
            model_ref = self.options.stage2_model if stage == "stage2" else self.options.stage1_model
            normalized = self.options.settings if self.options.settings_normalized else None
            defaults = normalize_user_model_settings(self.options.settings, providers=self.options.settings.get("providers", {}))
            route_args = dict(stage=stage, settings=self.options.settings, normalized_settings=normalized,
                              normalized_user=defaults, operation="pipeline", effect=action["tag"])
            provider_id, model = provider_for_model(model_ref, **route_args)
            self._target = (provider_id, model)
            if provider_id == "chatgpt":
                from .chatgpt_provider import request, transport_error
                if not self.options.chatgpt_owner or not self.options.chatgpt_profile or self.options.chatgpt_generation is None:
                    raise ChatGPTError("chatgpt_profile_required")
                sign_in = chatgpt_routing_context(self.options.chatgpt_owner, profile_id=self.options.chatgpt_profile,
                                                   generation=self.options.chatgpt_generation)
                target = send_target(model_ref, sign_in=sign_in, stage=stage, settings=self.options.settings,
                                     normalized_settings=normalized, user_settings=defaults,
                                     operation="pipeline", effect=action["tag"])
                if not target["offered"]:
                    raise ChatGPTError(chatgpt_routing_error(target.get("reason")))
                try:
                    response = asyncio.run(request(
                        self.options.chatgpt_owner, self.options.chatgpt_profile, self.options.chatgpt_generation,
                        model, action, None, self.options.max_response_bytes, self.options.chatgpt_cancel,
                        (self.observation[0], self.observation[2]) if self.observation else None,
                        purpose="vision" if action["tag"] in provider_wire.IMAGE_EFFECTS else "llm",
                        images=self.images, transport=self.transport, usage=chatgpt_usage, on_bytes=self.on_bytes,
                        on_wire_wait_finished=wire_wait_finished, on_request_saved=self._request_saved,
                        on_thinking_sent=lambda value: setattr(self, "thinking_sent", value),
                    ))
                # A time limit or a broken connection is named by the shared core, so the
                # failure detail keeps its code (step 4, 2026-11-14).
                except (TimeoutError, httpx.TimeoutException):
                    raise transport_error("timeout") from None
                except httpx.TransportError:
                    raise transport_error("unavailable") from None
            else:
                connection = (connection_for(provider_id, self.options.settings, normalized_settings=normalized)
                              if normalized is not None else connection_for(provider_id, self.options.settings))
                if connection["requires_api_key"] and not connection.get("api_key"):
                    self.failure_detail = "credentials_unavailable"
                    raise ValueError("provider credentials unavailable")
                self._secrets = (str(connection.get("api_key") or ""),)
                with provider_slot(provider_id, timeout=timeout, cancel=self.options.execution_cancel):
                    remaining = timeout - (time.monotonic() - started)
                    if remaining <= 0:
                        raise TimeoutError
                    async def cancellable_request():
                        from .chatgpt_runtime import guarded
                        def check():
                            if self.options.execution_cancel is not None and self.options.execution_cancel.is_set():
                                raise _ExecutionCancelled()
                        return await guarded(self._request(connection, model, action, action["payload"]["prompt"], remaining), check, started + timeout)
                    response = asyncio.run(cancellable_request())
        except _ExecutionCancelled:
            assert provider_wire.classify_attempt_failure({"kind": "cancelled"})["outcome"] == "cancelled"
            return None
        except ChatGPTError as error:
            failure = provider_wire.classify_attempt_failure({"kind": "classified", "failure": error.failure})["failure"]
            self.chatgpt_failure_detail = {"code": error.code, "action": error.action,
                                          "request_id": getattr(error, "request_id", None), "param": getattr(error, "param", None),
                                          "status": getattr(error, "status", None), "reported": None, "event_count": 0, "last_event": None,
                                          **(error.diagnostic or {})}
            self._observation_truncated |= error.code in {"chatgpt_response_incomplete", "chatgpt_response_too_large", "chatgpt_cancelled"}
        except (TimeoutError, httpx.TimeoutException):
            if self.options.execution_cancel is not None and self.options.execution_cancel.is_set():
                provider_wire.classify_attempt_failure({"kind": "cancelled"})
                return None
            failure = provider_wire.classify_attempt_failure({"kind": "deadline", "rate_wait": self.failure_detail == "rate_limit_wait"})["failure"]
        except RateLimitUnavailable:
            self.failure_detail = "rate_limit_wait"
            failure = provider_wire.classify_attempt_failure({"kind": "rate_limit_unavailable"})["failure"]
        except RateAccountingUnavailable:
            _logger.warning("provider_rate_accounting_unavailable provider=%s", self._target[0])
            failure = provider_wire.classify_attempt_failure({"kind": "accounting_unavailable"})["failure"]
        except httpx.HTTPStatusError as error:
            status = error.response.status_code
            http_status = status
            # An image send's refusal may echo the image, so only text sends carry one.
            http_message = None if action["tag"] in provider_wire.IMAGE_EFFECTS else http_failure_message(self._failure_body, self._secrets)
            failure = provider_wire.classify_attempt_failure({"kind": "http", "status": status,
                "format": self._response_format, "body": self._failure_body, "alone": self._sent_alone})["failure"]
            # The pipeline records only the failure class; this line is where the
            # provider's own reason survives (a 400 for a field, a 403 for access).
            _logger.warning("provider_http_error %s", json.dumps({
                "action": action["tag"], "provider": self._target[0], "model": self._target[1],
                "status": status, **self._refusal,
            }, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
        except httpx.TransportError:
            failure = provider_wire.classify_attempt_failure({"kind": "transport"})["failure"]
        except ProviderOutputCut as cut:
            # The core's reading goes back to the core, which names the failure.
            failure = provider_wire.classify_attempt_failure({"kind": "malformed"})["failure"]
            cut_read = cut.read
        except (json.JSONDecodeError, KeyError, IndexError, TypeError):
            failure = provider_wire.classify_attempt_failure({"kind": "malformed"})["failure"]
        except ProviderObservationError:
            self.failure_detail = "observation_incomplete"
            self._observation_truncated = True
            failure = provider_wire.classify_attempt_failure({"kind": "observation_failed"})["failure"]
        except ValueError:
            failure = provider_wire.classify_attempt_failure({"kind": "configuration"})["failure"]
        except Exception as error:
            _logger.warning("provider_unexpected_error type=%s", type(error).__name__)
            failure = provider_wire.classify_attempt_failure({"kind": "unexpected"})["failure"]
        if chatgpt_usage:
            self.usage = chatgpt_usage[-1]
        elapsed_int = max(0, int((time.monotonic() - started) * 1000))
        if self.observation is not None and self._observation_request_saved:
            store, owner_id, execution_id = self.observation
            try:
                store.outcome(owner_id, execution_id, action, failure=failure, elapsed_ms=elapsed_int,
                              capture_complete=not self._observation_truncated)
            except ProviderObservationError:
                self.failure_detail = "observation_incomplete"
                failure = provider_wire.classify_attempt_failure({"kind": "observation_failed"})["failure"]
        elapsed = str(elapsed_int)
        if failure is not None:
            failed = {"tag": "provider_failed", "identity": identity, "failure": failure, "elapsed_ms": elapsed}
            if http_status is not None and not 200 <= http_status < 300 and 100 <= http_status <= 599:
                failed["http_status"] = http_status
                if http_message:
                    failed["http_message"] = http_message
            if cut_read is not None and failure == "malformed_payload":
                failed["read"] = cut_read
            return failed
        return {"tag": effect["result_tag"], "identity": identity, "response": response, "elapsed_ms": elapsed}

    def _request_saved(self, truncated: bool) -> None:
        self._observation_request_saved = True
        self._observation_truncated = truncated

    async def _request(self, connection: dict, model: str, action: dict, prompt: dict, timeout: float) -> str:
        # The shared core writes the body for the connection's dialect, byte for
        # byte as this transport wrote it (provider_wire), and names the header
        # the key goes under; a request it cannot build is a ValueError.
        # The core's thinking mark of a retry, relayed as it set it (2026-11-27).
        built = provider_wire.pipeline_request(connection, model, prompt, self.options.max_tokens, images=self.images,
                                               thinking=action.get("thinking"))
        self.thinking_sent = built.get("thinking_sent")
        self._response_format = built["format"]
        url = built["url"]
        headers = provider_wire.headers(built, connection.get("api_key") or "")
        kind = connection["kind"]
        body_bytes = built["body"].encode("utf-8")
        image_effect = action["tag"] in provider_wire.IMAGE_EFFECTS

        def capture_body(body: bytes) -> bytes:
            return provider_wire.observation_digest(body) if image_effect else body

        def refusal(body: bytes) -> dict:
            # A provider may echo any input in its rejection, including images.
            return {} if image_effect else provider_wire.refusal(body)
        if self.observation is not None:
            store, owner_id, execution_id = self.observation
            # The durable request record is the send authorization: a failed
            # insert must leave this method before it reaches HTTPX.
            request_truncated = store.request(
                owner_id, execution_id, action, provider_stage_record(action["tag"]),
                str(connection["id"]), model, capture_body(body_bytes),
            )
            self._request_saved(request_truncated)
            if request_truncated:
                raise ProviderObservationError("request_capture_truncated")
        # asyncio's deadline covers connect, body streaming and decoding as one
        # attempt. HTTPX performs no retries; redirects are not followed.
        raw = bytearray()
        response_status: int | None = None
        budget = self.rate_budget
        limits = connection.get("rate_limits")
        if limits is not None and budget is None:
            from . import db
            budget = ProviderRateBudget(db.engine)
        reservation = None
        input_used = None
        refused_raw = b""
        self._sent_alone = False
        try:
            async with asyncio.timeout(timeout):
                async with httpx.AsyncClient(timeout=timeout, transport=self.transport, follow_redirects=False) as client:
                    if budget is not None and limits is not None:
                        input_tokens = estimate_input_tokens(kind, limits["tpm"], len(body_bytes))
                        if input_tokens is None:
                            # Count the exact system, content and function schema,
                            # rather than guessing Japanese tokens from characters.
                            count_raw = bytearray()
                            async with client.stream("POST", built["count_tokens"]["url"], headers=headers,
                                                     content=built["count_tokens"]["body"].encode("utf-8")) as counted:
                                async for chunk in counted.aiter_bytes():
                                    if len(count_raw) + len(chunk) > min(16384, self.options.max_response_bytes):
                                        raise ValueError("token count response limit exceeded")
                                    count_raw.extend(chunk)
                                if counted.status_code >= 400:
                                    refused_raw = bytes(count_raw)
                                    self._refusal = {**refusal(refused_raw), "operation": "count_tokens"}
                                    counted.raise_for_status()
                            count_data = json.loads(count_raw)
                            input_tokens = estimate_input_tokens(kind, limits["tpm"], len(body_bytes), count_data)
                        self.failure_detail = "rate_limit_wait"
                        reservation = await budget.reserve(str(connection["id"]), kind, limits, input_tokens)
                        self.failure_detail = None
                        self._sent_alone = over_input_budget(limits, input_tokens)
                    async with client.stream("POST", url, headers=headers, content=body_bytes) as result:
                        response_status = result.status_code
                    # Preserve legacy behavior when capture is disabled: a
                    # status error is classified before reading its body.
                        if self.observation is None:
                            if result.status_code >= 400:
                                # Read a bounded refusal so the log can say why.
                                refused_raw = bytes((await result.aread())[:16384])
                                self._refusal = refusal(refused_raw)
                            result.raise_for_status()
                        async for chunk in result.aiter_bytes():
                            if len(raw) + len(chunk) > self.options.max_response_bytes:
                                raw.extend(chunk[:max(0, self.options.max_response_bytes - len(raw))])
                                if self.observation is not None:
                                    store, owner_id, execution_id = self.observation
                                    store.response(owner_id, execution_id, action, status=result.status_code, raw=capture_body(bytes(raw)), truncated=True)
                                self._observation_truncated = True
                                raise ValueError("provider response limit exceeded")
                            raw.extend(chunk)
                        if self.observation is not None:
                            store, owner_id, execution_id = self.observation
                            store.response(owner_id, execution_id, action, status=result.status_code, raw=capture_body(bytes(raw)))
                            if result.status_code >= 400:
                                refused_raw = bytes(raw[:16384])
                                self._refusal = refusal(refused_raw)
                            result.raise_for_status()
            read = provider_wire.read_pipeline(built["format"], response_status, bytes(raw))
            # A cut or malformed answer still used what it reports.
            self.usage = provider_wire.usage(built["format"], bytes(raw))
            if read.get("input_tokens") is not None:
                input_used = read["input_tokens"]
        except httpx.HTTPStatusError as error:
            self._failure_body = refused_raw.decode("utf-8", errors="replace")
            if budget is not None and error.response.status_code == 429:
                budget.cool_down(str(connection["id"]), retry_after_seconds(
                    error.response.headers, refused_raw, now=budget.clock(),
                ))
            raise
        except (TimeoutError, httpx.TimeoutException, httpx.TransportError):
            if self.observation is not None and response_status is not None:
                store, owner_id, execution_id = self.observation
                store.response(owner_id, execution_id, action, status=response_status, raw=capture_body(bytes(raw)), truncated=True)
                self._observation_truncated = True
            raise
        finally:
            if budget is not None and reservation is not None:
                budget.settle(str(connection["id"]), reservation, input_used if input_used is not None
                              else (None if limits["tpm"] else 0))
        # A response stopped at the output limit is cut off whatever it holds:
        # a tool input or JSON text that ends there is not the whole answer.
        if read["outcome"] == "cut":
            _logger.warning("provider_output_limit %s", json.dumps({
                "action": action["tag"], "provider": connection["id"], "model": model,
                "max_tokens": built["output_budget"], **({} if image_effect else read["cut"]),
            }, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
            raise ProviderOutputCut(read)
        if read["outcome"] != "answer":
            raise TypeError(read.get("detail") or "provider returned no text")
        return read["text"]
