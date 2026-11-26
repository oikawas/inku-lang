"""Server boundary for the shared saved-work contract."""

from __future__ import annotations

import json


def saved_work_bytes(request: bytes) -> bytes:
    """Pass an encoded request to the core without changing its answer."""
    from inku_render import pipeline_saved_work

    return pipeline_saved_work(request)


def saved_work(request: dict) -> dict:
    return json.loads(saved_work_bytes(json.dumps(request, ensure_ascii=False, allow_nan=False).encode("utf-8")))
