"""CLI wrapper for core's shared electronic watermark rules."""

from __future__ import annotations

import base64
import json
from typing import Any


WATERMARK_DEFAULTS: dict[str, Any] = {
    "enabled": True,
    "include_render_hash": True,
    "include_work_id": False,
    "include_created_at": False,
    "include_export_kind": False,
    "author": "",
    "visible": False,
}


def _saved_work(request: dict[str, Any]) -> dict[str, Any]:
    from inku_render import pipeline_saved_work

    raw = json.dumps(request, ensure_ascii=False, allow_nan=False).encode("utf-8")
    return json.loads(pipeline_saved_work(raw))


def watermark_defaults() -> dict[str, Any]:
    answer = _saved_work({"action": "watermark_defaults"})
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark defaults core refused: {answer!r}")
    return dict(answer["settings"])


def watermark_settings_from_args(args: Any) -> dict[str, Any]:
    """Build watermark settings without requiring the native wheel (e.g. for server-side export-card)."""
    defaults = dict(WATERMARK_DEFAULTS)
    if getattr(args, "no_watermark", False):
        defaults["enabled"] = False
    if getattr(args, "watermark_include_work_id", False):
        defaults["include_work_id"] = True
    if getattr(args, "watermark_include_created_at", False):
        defaults["include_created_at"] = True
    if getattr(args, "watermark_include_export_kind", False):
        defaults["include_export_kind"] = True
    if getattr(args, "watermark_visible", False):
        defaults["visible"] = True
    author = getattr(args, "watermark_author", None)
    if isinstance(author, str) and author.strip():
        defaults["author"] = author.strip()[:120]
    return defaults


def apply_svg_watermark(
    svg: str,
    *,
    settings: dict[str, Any] | None = None,
    context: dict[str, Any] | None = None,
    allow_visible: bool = True,
) -> tuple[str, bool, dict[str, Any] | None]:
    answer = _saved_work(
        {
            "action": "watermark_svg",
            "svg": svg,
            "settings": settings if settings is not None else watermark_defaults(),
            "context": context or {},
            "allow_visible": bool(allow_visible),
        }
    )
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark_svg core refused: {answer!r}")
    return str(answer["svg"]), bool(answer["applied"]), answer.get("payload")


def apply_png_watermark(
    png: bytes,
    *,
    settings: dict[str, Any] | None = None,
    context: dict[str, Any] | None = None,
) -> tuple[bytes, bool, dict[str, Any] | None]:
    answer = _saved_work(
        {
            "action": "watermark_png",
            "png_base64": base64.b64encode(png).decode("ascii"),
            "settings": settings if settings is not None else watermark_defaults(),
            "context": context or {},
        }
    )
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark_png core refused: {answer!r}")
    return base64.b64decode(answer["png_base64"]), bool(answer["applied"]), answer.get("payload")


def read_watermark(*, svg: str | None = None, png: bytes | None = None) -> dict[str, Any]:
    req: dict[str, Any] = {"action": "watermark_read"}
    if svg is not None:
        req["svg"] = svg
    elif png is not None:
        req["png_base64"] = base64.b64encode(png).decode("ascii")
    else:
        raise ValueError("either svg or png is required")
    answer = _saved_work(req)
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark_read core refused: {answer!r}")
    return {
        "found": bool(answer.get("found")),
        "format": answer.get("format"),
        "valid": bool(answer.get("valid")),
        "payload": answer.get("payload"),
        "visible": bool(answer.get("visible")),
    }
