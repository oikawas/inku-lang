"""Server wrapper for core's shared electronic watermark and PNG date-stamping rules."""

from __future__ import annotations

import base64
from functools import lru_cache
from typing import Any

from .saved_work import saved_work


@lru_cache(maxsize=1)
def watermark_defaults() -> dict[str, Any]:
    """Return the canonical watermark default settings owned by core."""
    answer = saved_work({"action": "watermark_defaults"})
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark defaults core refused: {answer!r}")
    return dict(answer["settings"])


def normalize_watermark_settings(raw: dict[str, Any] | None) -> dict[str, Any]:
    """Merge partial settings with core's defaults, keeping only known keys."""
    defaults = watermark_defaults()
    if not isinstance(raw, dict):
        return dict(defaults)
    out = dict(defaults)
    for key in ("enabled", "include_render_hash", "include_work_id", "include_created_at", "include_export_kind", "visible"):
        if key in raw and isinstance(raw[key], bool):
            out[key] = raw[key]
    if "author" in raw and isinstance(raw["author"], str):
        out["author"] = raw["author"].strip()[:120]
    return out


def context_from_history_row(row: dict[str, Any] | None, *, export_kind: str) -> dict[str, Any]:
    """Extract watermark context fields from a saved history item."""
    if not isinstance(row, dict):
        return {"export_kind": export_kind}
    ctx: dict[str, Any] = {"export_kind": export_kind}
    if row.get("render_hash"):
        ctx["render_hash"] = str(row["render_hash"])
    if row.get("id"):
        ctx["work_id"] = str(row["id"])
    at = row.get("at")
    if isinstance(at, (int, float)) and not isinstance(at, bool):
        ctx["created_at_ms"] = int(at)
    return ctx


def apply_svg_watermark(
    svg: str,
    *,
    settings: dict[str, Any] | None = None,
    context: dict[str, Any] | None = None,
    allow_visible: bool = True,
) -> tuple[str, bool, dict[str, Any] | None]:
    """Apply core's electronic watermark to an SVG document."""
    answer = saved_work(
        {
            "action": "watermark_svg",
            "svg": svg,
            "settings": normalize_watermark_settings(settings),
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
    """Apply core's electronic watermark chunks to PNG bytes."""
    answer = saved_work(
        {
            "action": "watermark_png",
            "png_base64": base64.b64encode(png).decode("ascii"),
            "settings": normalize_watermark_settings(settings),
            "context": context or {},
        }
    )
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark_png core refused: {answer!r}")
    return base64.b64decode(answer["png_base64"]), bool(answer["applied"]), answer.get("payload")


def build_png_watermark_chunks(
    *,
    settings: dict[str, Any] | None = None,
    context: dict[str, Any] | None = None,
    include_software: bool = True,
) -> tuple[bytes, bool, dict[str, Any] | None]:
    """Build raw PNG watermark chunks (`iTXt` + optional `tEXt Software`) via core."""
    answer = saved_work(
        {
            "action": "watermark_png_chunks",
            "settings": normalize_watermark_settings(settings),
            "context": context or {},
            "include_software": bool(include_software),
        }
    )
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark_png_chunks core refused: {answer!r}")
    return base64.b64decode(answer["chunks_base64"]), bool(answer["applied"]), answer.get("payload")


def stamp_png_capture_date(png: bytes, *, epoch_ms: int, utc_offset_minutes: int = 0) -> bytes:
    """Stamp EXIF + tEXt capture date onto PNG bytes via core."""
    clamped_offset = max(-23 * 60 - 59, min(23 * 60 + 59, int(utc_offset_minutes)))
    answer = saved_work(
        {
            "action": "png_stamp_capture_date",
            "png_base64": base64.b64encode(png).decode("ascii"),
            "epoch_ms": int(epoch_ms),
            "utc_offset_minutes": clamped_offset,
        }
    )
    if answer.get("outcome") != "ok":
        raise ValueError(f"png_stamp_capture_date core refused: {answer!r}")
    return base64.b64decode(answer["png_base64"])


def read_watermark(*, svg: str | None = None, png: bytes | None = None) -> dict[str, Any]:
    """Read and verify a watermark from SVG text or PNG bytes via core."""
    req: dict[str, Any] = {"action": "watermark_read"}
    if svg is not None:
        req["svg"] = svg
    elif png is not None:
        req["png_base64"] = base64.b64encode(png).decode("ascii")
    else:
        raise ValueError("either svg or png is required")
    answer = saved_work(req)
    if answer.get("outcome") != "ok":
        raise ValueError(f"watermark_read core refused: {answer!r}")
    return {
        "found": bool(answer.get("found")),
        "format": answer.get("format"),
        "valid": bool(answer.get("valid")),
        "payload": answer.get("payload"),
        "visible": bool(answer.get("visible")),
    }
