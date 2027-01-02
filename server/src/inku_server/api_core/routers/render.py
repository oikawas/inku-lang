"""Current render routes and compatibility request/response contracts."""

from __future__ import annotations

import itertools
import json
import logging
from collections.abc import AsyncIterator, Callable, Iterator
from hashlib import sha256
from typing import Literal

import anyio
from fastapi import APIRouter, Depends, Header, HTTPException, Request, Response
from fastapi.responses import StreamingResponse
from pydantic import BaseModel, Field, computed_field, field_validator

from ... import db as _db
from ...description_whitespace import trim_description_whitespace
from ... import pipeline_compat as _pipeline_compat
from ...pipeline_api import _host_error_status
from ...pipeline_candidate import CandidateHostError
from ...limits import limits_as_dict
import secrets

from ...saved_variants import SavedVariantRefused, ask as _variants
from ...color_catalogs import get_color_catalog, render_color_map_for_catalog
from ...schema import Score
from ..common import DESCRIPTION_LOCKED_DETAIL, _resolve_instruction_lang, _unexpected_http_error
from ..deps import _current_user, _request_login_bound
from ..models import CompositionRanges, JsonSeed, ProviderStageUsage, RecompositionResult
from ..rendering import (
    COLOR_CATALOG_ID_HEADER,
    COLOR_SOURCE_HEADER,
    LIMITS_SOURCE_HEADER,
    _COMPACT_SCORE_VERSIONS,
    _color_render_metadata,
    _limits_for_render,
    _render_hash_metadata,
    _render_score_svg,
    _render_with_metadata,
    _score_canvas_aspect_value,
    _score_with_canvas,
    _validated_canvas_aspect,
    _validated_canvas_aspect_override,
    _work_for_color_snapshot,
)


_logger = logging.getLogger(__name__)

router = APIRouter(dependencies=[Depends(_current_user), Depends(_request_login_bound)])


class DdlExportMigrationRequest(BaseModel):
    ddl: str = Field(max_length=100_000, description="The DDL text of the export to migrate.")
    language: Literal["ja", "en"] = Field(description="Language of the export's document: ja or en.")
    saijiki: Literal["inku.saijiki.v2", "inku.saijiki.v3"] = Field(
        "inku.saijiki.v2",
        description="Saijiki edition used for the migration: inku.saijiki.v2 or inku.saijiki.v3. Omitted means inku.saijiki.v2.",
    )
    plugins: list[dict] = Field(
        default_factory=list,
        max_length=64,
        description="Plugins the export carries, at most 64. Each item is an object with a definition object and an optional note string (omitted means an empty note). The whole list is at most 2,000,000 bytes of JSON. Omitted means none.",
    )


class DdlImportRequest(BaseModel):
    text: str = Field(max_length=4 * 1024 * 1024, description="Raw DDL text or exported DDL JSON (inku.ddl-export.v2) to validate and import, at most 4,194,304 characters.")
    language: Literal["ja", "en"] | None = Field(default=None, description="Preferred DDL language (ja or en). Omitted lets the importer infer from the input.")


@router.post("/api/ddl-export/import", summary="Validate and import a DDL file")
def import_ddl_file(request: DdlImportRequest) -> dict:
    """Validate and import a DDL text or DDL export file (including bundled plugin definitions). Requires a signed-in user. Returns 422 when the input is invalid or cannot be imported."""
    from ...ddl_export import import_ddl
    try:
        return import_ddl(request.text, request.language)
    except ValueError as error:
        raise HTTPException(status_code=422, detail=str(error)) from None


@router.post("/api/ddl-export/migrate-v2", summary="Migrate a Saijiki v2 DDL export")
def migrate_ddl_export(request: DdlExportMigrationRequest) -> dict:
    """Migrate a DDL export and return its new ddl and plugins, the edits that were made (edits) and the words replaced by a near one (approximated_words). Each plugin needs a definition object; its note, when given, must be a string. Requires a signed-in user. Raises 422 when a plugin is invalid, when the plugins are larger than 2,000,000 bytes of JSON, or when the export cannot be migrated."""
    from ...ddl_export import import_ddl

    if any(not isinstance(item.get("definition"), dict) or not isinstance(item.get("note", ""), str)
           for item in request.plugins):
        raise HTTPException(status_code=422, detail="invalid_export_definitions")
    if len(json.dumps(request.plugins, ensure_ascii=False).encode("utf-8")) > 2_000_000:
        raise HTTPException(status_code=422, detail="invalid_export_definitions")
    try:
        answer = import_ddl(json.dumps({"schema": "inku.ddl-export.v2", "ddl": request.ddl,
                                        "language": request.language, "plugins": request.plugins,
                                        "saijiki": request.saijiki}, ensure_ascii=False), request.language)
        return {"ddl": answer["ddl"], "plugins": answer["plugins"], "edits": answer["migrated_edits"],
                "approximated_words": answer["approximated_words"]}
    except (ValueError, KeyError, TypeError) as exc:
        raise HTTPException(status_code=422, detail="saijiki_export_migration_refused") from exc


@router.get("/api/composition/ranges", response_model=CompositionRanges, summary="Get composition ranges")
def composition_ranges() -> CompositionRanges:
    """Return the numeric ranges a recomposition may choose from, with their display words. Reads the core's display table without drawing; the list is empty when the table is not available. Requires a signed-in user and raises no HTTP errors of its own."""
    return _pipeline_compat.composition_ranges()


class DeclaredCanvasRatioRequest(BaseModel):
    source: str = Field(max_length=100_000, description="DDL source to inspect.")
    language: Literal["ja", "en", "auto"] = Field(
        description="The DDL language; auto resolves the source with Japanese as the fallback.")


class DeclaredCanvasRatioValue(BaseModel):
    width_units: int = Field(ge=1, description="Reduced width term.")
    height_units: int = Field(ge=1, description="Reduced height term.")


class DeclaredCanvasRatioResponse(BaseModel):
    declared: DeclaredCanvasRatioValue | None = Field(description="The first declared ratio, or null when absent.")


@router.post("/api/ddl/declared-canvas-ratio", response_model=DeclaredCanvasRatioResponse,
             summary="Read the declared canvas ratio")
def declared_canvas_ratio(body: DeclaredCanvasRatioRequest) -> dict:
    """Read the first canvas ratio declaration in the DDL's language without drawing. Requires a signed-in user."""
    from ...persistence.composition_rules import ask

    language = _resolve_instruction_lang(body.source, body.language)
    return ask({"action": "declared_canvas_ratio", "source": body.source, "language": language})


_LIMITS_FIELD_DESCRIPTION = (
    "Draw under these limits instead of the installation's settings. Missing keys "
    "keep their default, and each value is capped at today's setting -- a request "
    "can only lower a limit, never raise one. Omitted means the work's own "
    "recorded limits (when a work_id is given) or today's settings."
)

class ComposeRequest(BaseModel):
    ddl: str = Field(..., min_length=1, max_length=100_000, description="正規化DDL テキスト")
    batch_run_id: str | None = Field(default=None, max_length=200, description="Identifier of the client batch while drawing this item.")
    batch_line_number: int | None = Field(default=None, ge=1, description="Line number in the client batch.")
    batch_lease: str | None = Field(default=None, max_length=200, description="Lease for the client batch. Needs batch_run_id; without it the request is refused with 422 (batch_id_required).")
    model: str | None = Field(
        default=None,
        description="The drawing model, used for every send of this drawing, also when work_id is given. "
        "Omitted means the saved work's model when work_id is given, else the user's drawing model.",
    )
    description: str | None = Field(default=None, max_length=100_000, description="作者が書いた記述 (省略可)")
    instruction_lang: str = Field(default="auto", description="指示文言語 (auto / ja / en)")
    ui_lang: str | None = Field(default=None, description="UI表示言語")
    color_map: dict[str, str] | None = Field(default=None, description="Deprecated: ignored; catalog_id is resolved server-side")
    catalog_id: str | None = Field(default=None, description="使用するサーバー側色カタログID")
    canvas_aspect: str | None = Field(default=None, description="Canvas aspect plugin selection")
    auto_repair: bool = Field(default=True, description="Deprecated compatibility field; ignored")
    render_seed: int | None = Field(default=None, description="Renderer performance seed for reproducible replay")
    wild: bool = Field(default=False, description="Unleash the stroke performance (removes the amplitude ceiling); recorded and replayed like the seed")
    limits: dict[str, int] | None = Field(
        default=None,
        description=_LIMITS_FIELD_DESCRIPTION + " A managed saved work keeps its locked compiler resource policy.",
    )
    composition_seed: int | None = Field(default=None, description="Composition seed for shared-pipeline layout; omitted means the placement follows the performance seed")
    recompose_mode: Literal["principled", "chance"] | None = Field(
        default=None,
        description="Choose the saved DDL's numeric ranges again; omission keeps the existing rebuild. When the work's placement record is missing or holds nothing that may move, nothing is drawn and the answer holds only recomposition. Otherwise the work is drawn, and recomposition says what moved or why nothing did.",
    )
    fires_on: str | None = Field(
        default=None,
        max_length=200,
        description="Deprecated compatibility field; ignored",
    )
    imported_plugins: list[dict] | None = Field(
        default=None,
        max_length=64,
        description="DDL書き出し(inku.ddl-export.v2)が運ぶプラグイン定義と note。この新しい作品だけで使う",
    )
    # This endpoint does not run a sketch. Supplied text is retained as context
    # beside the description; it does not replace the authored DDL or description.
    sketch_text: str | None = Field(default=None, max_length=100_000, description="保存済みの写生文。記述を置換せず補足する。この入口では写生を呼ばない")
    sketch_grain: str | None = Field(default=None, pattern="^(fine|coarse)$", description="旧写生層の区切り（互換性のため受理するが現行パイプラインでは無視される）")
    work_id: str | None = Field(
        default=None,
        description="Id of the saved work being drawn again; the run forks from it with its saved settings and seeds",
    )
    lineage_parent_node_id: str | None = Field(default=None, description="Accepted for compatibility. /api/compose saves nothing, so no lineage node or edge is written.")
    derivation_kind: str | None = Field(default=None, description="Accepted for compatibility. /api/compose saves nothing, so no kind is recorded.")
    derivation_metadata: dict[str, object] = Field(default_factory=dict, description="Accepted for compatibility. /api/compose saves nothing, so nothing is recorded on a lineage edge. Defaults to an empty object.")


class LayoutUnchanged(BaseModel):
    """The answer to a recompose_mode request that found nothing to choose again. Nothing was drawn."""
    recomposition: RecompositionResult = Field(description="The result of the layout re-choice: outcome is unchanged, moves is empty, and reason is missing_placement_record or no_eligible_placement.")


class ComposeResponse(BaseModel):
    ddl: str = Field(description="The committed instructions (normalized DDL) that were drawn.")
    recomposition: RecompositionResult | None = Field(default=None, description="Result of the layout re-choice when recompose_mode was given. None when no re-choice ran.")
    # The committed pipeline document, also used when this work is saved.
    carriage_warnings: list[str] | None = Field(default=None, description="Warnings from the carriage-contract check. The check only inspects the instructions and does not change the drawing. None when none were recorded.")
    # Score 0.10 is the shared core's opaque delivery document. Compatibility
    # routes must not expand or coerce it through the retired Python model.
    score: dict = Field(description="The drawing score (JSON Score) as an object.")
    svg: str = Field(description="The rendered SVG markup of the drawing.")
    stage2_model: str | None = Field(default=None, description="Name of the model that composed the score (Stage 2). None when not recorded.")
    ddl_version: str | None = Field(default=None, description="Version of the instruction (DDL) format the drawing was written in.")
    ddl_engine_version: str | None = Field(default=None, description="Version of the DDL engine that read the instructions.")
    render_platform: str | None = Field(default=None, description="The device that rendered the drawing: server for this server.")
    render_build_number: str | None = Field(default=None, description="Build number of the app that rendered the drawing, read together with render_platform (each device numbers its builds separately).")
    render_color_profile: dict[str, str] | None = Field(default=None, description="Color profile of the output (sRGB), as an object of profile fields.")
    render_engine_id: str | None = Field(default=None, description="Identifier of the render engine that drew the image.")
    render_engine_version: str | None = Field(default=None, description="Version of the render engine that drew the image.")
    # The limits that governed this work. Present only when the row recorded
    # them; absent means "drawn before they were recorded", not "the defaults".
    render_limits: dict[str, int] | None = Field(default=None, description="The limits that governed this drawing. None when they were not recorded, which means drawn before they were recorded, not the defaults.")
    # Which of the four sources those numbers came from. `render_limits` says
    # what was used, not whether a redraw replayed the work's own ceiling or ran
    # at today's setting -- and the two are different pictures (ledger I-154).
    render_limits_source: str | None = Field(default=None, description="Where render_limits came from: request, work, work_unrecorded, or settings.")
    # What the hard ceiling did, when it fired. The first half applied it with
    # nowhere to say so; a work silently reduced from 900 marks to 400 looked
    # like a work that asked for 400.
    render_limit_notes: list[str] | None = Field(default=None, description="Kept for compatibility. This server writes no notes here, so it is left out of the response.")
    render_hash: str | None = Field(default=None, description="Hash that identifies this render from its inputs and output.")
    render_hash_short: str | None = Field(default=None, description="Short form of render_hash for display.")
    render_color_catalog_id: str | None = Field(default=None, description="Identifier of the color catalog used for the drawing.")
    render_color_catalog_name: str | None = Field(default=None, description="Display name of the color catalog used.")
    render_color_catalog_sub: str | None = Field(default=None, description="Secondary display label of the color catalog used.")
    render_color_map: dict[str, str] | None = Field(default=None, description="Map from color names to hex colors that the drawing used.")
    render_canvas_aspect: str | None = Field(default=None, description="Canvas aspect used for the drawing, as the aspect's identifier.")
    render_canvas_aspect_id: str | None = Field(default=None, description="Identifier of the canvas aspect used.")
    render_canvas_aspect_ratio: float | None = Field(default=None, description="Width-to-height ratio of the canvas aspect used.")
    render_seed: JsonSeed | None = Field(default=None, description="Performance seed that the drawing used, so it can be replayed. Serialized as a string.")
    render_wild: bool | None = Field(default=None, description="Whether the wild stroke performance (no amplitude ceiling) was used.")
    composition_seed: JsonSeed | None = Field(default=None, description="Composition seed that the drawing used. None means the placement followed the performance seed. Serialized as a string.")
    instruction_lang_requested: str | None = Field(default=None, description="Instruction language the request asked for: auto, ja, or en.")
    instruction_lang_resolved: str | None = Field(default=None, description="Instruction language actually used after resolving auto.")
    ui_lang: str | None = Field(default=None, description="Display language of the interface that made the request.")
    elapsed_ms: int = Field(default=0, description="Total time the request took, in milliseconds.")
    tokens_in: int | None = Field(default=None, description="Input tokens the model used. None when no model was called or the count was not recorded.")
    tokens_out: int | None = Field(default=None, description="Output tokens the model produced. None when no model was called or the count was not recorded.")
    retry_count: int = Field(default=0, description="Number of times the composition was retried.")
    retry_reasons: list[str] = Field(default_factory=list, description="Reasons for each composition retry, in order. Empty when there were no retries.")
    fallback_used: bool = Field(default=False, description="Whether the fallback composition was used instead of the model's answer.")
    coerce_relation_input_count: int = Field(default=0, description="Number of relations in the input before coercion.")
    coerce_relation_output_count: int = Field(default=0, description="Number of relations left after coercion.")
    coerce_relation_dropped_count: int = Field(default=0, description="Number of relations dropped during coercion.")
    coerce_relation_drop_rate: float | None = Field(default=None, description="Fraction of relations dropped during coercion. None when there were no relations.")
    coerce_warnings: list[str] = Field(default_factory=list, description="Warnings raised during coercion. Empty when there are none.")
    coerce_branch_counts: dict[str, int] = Field(default_factory=dict, description="Count of coercion results per branch, keyed by branch name.")
    sketch_text: str | None = Field(default=None, description="Sketch from life text that accompanied the drawing, kept as context beside the description.")
    sketch_grain: str | None = Field(default=None, description="Grain of the sketch from life: fine or coarse.")
    # This route saves nothing itself: the client saves what it drew through
    # POST /api/history, so the state has to travel back with the drawing or
    # the row it writes has no record of the layer at all.
    sketch_state: str | None = Field(default=None, description="State of the sketch from life for this drawing, such as off, fine, coarse, fallback, not_needed, or supplemented. The client saves it with the drawing.")
    pipeline_variation_id: str | None = Field(default=None, description="Identifier of the pipeline variation that produced the drawing.")
    pipeline_execution_id: str | None = Field(default=None, description="Identifier of the pipeline execution run for this drawing.")
    pipeline_revision: str | None = Field(default=None, description="Revision of the shared pipeline that produced the drawing.")
    compiler_outcome: str | None = Field(default=None, description="Outcome of the score compiler for this drawing.")
    pipeline_diagnostics: dict[str, object] | None = Field(default=None, description="Diagnostics recorded by the pipeline for this drawing. None when none were recorded.")


class InterpretRequest(BaseModel):
    description: str = Field(..., min_length=1, max_length=100_000, description="作者が書いた記述")
    stage1_input: str | None = Field(default=None, max_length=100_000, description="互換性のため受理するが現行パイプラインでは無視される（description が使われる）")
    sketch: bool = Field(default=False, description="写生層 (Stage 0.5) を通すか")
    sketch_text: str | None = Field(default=None, max_length=100_000, description="既にある写生文。与えられたら 0.5 を呼び直さずこれを使う")
    sketch_grain: str | None = Field(default=None, pattern="^(fine|coarse)$", description="旧写生層の区切り（互換性のため受理するが現行パイプラインでは無視される）")
    model: str | None = Field(
        default=None, description="Stage 1 モデル名 (未指定時は利用者の Stage 1 既定)"
    )
    instruction_lang: str = Field(default="auto", description="指示文言語 (auto / ja / en)")
    ui_lang: str | None = Field(default=None, description="UI表示言語")
    expand_intermediate: bool = Field(default=False, description="Deprecated compatibility field; ignored")

    @field_validator("description")
    @classmethod
    def _validate_description_not_blank(cls, v: str) -> str:
        if not trim_description_whitespace(v):
            raise ValueError("description cannot be blank")
        return v


class PaintRequest(BaseModel):
    description: str = Field(..., min_length=1, max_length=100_000, description="作者が書いた記述")

    @field_validator("description")
    @classmethod
    def _validate_description_not_blank(cls, v: str) -> str:
        if not trim_description_whitespace(v):
            raise ValueError("description cannot be blank")
        return v
    stage1_input: str | None = Field(default=None, max_length=100_000, description="互換性のため受理するが現行パイプラインでは無視される（description が使われる）")
    stage1_model: str | None = Field(default=None, description="Stage 1 モデル名")
    stage2_model: str | None = Field(default=None, description="Stage 2 モデル名")
    instruction_lang: str = Field(default="auto", description="指示文言語 (auto / ja / en)")
    ui_lang: str | None = Field(default=None, description="UI表示言語")
    color_map: dict[str, str] | None = Field(default=None, description="Deprecated: ignored; catalog_id is resolved server-side")
    canvas_aspect: str | None = Field(default=None, description="Canvas aspect plugin selection")
    save_history: bool = Field(default=False, description="描画結果を履歴に保存するか")
    save_artifacts: bool | None = Field(default=None, description="SVG/JSON/PNG などの副産物ファイルを保存するか")
    count_generation: bool = Field(default=True, description="完了した描画をユーザーの累積生成数に加算するか")
    history_input: str | None = Field(default=None, description="履歴に表示するユーザー記述")
    history_at: int | None = Field(default=None, description="履歴保存時刻")
    history_source_text: str | None = Field(default=None, description="作者が書いたラベルなしの履歴本文")
    history_display_label: str | None = Field(default=None, description="バッチ番号やdemoなどの表示ラベル")
    auto_title: bool = Field(default=False, description="True to give a new work a title written from its description before it is drawn (the author's setting auto_title). Ignored for a drawing with a lineage parent, which takes its parent's title.")
    batch_line_number: int | None = Field(default=None, description="Line number of this drawing in a batch run, recorded with the history row. None when not part of a batch.")
    batch_run_id: str | None = Field(default=None, description="Identifier of the batch run this drawing belongs to. None when not part of a batch.")
    batch_lease: str | None = Field(default=None, max_length=200, description="Lease for the client batch. Needs batch_run_id; without it the request is refused with 422 (batch_id_required).")
    lineage_parent_node_id: str | None = Field(default=None, description="Lineage node id of the work this drawing is derived from. Omitted (None) starts a new lineage. Recorded only when save_history is true.")
    derivation_kind: str | None = Field(default=None, description="How this drawing derives from its parent, recorded on the lineage edge when save_history is true (for example ddl_edit or description_edit). With a lineage parent and no kind given, the server records ddl_edit or description_edit; without a parent, no kind is recorded.")
    derivation_metadata: dict[str, object] = Field(default_factory=dict, description="Extra values stored with the lineage edge for this derivation when save_history is true. Defaults to an empty object.")
    catalog_id: str | None = Field(default=None, description="使用する色カタログID。auto では失敗時の落とし先、random では除外する直前ID")
    catalog_mode: Literal["fixed", "auto", "random"] = Field(default="fixed", description="色カタログの決め方。fixed=catalog_id をそのまま使う / auto=記述を読んでサーバーが選ぶ / random=catalog_id 以外から抽選")
    auto_repair: bool = Field(default=True, description="Deprecated compatibility field; ignored")
    render_seed: int | None = Field(default=None, description="Renderer performance seed for reproducible replay")
    wild: bool = Field(default=False, description="Unleash the stroke performance (removes the amplitude ceiling); recorded and replayed like the seed")
    composition_seed: int | None = Field(default=None, description="Composition seed: it re-salts the intermediate expansion (Stage 1.5) and, from render engine 23, decides where the renderer places the marks; omitted means the placement follows the performance seed")
    # The sketch. Carried per request, the way render_seed is: it is an
    # option of one drawing, not a setting of the user.
    sketch: bool = Field(default=False, description="写生を通すか（場所の広がりと季節・時刻の光を記述の横に補う）。既定は通さない")
    sketch_text: str | None = Field(default=None, max_length=100_000, description="既にある写生文 (作者が直した / 保存済み作品の再演)。与えられたら写生を呼び直さない")
    sketch_grain: str | None = Field(default=None, pattern="^(fine|coarse)$", description="旧写生層の区切り（保存互換のみ。新しい写生では使わない）")
    route: Literal["stages", "read_and_draw"] = Field(
        default="stages",
        description=(
            "How the description is drawn: stages (the default; the description passes through Stage 1, the "
            "composition reading, the laws and the colors) or read_and_draw (it is read from the speaker's eye, "
            "written as DDL and corrected once beside its drawing). With read_and_draw, sketch reads the "
            "description first and sketch_text is the author's edited reading."
        ),
    )
    composition: Literal["off", "on"] | None = Field(
        default=None,
        description=(
            "With read_and_draw only: on decides a composition and laws from the description (and its reading) "
            "before the DDL is written, and writes, measures and corrects the DDL toward them; off or left out "
            "draws read and draw as before. Ignored by stages."
        ),
    )
    placement: Literal["numbers", "words"] | None = Field(
        default=None, description="With read_and_draw, write positions as words with coordinates (default) or numbers alone."
    )
    kotei: Literal["off", "on"] | None = Field(
        default=None,
        description=(
            "With read_and_draw only: on gives the writer three words for how a thing is made (scraped, reserved, "
            "restated) and tells it when to use them; off or left out draws as before. Ignored by stages."
        ),
    )
    limits: dict[str, int] | None = Field(default=None, description=_LIMITS_FIELD_DESCRIPTION)


class PaintResponse(BaseModel):
    description: str = Field(description="The description the drawing was made from.")
    ddl: str = Field(description="The committed instructions (normalized DDL) that were drawn.")
    # The committed pipeline document, also used when this work is saved.
    carriage_warnings: list[str] | None = Field(default=None, description="Warnings from the carriage-contract check. The check only inspects the instructions and does not change the drawing. None when none were recorded.")
    thinking: str | None = Field(default=None, description="Always null. This server does not return the model's reasoning text.")
    score: dict = Field(description="The drawing score (JSON Score) as an object.")
    svg: str = Field(description="The rendered SVG markup of the drawing.")
    stage1_model: str | None = Field(default=None, description="Name of the model that interpreted the description (Stage 1). None when not recorded.")
    stage2_model: str | None = Field(default=None, description="Name of the model that composed the score (Stage 2). None when not recorded.")
    ddl_version: str | None = Field(default=None, description="Version of the instruction (DDL) format the drawing was written in.")
    ddl_engine_version: str | None = Field(default=None, description="Version of the DDL engine that read the instructions.")
    render_platform: str | None = Field(default=None, description="The device that rendered the drawing: server for this server.")
    render_build_number: str | None = Field(default=None, description="Build number of the app that rendered the drawing, read together with render_platform (each device numbers its builds separately).")
    render_color_profile: dict[str, str] | None = Field(default=None, description="Color profile of the output (sRGB), as an object of profile fields.")
    render_engine_id: str | None = Field(default=None, description="Identifier of the render engine that drew the image.")
    render_engine_version: str | None = Field(default=None, description="Version of the render engine that drew the image.")
    render_color_catalog_id: str | None = Field(default=None, description="Identifier of the color catalog used for the drawing.")
    render_color_catalog_name: str | None = Field(default=None, description="Display name of the color catalog used.")
    render_color_catalog_sub: str | None = Field(default=None, description="Secondary display label of the color catalog used.")
    render_color_map: dict[str, str] | None = Field(default=None, description="Map from color names to hex colors that the drawing used.")
    render_canvas_aspect: str | None = Field(default=None, description="Canvas aspect used for the drawing, as the aspect's identifier.")
    render_canvas_aspect_id: str | None = Field(default=None, description="Identifier of the canvas aspect used.")
    render_canvas_aspect_ratio: float | None = Field(default=None, description="Width-to-height ratio of the canvas aspect used.")
    render_seed: JsonSeed | None = Field(default=None, description="Performance seed that the drawing used, so it can be replayed. Serialized as a string.")
    render_wild: bool | None = Field(default=None, description="Whether the wild stroke performance (no amplitude ceiling) was used.")
    composition_seed: JsonSeed | None = Field(default=None, description="Composition seed that the drawing used. None means the placement followed the performance seed. Serialized as a string.")
    instruction_lang_requested: str | None = Field(default=None, description="Instruction language the request asked for: auto, ja, or en.")
    instruction_lang_resolved: str | None = Field(default=None, description="Instruction language actually used after resolving auto.")
    ui_lang: str | None = Field(default=None, description="Display language of the interface that made the request.")
    # The limits that governed this work. Present only when the row recorded
    # them; absent means "drawn before they were recorded", not "the defaults".
    render_limits: dict[str, int] | None = Field(default=None, description="The limits that governed this drawing. None when they were not recorded, which means drawn before they were recorded, not the defaults.")
    # Which of the four sources those numbers came from -- see RenderScoreResponse.
    render_limits_source: str | None = Field(default=None, description="Where render_limits came from: request, work, work_unrecorded, or settings.")
    # What the hard ceiling did, when it fired. The first half applied it with
    # nowhere to say so; a work silently reduced from 900 marks to 400 looked
    # like a work that asked for 400.
    render_limit_notes: list[str] | None = Field(default=None, description="Kept for compatibility. This server writes no notes here, so it is left out of the response.")
    render_hash: str | None = Field(default=None, description="Hash that identifies this render from its inputs and output.")
    render_hash_short: str | None = Field(default=None, description="Short form of render_hash for display.")
    history_id: str | None = Field(default=None, description="Identifier of the history row saved for this drawing. None when the drawing was not saved to history.")
    history_at: int | None = Field(default=None, description="Time the history row was recorded, as a Unix timestamp in milliseconds.")
    description_hash: str | None = Field(default=None, description="Hash of the description the drawing was made from.")
    lineage_node_id: str | None = Field(default=None, description="Lineage node id created for this drawing.")
    lineage_parent_node_id: str | None = Field(default=None, description="Lineage node id of the work this drawing is derived from. None when it starts a new lineage.")
    derivation_kind: str | None = Field(default=None, description="How this drawing derives from its parent, recorded on the lineage edge. None when no kind was recorded.")
    elapsed_stage1_ms: int | None = Field(default=None, description="Time spent on Stage 1 (interpretation, with the sketch and the catalog choice), in milliseconds. A paint sent again with its Idempotency-Key returns the time the work kept when it was drawn. None when the work kept none.")
    elapsed_stage2_ms: int | None = Field(default=None, description="Time spent on Stage 2 (hole completion), in milliseconds. A paint sent again with its Idempotency-Key returns the time the work kept when it was drawn. None when the work kept none.")
    elapsed_total_ms: int = Field(default=0, description="Total time the request took, in milliseconds.")
    tokens_in_stage1: int | None = Field(default=None, description="Input tokens of every send but hole completion (sketch, Stage 1, composition, laws, colors, image, read and draw), cache included. 0 when none was sent. None when no send reported it.")
    tokens_out_stage1: int | None = Field(default=None, description="Output tokens of every send but hole completion, thinking included. 0 when none was sent. None when no send reported it.")
    tokens_in_stage2: int | None = Field(default=None, description="Input tokens of hole completion (Stage 2), cache included. 0 when none was sent. None when no send reported it.")
    tokens_out_stage2: int | None = Field(default=None, description="Output tokens of hole completion (Stage 2), thinking included. 0 when none was sent. None when no send reported it.")
    interpret_fallback_used: bool = Field(default=False, description="Whether the Stage 1 fallback interpretation was used instead of the model's answer.")
    interpret_fallback_reasons: list[str] = Field(default_factory=list, description="Reasons the Stage 1 fallback was used, in order. Empty when it was not used.")
    compose_retry_count: int = Field(default=0, description="Number of times the Stage 2 composition was retried.")
    compose_retry_reasons: list[str] = Field(default_factory=list, description="Reasons for each Stage 2 composition retry, in order. Empty when there were no retries.")
    compose_fallback_used: bool = Field(default=False, description="Whether the Stage 2 fallback composition was used instead of the model's answer.")
    user_generation_count: int | None = Field(default=None, description="The user's cumulative count of completed drawings, after this drawing was counted. None when this drawing was not counted.")
    catalog_id: str | None = Field(default=None, description="Identifier of the color catalog used for the drawing.")
    coerce_relation_input_count: int = Field(default=0, description="Number of relations in the input before coercion.")
    coerce_relation_output_count: int = Field(default=0, description="Number of relations left after coercion.")
    coerce_relation_dropped_count: int = Field(default=0, description="Number of relations dropped during coercion.")
    coerce_relation_drop_rate: float | None = Field(default=None, description="Fraction of relations dropped during coercion. None when there were no relations.")
    coerce_warnings: list[str] = Field(default_factory=list, description="Warnings raised during coercion. Empty when there are none.")
    coerce_branch_counts: dict[str, int] = Field(default_factory=dict, description="Count of coercion results per branch, keyed by branch name.")
    sketch_text: str | None = Field(default=None, description="Sketch from life text that accompanied the drawing, kept as context beside the description.")
    sketch_grain: str | None = Field(default=None, description="Grain of the sketch from life: fine or coarse.")
    sketch_fallback_used: bool = Field(default=False, description="Whether the sketch from life fell back to a default. It says nothing about the other sketch states.")
    # What was written into the history row for this drawing (section 2.3 of the
    # contract). sketch_fallback_used stays: the flag and the column have
    # different readers, and the flag says nothing about the other four states.
    sketch_state: str | None = Field(default=None, description="State of the sketch from life written into the history row, such as off, fine, coarse, fallback, not_needed, or supplemented.")
    pipeline_variation_id: str | None = Field(default=None, description="Identifier of the pipeline variation that produced the drawing.")
    pipeline_execution_id: str | None = Field(default=None, description="Identifier of the pipeline execution run for this drawing.")
    pipeline_revision: str | None = Field(default=None, description="Revision of the shared pipeline that produced the drawing.")
    compiler_outcome: str | None = Field(default=None, description="Outcome of the score compiler for this drawing.")
    pipeline_diagnostics: dict[str, object] | None = Field(default=None, description="Diagnostics recorded by the pipeline for this drawing. None when none were recorded.")
    description_ddl: dict | None = Field(default=None, description="The record of a drawing made by reading its description (route read_and_draw): the reading, its state, the items dropped, each round and the requests that brought no answer to use, with why (`stops`). Metadata only, never image bytes. None for the stages.")
    catalog_reading: dict | None = Field(default=None, description="Light and color reading and selection method when a color catalog was chosen automatically from the description, on either drawing route; otherwise None.")
    provider_usage: dict[str, ProviderStageUsage] | None = Field(default=None, description="The tokens the drawing's sends used, by the stage they are timed under. Only stages that sent appear. None when nothing was sent.")


class RenderSvgRequest(BaseModel):
    score: dict = Field(description="The JSON Score to draw.")
    # The work being redrawn. Its own recorded colors decide this render, so a
    # definition that has since changed, been renamed, or been retired does not
    # silently repaint it. Absent means "a new drawing": catalog_id decides.
    work_id: str | None = Field(default=None, description="Id of the work being redrawn; its recorded colors decide this render")
    limits: dict[str, int] | None = Field(default=None, description=_LIMITS_FIELD_DESCRIPTION + " A Score before version 0.10.0 is drawn without limits; only the source of the ones chosen here is returned, in a header.")
    catalog_id: str | None = Field(default=None, description="Identifier of the server-side color catalog to draw with. None uses the default catalog for a new drawing.")
    canvas_aspect: str | None = Field(default=None, description="Canvas aspect plugin selection, by its identifier. None keeps the paper the work was drawn on when work_id is given; otherwise the score's own canvas.")
    svg_profile: str = Field(default="display", description="SVG output profile: display / editable / compat / live")
    render_seed: int | None = Field(default=None, description="Performance seed for reproducible replay. None draws with a new seed.")
    composition_seed: int | None = Field(default=None, description="Placement seed for arrangements; omitted means the placement follows the performance seed")
    wild: bool = Field(default=False, description="Unleash the stroke performance (removes the amplitude ceiling); recorded and replayed like the seed")


class RenderScoreRequest(BaseModel):
    score: dict = Field(description="The JSON Score to draw.")
    input: str = Field(default="", description="The description the score was made from. It is recorded with the render and used in the render hash.")
    ddl: str | None = Field(default=None, description="The instructions (normalized DDL) the score came from, recorded with the render. None when not available.")
    # Same key, same rule as RenderSvgRequest.
    work_id: str | None = Field(default=None, description="Id of the work being redrawn; its recorded colors decide this render")
    replay_saved_work: bool = Field(default=False, description="Replay the referenced saved work's Score and recorded conditions instead of client conditions. Needs work_id; without it the request is refused with 422.")
    limits: dict[str, int] | None = Field(default=None, description=_LIMITS_FIELD_DESCRIPTION + " A Score before version 0.10.0 is drawn without limits; the ones chosen here are only reported.")
    catalog_id: str | None = Field(default=None, description="Identifier of the server-side color catalog to draw with. None uses the default catalog for a new drawing.")
    canvas_aspect: str | None = Field(default=None, description="Canvas aspect plugin selection, by its identifier. None keeps the score's own canvas.")
    svg_profile: str = Field(default="display", description="SVG output profile: display / editable / compat / live")
    render_seed: int | None = Field(default=None, description="Performance seed for reproducible replay. None draws with a new seed.")
    wild: bool = Field(default=False, description="Unleash the stroke performance (removes the amplitude ceiling); recorded and replayed like the seed")
    composition_seed: int | None = Field(default=None, description="Composition seed for the placement. None means the placement follows the performance seed.")


class RenderScoreResponse(BaseModel):
    score: Score | dict = Field(description="The JSON Score that was drawn, as the renderer accepted it.")
    @computed_field
    @property
    def svg_sha256(self) -> str:
        """Bind a save to the exact preview without changing render identity."""
        return sha256(self.svg.encode("utf-8")).hexdigest()

    render_diagnostics: dict | None = Field(default=None, description="Diagnostics from the render engine. None when none were recorded.")
    # What the core drew around without stopping (an unusable host color); absent when nothing.
    render_warnings: list[dict] | None = Field(default=None, description="Warnings the render continued past, such as an unusable host color that was drawn in its default. None when there are none.")
    resource_execution: dict | None = Field(default=None, description="Record of the resources the render used. None when not recorded.")
    svg: str = Field(description="The rendered SVG markup of the drawing.")
    catalog_id: str = Field(description="Identifier of the color catalog the drawing used.")
    ddl_version: str = Field(description="Version of the instruction (DDL) format the drawing was written in.")
    ddl_engine_version: str = Field(description="Version of the DDL engine that read the instructions.")
    render_platform: str = Field(description="The device that rendered the drawing: server for this server.")
    render_build_number: str = Field(description="Build number of the app that rendered the drawing, read together with render_platform (each device numbers its builds separately).")
    render_color_profile: dict[str, str] = Field(description="Color profile of the output (sRGB), as an object of profile fields.")
    render_engine_id: str = Field(description="Identifier of the render engine that drew the image.")
    render_engine_version: str = Field(description="Version of the render engine that drew the image.")
    render_color_catalog_id: str = Field(description="Identifier of the color catalog used for the drawing.")
    render_color_catalog_name: str = Field(description="Display name of the color catalog used.")
    render_color_catalog_sub: str = Field(description="Secondary display label of the color catalog used.")
    render_color_map: dict[str, str] = Field(description="Map from color names to hex colors that the drawing used.")
    render_canvas_aspect: str = Field(description="Canvas aspect used for the drawing, as the aspect's identifier.")
    render_canvas_aspect_id: str = Field(description="Identifier of the canvas aspect used.")
    render_canvas_aspect_ratio: float = Field(description="Width-to-height ratio of the canvas aspect used.")
    render_seed: JsonSeed = Field(description="Performance seed that the drawing used, so it can be replayed. Serialized as a string.")
    render_wild: bool = Field(default=False, description="Whether the wild stroke performance (no amplitude ceiling) was used.")
    composition_seed: JsonSeed | None = Field(default=None, description="Composition seed that the drawing used. None means the placement followed the performance seed. Serialized as a string.")
    render_hash: str = Field(description="Hash that identifies this render from its inputs and output.")
    # Which source decided the colors: the work's own snapshot, or today's
    # catalog. A work that predates the snapshot still draws, but not in the
    # colors it was drawn in, and only this field says so.
    render_color_source: str = Field(description="Which source decided the colors: snapshot (the work's own recorded colors), catalog (today's catalog), or color_arrangement (a recolored arrangement of a saved work).")
    # The limits that governed this work. Present only when the row recorded
    # them; absent means "drawn before they were recorded", not "the defaults".
    render_limits: dict[str, int] | None = Field(default=None, description="The limits that governed this drawing. None when they were not recorded, which means drawn before they were recorded, not the defaults.")
    # Which of the four sources those numbers came from -- see the note above
    # `render_limits` and ledger I-154.
    render_limits_source: str | None = Field(default=None, description="Where render_limits came from: request, work, work_unrecorded, or settings.")
    # What the hard ceiling did, when it fired. The first half applied it with
    # nowhere to say so; a work silently reduced from 900 marks to 400 looked
    # like a work that asked for 400.
    render_limit_notes: list[str] | None = Field(default=None, description="Kept for compatibility. This server writes no notes here, so it is left out of the response.")
    render_hash_short: str = Field(description="Short form of render_hash for display.")
    derivation_metadata: dict[str, object] | None = Field(default=None, description="Extra values for the derivation this render belongs to, such as recorded laws layers. None when there are none.")


class ColorArrangementPlanRequest(BaseModel):
    work_id: str = Field(min_length=1, max_length=200, description="Id of the saved work to plan color arrangements for.")
    cursor: int = Field(default=0, ge=0, strict=True, description="Position in the list of arrangements to start the page from. 0 starts at the first page.")


class ColorArrangementRenderRequest(BaseModel):
    work_id: str = Field(min_length=1, max_length=200, description="Id of the saved work to draw in a color arrangement.")
    index: int = Field(ge=0, strict=True, description="Index of the color arrangement to draw, as listed by the plan.")
    wild: bool | None = Field(default=None, description="Unleash the stroke performance (removes the amplitude ceiling). Omitted or null means off, also when the saved work was drawn wild.")


def _saved_color_map(work: dict) -> tuple[dict[str, str], str]:
    catalog_id = work.get("render_color_catalog_id") or work.get("catalog_id")
    color_map = work.get("render_color_map")
    if not isinstance(color_map, dict) or not color_map:
        # Unlike ordinary replay, this action cannot guess a default palette.
        catalog = get_color_catalog(catalog_id) if catalog_id else None
        if catalog is None:
            raise HTTPException(status_code=422, detail="saved color catalog is unknown and has no snapshot")
        catalog_id = catalog["id"]
        color_map = render_color_map_for_catalog(catalog_id)
    if not catalog_id:
        raise HTTPException(status_code=422, detail="saved color catalog is unknown")
    return color_map, str(catalog_id)


def _color_request(work: dict, color_map: dict[str, str]) -> dict:
    return {"svg": work.get("svg") or "", "color_map": color_map, "work_id": str(work.get("id") or "")}


@router.post("/api/color-arrangements/plan", summary="Plan color arrangements")
def api_color_arrangement_plan(req: ColorArrangementPlanRequest, actor: dict = Depends(_current_user)) -> dict:
    """List one page of the color arrangements available for a saved work, as entries with next_cursor and total. Requires a signed-in user. Raises 404 when the work is not found and 422 when the saved color catalog is unknown or the plan is refused."""
    work = _work_for_color_snapshot(actor, req.work_id)
    color_map, _ = _saved_color_map(work)
    try:
        page = _variants("color_plan", **_color_request(work, color_map), cursor=req.cursor)
    except SavedVariantRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    return {key: page[key] for key in ("entries", "next_cursor", "total")}


def _with_laws_records(metadata: dict, laws_records: dict | None) -> dict:
    """The child's derivation record with the laws records it keeps (2026-10-20).

    Only the save of the child passes them: these children are drawn from the
    parent without a run to link, so their lineage edge carries the records that
    "change the layout" and the laws move read, as a linked work's fork context does."""
    return {**metadata, **(laws_records or {})}


def _render_color_arrangement_for_work(
    actor: dict, work: dict, index: int, laws_records: dict | None = None, *, wild: bool | None = None,
) -> RenderScoreResponse:
    color_map, catalog_id = _saved_color_map(work)
    try:
        recolored = _variants("color_render", **_color_request(work, color_map), index=index, catalog_id=catalog_id)
    except SavedVariantRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    snapshot = {**work, "render_color_map": recolored["color_map"], "render_color_catalog_id": catalog_id}
    render_seed = work.get("render_seed")
    if render_seed is None:
        raise HTTPException(status_code=422, detail="saved work has no performance seed to preserve its drawing")
    result = _render_authorized_score(RenderScoreRequest(
        score=work["score"], input=work.get("input") or "", ddl=work.get("ddl"),
        catalog_id=catalog_id, canvas_aspect=work.get("render_canvas_aspect_id"),
        render_seed=render_seed, composition_seed=work.get("composition_seed"),
        wild=wild is True,
    ), actor, snapshot)
    result.render_color_source = "color_arrangement"
    # The instructions are the parent's, so its laws records hold as they are.
    result.derivation_metadata = _with_laws_records(recolored["derivation_metadata"], laws_records)
    return result


@router.post("/api/render-color-arrangement", response_model=RenderScoreResponse, response_model_exclude_none=True, summary="Render a color arrangement")
def api_render_color_arrangement(req: ColorArrangementRenderRequest, actor: dict = Depends(_current_user)) -> RenderScoreResponse:
    """Draw a saved work in the color arrangement at the given index and return its score, SVG and render metadata. Requires a signed-in user. Raises 404 when the work is not found and 422 when the saved color catalog is unknown, the saved work has no performance seed or the arrangement is refused."""
    return _render_color_arrangement_for_work(actor, _work_for_color_snapshot(actor, req.work_id), req.index, wild=req.wild)


class GroundVariantPlanRequest(BaseModel):
    work_id: str = Field(min_length=1, max_length=200, description="Id of the saved work to plan ground variants for.")


class GroundVariantRenderRequest(BaseModel):
    work_id: str = Field(min_length=1, max_length=200, description="Id of the saved work to draw on another ground.")
    material: str = Field(min_length=1, max_length=40, description="Name of the ground to draw on, as listed by the ground plan.")
    wild: bool | None = Field(default=None, description="Unleash the stroke performance (removes the amplitude ceiling). Omitted or null means off, also when the saved work was drawn wild.")


class GroundVariantResponse(RenderScoreResponse):
    # The child's instructions with the new ground sentence.
    ddl: str = Field(description="The instructions (normalized DDL) with the new ground sentence.")


@router.post("/api/ground-variants/plan", summary="Plan ground variants")
def api_ground_variant_plan(req: GroundVariantPlanRequest, actor: dict = Depends(_current_user)) -> dict:
    """List the grounds a saved work is not drawn on, in Saijiki order, with its current ground. Requires a signed-in user. Raises 404 when the work is not found."""
    work = _work_for_color_snapshot(actor, req.work_id)
    score = work.get("score") if isinstance(work.get("score"), dict) else {}
    plan = _variants("ground_plan", score=score)
    return {key: plan[key] for key in ("current", "current_label_ja", "current_label_en", "entries")}


def _render_ground_variant_for_work(
    actor: dict, work: dict, material: str, laws_records: dict | None = None, *, wild: bool | None = None,
) -> GroundVariantResponse:
    score = work.get("score")
    try:
        changed = _variants("ground_render", score=score, source=work.get("ddl") or "", material=material,
                            language=work.get("instruction_lang_resolved"))
    except SavedVariantRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    render_seed = work.get("render_seed")
    if render_seed is None:
        raise HTTPException(status_code=422, detail="saved work has no performance seed to preserve its drawing")
    ddl = changed["ddl"]
    result = _render_authorized_score(RenderScoreRequest(
        score=changed["score"], input=work.get("input") or "", ddl=ddl,
        catalog_id=work.get("render_color_catalog_id") or work.get("catalog_id"),
        canvas_aspect=work.get("render_canvas_aspect_id"),
        render_seed=render_seed, composition_seed=work.get("composition_seed"),
        wild=wild is True,
    ), actor, work)
    # Only the ground sentence changes, and the layers record names no ground. The
    # basis keeps the parent's digest, so the laws move stops on the new DDL.
    result.derivation_metadata = _with_laws_records(changed["derivation_metadata"], laws_records)
    return GroundVariantResponse(**result.model_dump(), ddl=ddl)


@router.post("/api/render-ground-variant", response_model=GroundVariantResponse, response_model_exclude_none=True, summary="Render a ground variant")
def api_render_ground_variant(req: GroundVariantRenderRequest, actor: dict = Depends(_current_user)) -> GroundVariantResponse:
    """Draw a saved work on the ground named by material, keeping its performance seed. Returns the score, SVG, the instructions with the new ground sentence (ddl) and render metadata. Requires a signed-in user. Raises 404 when the work is not found and 422 when the ground change is refused or the saved work has no performance seed."""
    return _render_ground_variant_for_work(actor, _work_for_color_snapshot(actor, req.work_id), req.material, wild=req.wild)


class CanvasFitRenderRequest(BaseModel):
    work_id: str = Field(min_length=1, max_length=200, description="Id of the saved work to fit onto another canvas.")
    # The paper the work is fitted into.
    canvas_aspect: str = Field(min_length=1, max_length=64, description="Identifier of the canvas aspect (paper) to fit the work into.")


def _render_canvas_fit_for_work(
    actor: dict, work: dict, paper: str, laws_records: dict | None = None,
) -> RenderScoreResponse:
    """The saved Score in a centred frame of its ratio on another paper (はめ込み,
    2026-10-23). The Score is the parent's, its version included; the DDL stays."""
    paper = _validated_canvas_aspect(paper)
    try:
        fitted = _variants(
            "fit_render", score=work.get("score"),
            drawn_on=work.get("render_canvas_aspect_id"),
            paper=paper,
        )
    except SavedVariantRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    render_seed = work.get("render_seed")
    if render_seed is None:
        raise HTTPException(status_code=422, detail="saved work has no performance seed to preserve its drawing")
    result = _render_authorized_score(RenderScoreRequest(
        score=fitted["score"], input=work.get("input") or "", ddl=work.get("ddl") or "",
        catalog_id=work.get("render_color_catalog_id") or work.get("catalog_id"),
        canvas_aspect=paper, render_seed=render_seed, composition_seed=work.get("composition_seed"),
        wild=bool(work.get("render_wild")),
    ), actor, work)
    result.derivation_metadata = _with_laws_records(fitted["derivation_metadata"], laws_records)
    return result


@router.post("/api/render-canvas-fit", response_model=RenderScoreResponse, response_model_exclude_none=True, summary="Render a saved work on another canvas")
def api_render_canvas_fit(req: CanvasFitRenderRequest, actor: dict = Depends(_current_user)) -> RenderScoreResponse:
    """Draw a saved work fitted into a centred frame of its ratio on another paper. Everything in the saved score is kept except its canvas, which takes the new paper; the instructions are kept from the saved work. A work drawn wild stays wild. Requires a signed-in user. Raises 404 when the work is not found and 422 when the paper is not supported, the fit is refused, or the saved work has no performance seed."""
    return _render_canvas_fit_for_work(actor, _work_for_color_snapshot(actor, req.work_id), req.canvas_aspect)


class ToolVariantPlanRequest(BaseModel):
    work_id: str = Field(min_length=1, max_length=200, description="Id of the saved work to plan tool variants for.")
    mode: Literal["uniform", "per_sentence"] = Field(default="uniform", description="uniform: one tool for every sentence. per_sentence: a tool chosen for each sentence.")


class ToolVariantRenderRequest(BaseModel):
    work_id: str = Field(min_length=1, max_length=200, description="Id of the saved work to draw with other tools.")
    mode: Literal["uniform", "per_sentence"] = Field(default="uniform", description="uniform: one tool for every sentence. per_sentence: a tool chosen for each sentence.")
    # The tool asked for each sentence, keyed by its instruction index.
    tools: dict[str, str] = Field(min_length=1, max_length=200, description="Tool word for each sentence, keyed by the sentence's instruction index. At least one entry is required.")
    wild: bool | None = Field(default=None, description="Unleash the stroke performance (removes the amplitude ceiling). Omitted or null means off, also when the saved work was drawn wild.")


class ToolVariantResponse(RenderScoreResponse):
    # The child's instructions with the new tool words.
    ddl: str = Field(description="The instructions (normalized DDL) with the new tool words.")


def _touch_request(actor: dict, work: dict) -> dict:
    """The saved work as the core's touch change reads it: its config, source and Score."""
    from ...pipeline_runtime import get_service

    config = get_service().retouch_config(actor["id"], work["id"], work.get("ddl") or "")
    if config is None:
        raise HTTPException(status_code=422, detail="touch cannot change: binding_unavailable")
    return {"config": config, "source": work.get("ddl") or "", "score": work.get("score")}


@router.post("/api/tool-variants/plan", summary="Plan tool variants")
def api_tool_variant_plan(req: ToolVariantPlanRequest, actor: dict = Depends(_current_user)) -> dict:
    """List up to four tool changes of a saved work: one tool for every sentence (uniform), or a tool drawn for each (per_sentence). Each call draws new ones. Requires a signed-in user. Raises 404 when the work is not found and 422 when its tools cannot be changed."""
    work = _work_for_color_snapshot(actor, req.work_id)
    try:
        # A new seed each time, so another press offers other options.
        plan = _variants("tool_plan", **_touch_request(actor, work), mode=req.mode, seed=secrets.randbits(64))
    except SavedVariantRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    labels = {tool["value"]: {"ja": tool["ja"], "en": tool["en"]} for tool in plan["tool_labels"]}
    return {"mode": plan["mode"], "tools": labels, "sentences": plan["sentences"], "entries": plan["entries"]}


def _render_tool_variant_for_work(
    actor: dict, work: dict, mode: str, asked: dict[str, str], laws_records: dict | None = None, *, wild: bool | None = None,
) -> ToolVariantResponse:
    render_seed = work.get("render_seed")
    if render_seed is None:
        raise HTTPException(status_code=422, detail="saved work has no performance seed to preserve its drawing")
    # A tool word written into a recorded sentence is written into the record by the core.
    laws_records = laws_records or {}
    record = {"laws_layers": laws_records["laws_layers"]} if "laws_layers" in laws_records else {}
    try:
        changed = _variants("tool_render", **_touch_request(actor, work), mode=mode, tools=asked, **record)
    except SavedVariantRefused as error:
        raise HTTPException(status_code=422, detail=error.detail) from error
    ddl = changed["ddl"]
    result = _render_authorized_score(RenderScoreRequest(
        score=changed["score"], input=work.get("input") or "", ddl=ddl,
        catalog_id=work.get("render_color_catalog_id") or work.get("catalog_id"),
        canvas_aspect=work.get("render_canvas_aspect_id"),
        render_seed=render_seed, composition_seed=work.get("composition_seed"),
        wild=wild is True,
    ), actor, work)
    # The basis keeps the parent's digest, so the laws move stops on the new DDL.
    kept = {key: value for key, value in laws_records.items() if key != "laws_layers"}
    if changed.get("laws_layers") is not None:
        kept["laws_layers"] = changed["laws_layers"]
    result.derivation_metadata = _with_laws_records(changed["derivation_metadata"], kept)
    return ToolVariantResponse(**result.model_dump(), ddl=ddl)


@router.post("/api/render-tool-variant", response_model=ToolVariantResponse, response_model_exclude_none=True, summary="Render a tool variant")
def api_render_tool_variant(req: ToolVariantRenderRequest, actor: dict = Depends(_current_user)) -> ToolVariantResponse:
    """Draw a saved work with the tool word chosen for each sentence, keyed by instruction index. Returns the score, SVG, the changed instructions (ddl) and render metadata. Requires a signed-in user. Raises 404 when the work is not found and 422 when the change is refused or the saved work has no performance seed."""
    return _render_tool_variant_for_work(actor, _work_for_color_snapshot(actor, req.work_id), req.mode, req.tools, wild=req.wild)


@router.post("/api/render-score", response_model=RenderScoreResponse, response_model_exclude_none=True, summary="Render a score", responses={500: {"description": "Unexpected server failure"}})
def api_render_score(req: RenderScoreRequest, actor: dict = Depends(_current_user)) -> RenderScoreResponse:
    """Draw a score with SVG and metadata; a saved-work replay uses the saved conditions. Returns 404 when the work is not found. Invalid input returns 422, and unexpected failures return 500."""
    # Authorization stays outside the render handler: an unknown work is 404.
    if req.replay_saved_work and not req.work_id:
        raise HTTPException(status_code=422, detail="saved-work replay requires a work id")
    work = _work_for_color_snapshot(actor, req.work_id) if req.work_id else None
    if req.replay_saved_work:
        req = _saved_work_replay_request(work)
    return _render_authorized_score(req, actor, work)


def _saved_work_replay_request(work: dict) -> RenderScoreRequest:
    """Use one server-owned request for a saved replay's preview and child.

    A work refined by words before that was removed (2026-10-14) recorded the
    seed its words gave, so the recorded seed alone draws it again; a work that
    recorded no seed uses the provisional zero.
    """
    seed = work.get("render_seed")
    return RenderScoreRequest(
        work_id=work["id"], score=work["score"], input=work.get("input") or "", ddl=work.get("ddl"),
        catalog_id=work.get("catalog_id"),
        canvas_aspect=work.get("render_canvas_aspect_id"),
        render_seed=0 if seed is None else seed,
        composition_seed=work.get("composition_seed"),
        wild=bool(work.get("render_wild")),
    )


def _render_authorized_score(req: RenderScoreRequest, actor: dict, work: dict | None) -> RenderScoreResponse:
    if req.score.get("version") in _COMPACT_SCORE_VERSIONS:
        from ...pipeline_runtime import get_service
        return RenderScoreResponse(**get_service().replay_for(actor["id"], req.model_dump(), work))
    render_seed = req.render_seed
    try:
        # A legacy Score goes to the render core exactly as sent.
        limits, limits_source = _limits_for_render(work, req.limits)
        score = req.score
        canvas_aspect = _validated_canvas_aspect_override(req.canvas_aspect)
        if canvas_aspect is not None:
            score = _score_with_canvas(score, canvas_aspect)
        color_metadata, catalog_id, color_source = _color_render_metadata(
            work=work,
            catalog_id=req.catalog_id,
            canvas_aspect=_score_canvas_aspect_value(score),
        )
        render_metadata = {
            **color_metadata,
            "render_seed": render_seed,
            "render_wild": req.wild,
            "composition_seed": req.composition_seed,
            "render_limits": limits_as_dict(limits),
        }
        svg, render_metadata = _render_with_metadata(
            score, render_metadata, svg_profile=req.svg_profile, owner=actor["id"]
        )
        render_metadata = {
            **render_metadata,
            **_render_hash_metadata(
                input_text=req.input,
                ddl=req.ddl,
                score=score,
                svg=svg,
                catalog_id=catalog_id,
                render_metadata=render_metadata,
            ),
        }
    except HTTPException:
        raise
    except ValueError as e:
        raise HTTPException(status_code=422, detail=str(e)) from e
    except Exception as e:  # noqa: BLE001
        raise _unexpected_http_error("score render", 500) from e
    return RenderScoreResponse(
        score=score,
        svg=svg,
        catalog_id=catalog_id,
        render_color_source=color_source,
        render_limits_source=limits_source,
        render_limit_notes=None,
        **render_metadata,
    )


@router.post("/api/render-svg", summary="Render a score as SVG", responses={500: {"description": "Unexpected server failure"}})
def api_render_svg(req: RenderSvgRequest, actor: dict = Depends(_current_user)) -> Response:
    """Draw a score and return only the SVG as the response body. The color source, catalog id and limits source are returned in response headers. Returns 404 when the work is not found. Invalid input returns 422; unexpected failures return 500."""
    if req.score.get("version") in _COMPACT_SCORE_VERSIONS:
        from ...pipeline_runtime import get_service
        work = _work_for_color_snapshot(actor, req.work_id) if req.work_id else None
        result = get_service().replay_for(actor["id"], req.model_dump(), work)
        return Response(content=result["svg"], media_type="image/svg+xml; charset=utf-8", headers={
            COLOR_SOURCE_HEADER: result["render_color_source"],
            COLOR_CATALOG_ID_HEADER: result["render_color_catalog_id"],
            LIMITS_SOURCE_HEADER: result["render_limits_source"],
        })
    render_seed = req.render_seed
    work = _work_for_color_snapshot(actor, req.work_id) if req.work_id else None
    try:
        svg, resolved_catalog_id, color_source, limits_source = _render_score_svg(
            req.score,
            catalog_id=req.catalog_id,
            canvas_aspect=req.canvas_aspect,
            svg_profile=req.svg_profile,
            render_seed=render_seed,
            composition_seed=req.composition_seed,
            wild=req.wild,
            work=work,
            requested_limits=req.limits,
            owner=actor["id"],
        )
    except HTTPException:
        raise
    except ValueError as e:
        raise HTTPException(status_code=422, detail=str(e)) from e
    except Exception as e:  # noqa: BLE001
        raise _unexpected_http_error("svg render", 500) from e
    # The body of this endpoint is the SVG itself, so the things a caller cannot
    # read off it -- whether it got the work's own colors, and whether it got the
    # work's own limits -- ride here.
    return Response(
        content=svg,
        media_type="image/svg+xml; charset=utf-8",
        headers={
            COLOR_SOURCE_HEADER: color_source,
            COLOR_CATALOG_ID_HEADER: resolved_catalog_id,
            LIMITS_SOURCE_HEADER: limits_source,
        },
    )


def _reader_left(request: Request) -> Callable[[], bool]:
    """Whether the client of a sync route has gone, asked from its worker thread."""
    return lambda: anyio.from_thread.run(request.is_disconnected)


@router.post("/api/compose", response_model=ComposeResponse | LayoutUnchanged, response_model_exclude_none=True, summary="Compose a score from instructions")
def api_compose(req: ComposeRequest, request: Request, actor: dict = Depends(_current_user)) -> dict:
    """Draw from DDL: compile it into a score and render it through the same pipeline as a new work. Nothing is saved after success. An execution waiting for author action remains available. When the model call that completes unclear parts fails, the DDL is drawn as written. Requires a signed-in user. Returns 404 (history_not_found) when work_id is not found for the caller, 409 (pipeline_author_action_required or pipeline_patch_approval_required) when the run stops for the author's decision or nothing could be drawn, 422 when the DDL or a choice is invalid, and 503 with the failure's code when the server could not finish the run."""
    return _pipeline_compat.compose(actor["id"], req.model_dump(mode="json"), _reader_left(request))


@router.post("/api/interpret", summary="Interpret a description")
def api_interpret(req: InterpretRequest, request: Request, actor: dict = Depends(_current_user)) -> dict:
    """Interpret a description into DDL with Stage 1 and return the DDL without drawing it. Nothing is saved after success. An execution waiting for author action remains available. Requires a signed-in user. Returns 409 (pipeline_author_action_required or pipeline_patch_approval_required) when the run stops for the author's decision or a model call failed, and 503 with the failure's code when the server could not finish the run."""
    return _pipeline_compat.interpret(actor["id"], req.model_dump(mode="json"), _reader_left(request))


def _refuse_a_description_redraw_of_a_locked_parent(req: "PaintRequest") -> None:
    """These routes draw from the description. A child of a work its DDL holds
    would throw the edited DDL away, so it is refused; the pipeline's fork from
    the description is the way back to the words."""
    if req.lineage_parent_node_id and _db.lineage_node_description_locked(req.lineage_parent_node_id):
        raise HTTPException(status_code=409, detail=DESCRIPTION_LOCKED_DETAIL)


@router.post("/api/paint", response_model=PaintResponse, response_model_exclude_none=True, summary="Paint a work from a description")
def api_paint(
    req: PaintRequest,
    request: Request,
    idempotency_key: str | None = Header(default=None, alias="Idempotency-Key", max_length=200, description="Client-chosen key that identifies this drawing. Stored only when save_history is true: a repeated key then returns the drawing already saved with it, and reusing it for a different drawing is refused with 409. Without save_history nothing is stored after success, and a repeated key starts a new drawing. An execution waiting for author action remains available."),
    actor: dict = Depends(_current_user),
) -> dict:
    """Draw a work from a description: interpret it into instructions, compose a score, and render it. Returns the description, instructions, score, SVG and generation metadata. An execution waiting for author action remains available. Requires a signed-in user. Raises 409 when the parent work's description is locked or when the run stops for the author's decision or a model call failed (pipeline_author_action_required or pipeline_patch_approval_required), and 503 with the failure's code when the server could not finish the run."""
    _refuse_a_description_redraw_of_a_locked_parent(req)
    return _pipeline_compat.paint(
        actor["id"], req.model_dump(mode="json"), idempotency_key, _reader_left(request)
    )


def _next_or_none(iterator: Iterator[str]) -> str | None:
    return next(iterator, None)


async def _closing_in_threadpool(iterator: Iterator[str]) -> AsyncIterator[str]:
    """Read a blocking generator off the event loop and close it however the
    read ends.

    Starlette's own threadpool reader, on a client disconnect, drops the
    generator and leaves its closing to garbage collection, so the run of a
    reader that had left was cancelled late or never.
    """
    try:
        while (chunk := await anyio.to_thread.run_sync(_next_or_none, iterator)) is not None:
            yield chunk
    finally:
        with anyio.CancelScope(shield=True):
            await anyio.to_thread.run_sync(iterator.close)


@router.post("/api/paint/stream", summary="Paint a work and stream progress")
def api_paint_stream(
    req: PaintRequest,
    idempotency_key: str | None = Header(default=None, alias="Idempotency-Key", max_length=200, description="Client-chosen key that identifies this drawing. Stored only when save_history is true: a repeated key then returns the drawing already saved with it, and reusing it for a different drawing is refused with 409. Without save_history nothing is stored after success, and a repeated key starts a new drawing. An execution waiting for author action remains available."),
    actor: dict = Depends(_current_user),
) -> StreamingResponse:
    """Draw a work from a description and stream the progress as newline-delimited JSON events, ending with the result. An execution waiting for author action remains available. A refusal before the first event is returned as an HTTP status; a failure after that arrives as an error event. Requires a signed-in user. Raises 409 when the parent work's description is locked."""
    _refuse_a_description_redraw_of_a_locked_parent(req)
    # The response is committed once the first event is written. Pulling it
    # here lets a refusal before any layer settles (a label-only description,
    # a full pool, a failed Stage 1) reach the client as its HTTP status; a
    # failure after that point arrives as an in-band ``error`` event.
    events = _pipeline_compat.paint_events(
        actor["id"], req.model_dump(mode="json"), idempotency_key
    )
    try:
        first = next(events)
    except StopIteration:
        raise _unexpected_http_error("paint", 500) from None

    def lines() -> Iterator[str]:
        try:
            for event in itertools.chain([first], events):
                yield json.dumps(event, ensure_ascii=False) + "\n"
        except HTTPException as e:
            yield json.dumps(
                {"event": "error", "status": e.status_code, "detail": e.detail},
                ensure_ascii=False,
            ) + "\n"
        except CandidateHostError as e:
            yield json.dumps(
                {"event": "error", "status": _host_error_status(str(e)), "detail": e.detail()},
                ensure_ascii=False,
            ) + "\n"
        except Exception as e:  # noqa: BLE001
            _logger.exception("paint stream failed: %s", e)
            yield json.dumps(
                {"event": "error", "status": 500, "detail": "unexpected error"},
                ensure_ascii=False,
            ) + "\n"
        finally:
            # Closing the events cancels a run still going (SPEC §12.10).
            events.close()

    return StreamingResponse(
        _closing_in_threadpool(lines()),
        media_type="application/x-ndjson",
        headers={"Cache-Control": "no-store", "X-Accel-Buffering": "no"},
    )
