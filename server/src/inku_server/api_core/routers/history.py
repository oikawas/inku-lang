"""Endpoints for the history group, moved out of api.py unchanged."""

from __future__ import annotations

from datetime import datetime, timezone
import base64
from copy import deepcopy
import hashlib
import json
import math
import re
import time
from typing import Annotated, Any, Literal
from fastapi import APIRouter, Depends, File, Header, HTTPException, Path, Query, Request, Response, UploadFile
from pydantic import BaseModel, ConfigDict, Field
from ...animation_export import build_animation, build_layer_animation
from ...card_export import build_card
from ...model_settings import catalog_provider_ids
from ...watermark import (
    apply_png_watermark,
    apply_svg_watermark,
    build_png_watermark_chunks,
    context_from_history_row,
    normalize_watermark_settings,
    read_watermark,
)
from ...workpack_export import MAX_PACK, export_workpack_view
from ...workpack_import import import_workpack, plan_workpack, read_workpack
from ...limits import limits_as_dict
from ...sketch import SketchDetail, normalize_sketch_grain, sketch_state_of
from ...description_whitespace import trim_description_whitespace
from ...persistence.work_title import WorkTitleError, normalize_title
from ...error_detail import coded_detail
from ... import db as _db
from ... import thumbs_db as _thumbs_db
from ..common import DESCRIPTION_LOCKED_DETAIL, _unexpected_http_error, _APP_VERSION, _build_number
from ...persistence.description_lock import DESCRIPTION_READING_KINDS
from ...persistence.history import WRITABLE_DERIVATION_KINDS
from ...persistence.schema import LineageNodeRow
from ...persistence.variation_authority import LAWS_RECORD_KEYS
from ..deps import _current_user, _logger, _model_filter, _request_login_bound
from ...persistence.model_filter import ModelFilter
from ..state import _render_capacity
from ..thumbnails import submit_thumbnail_build
from ..rendering import _submit_history_artifact_rebuild
from ..models import HistoryItem, HistoryListResponse, HistoryPostBody
from ..rendering import _COMPACT_SCORE_VERSIONS, _effective_limits, _add_history_item, _output_save_settings, _render_metadata, _render_score_svg, _render_with_metadata, _resolved_catalog_id, _score_canvas_aspect_value, _score_with_canvas, _validated_canvas_aspect_override, _validated_svg_profile


router = APIRouter(dependencies=[Depends(_current_user)])


class HistoryIdsBody(BaseModel):
    ids: list[str] = Field(
        default_factory=list,
        max_length=1000,
        description="Ids of the works to act on. Ids that are not found for the caller are skipped. Empty by default.",
    )


class WorkPackExportBody(BaseModel):
    ids: list[str] = Field(
        ...,
        min_length=1,
        max_length=1000,
        description="Ids of the works to export, from 1 to 1000. Duplicates are removed, keeping the first.",
    )


@router.post("/api/history/export-workpack", summary="Export works as a work pack")
def api_history_export_workpack(body: WorkPackExportBody, actor: dict = Depends(_current_user)) -> Response:
    """Build a work pack from the works named in the body and return it as an attachment.

    The pack holds the works, the lineage nodes and edges they belong to, the
    notes on the works, the colophons on the lineage nodes that the caller may read, and the
    refinements. Returns 404 when any id is not found for the caller or the work is in the trash, and 400 when
    the pack would exceed 256 MiB.
    """
    try:
        payload = export_workpack_view(_db.SessionLocal, actor, body.ids, app_version=_APP_VERSION, build=int(_build_number() or 0))
    except LookupError as error:
        raise HTTPException(status_code=404, detail=str(error)) from error
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    return Response(content=payload, media_type="application/x-ndjson", headers={
        "Content-Disposition": 'attachment; filename="inku-works.inkupack"', "Cache-Control": "no-store"})


class WorkPackPlanResponse(BaseModel):
    works: int = Field(description="Number of works the import would add.")
    skipped: int = Field(description="Number of works in the pack that the import would skip.")
    skipped_trashed: int = Field(description="Number of the skipped works that are in the caller's trash. They are counted in skipped as well.")
    nodes: int = Field(description="Number of lineage nodes the import would add.")
    edges: int = Field(description="Number of lineage edges, the links from a parent node to a child node, that the import would add.")
    annotations: int = Field(description="Number of notes on works that the import would add.")
    colophons: int = Field(description="Number of colophons on lineage nodes that the import would add.")
    refinements: int = Field(description="Number of refinements that the import would add.")
    titles: list[str] = Field(description="The start of the input text of the first five works the import would add, up to 100 characters each.")


class WorkPackImportResponse(BaseModel):
    ids: list[str] = Field(description="Ids of the works the import added.")
    count: int = Field(description="Number of works the import added; the length of ids.")


def _read_uploaded_workpack(file: UploadFile):
    if file.size is not None and file.size > MAX_PACK:
        raise ValueError("Work pack exceeds 256 MiB")
    return read_workpack(file.file)


@router.post("/api/history/import-workpack/plan", response_model=WorkPackPlanResponse, summary="Preview a work pack import")
def api_history_import_workpack_plan(
    file: Annotated[UploadFile, File(description="The work pack to preview.")],
    actor: dict = Depends(_current_user),
) -> dict:
    """Read a work pack and report what importing it would add, without saving anything.

    The file is sent as multipart form data under the field name file. Works whose
    id belongs to another account are counted as added, since the import gives them
    new ids. Returns 422 when the file is larger than 256 MiB, is not a valid work
    pack, or the ids it would be given conflict with existing works.
    """
    try:
        return plan_workpack(_db.SessionLocal, actor["id"], _read_uploaded_workpack(file))
    except ValueError as error:
        raise HTTPException(status_code=422, detail=str(error)) from error


@router.post("/api/history/import-workpack", response_model=WorkPackImportResponse, summary="Import works from a work pack")
def api_history_import_workpack(
    file: Annotated[UploadFile, File(description="The work pack to import.")],
    actor: dict = Depends(_current_user),
) -> dict:
    """Import the works of a work pack that the caller does not have yet, and return their ids.

    Works the caller already has, in the trash too, are skipped, and works whose
    id belongs to another account get new ids. The import is applied in one step:
    all of the pack is saved or none of it is. Thumbnails for the imported works
    are queued after the import. The file is sent as multipart form data under the
    field name file. Returns 422 when the file is larger than 256 MiB, is not a
    valid work pack, the ids it would be given conflict with existing works, or a
    colophon's id is already used on another lineage node.
    """
    try:
        ids, thumbnails = import_workpack(_db.SessionLocal, actor["id"], _read_uploaded_workpack(file))
    except ValueError as error:
        raise HTTPException(status_code=422, detail=str(error)) from error
    for item in thumbnails:
        submit_thumbnail_build(item)
    return {"ids": ids, "count": len(ids)}


class AnimationExportBody(BaseModel):
    ids: list[str] = Field(
        ...,
        min_length=1,
        max_length=100,
        description="Ids of the works to animate, in playing order. One id makes a DDL line animation; several make a sequence. Duplicates are removed, keeping the first.",
    )
    format: Literal["apng", "gif"] = Field(default="apng", description="File format of the animation: apng or gif.")
    pattern: Literal["cut", "crossfade", "fade_white", "slide"] = Field(
        default="cut",
        description="Transition between works in a sequence: cut, crossfade, fade_white or slide. Not used for a single work.",
    )
    hold_seconds: float = Field(
        default=1.0, ge=0.1, le=30.0, description="Seconds each frame is held, from 0.1 to 30."
    )
    resolution: Literal["1k", "4k", "8k"] = Field(
        default="1k", description="Frame height of the animation: 1k is 1080 px, 4k is 2160 px, 8k is 4320 px. Not used when height_px is set."
    )
    height_px: int | None = Field(
        default=None,
        ge=64,
        le=12000,
        description="Height of each frame in pixels, from 64 to 12000. Omit to use the height of the chosen resolution.",
    )
    show_ddl: bool = Field(default=True, description="Show DDL beside a single work's line animation. Not used for a sequence.")
    replay: Literal["restart", "reverse", "once"] = Field(
        default="restart",
        description="How a line animation plays: restart (loop from the start), reverse (loop back and forth) or once (play one time). Not used for a sequence.",
    )


class HistoryStateResponse(BaseModel):
    """The listing's shape, without the listing.

    Three scalars, and every one of them earns its place: `total` catches a work
    appearing or being trashed, `newest_at` catches a new save, and `newest_id`
    separates two saves that landed in the same millisecond.
    """

    total: int = Field(description="Number of works the caller may read, in the live listing.")
    newest_at: int | None = Field(
        default=None,
        description="Save time of the newest work, in milliseconds since the Unix epoch. None when there are no works.",
    )
    newest_id: str | None = Field(
        default=None,
        description="Id of the newest work. None when there are no works.",
    )


class CardExportBody(BaseModel):
    id: str = Field(description="Id of the work to put on the card.")
    # The card takes its shape from the work (2026-11-28). A `layout` that an
    # older client still sends is ignored, as any unknown field is.
    # On by default. A card that carries no mark of where it came from is the
    # honest option to offer, not the one to make people opt into.
    seal: bool = Field(
        default=True,
        description="When true, the card carries a seal that marks where the work came from. Set false to leave the seal off.",
    )
    include_title: bool = Field(
        default=False,
        description="When true, include the work's title above the headnote when present.",
    )
    include_date: bool = Field(
        default=False,
        description="When true, include the day the work was saved (UTC, as YYYY.MM.DD) in the card footer metadata.",
    )
    include_model: bool = Field(
        default=False,
        description="When true, include the model name in the card footer metadata.",
    )
    # The bitmap's height in pixels; absent keeps the card's own size.
    height: int | None = Field(
        default=None,
        ge=256,
        le=4096,
        description="Height of the card's bitmap in pixels, from 256 to 4096. Omit to keep the card's own size (1080 wide, as tall as the work's shape needs).",
    )
    watermark: dict[str, Any] | None = Field(
        default=None,
        description="Optional watermark settings override; omits to use core watermark defaults.",
    )


class SvgExportBody(BaseModel):
    id: str | None = Field(default=None, max_length=128, description="Id of a saved work to export.")
    svg: str | None = Field(default=None, description="Raw SVG document when exporting an unsaved work.")
    profile: str = Field(default="display", description="SVG output profile: display / editable / compat / live.")
    description: str | None = Field(default=None, description="Optional description text to embed in <desc> for display profile.")
    watermark: dict[str, Any] | None = Field(default=None, description="Optional watermark settings override.")


class WatermarkChunksBody(BaseModel):
    id: str | None = Field(default=None, max_length=128, description="Optional saved work id for watermark context.")
    render_hash: str | None = Field(default=None, max_length=128, description="Optional render hash when no saved work id is given.")
    created_at_ms: int | None = Field(
        default=None,
        ge=-62_135_596_800_000,
        le=253_402_300_799_999,
        description="Optional creation timestamp in epoch milliseconds (UTC years 0001 to 9999).",
    )
    export_kind: str = Field(default="png", max_length=40, description="Export kind label (e.g. png, clipboard, contact_sheet).")
    include_software: bool = Field(default=True, description="Whether to include the tEXt Software=inku chunk.")
    watermark: dict[str, Any] | None = Field(default=None, description="Optional watermark settings override.")


class WatermarkReadBody(BaseModel):
    svg: str | None = Field(default=None, description="SVG text to inspect for an inku watermark.")
    png_base64: str | None = Field(default=None, description="Base64-encoded PNG bytes to inspect for an inku watermark.")


class HistoryMarks(BaseModel):
    """A work's marks, the answer of the routes that change one."""

    id: str = Field(description="Id of the work.")
    starred: bool = Field(description="Whether the work is starred.")
    note: str | None = Field(default=None, description="The work's comment, up to 240 characters; absent when it has none.")
    for_revision: bool = Field(description="Whether the work is marked for revision.")
    for_share: bool = Field(description="Whether the work is open to a user group.")
    share_group_id: str | None = Field(default=None, description="The user group the work is open to, kept while the share is off; absent when it has none.")


class HistoryStarBody(BaseModel):
    starred: bool = Field(default=False, description="True to star the work, false to remove the star.")
    note: str | None = Field(
        default=None,
        description="Note for the work. Outer spaces are trimmed and anything past 240 characters is cut off. Leave it out to keep the current note; send an empty string to clear it.",
    )


class HistoryForRevisionBody(BaseModel):
    for_revision: bool = Field(
        default=False,
        description="True to mark the work for revision, false to clear the mark.",
    )


class HistoryTitleBody(BaseModel):
    title: str | None = Field(
        description="The work's title: one line of 1 to 100 characters once the outer spaces are trimmed. An empty or blank string, or null, removes it."
    )


class HistoryTitle(BaseModel):
    """A work's title, the answer of the route that sets it."""

    id: str = Field(description="Id of the work.")
    title: str | None = Field(default=None, description="The work's title; absent when it has none.")


class HistoryForShareBody(BaseModel):
    """Whether a work is open to a user group, and optionally which group."""

    for_share: bool = Field(
        default=False,
        description="True to open the work to a user group, false to close it again.",
    )
    share_group_id: str | None = Field(
        default=None,
        description="Id of the user group to open the work to. Omit to keep the group the work already has, or the owner's group if it has none. Naming a group other than your own needs administrator rights.",
    )


class HistoryAclEntry(BaseModel):
    """One guest on one work's list."""

    subject_type: Literal["user", "org_group"] = Field(
        description="Kind of guest: user for one person, or org_group for a user group."
    )
    subject_id: str = Field(
        ..., min_length=1, max_length=100, description="Id of the guest user or user group."
    )
    permission: Literal["read", "write"] = Field(
        description="What the guest may do with the work: read or write."
    )


class HistoryAclEntryOut(HistoryAclEntry):
    id: str = Field(description="Id of this access entry.")
    history_id: str = Field(description="Id of the work the entry applies to.")
    at: int = Field(description="Time the entry was recorded, in milliseconds since the Unix epoch.")


class HistoryAclBody(BaseModel):
    """The whole list, not a patch.

    Sending the complete list is what makes revoking expressible: a subject the
    caller leaves out loses its access. A patch shape would need a separate
    delete verb, and a client that never learned it would never revoke anything.
    """

    entries: list[HistoryAclEntry] = Field(
        default_factory=list,
        max_length=200,
        description="The complete guest list for the work. An empty list removes every guest.",
    )


@router.get(
    "/api/history",
    response_model=HistoryListResponse,
    response_model_exclude_none=True,
    summary="List history items",
)
def api_history_get(
    offset: int = Query(default=0, ge=0, description="Number of works to skip before the first one returned."),
    limit: int = Query(default=10, ge=1, le=100, description="Maximum number of works to return, from 1 to 100."),
    trashed: bool = Query(default=False, description="When true, list works in the trash instead of the live works."),
    starred: bool = Query(default=False, description="When true, list only starred works."),
    for_revision: bool = Query(default=False, description="When true, list only works marked for revision."),
    for_share: bool = Query(default=False, description="When true, list only works opened to a user group."),
    q: str = Query(default="", max_length=200, description="Text to search the works for, up to 200 characters. Empty applies no text filter."),
    canvas_search: bool = Query(default=False, description="When true, the q text is searched in canvas search mode."),
    anchor_id: str | None = Query(
        default=None,
        max_length=100,
        description="Id of a work to bring into view. When it is found, offset moves to the page that holds it. Ignored when canvas_search is true and q is not empty.",
    ),
    include_svg: bool = Query(
        default=True,
        description="Send each work's whole SVG. Clients that draw from thumbnails send false.",
    ),
    batch_run_id: str | None = Query(default=None, max_length=100, description="When set, list only the caller's works from this batch run."),
    instruction_lang: Literal['ja', 'en'] | None = Query(default=None, description="Filter works by their resolved description language; omitted lists all languages."),
    model_filter: Annotated[ModelFilter | None, Depends(_model_filter)] = None,
    actor: dict = Depends(_current_user),
) -> HistoryListResponse:
    """Return one page of the works the caller may read: their own, those shared with them, and those opened to their user group.

    The filters narrow that set. batch_run_id restricts the result to the
    caller's own works in that batch, excluding works shared by others.

    The works come with their total count, the offset and the limit that were
    used. When anchor_id names a work that is found, the offset is moved to the
    page that holds it. Each work carries svg_bytes, its SVG size in bytes;
    without include_svg, the svg key is sent as an empty string.
    """
    if anchor_id and not (canvas_search and q.strip()):
        position = _db.item_position(
            actor["id"], anchor_id, trashed=trashed, starred=starred,
            for_revision=for_revision, for_share=for_share,
            actor=actor,
            **({"query_text": q} if q else {}),
            **({"batch_run_id": batch_run_id} if batch_run_id is not None else {}),
            **({"model_filter": model_filter} if model_filter is not None else {}),
            **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
        )
        if position is not None:
            offset = (position // limit) * limit
    items, total = _db.list_items(
        actor["id"],
        offset=offset,
        limit=limit,
        trashed=trashed,
        query_text=q,
        starred=starred,
        for_revision=for_revision,
        for_share=for_share,
        include_svg=include_svg,
        actor=actor,
        **({"canvas_search": True} if canvas_search else {}),
        **({"batch_run_id": batch_run_id} if batch_run_id is not None else {}),
        **({"model_filter": model_filter} if model_filter is not None else {}),
        **({"instruction_lang": instruction_lang} if instruction_lang is not None else {}),
    )
    # When the picture is present, count it here. When it is withheld,
    # persistence already measured its UTF-8 byte length in SQLite without
    # materializing the SVG; a client must not mistake the empty transport key
    # for the saved work's size.
    if include_svg:
        items = [{**item, "svg_bytes": len((item.get("svg") or "").encode("utf-8")) } for item in items]
    else:
        # Emptied, not removed. A client that has never heard of this flag still
        # finds the key where it has always been, holding a string; taking the
        # key away would make "no picture asked for" and "old server" the same
        # shape on the wire. Twenty-one works cost 23.5 MB with the pictures and
        # 163 KB without them, measured on the production database.
        items = [{**item, "svg": ""} for item in items]
    return HistoryListResponse(items=items, total=total, offset=offset, limit=limit)


class HistoryModelCount(BaseModel):
    model: str = Field(description="A model as the works recorded it, without surrounding spaces.")
    count: int = Field(description="Number of works whose instruction step or drawing step used this model.")


class HistoryModelsResponse(BaseModel):
    models: list[HistoryModelCount] = Field(
        description="Every model the caller's readable live works used, most works first; equal counts in the order of the model text."
    )
    unrecorded_count: int = Field(description="Number of those works that recorded no model for either step.")


@router.get("/api/history/models", response_model=HistoryModelsResponse, summary="List the models the works used")
def api_history_models(actor: dict = Depends(_current_user)) -> HistoryModelsResponse:
    """Return each model the works the caller may read used, with how many works used it, for the listing's model filter.

    The works are those of the live listing, without the trash; the star, revision
    and share marks do not narrow them. A work whose two steps used two models
    counts once under each.
    """
    counts, unrecorded = _db.history_model_counts(actor["id"], actor=actor)
    return HistoryModelsResponse(
        models=[HistoryModelCount(model=model, count=count) for model, count in counts],
        unrecorded_count=unrecorded,
    )


@router.get("/api/history/state", response_model=HistoryStateResponse, summary="Get the history listing state")
def api_history_state(actor: dict = Depends(_current_user)) -> HistoryStateResponse:
    """Return how many works the listing holds and which is newest, without the works themselves.

    A client can poll this and fetch the listing only when the answer changes.
    `newest_id` tells apart two works saved in the same millisecond, which share
    `newest_at`.
    """
    total, newest_at, newest_id = _db.list_state(actor["id"])
    return HistoryStateResponse(total=total, newest_at=newest_at, newest_id=newest_id)


def _line_animation_request(owner: str, item: dict, show_ddl: bool) -> dict:
    from ...pipeline_runtime import get_service
    from ...pipeline_api import saved_work_parent
    from ...pipeline_candidate import _bytes
    from ...macro_catalog import resolve_new_work_macro_catalog
    from ...color_catalogs import render_color_map_for_catalog

    service = get_service()
    _, work = saved_work_parent(service.store, owner, item["id"])
    config = service.config_for(owner, work)
    if "saved_config" in work:
        catalog = work.get("macro_catalog") or {}
    else:
        catalog = resolve_new_work_macro_catalog(service.binding, config)
        config["definitions"] = catalog["definitions"]
    compiler = deepcopy(config["compiler"])
    score = item.get("score") or {}
    policy = score.get("resource_policy") or {}
    if "saved_config" in work and policy:
        compiler["hard_resource_policy"] = policy["hard_policy"]
        compiler["operational_resource_budget"] = policy["operational_budget"]
    canvas_id = item.get("render_canvas_aspect_id") or "square"
    entry = next((entry for entry in service.binding.canvas_registry["registry"]["formats"] if entry["id"] == canvas_id), None)
    if entry is None:
        raise ValueError("unknown_canvas_format")
    seed = item.get("render_seed")
    if seed is None:
        raise ValueError("saved_render_seed_missing")
    color_id = item.get("render_color_catalog_id") or item.get("catalog_id") or "default"
    colors = item.get("render_color_map") or render_color_map_for_catalog(color_id)
    background = score.get("background", "white")
    palette = json.loads(service.binding.resolve_palette(_bytes({"color_map": colors, "catalog_id": color_id, "render_seed": str(seed), "background": background})))
    if palette.get("error"):
        raise ValueError("saved_palette_unavailable")
    host = compiler["host"]
    host.update(canvas_format_id=canvas_id, resolved_catalog_id=color_id, catalog_mode="saved", background=background, palette=palette)
    if item.get("composition_seed") is not None:
        compiler["composition_seed"] = str(item["composition_seed"])
    compiler.pop("stage15_variation", None)
    manifest = service.manifest
    render = deepcopy(manifest["render"])
    height = render["options"]["canvas"]["height"]
    render["options"].update(canvas={"width": round(height * entry["width_units"] / entry["height_units"]), "height": height},
                             canvas_aspect_id=canvas_id, catalog_id=color_id, resolved_color_map=colors,
                             render_seed=str(seed), composition_seed=compiler["composition_seed"],
                             wild=item.get("render_wild") is True, error_policy=compiler["error_policy"])
    locks = deepcopy(catalog.get("definition_locks", []))
    for lock in locks:
        if not lock["digest"].startswith("sha256:"):
            lock["digest"] = "sha256:" + lock["digest"]
    return {"document": {"source": item.get("ddl") or "", "language": item.get("instruction_lang_resolved") or config.get("language") or "ja",
                         "macro_locks": locks, "saijiki": "inku.saijiki.v5"},
            "definitions": config.get("definitions", []), "compiler": compiler, "options": render["options"],
            "clip": render["clip"], "saved_svg": item["svg"], "show_ddl": show_ddl}


@router.post("/api/history/export-animation", summary="Export works as an animation")
def api_history_export_animation(
    body: AnimationExportBody,
    actor: dict = Depends(_current_user),
) -> Response:
    """Build an APNG or GIF animation from the saved SVGs of the works sent.

    One work makes a DDL line animation; several make a sequence joined by the
    chosen transition. The file is returned as an attachment. Single-work
    responses include X-Inku-Matches-Saved-Svg and X-Inku-Compile-Outcome.
    Returns 404 when any id is not found for the caller or is in the trash, 409 when a work has no
    saved SVG, 400 when the animation cannot be built from the settings sent, and
    503 when render capacity is full.
    """
    ids = list(dict.fromkeys(body.ids))
    items = _db.get_items(actor["id"], ids)
    if len(items) != len(ids):
        raise HTTPException(status_code=404, detail="one or more history items were not found")
    svgs = [str(item.get("svg") or "") for item in items]
    if any(not svg for svg in svgs):
        raise HTTPException(status_code=409, detail="one or more works have no saved SVG")
    try:
        with _render_capacity(actor["id"]):
            if len(ids) == 1:
                payload, matches, outcome = build_layer_animation(
                    _line_animation_request(actor["id"], items[0], body.show_ddl),
                    output_format=body.format,
                    replay=body.replay,
                    hold_seconds=body.hold_seconds,
                    resolution=body.resolution,
                    height_px=body.height_px,
                )
            else:
                payload = build_animation(
                    svgs,
                    output_format=body.format,
                    pattern=body.pattern,
                    hold_seconds=body.hold_seconds,
                    resolution=body.resolution,
                    height_px=body.height_px,
                )
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    timestamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S")
    extension = "png" if body.format == "apng" else "gif"
    media_type = "image/apng" if body.format == "apng" else "image/gif"
    filename = f"inku-animation-{timestamp}.{extension}"
    return Response(
        content=payload,
        media_type=media_type,
        headers={
            "Content-Disposition": "attachment; filename=\"" + filename + "\"",
            "Cache-Control": "no-store",
            **({"X-Inku-Matches-Saved-Svg": str(matches).lower(), "X-Inku-Compile-Outcome": outcome} if len(ids) == 1 else {}),
        },
    )


# A model reference is "provider:model". The provider ids come from the core
# catalog (built in, retired such as "ovms", and the "chatgpt" sign-in), so a
# provider added there is stripped on the card too. The rest are vendor names
# the card stripped before it read the catalog; kept so those cards do not
# change.
_KNOWN_MODEL_PROVIDERS = catalog_provider_ids() | frozenset(
    {
        "azure",
        "bedrock",
        "cohere",
        "deepseek",
        "fireworks",
        "google",
        "groq",
        "local",
        "mistral",
        "mlx",
        "openrouter",
        "together",
        "vertex",
        "xai",
    }
)


def _card_date_label(raw: Any) -> str:
    if isinstance(raw, (int, float)) and not isinstance(raw, bool):
        if not math.isfinite(raw) or raw <= 0:
            return ""
        secs = raw / 1000.0 if raw > 1e11 else float(raw)
        try:
            dt = datetime.fromtimestamp(secs, tz=timezone.utc)
            return f"{dt.year:04d}.{dt.month:02d}.{dt.day:02d}"
        except (OverflowError, OSError, ValueError):
            return ""
    text = str(raw or "").strip()
    if not text:
        return ""
    try:
        dt = datetime.fromisoformat(text.replace("Z", "+00:00"))
    except ValueError:
        return ""
    if dt.tzinfo is not None:
        dt = dt.astimezone(timezone.utc)
    return f"{dt.year:04d}.{dt.month:02d}.{dt.day:02d}"


def _strip_known_provider(model: str) -> str:
    trimmed = model.strip()
    if ":" in trimmed:
        prefix, suffix = trimmed.split(":", 1)
        if prefix.strip().lower() in _KNOWN_MODEL_PROVIDERS and suffix.strip():
            return suffix.strip()
    return trimmed


def _card_model_label(item: dict[str, Any]) -> str:
    for key in ("stage2_model", "stage1_model"):
        raw = str(item.get(key) or "").strip()
        if not raw:
            continue
        cleaned = _strip_known_provider(raw)
        if cleaned:
            return cleaned
    return ""


@router.post("/api/history/export-card", summary="Export a work as a card")
def api_history_export_card(
    body: CardExportBody,
    actor: dict = Depends(_current_user),
) -> Response:
    """Build a PNG card for one work from its saved SVG.

    The picture keeps the work's own shape, framed on a warm paper plate with a
    band under it for the work's description (the headnote), optional metadata
    (title, date, model), and the inku seal. The PNG is returned as an
    attachment. Returns 404 when
    the work is not found for the caller or is in the trash, 409 when it has no saved SVG, 400 when
    the card cannot be built from the settings sent, and 503 when render capacity
    is full.
    """
    items = _db.get_items(actor["id"], [body.id])
    if not items:
        raise HTTPException(status_code=404, detail="history item not found")
    item = items[0]
    svg = str(item.get("svg") or "")
    if not svg:
        raise HTTPException(status_code=409, detail="this work has no saved SVG")
    card_title = str(item.get("title") or "").strip() if body.include_title else ""
    card_date = _card_date_label(item.get("at")) if body.include_date else ""
    card_model = _card_model_label(item) if body.include_model else ""
    try:
        with _render_capacity(actor["id"]):
            payload = build_card(
                svg,
                # The headnote is the description the author typed (the original text
                # when the work has one, else its input); ja.ts calls the canvas
                # overlay of this same text 詞書.
                headnote=str(item.get("source_text") or item.get("input") or ""),
                seal=body.seal,
                pixel_height=body.height,
                title=card_title,
                date=card_date,
                model=card_model,
            )
            wm_settings = normalize_watermark_settings(body.watermark)
            payload, _, _ = apply_png_watermark(
                payload,
                settings=wm_settings,
                context=context_from_history_row(item, export_kind="card"),
            )
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    timestamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S")
    filename = f"inku-card-{timestamp}.png"
    return Response(
        content=payload,
        media_type="image/png",
        headers={
            "Content-Disposition": "attachment; filename=\"" + filename + "\"",
            "Cache-Control": "no-store",
        },
    )


def _inject_svg_desc(svg: str, description: str) -> str:
    cleaned = re.sub(r"[\x00-\x08\x0b\x0c\x0e-\x1f\ufffe\uffff]", "", description).strip()
    if not cleaned:
        return svg
    escaped = cleaned.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    if re.search(r"<desc\b[^>]*>[\s\S]*?</desc>", svg, flags=re.IGNORECASE):
        return re.sub(
            r"<desc\b[^>]*>[\s\S]*?</desc>",
            lambda _: f"<desc>{escaped}</desc>",
            svg,
            count=1,
            flags=re.IGNORECASE,
        )
    match = re.search(r"<svg\b[^>]*>", svg, flags=re.IGNORECASE)
    if not match:
        return svg
    insert_at = match.end()
    return svg[:insert_at] + f"<desc>{escaped}</desc>" + svg[insert_at:]


@router.post("/api/history/export-svg", summary="Export a work as SVG with core watermark")
def api_history_export_svg(
    body: SvgExportBody,
    actor: dict = Depends(_current_user),
) -> Response:
    """Export a saved or unsaved work's SVG (`image/svg+xml`) with core's electronic watermark applied.

    Requires a signed-in user. Supply either `id` or `svg`, not both. Returns
    400 when neither or both are given or watermark application fails, 404 when
    the work is not found for the caller or is in the trash, 409 when the work has
    no SVG, 422 when profile is not one of the SVG profiles or re-rendering for a
    non-display profile fails, and 500 on unexpected render failure.
    """
    if body.id and body.svg:
        raise HTTPException(status_code=400, detail="provide either id or svg, not both")
    svg_profile = _validated_svg_profile(body.profile)
    item: dict | None = None
    if body.id:
        items = _db.get_items(actor["id"], [body.id])
        if not items:
            raise HTTPException(status_code=404, detail="history item not found")
        item = items[0]
        if svg_profile == "display":
            svg = str(item.get("svg") or "")
        else:
            score = item.get("score") or {}
            try:
                # Each renderer takes the account's render turn itself (replay_for
                # and _render_score_svg both enter _render_capacity), so holding it
                # here as well made the inner call wait on this one (I-776).
                if score.get("version") in _COMPACT_SCORE_VERSIONS:
                    from ...pipeline_runtime import get_service

                    svg = get_service().replay_for(
                        actor["id"],
                        {
                            "score": score,
                            "svg_profile": svg_profile,
                            "catalog_id": item.get("catalog_id") or item.get("render_color_catalog_id"),
                            "render_seed": item.get("render_seed"),
                            "composition_seed": item.get("composition_seed"),
                            "wild": bool(item.get("render_wild")),
                        },
                        item,
                    )["svg"]
                else:
                    svg, _, _, _ = _render_score_svg(
                        score,
                        owner=actor["id"],
                        catalog_id=item.get("catalog_id") or item.get("render_color_catalog_id"),
                        svg_profile=svg_profile,
                        render_seed=item.get("render_seed"),
                        composition_seed=item.get("composition_seed"),
                        wild=bool(item.get("render_wild")),
                        work=item,
                    )
            except HTTPException:
                raise
            except ValueError as e:
                raise HTTPException(status_code=422, detail=str(e)) from e
            except Exception as e:  # noqa: BLE001
                raise _unexpected_http_error("history svg export render", 500) from e
    elif body.svg:
        svg = body.svg
    else:
        raise HTTPException(status_code=400, detail="either id or svg is required")

    if not svg:
        raise HTTPException(status_code=409, detail="this work has no SVG")
    if svg_profile == "display" and body.description:
        svg = _inject_svg_desc(svg, body.description)

    wm_settings = normalize_watermark_settings(body.watermark)
    try:
        svg, applied, _ = apply_svg_watermark(
            svg,
            settings=wm_settings,
            context=context_from_history_row(item, export_kind="svg"),
            allow_visible=True,
        )
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    if wm_settings.get("enabled") and not applied:
        raise HTTPException(status_code=400, detail="invalid SVG document")
    return Response(
        content=svg,
        media_type="image/svg+xml; charset=utf-8",
        headers={
            "Content-Security-Policy": "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:",
            "Cache-Control": "no-store",
        },
    )


@router.post("/api/history/watermark-chunks", summary="Build core PNG watermark chunks")
def api_history_watermark_chunks(
    body: WatermarkChunksBody,
    actor: dict = Depends(_current_user),
) -> dict:
    """Build raw PNG watermark chunks (`iTXt` + optional `tEXt Software`) via core.

    Requires a signed-in user. Returns `{"applied", "chunks_base64", "payload"}`.
    Returns 404 when `id` is given and not found for the caller or is in the
    trash, and 400 when the chunks cannot be built. Watermark settings that are
    unknown or of the wrong type are ignored and the defaults apply.
    """
    item: dict | None = None
    if body.id:
        items = _db.get_items(actor["id"], [body.id])
        if not items:
            raise HTTPException(status_code=404, detail="history item not found")
        item = items[0]
    ctx = context_from_history_row(item, export_kind=body.export_kind)
    if body.render_hash and "render_hash" not in ctx:
        ctx["render_hash"] = body.render_hash
    if body.created_at_ms is not None and "created_at_ms" not in ctx:
        ctx["created_at_ms"] = body.created_at_ms

    wm_settings = normalize_watermark_settings(body.watermark)
    try:
        chunks, applied, payload = build_png_watermark_chunks(
            settings=wm_settings,
            context=ctx,
            include_software=body.include_software,
        )
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    return {
        "applied": applied,
        "chunks_base64": base64.b64encode(chunks).decode("ascii"),
        "payload": payload,
    }


@router.post("/api/history/watermark-read", summary="Read and verify an inku watermark")
def api_history_watermark_read(
    body: WatermarkReadBody,
    actor: dict = Depends(_current_user),
) -> dict:
    """Read and verify an electronic watermark from SVG text or base64 PNG bytes via core.

    Requires a signed-in user. Supply either `svg` or `png_base64`, not both.
    Returns 400 when neither or both are given, `png_base64` is invalid base64,
    or the input cannot be parsed.
    """
    del actor
    if body.svg is not None and body.png_base64 is not None:
        raise HTTPException(status_code=400, detail="provide either svg or png_base64, not both")
    try:
        if body.svg is not None:
            return read_watermark(svg=body.svg)
        if body.png_base64 is not None:
            try:
                raw = base64.b64decode(body.png_base64, validate=True)
            except Exception as error:  # noqa: BLE001
                raise HTTPException(status_code=400, detail="invalid png_base64") from error
            return read_watermark(png=raw)
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    raise HTTPException(status_code=400, detail="either svg or png_base64 is required")


# A year, and immutable: a saved work's SVG never changes, so neither does the
# picture baked from it. `v` exists for the case that is not covered by that --
# a rebuild bakes a work again, and a browser told `immutable` would never ask.
# Clients pass the work's render_hash there, so a rebuilt thumbnail arrives
# under a URL the cache has not seen. The server ignores its value; answering
# 404 for a mismatch would blank the listing for the length of a rebuild.
_THUMB_CACHE_CONTROL = "private, max-age=31536000, immutable"


def _thumb_etag(row: dict) -> str:
    # The source hash identifies the picture; the scale distinguishes the two
    # sizes baked from it. built_at only stands in for works saved before the
    # render hash existed.
    source = row.get("source_render_hash") or f"built-{row.get('built_at')}"
    return _artwork_etag(source, row.get("scale"))


def _artwork_etag(source: str, variant: str | int) -> str:
    # Work packs preserve historical render hashes, including free-form text.
    if not re.fullmatch(r"[a-zA-Z0-9:._-]+", source):
        source = hashlib.sha256(source.encode()).hexdigest()
    return f'"{source}-{variant}"'


@router.get("/api/history/{item_id}/thumb", summary="Get a work's thumbnail")
def api_history_thumb(
    item_id: Annotated[str, Path(description="Id of the work.")],
    request: Request,
    scale: int = Query(default=1, ge=1, le=2, description="Thumbnail size: 1 for the standard size, 2 for the double size."),
    v: str = Query(default="", max_length=100, description="Cache key; the work's render hash. Not read."),
    actor: dict = Depends(_current_user),
) -> Response:
    """The listing's picture of one work, as a PNG.

    Nothing is drawn here. The bytes were baked from the SVG this work has been
    holding since it was saved; if none were, the answer is 404 and the client
    draws the SVG itself. When If-None-Match carries the thumbnail's current ETag,
    the answer is 304.
    """
    # This uses the listing's visibility rule without materializing the work.
    # A thumbnail page asks once per image; loading every SVG and lineage just
    # to answer the permission question made those requests compete with their
    # own PNG transfer.
    if not _db.can_read_history_listing_picture(actor["id"], item_id, actor=actor):
        raise HTTPException(status_code=404, detail="history item not found")
    if request.headers.get("if-none-match"):
        metadata = _thumbs_db.get_thumb_metadata(item_id, scale)
        if metadata is None:
            raise HTTPException(status_code=404, detail="thumbnail not found")
        etag = _thumb_etag(metadata)
        if request.headers["if-none-match"] == etag:
            return Response(status_code=304, headers={"ETag": etag, "Cache-Control": _THUMB_CACHE_CONTROL})
    row = _thumbs_db.get_thumb(item_id, scale)
    if row is None:
        raise HTTPException(status_code=404, detail="thumbnail not found")
    etag = _thumb_etag(row)
    headers = {"ETag": etag, "Cache-Control": _THUMB_CACHE_CONTROL}
    if request.headers.get("if-none-match") == etag:
        return Response(status_code=304, headers=headers)
    return Response(content=row["png"], media_type="image/png", headers=headers)


class CompositionBoxUnit(BaseModel):
    """One chunk of a work's instructions: its title, its thing and where it is drawn."""

    title: str = Field(description="The chunk's title, as its title line or the composition record names it.")
    thing: int | None = Field(description="The number of the composition record's thing this chunk is, or null when none is.")
    lines: list[int] = Field(description="The chunk's zero-based line numbers in the work's instructions, its title line included when it has one.")
    sentences: int = Field(description="How many sentences the chunk has.")
    unplaced: int = Field(description="How many of the chunk's sentences have no numeric place (a plugin word alone).")
    box: list[float] | None = Field(
        description="The union of the placed sentences' boxes as canvas fractions [x0, y0, x1, y1], or null when none is "
                    "placed or the work was fitted onto another paper.",
    )
    places: dict[str, str] = Field(
        default_factory=dict,
        description="Each of the nine places (golden_ul, golden_ur, golden_ll, golden_lr, third_left, third_right, "
                    "third_top, third_bottom, center) with what moving the chunk there would do: ok, clamped (stops at "
                    "the canvas edge), or the reason it is refused (unchanged, too_large, leaves_canvas, scene_word, "
                    "no_numeric_place, fitted).",
    )


class ChunkPlaceBody(BaseModel):
    """One chunk of a work and the place to move it to."""

    model_config = ConfigDict(extra="forbid")
    chunk: str = Field(min_length=1, max_length=200, description="The chunk's title, as composition-boxes names it.")
    at: Literal["golden_ul", "golden_ur", "golden_ll", "golden_lr", "third_left", "third_right", "third_top",
                "third_bottom", "center"] = Field(description="The place to move the chunk to.")


class ChunkPlaced(BaseModel):
    """What moved: the chunk, its thing, where it was and where it went."""

    title: str = Field(description="The chunk's title.")
    thing: int | None = Field(description="The composition record's thing this chunk is, or null.")
    at: str = Field(description="The place asked for.")
    at_from: str | None = Field(description="The place the chunk's center was at (within 0.02), or null.")
    from_: list[float] = Field(alias="from", description="The chunk's center before, as canvas fractions [x, y].")
    to: list[float] = Field(description="The chunk's center after, as canvas fractions [x, y].")
    clamped: bool = Field(description="Whether the chunk stopped short of the place to stay on the canvas.")

    model_config = ConfigDict(populate_by_name=True)


class ChunkPlaceResponse(BaseModel):
    """The child instructions with one chunk moved; nothing is drawn or saved."""

    ddl: str = Field(description="The child's instructions, titled, with only the chunk's numbers changed.")
    place: ChunkPlaced = Field(description="What moved.")


class CompositionBoxesResponse(BaseModel):
    """A work's chunks, tied to its composition record's things and to the picture."""

    units: list[CompositionBoxUnit] = Field(description="The chunks in the order their first sentences come; empty when the instructions have none.")
    free_lines: bool = Field(
        default=False,
        description="Whether the instructions draw free lines: moving one thing may draw them again.",
    )


@router.get(
    "/api/history/{item_id}/composition-boxes",
    response_model=CompositionBoxesResponse,
    summary="Get a work's chunks and their boxes",
)
def api_history_composition_boxes(
    item_id: Annotated[str, Path(description="Id of the work.")], actor: dict = Depends(_current_user)
) -> CompositionBoxesResponse:
    """Return the chunks of one work's instructions with the composition record's thing, the lines and the box of each.

    The work's own composition record titles untitled instructions; a work without one uses the record of the
    ancestor it keeps its composition from (composition_inherited). Returns 404 when the work is not found for
    the caller, and 422 when no configuration can be made to read the work's instructions.
    """
    from ...composition_record import CompositionBoxesRefused, composition_boxes

    item, config, _, inherited_record = _chunk_input(actor, item_id)
    try:
        units, free_lines = composition_boxes(config, item.get("ddl") or "", _own_composition_record(item), inherited_record,
                                              item.get("derivation_kind"), item.get("score"))
    except CompositionBoxesRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    return CompositionBoxesResponse(units=units, free_lines=free_lines)


def _chunk_input(actor: dict, item_id: str) -> tuple[dict, dict, dict | None, dict | None]:
    """A work, the config its instructions are read with, and the composition record that titles them."""
    from ...pipeline_runtime import get_service

    items = _db.get_items(actor["id"], [item_id])
    if not items:
        raise HTTPException(status_code=404, detail="history item not found")
    item = items[0]
    config = get_service().retouch_config(actor["id"], item["id"], item.get("ddl") or "")
    if config is None:
        raise HTTPException(status_code=422, detail="composition boxes cannot be read: binding_unavailable")
    return item, config, *_composition_records(actor, item)


def _composition_records(actor: dict, item: dict) -> tuple[dict | None, dict | None]:
    """The composition that titles a work's instructions, and the ancestor's record when it is an ancestor's."""
    from ...composition_record import composition_of

    composition = composition_of(item)
    inherited = item.get("composition_inherited")
    inherited_record = None
    if composition is None and isinstance(inherited, dict):
        # A child that keeps no record of its own titles its chunks from the
        # ancestor's (step 1d): that ancestor's things, and its line owners,
        # which the core reads only for an untitled DDL with exactly as many
        # lines as the ancestor's; another DDL is left untitled, as before.
        ancestors = _db.get_items_without_svg(actor["id"], [inherited["history_id"]])
        composition = composition_of(ancestors[0]) if ancestors else None
        description = ancestors[0].get("description_ddl") if ancestors else None
        record = description.get("composition") if isinstance(description, dict) else None
        inherited_record = record if isinstance(record, dict) else None
    return composition, inherited_record


def _own_composition_record(item: dict) -> dict | None:
    description = item.get("description_ddl")
    record = description.get("composition") if isinstance(description, dict) else None
    return record if isinstance(record, dict) else None


@router.post(
    "/api/history/{item_id}/chunk-place",
    response_model=ChunkPlaceResponse,
    response_model_by_alias=True,
    summary="Move one chunk of a work to a place",
    responses={422: {"description": "The chunk cannot move there; detail names the reason."}},
)
def api_history_chunk_place(
    item_id: Annotated[str, Path(description="Id of the work.")], body: ChunkPlaceBody, actor: dict = Depends(_current_user)
) -> ChunkPlaceResponse:
    """Return the work's instructions with one chunk moved to one of nine places.

    Only the numbers of the chunk's sentences change, and never its size. Nothing is drawn or saved: the caller
    draws the instructions as a DDL fork of the work and saves the drawn option. Returns 404 when the work is not
    found for the caller, and 422 with the reason when the chunk cannot move there (no_chunk, scene_word,
    no_numeric_place, too_large, leaves_canvas, unchanged, undrawable — a moved sentence the compiler would not
    draw — fitted, paper). When the work's saved conditions cannot be read, the
    detail is a message that ends with binding_unavailable.
    """
    from ...composition_record import CompositionBoxesRefused, chunk_place

    item, config, composition, _ = _chunk_input(actor, item_id)
    try:
        ddl, place = chunk_place(config, item.get("ddl") or "", composition, body.chunk, body.at,
                                 item.get("derivation_kind"), item.get("score"))
    except CompositionBoxesRefused as error:
        raise HTTPException(status_code=422, detail=error.reason) from error
    return ChunkPlaceResponse(ddl=ddl, place=ChunkPlaced.model_validate(place))


GRAB_MOVES_MAX = 32
_GrabLines = Annotated[list[Annotated[int, Field(ge=0, le=100_000)]], Field(min_length=1, max_length=1000)]
# A canvas fraction; the core stops a thing at the canvas edge.
_GrabAmount = Annotated[float, Field(ge=-4, le=4, allow_inf_nan=False)]
_GRAB_LINES = ("The numbers of the instruction lines that move, as units[].alone or units[].together gave them when the "
               "thing was held: from 0, not counting title and blank lines, so they stay the same through the moves.")


class GrabMove(BaseModel):
    """One thing moved by an amount."""

    model_config = ConfigDict(extra="forbid")
    lines: _GrabLines = Field(description=_GRAB_LINES)
    dx: _GrabAmount = Field(description="How far to the right, as a fraction of the canvas width; from -4 to 4.")
    dy: _GrabAmount = Field(description="How far down, as a fraction of the canvas height; from -4 to 4.")


class GrabPlaceMove(BaseModel):
    """One thing moved to one of the nine places."""

    model_config = ConfigDict(extra="forbid")
    lines: _GrabLines = Field(description=_GRAB_LINES)
    at: Literal["golden_ul", "golden_ur", "golden_ll", "golden_lr", "third_left", "third_right", "third_top",
                "third_bottom", "center"] = Field(description="The place to move the thing to.")
    about: _GrabLines = Field(description="The lines whose center goes to the place: the thing's own (units[].alone.lines), "
                                          "also when others move with it.")


class GrabLayersRequest(BaseModel):
    """Ask for the picture in three parts, split at the held thing."""

    model_config = ConfigDict(extra="forbid")
    layers: list[Annotated[int, Field(ge=0, le=100_000)]] = Field(
        min_length=1, max_length=10_000,
        description="The held thing's instruction numbers (units[].alone.instructions or units[].together.instructions). A number the saved Score does not have is refused with 422 (grab_refused, invalid_layers).",
    )


class GrabBody(BaseModel):
    """The moves made so far, and what to answer beside the things."""

    model_config = ConfigDict(extra="forbid")
    moves: list[GrabMove | GrabPlaceMove] = Field(
        default_factory=list, max_length=GRAB_MOVES_MAX,
        description="The moves in the order they were made, made again from the saved work; up to 32. Only the last may "
                    "name a place instead of an amount. Empty by default: the saved picture.",
    )
    point: tuple[Annotated[float, Field(ge=-1, le=2, allow_inf_nan=False)],
                 Annotated[float, Field(ge=-1, le=2, allow_inf_nan=False)]] | None = Field(
        default=None, description="A point of the picture after the moves, as canvas fractions [x, y]: picked names the thing there.")
    reach: float | None = Field(
        default=None, ge=0, le=1, allow_inf_nan=False,
        description="How far from the point a thing is still picked, as a fraction of the canvas's shorter side. 0 when omitted: only what is exactly under the point.")
    draw: Literal["whole"] | GrabLayersRequest | None = Field(
        default=None, description='The picture to draw after the moves: "whole" for one SVG, {"layers": [...]} for three. None by default.')


class GrabSaveBody(BaseModel):
    """The moves to save."""

    model_config = ConfigDict(extra="forbid")
    moves: list[GrabMove] = Field(min_length=1, max_length=GRAB_MOVES_MAX,
                                  description="The moves in the order they were made, as /grab answered them; 1 to 32.")


class GrabPiece(BaseModel):
    """What moves with one hold, and how far it can go."""

    lines: list[int] = Field(description="The line numbers to send as a move's lines.")
    instructions: list[int] = Field(description="The numbers of the drawn instructions to send as draw.layers.")
    box: list[float] = Field(description="Its box as canvas fractions [x0, y0, x1, y1].")
    dx: list[float] = Field(description="How far it can go to the left and to the right, [least, most].")
    dy: list[float] = Field(description="How far it can go up and down, [least, most].")


class GrabUnit(BaseModel):
    """One thing of the picture."""

    id: int = Field(description="Its number; picked names it. It stays the same through the moves.")
    title: str | None = Field(description="Its name, or null when the instructions give none.")
    thing: int | None = Field(description="The number of the composition record's thing it is, or null.")
    text: str = Field(description="Its first sentence.")
    alone: GrabPiece | None = Field(description="The thing by itself, or null when it cannot be held.")
    together: GrabPiece | None = Field(description="The thing with those that touch it; the same as alone when none does, and null when alone is null.")
    reason: str | None = Field(description="Why it cannot be held (background, not_drawn, scene_word, ...), or null.")


class GrabLayers(BaseModel):
    """The picture in three parts, in the order they are painted. A part that draws nothing is null."""

    below: str | None = Field(description="The SVG of what is painted below the held thing, the background included.")
    held: str | None = Field(description="The SVG of the held thing, without a background.")
    above: str | None = Field(description="The SVG of what is painted above it, without a background.")


class GrabResponse(BaseModel):
    """The picture after the moves; nothing is saved."""

    moves: list[GrabMove] = Field(description="The moves as they were made: each stopped at the canvas edge, and a place turned "
                                              "into its amount. Send these the next time.")
    units: list[GrabUnit] = Field(description="The things after the moves, in the order of the instructions.")
    picked: int | None = Field(description="The id of the thing at the point, or null.")
    layers: GrabLayers | None = Field(description="The three parts, when draw asked for them.")
    svg: str | None = Field(description="The whole picture, when draw asked for it. A save of the same moves keeps this SVG.")


_GRAB_REFUSALS: dict[int | str, dict] = {
    404: {"description": "The work is not found among the caller's own."},
    422: {"description": "The work or a move is refused (detail.code grab_refused; detail.reason names why and detail.move "
                         "which move), the picture exceeds the SVG limit (generated_svg_too_large), or the body is invalid."},
    500: {"description": "The server failed to draw it; detail.code names the fault."},
    503: {"description": "Render capacity is full (render_capacity_full, with Retry-After), or this server cannot draw it."},
}


_GRAB_DRAWN_WITH = ("draw_route", "sketch_requested", "composition_requested", "kotei_requested")


def _grab_work(actor: dict, item_id: str) -> tuple[dict, Any, Any, dict]:
    """The caller's own work with what the core reads beside it: `(work, facts, linked, drawn_with)`.

    The work's SVG is not read. `drawn_with` is the drawing settings a listed
    work tells only inside its draw_options.

    A reader of someone else's work -- an administrator, a leader, a guest --
    cannot move its things: the child would be theirs, made of a saved context
    that is not.
    """
    from ...persistence.schema import HistoryRow
    from ...persistence.variation_authority import VariationAuthorityAdapterError
    from ...pipeline_runtime import get_service
    from ...work_grab import GrabFacts, GrabRefused

    with _db.SessionLocal() as session:
        row = session.query(HistoryRow.user_id, HistoryRow.trashed, *(
            getattr(HistoryRow, name) for name in _GRAB_DRAWN_WITH)).filter(HistoryRow.id == item_id).first()
    if row is None or row.user_id != actor["id"]:
        raise HTTPException(status_code=404, detail="history item not found")
    if row.trashed:
        raise GrabRefused("trashed", "the work is in the trash")
    items = _db.get_items_without_svg(actor["id"], [item_id])
    if not items:
        raise HTTPException(status_code=404, detail="history item not found")
    item = items[0]
    if not (item.get("ddl") or "").strip():
        raise GrabRefused("no_ddl", "the work has no instructions")
    if (item.get("score") or {}).get("version") not in _COMPACT_SCORE_VERSIONS:
        raise GrabRefused("old_score", "the work's Score is older than 0.10")
    if item.get("render_seed") is None:
        raise GrabRefused("no_seed", "the work has no recorded render seed")
    service = get_service()
    try:
        linked = service.store.read_linked_history(actor["id"], item_id, include_svg=False)
    except VariationAuthorityAdapterError as error:
        raise GrabRefused("linked_history_context_unavailable") from error
    config = linked.saved_config if linked is not None else service.retouch_config(actor["id"], item_id, item["ddl"])
    if config is None:
        raise GrabRefused("binding_unavailable")
    _, inherited_record = _composition_records(actor, item)
    facts = GrabFacts(config, _own_composition_record(item), inherited_record, item.get("derivation_kind"))
    return item, facts, linked, {name: getattr(row, name) for name in _GRAB_DRAWN_WITH}


# What the server failed at, whatever the work is.
_GRAB_SERVER_FAULTS = frozenset({"invalid_render_boundary", "binding_saved_performance_unavailable", "internal_invariant"})


def _grab_not_drawn(error: Exception) -> HTTPException:
    """A drawing refused for what the work is, or failed for what the server is."""
    from ...work_grab import GrabRefused

    code = str(error)
    if code in _GRAB_SERVER_FAULTS:
        _logger.error("grab drawing failed: %s", code)
        return HTTPException(status_code=500, detail=coded_detail(code, "the server could not draw the picture"))
    return HTTPException(status_code=422, detail=GrabRefused(code).detail)


def _grab_render_input(actor: dict, item: dict, linked, request: dict):
    """What the moved picture is drawn from."""
    from ...pipeline_runtime import get_service

    return get_service().saved_render_input_for(
        actor["id"], request, item, item["render_seed"], lambda: linked.usable_context_bytes)


@router.post(
    "/api/history/{item_id}/grab",
    response_model=GrabResponse,
    summary="Move things of a work's picture by hand",
    responses=_GRAB_REFUSALS,
)
def api_history_grab(
    item_id: Annotated[str, Path(description="Id of the work.")], body: GrabBody, actor: dict = Depends(_current_user)
) -> GrabResponse:
    """Return the things of one work's picture after the moves, and the picture when asked. Nothing is saved and no model is asked.

    The server keeps no draft: the caller sends every move each time, and they are made again from the saved
    work. The work must be the caller's own, also for an administrator (404). It is refused with 422
    `grab_refused` when it is in the trash (trashed), has no instructions (no_ddl) or no seed (no_seed), its
    Score is older than 0.10 (old_score), it was fitted onto another paper (fitted), or its saved conditions
    cannot be read; a move when the core refuses it (unchanged, no_numeric_place, undrawable, invalid_request for
    lines the instructions do not have, ...), with the move's zero-based number in `move`.
    A list of moves in which any but the last names a place is refused with 422 too.
    """
    from ...pipeline_candidate import CandidateHostError
    from ...pipeline_runtime import get_service
    from ...work_grab import GrabRefused, grab_map, moved_scene, render_request

    if any(isinstance(move, GrabPlaceMove) for move in body.moves[:-1]):
        raise HTTPException(status_code=422, detail="only the last move may name a place")
    service = get_service()
    try:
        item, facts, linked, _ = _grab_work(actor, item_id)
        scene = moved_scene(facts, item["ddl"], item["score"], [move.model_dump() for move in body.moves])
        request = render_request(item, scene.score)
        built = _grab_render_input(actor, item, linked, request)
        found = grab_map(scene, built.payload, body.point, body.reach)
        layers = svg = None
        if isinstance(body.draw, GrabLayersRequest):
            held = sorted(set(body.draw.layers))
            if held[-1] >= len(scene.score["instructions"]):
                raise GrabRefused("invalid_layers", "the Score has no such instruction")
            layers = service.saved_layers_for(actor["id"], built.payload, held)
        elif body.draw == "whole":
            svg = service.replay_for(actor["id"], request, item, built)["svg"]
    except GrabRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    except CandidateHostError as error:
        raise _grab_not_drawn(error) from error
    return GrabResponse(moves=scene.moves, units=found["units"], picked=found["picked"], layers=layers, svg=svg)


def _grab_saved_before(actor: dict, idempotency_key: str, item: dict, scene) -> HistoryItem | None:
    """The work an earlier save with this key made, or None. Another save's key is refused."""
    from ...persistence.schema import HistoryRow
    from ...work_grab import GrabRefused

    with _db.SessionLocal() as session:
        row = session.query(HistoryRow.id, HistoryRow.trashed).filter(
            HistoryRow.user_id == actor["id"], HistoryRow.idempotency_key == idempotency_key,
        ).first()
    if row is None:
        return None
    if row.trashed:
        raise HTTPException(status_code=422, detail=GrabRefused(
            "saved_trashed", "the work this key saved is in the trash").detail)
    saved = next(iter(_db.get_items(actor["id"], [row.id])), {})
    if (saved.get("lineage_parent_node_id") != item.get("lineage_node_id") or saved.get("derivation_kind") != "layout_change"
            or (saved.get("derivation_metadata") or {}).get("moves") != scene.records or saved.get("ddl") != scene.ddl):
        raise HTTPException(status_code=409, detail=coded_detail(
            "idempotency_conflict", "The idempotency key belongs to a different drawing."))
    return HistoryItem(**saved)


@router.post(
    "/api/history/{item_id}/grab/save",
    response_model=HistoryItem,
    response_model_exclude_none=True,
    summary="Save a work whose things were moved by hand",
    responses={**_GRAB_REFUSALS, 409: {"description": "The Idempotency-Key belongs to a different save (idempotency_conflict)."}},
)
def api_history_grab_save(
    item_id: Annotated[str, Path(description="Id of the work the moves start from.")],
    body: GrabSaveBody,
    idempotency_key: str = Header(
        alias="Idempotency-Key", min_length=1, max_length=200,
        description="Key that makes a repeated save return the work saved earlier instead of saving it again.",
    ),
    actor: dict = Depends(_current_user),
) -> HistoryItem:
    """Save the picture /grab draws after the same moves as a new work, a child of the work, and return it.

    The picture is drawn on the server from the saved work and the moves; the original does not change. The
    child is a `layout_change` whose derivation_metadata keeps the moves, and its instructions hold it
    (description_locked). No model is asked and the drawing is not counted. The row, its lineage and its saved
    conditions are written in one transaction. Refused as /grab is, and with 422 `grab_refused` also when the
    moves come back to the saved picture (unchanged) and when the work this key saved is in the trash
    (saved_trashed). Returns 404 also when the work was permanently deleted while the picture was drawn.
    """
    from ...persistence.variation_authority import VariationAuthorityAdapterError, VariationAuthorityStore
    from ...pipeline_api import laws_records_of
    from ...pipeline_candidate import CandidateHostError
    from ...pipeline_runtime import get_service
    from ...work_grab import GrabRefused, child_authoring, moved_scene, render_request, write_child_authoring

    started = time.monotonic()
    try:
        item, facts, linked, drawn_with = _grab_work(actor, item_id)
        scene = moved_scene(facts, item["ddl"], item["score"], [move.model_dump() for move in body.moves])
        if scene.score == item["score"]:
            raise GrabRefused("unchanged", "nothing moved")
    except GrabRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    saved = _grab_saved_before(actor, idempotency_key, item, scene)
    if saved is not None:
        return saved
    request = render_request(item, scene.score)
    try:
        replayed = get_service().replay_for(actor["id"], request, item, _grab_render_input(actor, item, linked, request))
    except CandidateHostError as error:
        raise _grab_not_drawn(error) from error
    store = VariationAuthorityStore(_db.engine)
    metadata: dict[str, object] = {"moves": scene.records}
    authoring = None
    if linked is not None:
        try:
            authoring = child_authoring(
                store, linked, scene.ddl, canvas_ratio=replayed["render_canvas_aspect_ratio"],
                render=_replayed_render(replayed), diagnostics=_replayed_diagnostics(linked, replayed))
        except VariationAuthorityAdapterError as error:
            raise HTTPException(status_code=422, detail=GrabRefused(
                "linked_history_context_unavailable").detail) from error
    else:
        # A work drawn from its parent without a run has no saved context: its
        # child keeps the laws records on its edge, as any layout change does.
        metadata.update(laws_records_of(store, actor["id"], item_id))

    def persist(row: dict) -> dict:
        with _db.SessionLocal.begin() as session:
            added = _db.add_item(row, session=session, actor=actor)
            if authoring is not None and not added.get("_idempotent_replay"):
                write_child_authoring(session, store, actor["id"], added["id"], linked.variation_id,
                                      item.get("source_text") or item.get("input") or "", authoring, row["at"])
            return added

    catalog_id = replayed["catalog_id"]
    added = _add_history_item(
        actor=actor,
        input_text=item.get("input") or "",
        ddl=scene.ddl,
        score=scene.score,
        svg=replayed["svg"],
        at=_db._now_ms(),
        elapsed_ms=round((time.monotonic() - started) * 1000),
        catalog_id=None if catalog_id == "default" else catalog_id,
        lineage_parent_node_id=item.get("lineage_node_id"),
        derivation_kind="layout_change",
        derivation_metadata=metadata,
        idempotency_key=idempotency_key,
        persist_item=persist,
        **{key: item.get(key) for key in (
            "ddl_source_origin", "source_text", "interpret_fallback", "compose_fallback", "catalog_mode",
            "stage1_model", "stage2_model", "tokens_in", "tokens_out", "sketch_text", "sketch_grain", "sketch_state",
            "display_label",
        )},
        render_metadata={
            **{key: value for key, value in replayed.items() if key not in {"score", "svg", "catalog_id"}},
            **{key: item.get(key) for key in (
                "instruction_lang_requested", "instruction_lang_resolved", "ui_lang", "interpretation_seed")},
            **drawn_with,
        },
    )
    if added.get("_idempotent_replay"):
        # Two saves with one key at once: the first one's work is the answer.
        return _grab_saved_before(actor, idempotency_key, item, scene)
    return HistoryItem(**_db.get_items(actor["id"], [added["id"]])[0])


class CompositionThesesBody(BaseModel):
    """The work whose description the theses are for, and the model that writes them."""

    model_config = ConfigDict(extra="forbid")
    history_id: str = Field(min_length=1, max_length=200, description="Id of the work.")
    model: str = Field(min_length=1, max_length=200, description="The model that writes the theses, as the model "
                                                                  "catalog names it; sent under the work's connection.")


class CompositionThesesResponse(BaseModel):
    """Four theses, each building the work's picture another way; nothing is drawn or saved."""

    theses: list[str] = Field(min_length=4, max_length=4, description="Four theses, different from each other and "
                                                                       "from the work's own.")
    prompt_digest: str = Field(description="The digest of the request whose answer gave them. A drawing with one "
                                           "of them fixed sends it as composition_thesis_prompt_digest.")
    model: str = Field(description="The model that wrote them.")
    current_thesis: str | None = Field(description="The work's thesis the theses differ from, or null.")


@router.post(
    "/api/composition/theses",
    response_model=CompositionThesesResponse,
    summary="Propose four theses for a work's composition",
    dependencies=[Depends(_request_login_bound)],
    responses={
        409: {"description": "The work's description is fixed by its DDL (description_locked), or the send was stopped (stopped): the session signed out, another session of the account signed out while the model was being asked through Sign in with ChatGPT, or the Server is shutting down."},
        422: {"description": "The work is not a read-and-draw work, or the model cannot be used; detail names why."},
        502: {"description": "The model failed or answered twice what the check refused; detail names why."},
    },
)
def api_composition_theses(body: CompositionThesesBody, actor: dict = Depends(_current_user)) -> CompositionThesesResponse:
    """Ask the model for four theses for one work's description.

    The request is built from the description, its reading and the work's thesis, and the answer is checked: four sentences, none empty or longer than 400 characters, different from each other and from the
    work's thesis. A refused answer is asked once more with the problems. One send (two when asked again) counts
    against the work's connection. Returns 404 when the work is not found for the caller.
    """
    from ...composition_theses import propose_theses_http

    items = _db.get_items(actor["id"], [body.history_id])
    if not items:
        raise HTTPException(status_code=404, detail="history item not found")
    if _db.history_description_locked(body.history_id):
        raise HTTPException(status_code=409, detail=DESCRIPTION_LOCKED_DETAIL)
    return CompositionThesesResponse(**propose_theses_http(actor["id"], items[0], body.model))


@router.get("/api/history/{item_id}/svg", summary="Get a work's SVG", responses={500: {"description": "Unexpected server failure"}})
def api_history_svg(
    item_id: Annotated[str, Path(description="Id of the work.")],
    profile: str = Query(default="display", description="SVG output profile: display / editable / compat / live"),
    actor: dict = Depends(_current_user),
    request: Request = None,
) -> Response:
    """Return the SVG of one work in the requested profile.

    The display profile returns the SVG saved with the work. Other profiles are
    drawn again from the work's saved score. Returns 404 when the work is not
    found for the caller, 422 for an unknown profile or an invalid redraw, and 500 for an unexpected failure.
    The display profile answers 304 when If-None-Match carries the work's current ETag.
    """
    svg_profile = _validated_svg_profile(profile)
    if svg_profile == "display" and request is not None and request.headers.get("if-none-match"):
        render_hash = _db.readable_history_render_hash(actor["id"], item_id)
        if render_hash:
            etag = _artwork_etag(render_hash, "display")
            if request.headers["if-none-match"] == etag:
                return Response(status_code=304, headers={"ETag": etag, "Cache-Control": _THUMB_CACHE_CONTROL})
    if svg_profile == "display":
        # The saved SVG and its validator are all the display profile returns.
        item = _db.readable_history_fields(actor["id"], item_id, ("svg", "render_hash"))
        if not item:
            raise HTTPException(status_code=404, detail="history item not found")
        score = {}
    else:
        items = _db.get_items(actor["id"], [item_id])
        if not items:
            raise HTTPException(status_code=404, detail="history item not found")
        item = items[0]
        score = item.get("score") or {}
    if svg_profile == "display":
        svg = item.get("svg") or ""
    elif score.get("version") in _COMPACT_SCORE_VERSIONS:
        # The plain render below cannot carry a compact Score's resource
        # policy, and the core refuses such a Score without one
        # (InvalidCompactPerformance). The shared replay reads the policy,
        # colors, paper and limits off the work itself, as /api/render-svg
        # does, and a refusal reaches the app's handler with its reason.
        from ...pipeline_runtime import get_service

        svg = get_service().replay_for(
            actor["id"],
            {
                "score": score,
                "svg_profile": svg_profile,
                "catalog_id": item.get("catalog_id") or item.get("render_color_catalog_id"),
                "render_seed": item.get("render_seed"),
                "composition_seed": item.get("composition_seed"),
                "wild": bool(item.get("render_wild")),
            },
            item,
        )["svg"]
    else:
        try:
            # The work is already in hand here, so it supplies its own colors:
            # this redraw is the same work, and re-resolving the id would give
            # it today's definition instead of the one it was drawn with.
            svg, _, _, _ = _render_score_svg(
                score,
                owner=actor["id"],
                catalog_id=item.get("catalog_id") or item.get("render_color_catalog_id"),
                svg_profile=svg_profile,
                # Both seeds off the row, not one. `wild` and `composition_seed`
                # were read here and `render_seed` was not, so the marks landed
                # where the saved work put them and every stroke was drawn by a
                # different hand. What separates this export from the saved
                # picture is the engine having moved on (principle 7); a seed
                # left behind put a second difference on top of that one.
                render_seed=item.get("render_seed"),
                composition_seed=item.get("composition_seed"),
                wild=bool(item.get("render_wild")),
                work=item,
            )
        except HTTPException:
            raise
        except ValueError as e:
            raise HTTPException(status_code=422, detail=str(e)) from e
        except Exception as e:  # noqa: BLE001
            raise _unexpected_http_error("history svg render", 500) from e
    headers = {"Content-Security-Policy": "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:"}
    if svg_profile == "display" and item.get("render_hash"):
        headers.update({"ETag": _artwork_etag(item["render_hash"], "display"), "Cache-Control": _THUMB_CACHE_CONTROL})
    return Response(content=svg, media_type="image/svg+xml; charset=utf-8", headers=headers)


@router.get(
    "/api/history/{item_id}/onpu",
    summary="Get a work's Onpu",
    responses={
        200: {"description": "The Onpu JSON (schema inku.onpu.v1).", "content": {"application/json": {}}},
        404: {"description": "The work is not found for the caller."},
        422: {"description": "No Onpu can be made of the work; detail.reason names why "
                             "(score_unreadable, input_budget_exceeded, invalid_onpu_input, ...)."},
        429: {"description": "The caller's Onpu, or four in all, are being made (onpu_busy)."},
        500: {"description": "Unexpected server failure"},
    },
)
def api_history_onpu(item_id: Annotated[str, Path(description="Id of the work.")],
                     actor: dict = Depends(_current_user)) -> Response:
    """Return the Onpu (音譜) of one work: the music the shared core makes from its DDL and Score.

    The Server only makes the Onpu; the client sounds it. The same work answers the same Onpu: it is made
    from the work's Score, its DDL, its performance seed and its drawing's colors and canvas, and a work
    without a performance seed is given none. Nothing is saved. Returns 404 when the work is not found for
    the caller (the rule of the work's SVG), 422 `onpu_unavailable` with the reason when no Onpu can be
    made of it (an unreadable Score, a DDL longer than 100,000 characters or a Score larger than 16 MiB),
    and 429 `onpu_busy` with Retry-After while the caller's previous Onpu, or four in all, are being made.
    Returns 503 binding_onpu_unavailable when this server cannot make Onpu.
    Every answer is `Cache-Control: no-store`.
    """
    from ..onpu import make_onpu

    try:
        answer = make_onpu(actor["id"], item_id)
    except HTTPException as error:
        raise HTTPException(status_code=error.status_code, detail=error.detail,
                            headers={**(error.headers or {}), "Cache-Control": "no-store"}) from None
    return Response(content=answer, media_type="application/json", headers={"Cache-Control": "no-store"})


def _derived_sketch_state(body: HistoryPostBody) -> str:
    """Name the state for a client that saved a drawing without naming one.

    Read off the same two fields the row already carries, through the one
    derivation function, so this writer cannot mean something different by
    "off" than the paint route does.
    """
    prose = (body.sketch_text or "").strip()
    detail = (
        SketchDetail(text=prose, grain=normalize_sketch_grain(body.sketch_grain))
        if prose
        else None
    )
    return sketch_state_of(
        detail,
        requested=False,
        has_description=bool(trim_description_whitespace(body.input or "")),
    )


def _parent_laws_records(owner_id: str, parent_node_id: str) -> dict:
    """The laws records of the owner's work at one lineage node, or none."""
    from ...persistence.variation_authority import VariationAuthorityStore
    from ...pipeline_api import laws_records_of

    with _db.SessionLocal() as session:
        node = session.get(LineageNodeRow, parent_node_id)
        parent_id = node.history_id if node else None
    return laws_records_of(VariationAuthorityStore(_db.engine), owner_id, parent_id) if parent_id else {}


def _replayed_diagnostics(linked, replayed: dict) -> dict:
    """The saved context's diagnostics of a linked work drawn again without a run."""
    diagnostics = dict(linked.pipeline_diagnostics or {
        "upstream_diagnostics": [], "downstream_diagnostics": [],
        "resource_omissions": [], "relation_omissions": [],
    })
    diagnostics.update(render_diagnostics=replayed.get("render_diagnostics"),
                       resource_execution=replayed.get("resource_execution"))
    diagnostics.pop("render_warnings", None)
    if replayed.get("render_warnings"):
        diagnostics["render_warnings"] = replayed["render_warnings"]
    return diagnostics


def _replayed_render(replayed: dict) -> dict:
    """The saved context's canvas and clip of a work drawn again without a run."""
    from ...pipeline_runtime import get_service

    manifest = get_service().manifest["render"]
    height = manifest["options"]["canvas"]["height"]
    return {"canvas": {"width": round(height * replayed["render_canvas_aspect_ratio"]), "height": height},
            "clip": manifest["clip"]}


@router.post("/api/history", response_model=HistoryItem, response_model_exclude_none=True, summary="Save a work to history", responses={500: {"description": "Unexpected server failure"}})
def api_history_post(
    body: HistoryPostBody,
    idempotency_key: str | None = Header(
        default=None,
        alias="Idempotency-Key",
        max_length=200,
        description="Key that makes a repeated save return the work saved earlier instead of saving it again. Omit to save on every call.",
    ),
    actor: dict = Depends(_current_user),
) -> HistoryItem:
    """Save a work into the caller's history and return it.

    The body may carry a score that is checked, coerced and drawn on the server,
    a replay of a saved work, or a child of a lineage node. Returns 404 when a
    named lineage node or parent is not found; 409 when a child that reads the
    description again names a parent whose description is locked, when a replay
    preview has changed, or when a replay's saved source authority is unavailable;
    and 422 when the score, the replay request or what derivation_kind needs is
    invalid. An unexpected rendering failure returns 500.
    """
    if body.lineage_parent_node_id and body.derivation_kind not in WRITABLE_DERIVATION_KINDS:
        raise HTTPException(status_code=422, detail="invalid lineage derivation kind")
    replay_link = None
    # A sender never names a laws record: the Server writes them only on the edges
    # of the children it draws from their parent (color arrangement, support,
    # touches, redraw) and of a layout or catalog change child, and reads them only
    # there (2026-10-20).
    if any(key in body.derivation_metadata for key in LAWS_RECORD_KEYS):
        body = body.model_copy(update={"derivation_metadata": {
            key: value for key, value in body.derivation_metadata.items() if key not in LAWS_RECORD_KEYS}})
    # This copies records at save time; carries_laws_record selects which edges
    # may be read later and therefore is a different set.
    if body.derivation_kind in ("layout_change", "catalog_change") and body.lineage_parent_node_id:
        # "Change the layout" keeps the layers the laws placed, and the screen saves
        # its child as drawn: the child keeps its parent's records, so that the
        # layout can change again. A catalog change draws the parent's Score in
        # another catalog with the same instructions, so its child keeps them for
        # the layout and the laws move (2026-10-21; until then it kept none, and
        # both answered unsupported_sentence on 5173 Build 1303). The core reads
        # each only while the child's instructions still match it (2026-10-20).
        body = body.model_copy(update={"derivation_metadata": {
            **body.derivation_metadata, **_parent_laws_records(actor["id"], body.lineage_parent_node_id)}})
    # A work read again from the description (model or language comparison
    # and the like) cannot descend from a work its DDL holds.
    if (
        body.lineage_parent_node_id
        and body.derivation_kind in DESCRIPTION_READING_KINDS
        and _db.lineage_node_description_locked(body.lineage_parent_node_id)
    ):
        raise HTTPException(status_code=409, detail=DESCRIPTION_LOCKED_DETAIL)
    replay_save = any(value is not None for value in (
        body.replay_work_id, body.replay_render_hash, body.replay_svg_sha256,
    ))
    if not replay_save:
        render_seed = body.render_seed
    if replay_save:
        from .render import _render_authorized_score, _saved_work_replay_request
        from ..rendering import _work_for_color_snapshot

        if not all((body.replay_work_id, body.replay_render_hash, body.replay_svg_sha256)) or body.derivation_kind != "replay":
            raise HTTPException(status_code=422, detail="replay save requires a source work and preview hashes")
        parent = _work_for_color_snapshot(actor, body.replay_work_id)
        if not body.lineage_parent_node_id or body.lineage_parent_node_id != parent.get("lineage_node_id"):
            raise HTTPException(status_code=422, detail="replay parent must match the source work")
        if parent.get("pipeline_variation_id"):
            from ...persistence.schema import VariationAuthorityActionRow
            from ...persistence.variation_authority import VariationAuthorityAdapterError, VariationAuthorityStore

            store = VariationAuthorityStore(_db.engine)
            try:
                linked = store.read_linked_history(actor["id"], parent["id"])
            except VariationAuthorityAdapterError as error:
                raise HTTPException(status_code=409, detail="saved source authority is unavailable") from error
            if linked is None:
                raise HTTPException(status_code=409, detail="managed replay requires the source owner's saved authority")
            with _db.SessionLocal() as session:
                acknowledged = session.query(VariationAuthorityActionRow.action_id).filter(
                    VariationAuthorityActionRow.owner_id == actor["id"],
                    VariationAuthorityActionRow.variation_id == linked.variation_id,
                    VariationAuthorityActionRow.revision == linked.revision,
                    VariationAuthorityActionRow.ddl_digest == linked.ddl_digest,
                ).first()
            if acknowledged is None:
                raise HTTPException(status_code=409, detail="saved source authority is unavailable")
            replay_link = (store, linked)
        replay_request = _saved_work_replay_request(parent)
        provisional_seed = parent.get("render_seed") is None
        replayed = _render_authorized_score(replay_request, actor, parent).model_dump(exclude_none=True, by_alias=True)
        if replayed["render_hash"] != body.replay_render_hash or replayed["svg_sha256"] != body.replay_svg_sha256:
            raise HTTPException(status_code=409, detail="replay preview changed; redraw before saving")
        inherited = {key: parent.get(key) for key in (
            "input", "ddl", "ddl_source_origin", "source_text", "interpret_fallback", "compose_fallback",
            "catalog_mode", "stage1_model", "stage2_model", "instruction_lang_requested",
            "instruction_lang_resolved", "ui_lang", "sketch_text", "sketch_grain", "sketch_state",
            "elapsed_ms", "tokens_in", "tokens_out", "display_label", "batch_line_number", "batch_run_id",
        )}
        inherited.update(input=inherited["input"] or "", count_generation=False)
        body = body.model_copy(update=inherited)
        score, svg, catalog_id = replayed["score"], replayed["svg"], replayed["catalog_id"]
        coerce_observability = None
        render_metadata = {
            **{key: value for key, value in replayed.items() if key not in {"score", "svg", "catalog_id"}},
            **{key: parent.get(key) for key in (
                "instruction_lang_requested", "instruction_lang_resolved", "ui_lang", "interpretation_seed",
            )},
        }
        replay_record = {}
        if replay_link is None:
            # A linked source gives its records through the link below; a work drawn
            # from its parent without a run gives the ones on its own edge.
            from ...persistence.variation_authority import VariationAuthorityStore

            replay_record = VariationAuthorityStore(_db.engine).read_derived_laws_records(actor["id"], parent["id"])
        body = body.model_copy(update={"derivation_metadata": {
            "replay_work_id": parent["id"], "replay_render_hash": replayed["render_hash"],
            "replay_svg_sha256": replayed["svg_sha256"],
            "provisional_render_seed": provisional_seed, **replay_record,
        }})
        if replay_link is not None:
            diagnostics = _replayed_diagnostics(linked, replayed)
    elif body.derivation_kind in ("color_arrangement_change", "ground_change", "tool_change", "canvas_fit"):
        from .render import (
            _render_canvas_fit_for_work, _render_color_arrangement_for_work, _render_ground_variant_for_work,
            _render_tool_variant_for_work,
        )
        from ..rendering import _work_for_color_snapshot

        if body.derivation_kind == "color_arrangement_change":
            index = body.derivation_metadata.get("color_arrangement_index")
            if type(index) is not int or index < 0 or not body.lineage_parent_node_id:
                raise HTTPException(status_code=422, detail="color arrangement requires a parent and valid index")
        elif body.derivation_kind == "canvas_fit":
            paper = body.derivation_metadata.get("to_canvas_aspect")
            if not isinstance(paper, str) or not body.lineage_parent_node_id:
                raise HTTPException(status_code=422, detail="canvas fit requires a parent and a paper")
        elif body.derivation_kind == "ground_change":
            material = body.derivation_metadata.get("ground_material")
            if not isinstance(material, str) or not body.lineage_parent_node_id:
                raise HTTPException(status_code=422, detail="ground change requires a parent and a ground material")
        else:
            tool_mode = body.derivation_metadata.get("tool_mode")
            tools = body.derivation_metadata.get("tools")
            if (tool_mode not in ("uniform", "per_sentence") or not isinstance(tools, dict)
                    or not all(isinstance(key, str) and isinstance(value, str) for key, value in tools.items())
                    or not body.lineage_parent_node_id):
                raise HTTPException(status_code=422, detail="touch change requires a parent, a mode and the tools")
        with _db.SessionLocal() as session:
            node = session.get(LineageNodeRow, body.lineage_parent_node_id)
            parent_id = node.history_id if node else None
        if not parent_id:
            raise HTTPException(status_code=404, detail="unknown work")
        parent = _work_for_color_snapshot(actor, parent_id)
        from ...persistence.variation_authority import VariationAuthorityStore
        from ...pipeline_api import laws_records_of

        # The child is drawn without a run, so nothing links it: it keeps the
        # parent's laws records on its edge, which "change the layout" and the
        # laws move read (2026-10-20).
        laws_records = laws_records_of(VariationAuthorityStore(_db.engine), actor["id"], parent_id)
        if body.derivation_kind == "color_arrangement_change":
            replayed = _render_color_arrangement_for_work(actor, parent, index, laws_records, wild=body.render_wild).model_dump(exclude_none=True, by_alias=True)
        elif body.derivation_kind == "canvas_fit":
            replayed = _render_canvas_fit_for_work(actor, parent, paper, laws_records).model_dump(exclude_none=True, by_alias=True)
        elif body.derivation_kind == "ground_change":
            replayed = _render_ground_variant_for_work(actor, parent, material, laws_records, wild=body.render_wild).model_dump(exclude_none=True, by_alias=True)
        else:
            replayed = _render_tool_variant_for_work(actor, parent, tool_mode, tools, laws_records, wild=body.render_wild).model_dump(exclude_none=True, by_alias=True)
        # Only the parent and the server-derived index decide this child. Sent
        # Score, map, seeds and limits cannot rewrite the work being recolored.
        inherited = {key: parent.get(key) for key in (
            "input", "ddl", "ddl_source_origin", "source_text", "interpret_fallback", "compose_fallback",
            "catalog_mode", "stage1_model", "stage2_model", "instruction_lang_requested",
            "instruction_lang_resolved", "sketch_text", "sketch_grain", "sketch_state",
        )}
        inherited["input"] = inherited["input"] or ""
        if body.derivation_kind in ("ground_change", "tool_change"):
            # The child's instructions name the ground or the tools it is drawn with.
            inherited["ddl"] = replayed["ddl"]
        # The record is the shared core's, rebuilt from the parent (2026-10-17).
        inherited["derivation_metadata"] = replayed["derivation_metadata"]
        body = body.model_copy(update=inherited)
        score = replayed["score"]
        svg = replayed["svg"]
        catalog_id = replayed["catalog_id"]
        coerce_observability = None
        render_metadata = {
            **{key: value for key, value in replayed.items() if key not in {"score", "svg", "catalog_id", "derivation_metadata", "ddl"}},
            **body.model_dump(include={"instruction_lang_requested", "instruction_lang_resolved", "ui_lang"}),
        }
    elif isinstance(body.score, dict) and body.score.get("version") in _COMPACT_SCORE_VERSIONS:
        # A compact Score (0.10 and later, every work the app makes now) is
        # drawn only through the shared replay with its resource policy, as
        # /api/render-score and a saved work's SVG are. The plain render below
        # refuses it with InvalidCompactPerformance, so saving a refinement
        # option of such a work answered 422. It is kept as sent: it is what a
        # later redraw replays, and there is nothing to coerce.
        from ... import pipeline_runtime

        catalog_id = _resolved_catalog_id(body.catalog_id)
        replayed = pipeline_runtime.get_service().replay_for(actor["id"], {
            "score": body.score,
            "catalog_id": catalog_id,
            "canvas_aspect": _validated_canvas_aspect_override(body.canvas_aspect),
            "render_seed": render_seed,
            "composition_seed": body.composition_seed,
            "wild": bool(body.render_wild),
        }, None)
        score = body.score
        svg = replayed["svg"]
        coerce_observability = None
        render_metadata = {
            **{key: value for key, value in replayed.items() if key not in {"score", "svg", "catalog_id"}},
            "instruction_lang_requested": body.instruction_lang_requested,
            "instruction_lang_resolved": body.instruction_lang_resolved,
            "ui_lang": body.ui_lang,
        }
    else:
        # The core validates legacy Scores as sent, without host normalization.
        limits = _effective_limits()
        score = body.score
        coerce_observability = None
        try:
            catalog_id = _resolved_catalog_id(body.catalog_id)
            canvas_aspect = _validated_canvas_aspect_override(body.canvas_aspect)
            if canvas_aspect is not None:
                score = _score_with_canvas(score, canvas_aspect)
            render_metadata = {
                **_render_metadata(catalog_id, canvas_aspect=_score_canvas_aspect_value(score)),
                "instruction_lang_requested": body.instruction_lang_requested,
                "instruction_lang_resolved": body.instruction_lang_resolved,
                "ui_lang": body.ui_lang,
                "render_seed": render_seed,
                "composition_seed": body.composition_seed,
                # What actually governed this work. Without it a per-install setting
                # would make the same description a different work with nothing on
                # the row to say why.
                "render_limits": limits_as_dict(limits),
            }
            svg, render_metadata = _render_with_metadata(score, render_metadata, owner=actor["id"])
        except HTTPException:
            raise
        except ValueError as e:
            raise HTTPException(status_code=422, detail=str(e)) from e
        except Exception as e:  # noqa: BLE001
            raise _unexpected_http_error("history score render", 500) from e
    def persist_managed(item):
        store, linked = replay_link
        with _db.SessionLocal.begin() as session:
            saved = _db.add_item(item, session=session, actor=actor)
            store.link_history(actor["id"], saved["id"], linked.variation_id, linked.revision,
                linked.ddl_digest, snapshot={
                    "variation_id": linked.variation_id, "authority": {"revision": linked.revision},
                    "document": {"source": body.ddl}, "delivery": {"source_digest": linked.ddl_digest},
                    "placement_record": linked.placement_record,
                    "config": linked.saved_config, "completion_ranges": linked.completion_ranges,
                    "laws_layers": linked.laws_layers, "laws_basis": linked.laws_basis,
                }, context={"host_options": linked.host_options, "macro_catalog": linked.macro_catalog},
                pipeline_diagnostics=diagnostics, parent_context=linked.usable_context_bytes, render=_replayed_render(replayed),
                connection=session.connection())
            if body.count_generation and not saved.get("_idempotent_replay"):
                if _db.increment_user_generation_count(actor["id"], session=session) is None:
                    raise HTTPException(status_code=404, detail="user not found")
            return saved

    item_dict = _add_history_item(
        actor=actor,
        input_text=body.input,
        ddl=body.ddl,
        ddl_source_origin=body.ddl_source_origin,
        interpret_fallback=body.interpret_fallback,
        # Taken as the sender wrote it, including "none". Deriving it here is
        # not possible: this route never ran Stage 2, so only the client that
        # holds the paint response knows whether it fell.
        compose_fallback=body.compose_fallback,
        score=score,
        svg=svg,
        at=body.at,
        elapsed_ms=body.elapsed_ms,
        stage1_model=body.stage1_model,
        stage2_model=body.stage2_model,
        tokens_in=body.tokens_in,
        tokens_out=body.tokens_out,
        catalog_id=None if catalog_id == "default" else catalog_id,
        catalog_mode=body.catalog_mode,
        save_artifacts=body.save_artifacts,
        render_metadata=render_metadata,
        source_text=body.source_text,
        image_provenance=body.image_provenance,
        image_ddl=body.image_ddl,
        display_label=body.display_label,
        batch_line_number=body.batch_line_number,
        batch_run_id=body.batch_run_id,
        lineage_parent_node_id=body.lineage_parent_node_id,
        derivation_kind=body.derivation_kind,
        derivation_metadata=body.derivation_metadata,
        idempotency_key=idempotency_key,
        sketch_text=body.sketch_text,
        sketch_grain=body.sketch_grain,
        # The client knows its own path and may name the state (the field is
        # pattern-checked, so an unknown value is already a 422). A client that
        # says nothing still gets a state: leaving NULL here would record every
        # work this endpoint saves as older than the column.
        sketch_state=body.sketch_state or _derived_sketch_state(body),
        coerce_observability=coerce_observability.persistable() if coerce_observability else None,
        persist_item=persist_managed if replay_link is not None else None,
    )
    if replay_link is not None:
        item_dict = _db.get_items(actor["id"], [item_dict["id"]])[0]
    if replay_link is None and body.count_generation and not item_dict.get("_idempotent_replay"):
        if _db.increment_user_generation_count(actor["id"]) is None:
            raise HTTPException(status_code=404, detail="user not found")
    return HistoryItem(**item_dict)


@router.delete("/api/history", summary="Permanently delete all trashed works")
def api_history_delete(
    x_inku_confirm: str | None = Header(
        default=None,
        alias="X-Inku-Confirm",
        description="Must be permanent-delete-trash to confirm emptying the trash. Any other value, or none, is refused with 409.",
    ),
    actor: dict = Depends(_current_user),
) -> dict[str, int | bool]:
    """Permanently delete every work the caller owns that is in the trash.

    Returns the number of works deleted. Returns 409 when the X-Inku-Confirm
    header does not carry the confirmation value.
    """
    if x_inku_confirm != "permanent-delete-trash":
        raise HTTPException(
            status_code=409,
            detail="X-Inku-Confirm: permanent-delete-trash is required",
        )
    count = _db.delete_all_trashed_items(actor["id"])
    return {"ok": True, "count": count}


@router.post("/api/history/trash", summary="Move works to the trash")
def api_history_trash(body: HistoryIdsBody, actor: dict = Depends(_current_user)) -> dict[str, int | bool]:
    """Move the works named in the body to the trash. Only works the caller may change are moved; others are skipped.

    Returns {"ok": true, "count": n}, where n is the number of works moved.
    """
    count = _db.trash_items(actor["id"], body.ids)
    return {"ok": True, "count": count}


@router.post("/api/history/restore", summary="Restore works from the trash")
def api_history_restore(body: HistoryIdsBody, actor: dict = Depends(_current_user)) -> dict[str, int | bool]:
    """Move the trashed works named in the body back to history. Only works the caller may change are moved; others are skipped.

    Returns {"ok": true, "count": n}, where n is the number of works restored.
    """
    count = _db.restore_items(actor["id"], body.ids)
    return {"ok": True, "count": count}


@router.patch(
    "/api/history/{item_id}/star",
    response_model=HistoryMarks,
    response_model_exclude_none=True,
    summary="Set the star and note of a work",
)
def api_history_star(
    item_id: Annotated[str, Path(description="Id of the work.")],
    body: HistoryStarBody,
    actor: dict = Depends(_current_user),
) -> HistoryMarks:
    """Set or clear the star of one work and set its note.

    Returns the work's marks. Returns 404 when the work is not found or the
    caller may not write it.
    """
    item = _db.set_item_starred(actor["id"], item_id, body.starred, body.note)
    if not item:
        raise HTTPException(status_code=404, detail="history item not found")
    return HistoryMarks(**item)


@router.patch(
    "/api/history/{item_id}/for-revision",
    response_model=HistoryMarks,
    response_model_exclude_none=True,
    summary="Set the for-revision mark of a work",
)
def api_history_for_revision(
    item_id: Annotated[str, Path(description="Id of the work.")], body: HistoryForRevisionBody, actor: dict = Depends(_current_user)
) -> HistoryMarks:
    """Mark or unmark one work for revision.

    Returns the work's marks. Returns 404 when the work is not found or the caller may not write it.
    """
    item = _db.set_item_for_revision(actor["id"], item_id, body.for_revision)
    if not item:
        raise HTTPException(status_code=404, detail="history item not found")
    return HistoryMarks(**item)


@router.patch(
    "/api/history/{item_id}/title",
    response_model=HistoryTitle,
    response_model_exclude_none=True,
    summary="Set the title of a work",
)
def api_history_title(
    item_id: Annotated[str, Path(description="Id of the work.")], body: HistoryTitleBody, actor: dict = Depends(_current_user)
) -> HistoryTitle:
    """Set or remove one work's title.

    Returns the work's title. Returns 422 with `title_too_long` or
    `title_control_character` when the rule refuses the title, and 404 when
    the work is not found or the caller may not write it.
    """
    try:
        title = normalize_title(body.title)
    except WorkTitleError as exc:
        raise HTTPException(status_code=422, detail=f"title_{exc.code}") from exc
    item = _db.set_item_title(actor["id"], item_id, title)
    if not item:
        raise HTTPException(status_code=404, detail="history item not found")
    return HistoryTitle(**item)


@router.patch(
    "/api/history/{item_id}/for-share",
    response_model=HistoryMarks,
    response_model_exclude_none=True,
    summary="Set the share state of a work",
)
def api_history_for_share(
    item_id: Annotated[str, Path(description="Id of the work.")], body: HistoryForShareBody, actor: dict = Depends(_current_user)
) -> HistoryMarks:
    """Open one work to a user group, or close it again.

    Returns the work's marks. Returns 404 when the work is not found or the
    caller may not change it, 403 when the caller names a user group other
    than their own without administrator rights, and 400 when the share
    parameters are invalid.
    """
    try:
        item = _db.set_item_for_share(actor["id"], item_id, body.for_share, body.share_group_id)
    except PermissionError as error:
        raise HTTPException(status_code=403, detail=str(error)) from error
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    if not item:
        raise HTTPException(status_code=404, detail="history item not found")
    return HistoryMarks(**item)


@router.get("/api/history/{item_id}/acl", response_model=list[HistoryAclEntryOut], summary="List the guests of a work")
def api_history_acl_get(item_id: Annotated[str, Path(description="Id of the work.")], actor: dict = Depends(_current_user)) -> list[HistoryAclEntryOut]:
    """List the guest entries on one work.

    Returns 404 when the work is not found, or when the caller is neither its owner nor an administrator.
    """
    entries = _db.list_history_acl(actor["id"], item_id)
    if entries is None:
        # 404 rather than 403 throughout: telling a caller who may not see a work
        # that it exists is itself a disclosure.
        raise HTTPException(status_code=404, detail="history item not found")
    return [HistoryAclEntryOut(**entry) for entry in entries]


@router.put("/api/history/{item_id}/acl", response_model=list[HistoryAclEntryOut], summary="Replace the guest list of a work")
def api_history_acl_put(
    item_id: Annotated[str, Path(description="Id of the work.")], body: HistoryAclBody, actor: dict = Depends(_current_user)
) -> list[HistoryAclEntryOut]:
    """Replace the whole guest list of one work with the entries sent.

    A subject left out of the list loses its access. Returns the new list.
    Returns 404 when the work is not found, or when the caller is neither its owner nor an administrator.
    When one subject is named twice, the last entry wins.
    """
    try:
        entries = _db.replace_history_acl(actor["id"], item_id, [e.model_dump() for e in body.entries])
    except ValueError as error:
        raise HTTPException(status_code=400, detail=str(error)) from error
    if entries is None:
        raise HTTPException(status_code=404, detail="history item not found")
    return [HistoryAclEntryOut(**entry) for entry in entries]


# Bound each background job; a client with more works asks again.
_REBUILD_OUTPUT_FILES_MAX = 50


@router.post("/api/history/rebuild-output-files", summary="Rebuild output files for works")
def api_history_rebuild_output_files(body: HistoryIdsBody, actor: dict = Depends(_current_user)) -> dict[str, int | bool]:
    """Queue writing the output files again for the works named in the body.

    Accepts at most 50 ids per request. Returns {"ok": true, "count": n}, where n
    is the number of works queued, not a completion count. Ids that are not found for
    the caller or are in the trash are skipped. Returns 409 when output
    file saving is switched off, 422 for more than 50 ids, and 503 when the
    output save queue cannot accept the request.
    """
    # Saving files is the administrator's switch; this route used to write them
    # with the switch off.
    if not _output_save_settings()["enabled"]:
        raise HTTPException(status_code=409, detail="output file saving is disabled")
    if len(body.ids) > _REBUILD_OUTPUT_FILES_MAX:
        raise HTTPException(status_code=422, detail=f"at most {_REBUILD_OUTPUT_FILES_MAX} works per request")
    items = _db.get_items(actor["id"], body.ids)
    if items and not _submit_history_artifact_rebuild(items):
        raise HTTPException(status_code=503, detail="output save queue is full", headers={"Retry-After": "1"})
    return {"ok": True, "count": len(items)}


@router.post("/api/history/permanent-delete", summary="Permanently delete trashed works")
def api_history_permanent_delete(body: HistoryIdsBody, actor: dict = Depends(_current_user)) -> dict[str, int | bool]:
    """Permanently delete the works named in the body that are in the trash.

    Works outside the trash, or that the caller may not change, are skipped without
    an error. Works made from a deleted work stay, and their lineage keeps an empty
    node in its place.

    Returns {"ok": true, "count": n}, where n is the number of works deleted.
    """
    count = _db.delete_items(actor["id"], body.ids, require_trashed=True)
    return {"ok": True, "count": count}
