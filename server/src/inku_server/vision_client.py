"""One text answer about images, from any provider kind the settings know.

The colophon asks a Vision model a question with images attached (the
juxtaposition and the AI refinement did too, until 2026-11-13). It used to
speak only the
OpenAI-compatible dialect, so a Vision model published through the Gemini or
Anthropic API was offered and then refused at the point of use. The request
shapes follow the pipeline transport (pipeline_provider.py): the same endpoints,
the same header for the key, the model id as one quoted path segment. The
shared core writes those requests and reads their answers (provider_wire).
"""

from __future__ import annotations

import asyncio
import json
import logging
import time
from typing import Any

import httpx

from . import provider_wire
from .chatgpt_store import ChatGPTError
from .model_settings import connection_for
from .text_provider import ProviderFailure, ProviderResponseTooLarge, send_text
from .verified_model_catalog import sign_in, sign_in_service
from .request_timeout import request_timeout_seconds

_logger = logging.getLogger(__name__)


def vision_connection(provider: str, settings: dict[str, Any]) -> dict[str, Any]:
    if provider != "chatgpt":
        return connection_for(provider, settings)
    try:
        # The kind and where it is sent are the service's descriptor's.
        return {"id": "chatgpt", "kind": sign_in_service("chatgpt")["kind"], "base_url": sign_in("auth_constants")["resource"],
                "owner_id": settings["chatgpt_owner_id"], "profile_id": settings["chatgpt_profile_id"],
                "generation": settings["chatgpt_generation"]}
    except KeyError:
        raise ChatGPTError("chatgpt_not_connected") from None


def check_vision_access(connection: dict[str, Any], model_id: str, *, settings: dict[str, Any]) -> None:
    """Even a cached reading belongs to the pinned owner's currently offered model."""
    if connection.get("kind") != "chatgpt_responses":
        return
    from .model_settings import chatgpt_routing_context, chatgpt_routing_error, send_target
    context = chatgpt_routing_context(connection["owner_id"], profile_id=connection["profile_id"],
                                      generation=connection["generation"], refresh=False)
    target = send_target(f"chatgpt:{model_id}", stage="vision", settings=settings,
                         operation="okugaki", sign_in=context)
    if not target["offered"]:
        raise ChatGPTError(chatgpt_routing_error(target.get("reason")))


class VisionRequestRejected(ProviderFailure):
    """The provider refused an image request without asking us to retry."""


def vision_text(connection: dict[str, Any], model_id: str, *, system: str, text: str, images: list[str],
                temperature: float, max_tokens: int, transport: httpx.BaseTransport | None = None) -> str:
    """Ask once and return the answer's text, stripped. A timeout is a TimeoutError."""
    if connection.get("kind") == "chatgpt_responses":
        from .chatgpt_provider import request_vision, transport_error
        # Every image must be a base64 data URL; the core refuses any other
        # before a token or the model list is asked for.
        provider_wire.chatgpt_vision_request(model_id, system=system, text=text, images=images, answer_limit=512 * 1024)
        try:
            return asyncio.run(request_vision(
                connection["owner_id"], connection["profile_id"], connection["generation"], model_id,
                system=system, text=text, images=images,
                deadline=time.monotonic() + request_timeout_seconds(),
                transport=transport,
            )).strip()
        except ChatGPTError:
            raise
        # The shared core names a time limit and a broken connection (step 4, 2026-11-14).
        except (TimeoutError, httpx.TimeoutException):
            raise transport_error("timeout") from None
        except httpx.HTTPError:
            raise transport_error("unavailable") from None
        except (ValueError, KeyError, TypeError):
            raise ChatGPTError("chatgpt_response_invalid") from None
    if connection.get("requires_api_key") and not connection.get("api_key"):
        raise ValueError(f"{connection.get('id')} API key is not configured")
    timeout = request_timeout_seconds()
    try:
        built, response, read = send_text(connection, model_id, system=system, text=text, images=images,
                                          temperature=temperature, max_tokens=max_tokens, timeout=timeout, transport=transport)
    except httpx.TimeoutException as exc:
        raise TimeoutError("Vision provider timed out") from exc
    except (httpx.HTTPError, ProviderResponseTooLarge) as exc:
        raise ProviderFailure("Vision provider failed") from exc
    if response.status_code >= 400:
        # The same line the pipeline writes, so a refusal here says why too.
        _logger.warning("provider_http_error %s", json.dumps({
            "action": "vision", "provider": connection.get("id"), "model": model_id,
            "status": response.status_code, **provider_wire.refusal(response.content[:16384]),
        }, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
    if 400 <= response.status_code < 500 and response.status_code != 429:
        raise VisionRequestRejected("Vision provider refused the request")
    try:
        response.raise_for_status()
    except httpx.HTTPStatusError as exc:
        raise ProviderFailure("Vision provider failed") from exc
    if read["outcome"] != "answer":
        detail = read.get("detail") or "provider returned an unexpected answer"
        cause = ValueError(detail) if detail == "provider response is not JSON" else TypeError(detail)
        raise ProviderFailure("Vision provider answer is malformed") from cause
    if read.get("cut") is not None:
        # Returned as it is: a cut colophon is still prose, and cut advice JSON
        # fails where it is parsed. This line says the budget, not the image, ran out.
        _logger.warning("provider_output_limit %s", json.dumps({
            "action": "vision", "provider": connection.get("id"), "model": model_id,
            "max_tokens": built["output_budget"], **read["cut"],
        }, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
    return read["text"]
