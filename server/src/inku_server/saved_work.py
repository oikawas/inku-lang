"""Server boundary for the shared saved-work contract."""

from __future__ import annotations

import json
from functools import lru_cache


def saved_work_bytes(request: bytes) -> bytes:
    """Pass an encoded request to the core without changing its answer."""
    from inku_render import pipeline_saved_work

    return pipeline_saved_work(request)


def saved_work(request: dict) -> dict:
    try:
        encoded = json.dumps(request, ensure_ascii=False, allow_nan=False).encode("utf-8")
    except UnicodeEncodeError as error:
        raise ValueError("request contains invalid UTF-8 / lone surrogates") from error
    return json.loads(saved_work_bytes(encoded))


def shipping_rule(request: dict) -> dict:
    answer = saved_work(request)
    if answer.get("outcome") != "ok":
        raise ValueError(f"shipping defaults core: {answer!r}")
    return answer


@lru_cache(maxsize=1)
def shipping_defaults() -> dict:
    return shipping_rule({"action": "pipeline_defaults"})
