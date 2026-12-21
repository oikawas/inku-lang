"""The render/history seam: turning a Score into SVG and persisting the artifacts."""

from __future__ import annotations

import json
import uuid
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path
from typing import get_args
from fastapi import HTTPException
from ..error_detail import score_invalid_detail, score_not_renderable_detail
from ..color_catalogs import DEFAULT_COLOR_CATALOG_ID, get_color_catalog, render_color_map_for_catalog
from ..layer_versions import DDL_ENGINE_VERSION, DDL_VERSION
from ..limits import (
    LIMIT_FIELD_NAMES,
    Limits,
    limits_from_settings,
    normalize_limits,
    SVG_LIMIT_FIELD,
    SVG_MIB,
    normalize_svg_limit_mib,
)
from ..plugins import canvas_aspect_ids, canvas_aspect_ratio_for_aspect, normalize_canvas_aspect_id
from ..render_engines import SVG_PROFILES, current_render_engine, new_render_seed
from ..schema import CanvasSpec, Score, ScoreVersion
from .. import db as _db
from ..persistence.history import SERVER_RENDER_PLATFORM
from .common import _build_number, _model_metadata
from .deps import _logger
from .state import _SAVE_QUEUE_LIMIT, _increment_save_stat, _render_capacity, _save_executor, _save_slots
from .thumbnails import submit_thumbnail_build as _submit_thumbnail_build


_SRGB_COLOR_PROFILE = {
    "id": "srgb",
    "name": "sRGB IEC61966-2.1",
    "standard": "IEC 61966-2-1:1999",
}


def _generated_svg_limit_bytes() -> int:
    """Read current installation safety policy for this render, never its work."""
    settings = _db.get_render_limit_settings()
    return normalize_svg_limit_mib(settings.get(SVG_LIMIT_FIELD)) * SVG_MIB


def _generated_svg_refusal(answer: object) -> HTTPException | None:
    if isinstance(answer, dict) and answer.get("error") == "svg_output_too_large":
        limit_bytes = answer.get("limit_bytes")
        if type(limit_bytes) is not int or limit_bytes < 0:
            return None
        return HTTPException(status_code=422, detail={
            "code": "generated_svg_too_large",
            "limit_mib": limit_bytes / SVG_MIB,
            "limit_bytes": limit_bytes,
        })


def _svg_limit_binding_unavailable() -> HTTPException:
    return HTTPException(status_code=503, detail={"code": "svg_limit_binding_unavailable"})


def _effective_limits() -> Limits:
    """Read the stored limits ONCE for this request.

    Every versionless saved-Score route calls this and passes the result to the
    compatibility seam by name, so it cannot silently use process defaults.
    """
    return limits_from_settings(_db.get_render_limit_settings())


def _limits_for_render(
    work: dict | None = None,
    requested: dict[str, int] | None = None,
) -> tuple[Limits, str]:
    """The limits this render runs under, and where they came from.

    Four sources, in the order they bind:

      request           the caller named them. Bounded element-wise by today's
                        settings below, so a caller cannot raise a ceiling the
                        administrator lowered.
      work              the work's own row recorded them. This is what makes a
                        redraw faithful: the row is already in hand for the
                        colors, and reading only the colors off it drew the old
                        work under today's numbers.
      work_unrecorded   a work is in hand but its row has none. Today's settings
                        draw it, and the caller is told so rather than left to
                        read `render_limits` and assume it replayed.
      settings          no work at all -- a new drawing.

    The work's own values are NOT bounded by today's settings: the server wrote
    them itself, and clamping them would make a lowered setting silently
    un-replay every work above it. `normalize_limits` still runs over them,
    because the row is TEXT that a missing key or a string can come out of.
    """
    settings_limits = _effective_limits()
    if requested is not None:
        # Element-wise, not "reject if any exceeds": rounding is how every other
        # limit reader answers a number it cannot honour (`normalize_limits`),
        # and a request naming one impossible field should not lose the other
        # eight. LIMIT_ABSOLUTE_MAX alone is not a bound anyone can afford --
        # 100,000 marks measured ~1.8 GB of SVG.
        asked = normalize_limits(requested)
        bounded = {
            name: min(asked[name], getattr(settings_limits, name))
            for name in LIMIT_FIELD_NAMES
        }
        return Limits(**bounded), LIMITS_SOURCE_REQUEST
    if work is not None:
        recorded = work.get("render_limits")
        if isinstance(recorded, dict) and recorded:
            return Limits(**normalize_limits(recorded)), LIMITS_SOURCE_WORK
        return settings_limits, LIMITS_SOURCE_WORK_UNRECORDED
    return settings_limits, LIMITS_SOURCE_SETTINGS


def _output_save_settings() -> dict:
    return _db.get_output_save_settings()


def _current_output_dir() -> Path:
    return Path(_output_save_settings()["output_dir"])


def _output_prefix(user_id: str, item_id: str, at_ms: int) -> Path:
    dt = datetime.fromtimestamp(at_ms / 1000, tz=timezone.utc).astimezone()
    date_dir = _current_output_dir() / user_id / dt.strftime("%Y-%m-%d")
    return date_dir / (dt.strftime("%Y%m%d_%H%M%S") + "_" + item_id[:8])


def _save_output_files(
    prefix: Path,
    input_text: str,
    ddl: str | None,
    score: dict,
    svg: str,
    render_metadata: dict | None = None,
    model_metadata: dict | None = None,
) -> None:
    try:
        prefix.parent.mkdir(parents=True, exist_ok=True)
        if input_text:
            Path(f"{prefix}_instruction.txt").write_text(input_text, encoding="utf-8")
        if ddl:
            Path(f"{prefix}_normalized.ddl").write_text(ddl, encoding="utf-8")
        score_payload = {"score": score, **(model_metadata or {}), **(render_metadata or {})}
        Path(f"{prefix}_score.json").write_text(json.dumps(score_payload, ensure_ascii=False, indent=2), encoding="utf-8")
        svg_bytes = svg.encode("utf-8")
        Path(f"{prefix}_output.svg").write_bytes(svg_bytes)
    except Exception:
        _logger.exception("failed to save output files: prefix=%s", prefix)
        return

    from inku_analysis.rasterizer import RasterizerUnavailable, svg_to_png

    try:
        png_bytes = svg_to_png(svg, width=int(_output_save_settings()["png_size"]))
        Path(f"{prefix}_output.png").write_bytes(png_bytes)
    except RasterizerUnavailable:
        _logger.warning("no SVG rasterizer is installed; skipped PNG output: prefix=%s", prefix)
    except Exception:
        _logger.exception("failed to save PNG output: prefix=%s", prefix)


def _render_hash_metadata(
    *,
    input_text: str,
    ddl: str | None,
    score: Score | dict,
    svg: str,
    catalog_id: str | None,
    render_metadata: dict | None,
) -> dict[str, str]:
    score_payload = score.model_dump(by_alias=True) if isinstance(score, Score) else score
    item = {
        "input": input_text,
        "ddl": ddl,
        "score": score_payload,
        "svg": svg,
        "catalog_id": catalog_id,
        **(render_metadata or {}),
    }
    render_hash = _db.render_hash_for_item(item)
    return {
        "render_hash": render_hash,
        "render_hash_short": _db.render_hash_short(render_hash) or "",
    }


def _validated_svg_profile(svg_profile: str | None) -> str:
    profile = (svg_profile or "display").strip().lower()
    if profile not in SVG_PROFILES:
        raise HTTPException(status_code=422, detail=f"unsupported svg profile: {svg_profile}")
    return profile


def _composition_seed(value: object) -> int | None:
    """Read a composition seed the way the rest of the server reads one.

    `is None`, never `or`: 0 is a seed the placement stage must honour, and
    db.py:1911 tests the same field the same way. A row written before the
    column held numbers can still carry a non-numeric string; that is not a
    seed, so it falls back to the performance seed instead of raising.
    """
    if value is None:
        return None
    try:
        return int(value)
    except (TypeError, ValueError):
        return None


# How the render binding prefixes the RenderError it raises for a Score the
# core will not draw.
_RENDER_REFUSAL_PREFIX = "render failed: "
_INVALID_RENDER_REQUEST_PREFIX = "invalid render request: "

# Score versions whose saved resource policy governs every performance: 0.10.0
# and every later one. The plain render refuses them, so their redraws go
# through the shared replay (`replay_for`) instead. Read off the schema's list,
# so a new Score version is not refused for being missing here (11-28 review F).
def _version_triple(version: str) -> tuple[int, int, int] | None:
    """`MAJOR.MINOR.PATCH` as numbers, or None for any other text (the core's reading)."""
    parts = version.split(".")
    if len(parts) != 3 or not all(part.isascii() and part.isdigit() for part in parts):
        return None
    return int(parts[0]), int(parts[1]), int(parts[2])


class _CompactScoreVersions:
    """The Score versions that draw through the shared replay.

    Every known version from 0.10.0, and a version newer than the newest the
    schema lists: the core reads a newer Score as its latest edition (a saved
    Score of a newer inku is drawn, with a warning), so it takes the compact
    route when it stores a resource policy. A text that is no version, and a
    version below 0.10.0 or between known ones, is not one.
    """

    def __init__(self, known: frozenset[str]) -> None:
        self._known = known
        self._latest = max(
            triple for version in get_args(ScoreVersion)
            if (triple := _version_triple(version)) is not None
        )

    def __contains__(self, version: object) -> bool:
        if not isinstance(version, str):
            return False
        if version in self._known:
            return True
        triple = _version_triple(version)
        return triple is not None and triple > self._latest


_COMPACT_SCORE_VERSIONS = _CompactScoreVersions(frozenset(
    version for version in get_args(ScoreVersion)
    if tuple(int(part) for part in version.split(".")) >= (0, 10, 0)
))


@contextmanager
def _render_refusals_as_422():
    """Answer a Score the render core refuses with 422 and the core's reason.

    The core refuses what it will not draw -- an invalid mark, more marks than a
    Score may hold, a mark or an output past its size limit -- and names the
    reason. That is the sent Score, not a failure of this server, so the reason
    is answered and no traceback is logged. The routes' own handlers used to
    catch it as unexpected: "svg render failed", with a traceback in the log.
    """
    try:
        yield
    except ValueError as error:
        message = str(error)
        try:
            answer = json.loads(message)
        except (ValueError, TypeError):
            answer = None
        refusal = _generated_svg_refusal(answer)
        if refusal is not None:
            raise refusal from error
        prefix = next((p for p in (_RENDER_REFUSAL_PREFIX, _INVALID_RENDER_REQUEST_PREFIX)
                       if message.startswith(p)), None)
        if prefix is None:
            raise
        reason = message[len(prefix):]
        detail = score_invalid_detail(reason) if prefix == _INVALID_RENDER_REQUEST_PREFIX else score_not_renderable_detail(reason)
        raise HTTPException(status_code=422, detail=detail) from error


def _render_score_svg(
    score_payload: dict,
    *,
    catalog_id: str | None,
    canvas_aspect: str | None = None,
    svg_profile: str | None = None,
    render_seed: int | None = None,
    composition_seed: int | None = None,
    wild: bool = False,
    work: dict | None = None,
    requested_limits: dict[str, int] | None = None,
    owner: str | None = None,
) -> tuple[str, str, str, str]:
    """Render a Score to SVG.

    Returns the SVG, the catalog id that actually decided its colors, which
    source that id came from, and which source decided the limits.
    """
    _, limits_source = _limits_for_render(work, requested_limits)
    score = score_payload
    # Three answers to "which paper", in the order they bind: the caller's
    # override, the paper the work was performed on, and the Score's own
    # declaration. The middle one is read off the work's row because the Score
    # now records what the composition was built for, which is not always the
    # paper the picture was drawn on.
    canvas = _validated_canvas_aspect_override(canvas_aspect)
    if canvas is None and work is not None:
        recorded = work.get("render_canvas_aspect_id")
        if recorded is not None:
            canvas = normalize_canvas_aspect_id(str(recorded))
    render_metadata, resolved_catalog_id, color_source = _color_render_metadata(
        work=work, catalog_id=catalog_id
    )
    with _render_capacity(owner), _render_refusals_as_422():
        svg_limit = _generated_svg_limit_bytes()
        svg = current_render_engine().render(
            score,
            color_map=render_metadata["render_color_map"],
            catalog_id=render_metadata.get("render_color_catalog_id"),
            canvas_aspect=canvas,
            svg_profile=_validated_svg_profile(svg_profile),
            render_seed=render_seed,
            composition_seed=_composition_seed(composition_seed),
            wild=wild,
            max_svg_bytes=svg_limit,
        ).svg
    return svg, resolved_catalog_id, color_source, limits_source


def _history_output_prefix(item: dict) -> Path:
    output_path = item.get("output_path")
    if output_path:
        return Path(output_path)
    return _output_prefix(item["user_id"], item["id"], item["at"])


def _history_render_metadata(item: dict) -> dict | None:
    if isinstance(item.get("render_metadata"), dict):
        metadata = dict(item["render_metadata"])
        if metadata.get("render_canvas_aspect_id") is None and metadata.get("render_canvas_aspect") is not None:
            canvas_aspect_id = normalize_canvas_aspect_id(metadata.get("render_canvas_aspect"))
            metadata["render_canvas_aspect_id"] = canvas_aspect_id
            metadata.setdefault("render_canvas_aspect", canvas_aspect_id)
            metadata.setdefault("render_canvas_aspect_ratio", canvas_aspect_ratio_for_aspect(canvas_aspect_id))
        if item.get("render_hash") is not None:
            metadata["render_hash"] = item["render_hash"]
            metadata["render_hash_short"] = item.get("render_hash_short") or _db.render_hash_short(item.get("render_hash"))
        return metadata
    keys = (
        "stage1_prompt_digest",
        "stage1_prompt_base_digest",
        "stage2_prompt_digest",
        "ddl_version",
        "ddl_engine_version",
        "render_platform",
        "render_build_number",
        "render_color_profile",
        "render_engine_id",
        "render_engine_version",
        "render_canvas_aspect",
        "render_canvas_aspect_id",
        "render_canvas_aspect_ratio",
        "render_hash",
        "render_hash_short",
        "render_color_catalog_id",
        "render_color_catalog_name",
        "render_color_catalog_sub",
        "render_color_map",
    )
    metadata = {key: item[key] for key in keys if item.get(key) is not None}
    return metadata or None


def _history_model_metadata(item: dict) -> dict | None:
    metadata = _model_metadata(
        stage1_model=item.get("stage1_model"),
        stage2_model=item.get("stage2_model"),
    )
    return metadata or None


def _save_history_artifacts(item: dict) -> None:
    _save_output_files(
        _history_output_prefix(item),
        item.get("input", ""),
        item.get("ddl"),
        item.get("score", {}),
        item.get("svg", ""),
        _history_render_metadata(item),
        _history_model_metadata(item),
    )


def _run_history_artifact_save(item: dict) -> None:
    try:
        _save_history_artifacts(item)
        _increment_save_stat("completed")
    except Exception:
        _increment_save_stat("failed")
        _logger.exception("unexpected artifact save failure: history_id=%s", item.get("id"))
    finally:
        _save_slots.release()


def _submit_history_artifact_save(item: dict) -> bool:
    if not _output_save_settings()["enabled"]:
        _increment_save_stat("skipped")
        return False
    if not _save_slots.acquire(blocking=False):
        _increment_save_stat("skipped")
        _logger.warning(
            "artifact save queue is full; skipped background save: history_id=%s queue_limit=%s",
            item.get("id"),
            _SAVE_QUEUE_LIMIT,
        )
        return False
    _increment_save_stat("submitted")
    try:
        _save_executor.submit(_run_history_artifact_save, item)
    except Exception:
        _increment_save_stat("failed")
        _save_slots.release()
        _logger.exception("failed to submit artifact save job: history_id=%s", item.get("id"))
        return False
    return True


def _run_history_artifact_rebuild(items: list[dict]) -> None:
    try:
        for item in items:
            try:
                _save_history_artifacts(item)
            except Exception:
                _logger.exception("unexpected artifact rebuild failure: history_id=%s", item.get("id"))
                _increment_save_stat("failed")
        _increment_save_stat("completed")
    finally:
        _save_slots.release()


def _submit_history_artifact_rebuild(items: list[dict]) -> bool:
    if not _save_slots.acquire(blocking=False):
        _increment_save_stat("skipped")
        return False
    _increment_save_stat("submitted")
    try:
        _save_executor.submit(_run_history_artifact_rebuild, items)
    except Exception:
        _increment_save_stat("failed")
        _save_slots.release()
        _logger.exception("failed to submit artifact rebuild job")
        return False
    return True


def _score_canvas_aspect_value(score: Score | dict) -> str:
    canvas = score.get("canvas") if isinstance(score, dict) else score.canvas
    if isinstance(canvas, CanvasSpec):
        return canvas.aspect
    if isinstance(canvas, dict):
        return str(canvas.get("aspect") or "square")
    return str(canvas or "square")


def _base_render_metadata(canvas_aspect: str | None) -> dict:
    metadata = {
        "ddl_version": DDL_VERSION,
        "ddl_engine_version": DDL_ENGINE_VERSION,
        "render_platform": SERVER_RENDER_PLATFORM,
        "render_build_number": _build_number(),
        "render_color_profile": dict(_SRGB_COLOR_PROFILE),
    }
    if canvas_aspect is not None:
        canvas_aspect_id = normalize_canvas_aspect_id(canvas_aspect)
        metadata["render_canvas_aspect"] = canvas_aspect_id
        metadata["render_canvas_aspect_id"] = canvas_aspect_id
        metadata["render_canvas_aspect_ratio"] = canvas_aspect_ratio_for_aspect(canvas_aspect_id)
    return metadata


def _render_metadata(catalog_id: str | None, *, canvas_aspect: str | None = None) -> dict:
    catalog = get_color_catalog(catalog_id)
    color_map = render_color_map_for_catalog(catalog_id)
    if catalog is None or color_map is None:
        raise HTTPException(status_code=422, detail=f"unsupported color catalog: {catalog_id}")
    metadata = _base_render_metadata(canvas_aspect)
    metadata.update({
        "render_color_catalog_id": str(catalog["id"]),
        "render_color_catalog_name": str(catalog["name"]),
        "render_color_catalog_sub": str(catalog["sub"]),
    })
    metadata["render_color_map"] = color_map
    return metadata


def _render_warnings(metadata: dict, during: str) -> list | None:
    """The render's warnings, logged; None when the core raised none.

    The core does not stop for them: a host color that is not #rrggbb is drawn
    in its default. So the log, and for a pipeline work its diagnostics, are
    where they show. They carry names and kinds, never the values.
    """
    warnings = metadata.get("render_warnings") or None
    if warnings:
        _logger.warning("render warnings during %s: %s", during, json.dumps(warnings, ensure_ascii=False))
    return warnings


def _render_with_metadata(
    score: Score, render_metadata: dict, *, svg_profile: str | None = None, owner: str | None = None
) -> tuple[str, dict]:
    recorded_seed = render_metadata.get("render_seed")
    effective_seed = int(new_render_seed() if recorded_seed is None else recorded_seed)
    # The two seeds are read differently on purpose: an absent performance seed
    # is drawn fresh, while an absent composition seed means "the placement
    # follows the performance seed" and 0 means the seed 0.
    composition_seed = _composition_seed(render_metadata.get("composition_seed"))
    wild = bool(render_metadata.get("render_wild"))
    render_metadata = {**render_metadata, "render_seed": effective_seed, "render_wild": wild}
    with _render_capacity(owner), _render_refusals_as_422():
        svg_limit = _generated_svg_limit_bytes()
        result = current_render_engine().render(
            score,
            color_map=render_metadata["render_color_map"],
            catalog_id=render_metadata.get("render_color_catalog_id"),
            # The paper performed on, from the one place that records it. When
            # the metadata names none, the Score's own declaration stands.
            canvas_aspect=render_metadata.get("render_canvas_aspect_id"),
            svg_profile=_validated_svg_profile(svg_profile),
            render_seed=effective_seed,
            composition_seed=composition_seed,
            wild=wild,
            max_svg_bytes=svg_limit,
        )
    _render_warnings(result.metadata, "render")
    return result.svg, {**render_metadata, **result.metadata}


def _resolved_catalog_id(catalog_id: str | None) -> str:
    catalog = get_color_catalog(catalog_id)
    if catalog is None:
        raise HTTPException(status_code=422, detail=f"unsupported color catalog: {catalog_id}")
    return str(catalog["id"])


# What decided the colors of one render. Reported so that a caller which asked
# for a work's own colors can tell whether it got them: a work saved before the
# snapshot existed still draws, but from today's definition, and the two are
# not the same picture.
COLOR_SOURCE_SNAPSHOT = "snapshot"
COLOR_SOURCE_CATALOG = "catalog"
# /api/render-svg answers with the picture itself, so these ride in headers.
# The id is here too because a caller that sent a work reference did NOT decide
# the catalog -- the work did -- and cannot otherwise learn which one drew it.
COLOR_SOURCE_HEADER = "X-Inku-Color-Source"
COLOR_CATALOG_ID_HEADER = "X-Inku-Color-Catalog-Id"

# What decided the limits of one render, reported for the reason the color
# source is. `render_limits` says which numbers were used; it does not say
# whether they came off the work's own row or off today's settings, and a work
# redrawn under a smaller ceiling than the one it was drawn under is a different
# picture. Only this tells the two apart.
LIMITS_SOURCE_REQUEST = "request"
LIMITS_SOURCE_WORK = "work"
# The work is in hand but its row records no limits: drawn before they were
# recorded. It draws at today's settings, which is NOT the same answer as
# "nobody named a work" -- that one had nothing else to draw at.
LIMITS_SOURCE_WORK_UNRECORDED = "work_unrecorded"
LIMITS_SOURCE_SETTINGS = "settings"
# /api/render-svg answers with the picture itself, so this rides in a header.
LIMITS_SOURCE_HEADER = "X-Inku-Limits-Source"


def _work_for_color_snapshot(actor: dict, work_id: str) -> dict:
    """The work whose colors are being asked for.

    Read under the caller's own user id, so a work_id naming someone else's
    work is indistinguishable here from one naming nothing at all: both leave
    `get_items` empty and answer 404. That is the authorization point for this
    key -- there is no second path to a stored snapshot.
    """
    items = _db.get_items(actor["id"], [work_id])
    if not items:
        raise HTTPException(status_code=404, detail="unknown work")
    return items[0]


def _snapshot_render_metadata(item: dict, *, canvas_aspect: str | None = None) -> dict | None:
    """Render metadata built from what the work recorded, not from the catalog.

    Returns None when the row carries no snapshot; the caller then falls to the
    current definition and says so. The catalog id is carried through unchanged
    because it is not only a nameplate: the renderer hashes it into the seed
    that picks each chromatic work color (`_WORK_COLOR_SEED_FIELDS`), so a work
    redrawn under a different id gets a different assignment out of the very
    same map.
    """
    color_map = item.get("render_color_map")
    if not isinstance(color_map, dict) or not color_map:
        return None
    drawn_with = item.get("render_color_catalog_id") or item.get("catalog_id") or DEFAULT_COLOR_CATALOG_ID
    catalog = get_color_catalog(drawn_with)
    metadata = _base_render_metadata(canvas_aspect)
    metadata.update({
        "render_color_catalog_id": str(drawn_with),
        "render_color_catalog_name": str(
            item.get("render_color_catalog_name") or (catalog["name"] if catalog else drawn_with)
        ),
        "render_color_catalog_sub": str(
            item.get("render_color_catalog_sub") or (catalog["sub"] if catalog else "")
        ),
    })
    metadata["render_color_map"] = {str(key): str(value) for key, value in color_map.items()}
    return metadata


def _color_render_metadata(
    *,
    work: dict | None,
    catalog_id: str | None,
    canvas_aspect: str | None = None,
) -> tuple[dict, str, str]:
    """The colors this render will use, and where they came from.

    With no work reference this is the path every drawing took before: the id
    picks today's definition, and an id today's build does not know is a 422.
    With one, the work's own snapshot wins and `_resolved_catalog_id` is never
    reached -- which is what lets a retired or since-renamed id still draw.
    """
    if work is not None:
        snapshot = _snapshot_render_metadata(work, canvas_aspect=canvas_aspect)
        if snapshot is not None:
            return snapshot, str(snapshot["render_color_catalog_id"]), COLOR_SOURCE_SNAPSHOT
        # A work with no snapshot falls to the current definition rather than
        # 422: refusing here would leave exactly the works that predate the
        # snapshot unable to be redrawn at all.
        resolved = _resolved_catalog_id(catalog_id) if get_color_catalog(catalog_id) else DEFAULT_COLOR_CATALOG_ID
        return _render_metadata(resolved, canvas_aspect=canvas_aspect), resolved, COLOR_SOURCE_CATALOG
    resolved = _resolved_catalog_id(catalog_id)
    return _render_metadata(resolved, canvas_aspect=canvas_aspect), resolved, COLOR_SOURCE_CATALOG


def _validated_canvas_aspect(value: str | None) -> str:
    if value is None:
        return normalize_canvas_aspect_id(None)
    if value not in canvas_aspect_ids():
        raise HTTPException(status_code=422, detail=f"unsupported canvas aspect: {value}")
    return value


def _validated_canvas_aspect_override(value: str | None) -> str | None:
    if value is None:
        return None
    return _validated_canvas_aspect(value)


def _score_with_canvas(score: Score | dict, canvas_aspect: str) -> Score | dict:
    data = dict(score) if isinstance(score, dict) else score.model_dump(by_alias=True)
    existing = data.get("canvas")
    # A declared ratio (DDL 26) stays with its Score, as a ground does.
    if isinstance(existing, dict) and (
        existing.get("ground") is not None or existing.get("declared_ratio") is not None
    ):
        data["canvas"] = {**existing, "aspect": canvas_aspect}
    else:
        data["canvas"] = canvas_aspect
    return data if isinstance(score, dict) else Score.model_validate(data)


def _add_history_item(
    *,
    actor: dict,
    input_text: str,
    ddl: str | None,
    score: Score | dict,
    svg: str,
    at: int,
    ddl_source_origin: str | None = None,
    interpret_fallback: str | None = None,
    compose_fallback: str | None = None,
    elapsed_ms: int = 0,
    stage1_model: str | None = None,
    stage2_model: str | None = None,
    tokens_in: int | None = None,
    tokens_out: int | None = None,
    catalog_id: str | None = None,
    catalog_mode: str | None = None,
    save_artifacts: bool = True,
    render_metadata: dict | None = None,
    source_text: str | None = None,
    image_provenance: str | None = None,
    image_ddl: dict | None = None,
    display_label: str | None = None,
    batch_line_number: int | None = None,
    batch_run_id: str | None = None,
    lineage_parent_node_id: str | None = None,
    derivation_kind: str | None = None,
    derivation_metadata: dict[str, object] | None = None,
    idempotency_key: str | None = None,
    sketch_text: str | None = None,
    sketch_grain: str | None = None,
    sketch_state: str | None = None,
    coerce_observability: dict | None = None,
    persist_item=None,
) -> dict:
    item_id = str(uuid.uuid4())
    # A compact Score arrives as a dict and is kept exactly as sent.
    score_dict = score if isinstance(score, dict) else score.model_dump(by_alias=True)
    prefix = _output_prefix(actor["id"], item_id, at)
    metadata = dict(render_metadata or {})
    metadata.setdefault("ddl_version", DDL_VERSION)
    metadata.setdefault("ddl_engine_version", DDL_ENGINE_VERSION)
    if not metadata.get("render_hash"):
        metadata.update(
            _render_hash_metadata(
                input_text=input_text,
                ddl=ddl,
                score=score_dict,
                svg=svg,
                catalog_id=catalog_id,
                render_metadata=metadata,
            )
        )
    try:
        item_dict = (persist_item or _db.add_item)({
        "id": item_id,
        "user_id": actor["id"],
        "output_path": str(prefix),
        "input": input_text,
        "ddl": ddl,
        "ddl_source_origin": ddl_source_origin,
        "interpret_fallback": interpret_fallback,
        "compose_fallback": compose_fallback,
        "score": score_dict,
        "svg": svg,
        "at": at,
        "elapsed_ms": elapsed_ms,
        "stage1_model": stage1_model,
        "stage2_model": stage2_model,
        "tokens_in": tokens_in,
        "tokens_out": tokens_out,
"catalog_id": catalog_id,
"catalog_mode": catalog_mode,
"source_text": source_text if source_text is not None else input_text,
"image_provenance": image_provenance,
"image_ddl": image_ddl,
"display_label": display_label,
"batch_line_number": batch_line_number,
"batch_run_id": batch_run_id,
"lineage_parent_node_id": lineage_parent_node_id,
"derivation_kind": derivation_kind,
"derivation_metadata": derivation_metadata or {},
"idempotency_key": idempotency_key,
"sketch_text": sketch_text,
"sketch_grain": sketch_grain,
"sketch_state": sketch_state,
"score_pre_coerce": (coerce_observability or {}).get("score_pre_coerce"),
"coerce_trace_version": (coerce_observability or {}).get("trace_version"),
"coerce_catalog_digest": (coerce_observability or {}).get("catalog_digest"),
"coerce_trace": {
    key: value
    for key, value in (coerce_observability or {}).items()
    if key not in {"score_pre_coerce", "trace_version", "catalog_digest", "catalog_snapshot"}
} if coerce_observability else None,
"coerce_catalog_snapshot": (coerce_observability or {}).get("catalog_snapshot"),
**metadata,
    })
    except ValueError as exc:
        status_code = 404 if str(exc) == "lineage parent not found" else 422
        raise HTTPException(status_code=status_code, detail=str(exc)) from exc
    # The writer may have filled a missing language (or returned an existing
    # idempotent save); do not overwrite it with the request's empty metadata.
    if "instruction_lang_resolved" in item_dict:
        metadata["instruction_lang_resolved"] = item_dict["instruction_lang_resolved"]
    if save_artifacts:
        item_dict.update(metadata)
        item_dict["render_metadata"] = metadata
        _submit_history_artifact_save(item_dict)
    else:
        item_dict.update(metadata)
    # Unconditional, unlike the artifact save above: the listing draws from
    # thumbnails whether or not this installation also keeps files on disk.
    _submit_thumbnail_build(item_dict)
    return item_dict
