"""Endpoints for the public group, moved out of api.py unchanged."""

from __future__ import annotations

import asyncio
import json
import time
import urllib.parse

import httpx
from typing import Annotated, Literal

from fastapi import APIRouter, Depends, HTTPException, Path, Query, Response
from fastapi.responses import FileResponse, JSONResponse, PlainTextResponse
from pydantic import BaseModel, Field
from ...chatgpt_store import ChatGPTError
from ...color_catalogs import RENAMED_COLOR_CATALOG_IDS, color_catalogs
from ...layer_versions import DDL_ENGINE_VERSION, DDL_VERSION
from ...plugins import PLUGIN_PACKAGE_MANAGER
from ...reference import build_reference, render_markdown
from ...saijiki import display_categories
from ...saijiki_generated import BUNDLES
from ...render_engines import current_render_engine
from ...distribution_notices import NoticesResponse, notice_bytes, notice_catalog
from ...model_settings import connection_for, default_user_model_settings, model_provider_catalog, normalize_model_settings, provider_for_model, public_model_settings
from ...verified_model_catalog import core_catalog, sign_in_provider_groups
from ...text_provider import ProviderFailure, ProviderResponseTooLarge, send_text
from ...provider_rate_limits import RateAccountingUnavailable, RateLimitUnavailable
from ...request_timeout import request_timeout_seconds
from ... import db as _db
from ..common import MODEL_NOT_OFFERED_DETAIL, _APP_VERSION, _RELEASE_VERSION, _build_number, _env_flag, _model_offered_to, _normalize_instruction_lang, _normalize_ui_lang, _resolve_instruction_lang, _unexpected_http_error
from ..deps import _current_user
from ..models import ModelSettingsResponse
from ..vision import chatgpt_vision_error


router = APIRouter()
authenticated_router = APIRouter(dependencies=[Depends(_current_user)])


class AppInfoResponse(BaseModel):
    name: str = Field(description="Product name. Always inku-server.")
    # The application version of the running tree, from web/APP_VERSION -- the
    # same value the UI shows. release_version is the tagged distribution and
    # lags on purpose while releases are on hold.
    version: str = Field(description="Application version of the running source tree, the same value the web UI shows.")
    release_version: str = Field(
        description="Version of the tagged distribution. It can lag behind version while releases are on hold."
    )
    build_number: str | None = Field(
        default=None,
        description="Build number read from the web build number file. Null when the file is missing or empty.",
    )
    developer_mode: bool = Field(
        default=False,
        description="True when the INKU_DEVELOPER_MODE environment variable is set to 1, true, yes or on.",
    )
    # Whether this server belongs to one person.  The client reads it to drop
    # the doors that lead nowhere when there is nobody else to be.
    single_user_mode: bool = Field(
        default=False,
        description="True when this server belongs to one person. Clients use it to hide controls that lead nowhere.",
    )
    chatgpt_plan_available: bool = Field(
        default=False, description="True when Sign in with ChatGPT can be used on this server.",
    )
    chatgpt_plan_unavailable_reason: str | None = Field(
        default=None,
        description="Why Sign in with ChatGPT is unavailable, such as chatgpt_disabled, chatgpt_mode_not_allowed or chatgpt_startup_unverified. Null when it is available.",
    )
    # Whether this server keeps the second thumbnail size. The client asks for
    # it only where both this is on and the screen is dense enough to use it;
    # asking otherwise would be a 404 per thumbnail.
    thumbnail_hidpi: bool = Field(
        default=False,
        description="True when the server keeps the second, 2x thumbnail size. Clients request 2x thumbnails only when this is true.",
    )
    render_engine_id: str = Field(description="Identifier of the active render engine.")
    render_engine_version: str = Field(description="Version of the active render engine.")
    ddl_version: str = Field(description="Version of the DDL format that this server reads and writes.")
    ddl_engine_version: str = Field(description="Version of the DDL engine that interprets DDL.")
    onpu_engine_version: str = Field(
        description="Version of the sound engine that makes and plays a work's Onpu. 0 while the engine is in development.",
    )
    score_version: str = Field(description="Newest Score version the shared core can read and write.")


class ColorCatalogsResponse(BaseModel):
    default_catalog_id: str = Field(description="Identifier of the catalog used when a request names none.")
    catalogs: list[dict] = Field(
        description="The color catalogs in server order. Each entry is a catalog object whose keys are defined by the catalog data.",
    )
    # Old id -> the id it answers to today. A client holding a work saved
    # before a rename has no other way to name the catalog it was drawn with;
    # an id in neither `catalogs` nor here is retired.
    renamed_catalog_ids: dict[str, str] = Field(
        description="Maps each old catalog identifier to the current identifier that replaces it. An identifier in neither catalogs nor this map is retired.",
    )


class DemoInstructionBody(BaseModel):
    seed_phrase: str = Field(
        ..., min_length=1, max_length=1000,
        description="The phrase the demo instruction is written from. Required, 1 to 1000 characters.",
    )
    model: str | None = Field(
        default=None,
        description="Model to ask for the instruction. When omitted, the Stage 1 default model is used. A model not offered to the caller is refused with 403.",
    )
    instruction_lang: str = Field(
        default="auto",
        description="Language of the instruction: ja, en, or auto. With auto, the language is read from seed_phrase, falling back to ui_lang. Any other value is refused with 422.",
    )
    ui_lang: str | None = Field(
        default=None,
        description="The viewer's interface language, such as ja or en. It is the fallback when auto cannot tell the language from seed_phrase. Unsupported values fall back to ja.",
    )


class DemoInstructionResponse(BaseModel):
    instruction: str = Field(description="The generated demo instruction text, with surrounding quotation marks removed.")


@router.get("/health", summary="Check that the server is running")
async def health() -> dict[str, bool]:
    """Report that the server process is up. Public: no sign-in is needed.

    Returns {"ok": true}. The check does not touch the database or the render engine.
    """
    return {"ok": True}


@router.get("/api/info", response_model=AppInfoResponse, summary="Get server version and feature flags")
def api_info() -> AppInfoResponse:
    """Return the server name, versions and feature flags that clients read at startup. Public: no sign-in is needed.

    Reports whether Sign in with ChatGPT is available and, when it is not, why. Also
    reports the active render engine, the DDL versions, the sound engine version and the single-user flag.
    """
    from ...chatgpt_runtime import availability
    from inku_render import onpu_engine_version, score_version
    available, reason = availability()
    engine = current_render_engine()
    return AppInfoResponse(
        name="inku-server",
        version=_APP_VERSION,
        release_version=_RELEASE_VERSION,
        build_number=_build_number(),
        developer_mode=_env_flag("INKU_DEVELOPER_MODE"),
        single_user_mode=_db.single_user_mode_enabled(),
        chatgpt_plan_available=available,
        chatgpt_plan_unavailable_reason=reason,
        thumbnail_hidpi=bool(_db.get_thumbnail_settings()["hidpi"]),
        render_engine_id=engine.id,
        render_engine_version=engine.version,
        ddl_version=DDL_VERSION,
        ddl_engine_version=DDL_ENGINE_VERSION,
        onpu_engine_version=onpu_engine_version(),
        score_version=score_version(),
    )


@authenticated_router.get("/api/color-catalogs", response_model=ColorCatalogsResponse, summary="List color catalogs")
def api_color_catalogs() -> ColorCatalogsResponse:
    """Return the color catalogs, the default catalog identifier and the map of renamed catalog identifiers.

    Requires a signed-in user; responds 401 when there is no valid session.
    """
    return ColorCatalogsResponse(
        default_catalog_id="default",
        catalogs=color_catalogs(),
        renamed_catalog_ids=dict(RENAMED_COLOR_CATALOG_IDS),
    )


@router.get("/api/notices", response_model=NoticesResponse, summary="List third-party notices")
def api_notices() -> NoticesResponse:
    """Return the third-party notice components bundled with this build. Public: no sign-in is needed.

    Only components whose notice files are present in this build are listed,
    so a native build and a container image can list different components.
    """
    return notice_catalog(_RELEASE_VERSION)


@router.get("/api/notices/{notice_id}", response_class=PlainTextResponse, summary="Get a third-party notice text")
def api_notice_text(
    notice_id: Annotated[str, Path(description="Identifier of the notice, as the id field of GET /api/notices. Not a file name.")],
) -> PlainTextResponse:
    """Return the full text of one third-party notice as plain text. Public: no sign-in is needed.

    Responds 404 when the notice identifier is unknown or its file is not present in this build.
    """
    try:
        return PlainTextResponse(notice_bytes(notice_id))
    except FileNotFoundError:
        raise HTTPException(status_code=404, detail="Notice not found") from None


def _chatgpt_offered_models(actor: dict, settings: dict):
    """Return (available, profile_id, generation, offered) for the caller's Sign in with ChatGPT.

    `offered` maps "llm" and "vision" to the published, enabled models the shared core offers
    for that purpose, or is None when the caller has no usable sign-in publication.
    """
    from ...chatgpt_runtime import check_owner
    from ...chatgpt_provider import pin
    from ...chatgpt_models import saved_publication
    from ...chatgpt_store import ChatGPTError
    try:
        check_owner(actor["id"])
    except (ChatGPTError, ValueError, KeyError):
        return False, None, None, None
    try:
        profile_id, generation = pin(actor["id"])
        models = [model for model in saved_publication(actor["id"], profile_id, generation)["models"] if model["enabled"]]
        from ...model_settings import routing_context
        providers, keys = routing_context(settings)
        sign_in = {"connected": True, "eligible": True, "owner": actor["id"], "active_owner": actor["id"],
                   "profile_id": profile_id, "active_profile_id": profile_id, "generation": generation,
                   "active_generation": generation, "models": models}
        choices = {}
        for purpose in ("llm", "vision"):
            response = core_catalog("model_choices", host="server", providers=providers, keys=keys,
                                    stage="stage1" if purpose == "llm" else "vision",
                                    operation="pipeline" if purpose == "llm" else "vision_advice",
                                    effect="generate_normalized_ddl", user_settings=actor.get("model_settings") or {},
                                    sign_in=sign_in, language="en")
            choices[purpose] = {row["id"]: row for row in response["groups"].get("chatgpt", {}).get("models", []) if row["offered"]}
    except (ChatGPTError, ValueError, KeyError):
        return True, None, None, None
    # Each model carries the core's routing answer, as the other providers' models do.
    return True, profile_id, generation, {
        purpose: [{**model, "routing_available": choices[purpose][model["id"]]["available"],
                   "routing_reason": choices[purpose][model["id"]]["reason"]}
                  for model in models if model["id"] in choices[purpose]]
        for purpose in ("llm", "vision")}


@router.get("/api/models", response_model=ModelSettingsResponse, summary="Get model settings for the caller")
def api_models(actor: dict = Depends(_current_user)) -> ModelSettingsResponse:
    """Return the model catalogs offered to the signed-in caller and the caller's model settings.

    The drawing (llm) and vision catalogs are returned. When the caller is signed in with
    ChatGPT, its group comes first in both, listing the published models for each purpose,
    with its labels in both languages and its abbreviation from the shared core. Requires a
    signed-in user; responds 401 when there is no valid session.
    """
    settings = _db.get_model_settings()
    developer_mode = _env_flag("INKU_DEVELOPER_MODE")
    base_llm = model_provider_catalog(settings, include_disabled=False, include_developer=developer_mode, purpose="llm")
    vision = model_provider_catalog(settings, include_disabled=False, include_developer=developer_mode, purpose="vision")
    drawing = base_llm
    chatgpt_available, profile_id, generation, offered = _chatgpt_offered_models(actor, settings)
    if offered is not None:
        drawing, vision = (sign_in_provider_groups(target, [{"service": "chatgpt", "models": offered[purpose]}])
                           for purpose, target in (("llm", drawing), ("vision", vision)))
    key_status = public_model_settings(settings, include_developer=developer_mode)["providers"]
    def with_key_status(groups):
        return [{**group, "api_key_set": bool(key_status.get(group["id"], {}).get("api_key_set", False))}
                for group in groups]
    return ModelSettingsResponse(
        drawing_catalog=with_key_status(drawing), chatgpt_profile_id=profile_id, chatgpt_generation=generation,
        chatgpt_plan_available=chatgpt_available,
        catalog=with_key_status(base_llm),
        llm_catalog=with_key_status(base_llm),
        vision_catalog=with_key_status(vision),
        settings={"model_settings": actor.get("model_settings") or {}, "model_defaults": default_user_model_settings()},
    )


class ModelReferenceQuery(BaseModel):
    action: str = Field(description="Reference operation supplied by the shared core")
    ref: str = Field(default="", description="Stored or selected model reference")
    provider: str = Field(default="", description="Provider used to qualify the reference")
    default_provider: str = Field(default="", description="Provider used when ownership is ambiguous; an empty value uses the core default")
    default_model: str = Field(default="", description="Model used for an empty reference")


class ModelReferencesRequest(BaseModel):
    queries: list[ModelReferenceQuery] = Field(max_length=2048, description="Model references to resolve in order")
    language: Literal["ja", "en"] | None = Field(
        default=None,
        description="Language of the sign-in service labels in the results (ja or en); English when omitted",
    )


class ModelReferencesResponse(BaseModel):
    results: list[dict] = Field(description="Shared-core reference results in request order")


@router.post("/api/model-references", response_model=ModelReferencesResponse, summary="Resolve model references")
def api_model_references(body: ModelReferencesRequest, actor: dict = Depends(_current_user)) -> ModelReferencesResponse:
    """Resolve model references against active services and the caller's published Sign in with ChatGPT models.

    The sign-in service's label in each result follows `language`, with its abbreviation.
    Requires a signed-in user; responds 401 when there is no valid session.
    """
    clean = normalize_model_settings(_db.get_model_settings())
    groups = [{"id": provider["id"], "label": provider["label"], "active": provider["active"],
               "models": provider["models"]} for provider in clean["providers"].values()]
    settings = _db.get_model_settings()
    _available, _profile_id, _generation, offered = _chatgpt_offered_models(actor, settings)
    if offered is not None:
        key_status = public_model_settings(settings, include_developer=_env_flag("INKU_DEVELOPER_MODE"))["providers"]
        api_key_set = bool(key_status.get("chatgpt", {}).get("api_key_set", False))
        chatgpt_groups = [group for purpose in ("llm", "vision")
                          for group in sign_in_provider_groups([], [{"service": "chatgpt", "models": offered[purpose]}])
                          if group.get("id") == "chatgpt"]
        if chatgpt_groups:
            models = {model["id"]: model for group in chatgpt_groups for model in group["models"]}
            groups.append({**chatgpt_groups[0], "api_key_set": api_key_set, "models": list(models.values())})
    providers = {group["id"]: group for group in groups}
    language = {"language": body.language} if body.language else {}
    results = core_catalog("reference_batch", providers=providers,
                           queries=[query.model_dump() for query in body.queries], **language)["results"]
    return ModelReferencesResponse(results=results)


PLUGIN_PREVIEW_ROUTE = "/api/saijiki/plugin-preview"


def _preview_url(qualified_name: str, *, hidpi: bool, version: str = "") -> str:
    """Where the browser fetches this word's artwork.

    The name rides as a query parameter rather than in the path: a qualified
    name is the package's `Namespace.id`, and
    a query value needs no decisions about what a path segment may hold.
    `version` changes when an administrator replaces a package word's picture,
    so the day-long cache does not keep showing the old one.
    """
    fields = {"name": qualified_name, "scale": "2" if hidpi else "1"}
    if version:
        fields["v"] = version
    query = urllib.parse.urlencode(fields)
    return f"{PLUGIN_PREVIEW_ROUTE}?{query}"


def _enabled_plugin_entries() -> list[dict[str, object]]:
    entries: list[dict[str, object]] = []
    # Both installed and bundled v2 packages carry their own example.
    entries.extend(PLUGIN_PACKAGE_MANAGER.saijiki_entries())
    # v2.14: the loader says whether a picture exists at each scale; the URL is
    # this layer's to write, since this layer owns the route. A word with no
    # picture carries "" and the panel falls back to the shared mark.
    for entry in entries:
        name = str(entry.get("qualified_name", ""))
        version = str(entry.pop("preview_version", "") or "")
        entry["preview_url"] = _preview_url(name, hidpi=False, version=version) if entry.get("has_preview") else ""
        entry["preview_url_2x"] = (
            _preview_url(name, hidpi=True, version=version) if entry.get("has_preview_hidpi") else ""
        )
    return entries


@authenticated_router.get("/api/saijiki", summary="List Saijiki vocabulary")
def api_saijiki(
    lang: str = Query(default="ja", pattern="^(ja|en)$", description="Language of the words in each category: ja or en. Category names are sent in both languages."),
) -> dict[str, object]:
    """Return the Saijiki vocabulary for display: the core categories and the
    words of enabled v2 plugin packages. Requires a signed-in user."""
    return {
        "bundles": BUNDLES,
        "categories": display_categories(lang),
        "plugins": _enabled_plugin_entries(),
    }


@authenticated_router.get(PLUGIN_PREVIEW_ROUTE, summary="Get a plugin word's preview image")
def api_plugin_preview(
    name: str = Query(
        min_length=1, max_length=200,
        description="Qualified plugin id, written as Namespace.id.",
    ),
    scale: str = Query(
        default="1", pattern="^[12]$",
        description="Image scale: 1 for the standard size, 2 for the high-density size. Other values are refused with 422.",
    ),
) -> Response:
    """Return the preview image of one plugin word in the Saijiki.

    It is a separate request, so a client can cache the image instead of
    receiving it with every Saijiki listing. Requires a signed-in user. Responds
    404 when the name matches no word of an installed plugin package, or when
    that word has no picture at this scale.
    """
    bundled = PLUGIN_PACKAGE_MANAGER.bundled_preview(name, hidpi=(scale == "2"))
    if bundled is not None:
        return Response(content=bundled, media_type="image/png", headers={"Cache-Control":"private, max-age=86400"})
    path = PLUGIN_PACKAGE_MANAGER.preview_path_for_qualified_name(name, hidpi=(scale == "2"))
    if path is None:
        raise HTTPException(status_code=404, detail="no preview for that word")
    # Immutable for a day: a picture changes only when its plugin package is
    # replaced, and the panel asks for it on every hover.
    return FileResponse(
        path, media_type="image/png", headers={"Cache-Control": "private, max-age=86400"}
    )


@authenticated_router.get("/api/reference", summary="Get the implementation reference")
def api_reference(
    format: str = Query(
        default="json", pattern="^(json|md)$",
        description="Response format: json for the structured object, or md for a Markdown document.",
    ),
) -> Response:
    """Machine-generated mirror of implementation tables (read-only). Requires a signed-in user."""
    reference = build_reference()
    if format == "md":
        return Response(content=render_markdown(reference), media_type="text/markdown")
    return JSONResponse(content=reference)


@authenticated_router.get("/api/client-config", summary="Get client configuration")
def api_client_config() -> dict[str, object]:
    """Server-owned values every client needs. Readable by any signed-in user; values are editable by administrators only."""
    from ...pipeline_runtime import get_binding
    return {
        "binding_protocol_version": get_binding().versions["protocol_version"],
        "render_fanout_limit": int(_db.get_render_concurrency_settings()["client_limit"]),
        "description_meter": _db.get_description_meter_settings(),
        "image_upload_notice": _db.get_image_upload_notice_settings(),
    }


def _demo_instruction_system(lang: str) -> str:
    if lang == "en":
        return (
            "Generate one short, concrete visual prompt for inku. "
            "Return only the prompt text. Keep it under 40 words. "
            "Use sensory detail and a clear scene, but do not explain."
        )
    return (
        "inkuのデモ描画に使う短い指示文を1つ生成してください。"
        "返答は指示文のみ。40語以内。"
        "情景、質感、動きが感じられる具体的な文章にし、説明は不要です。"
    )


def _generate_demo_instruction(seed_phrase: str, *, model: str | None, lang: str,
                               owner_id: str | None = None, settings: dict | None = None,
                               transport: httpx.MockTransport | None = None) -> str:
    # No env fallback and no literal: both named ovms models, so an unconfigured
    # demo asked a withdrawn provider for its instruction. provider_for_model
    # reads the Stage 1 default when the model is None, which is the same answer
    # every other caller gets.
    if settings is None:
        settings = _db.get_model_settings()
    provider, model_id = provider_for_model(model or None, stage="stage1", settings=settings)
    # One deadline for every provider: a request worker is not held for minutes
    # over a one-line demo prompt when a provider stops answering.
    timeout = request_timeout_seconds()
    system = _demo_instruction_system(lang)
    if provider == "chatgpt":
        from ...chatgpt_provider import pin, request, transport_error

        if owner_id is None:
            raise ChatGPTError("chatgpt_not_connected")
        # Reuse the core's short text LLM action and its single-result schema.
        action = {"tag": "generate_sketch", "payload": {"prompt": {
            "system": system,
            "message": seed_phrase,
            "response_schema": {
                "type": "object", "properties": {"instruction": {"type": "string"}},
                "required": ["instruction"],
            },
        }}}
        deadline = time.monotonic() + timeout
        try:
            profile_id, generation = pin(owner_id)
            from ...model_settings import chatgpt_routing_context, chatgpt_routing_error, send_target
            context = chatgpt_routing_context(owner_id, profile_id=profile_id, generation=generation)
            target = send_target(model, stage="stage1", settings=settings, operation="demo", sign_in=context)
            if not target["offered"]:
                raise ChatGPTError(chatgpt_routing_error(target.get("reason")))
            answer = asyncio.run(request(
                owner_id, profile_id, generation, model_id, action, deadline, 512 * 1024,
                purpose="llm", transport=transport, images=[],
            ))
            text = json.loads(answer)["instruction"].strip().strip("\"'“”‘’")
        except (TimeoutError, httpx.TimeoutException):
            raise transport_error("timeout") from None
        except httpx.HTTPError:
            raise transport_error("unavailable") from None
        except (ValueError, KeyError, TypeError, AttributeError):
            raise ChatGPTError("chatgpt_response_invalid") from None
        if not text:
            raise ChatGPTError("chatgpt_response_invalid")
        return text
    connection = connection_for(provider, settings)
    if connection.get("requires_api_key") and not connection.get("api_key"):
        raise ValueError(f"{provider} API key is not configured")
    # Asked as the colophon is (provider_wire): no temperature for Claude, which
    # claude-sonnet-5 refuses with a 400, nor for Gemini, which is tuned for its
    # default; room for the thinking Claude 5 does unasked and Gemini counts.
    try:
        _, response, read = send_text(connection, model_id, system=system, text=seed_phrase,
                                      images=[], temperature=0.9, max_tokens=180, timeout=timeout, transport=transport)
        response.raise_for_status()
    except httpx.TimeoutException as exc:
        raise TimeoutError("Demo instruction provider timed out") from exc
    except (httpx.HTTPError, ProviderResponseTooLarge) as exc:
        raise ProviderFailure("Demo instruction provider failed") from exc
    if read["outcome"] != "answer":
        cause = ValueError(read.get("detail") or "demo instruction answer is malformed")
        raise ProviderFailure("Demo instruction answer is malformed") from cause
    # Gemma returns its thoughts as parts beside the answer; they are not read.
    text = read["text"]
    text = text.strip().strip("\"'“”‘’")
    if not text:
        raise ProviderFailure("Demo instruction answer is empty") from ValueError("empty demo instruction")
    return text


@authenticated_router.post("/api/demo/instruction", response_model=DemoInstructionResponse, summary="Get a demo instruction from a seed phrase", responses={
    403: {"description": "Model not offered or ChatGPT request refused"},
    500: {"description": "Unexpected server failure"},
    502: {"description": "Provider request or response failed"},
    503: {"description": "ChatGPT unavailable or rate admission or accounting failed"},
    504: {"description": "Provider timed out"},
})
def api_demo_instruction(req: DemoInstructionBody, actor: dict = Depends(_current_user)) -> DemoInstructionResponse:
    """Ask the chosen model for one short demo instruction, written from the seed phrase.

    Requires a signed-in user. Responds 403 when the model is not offered to the
    caller, or when a ChatGPT request is refused; 503 when the ChatGPT connection
    is unavailable or times out. The 403 for a refused ChatGPT request and the
    503 carry the error code and the next action in their details; the 403 for a
    model that is not offered has a plain message. Returns 422 for invalid input
    or configuration, 502 for provider failures, 503 for rate admission or
    accounting failures, 504 for a timeout and 500 for unexpected errors.
    """
    settings = _db.get_model_settings()
    resolved = provider_for_model(req.model or None, stage="stage1", settings=settings)
    # The personal connection checks the pinned registration and publication
    # inside request(), returning its typed refusal instead of a generic 403.
    if resolved[0] != "chatgpt" and not _model_offered_to(
        actor, req.model, stage="stage1", purpose="llm", settings=settings, resolved=resolved, operation="demo",
    ):
        raise HTTPException(status_code=403, detail=MODEL_NOT_OFFERED_DETAIL)
    instruction_lang = _resolve_instruction_lang(
        req.seed_phrase,
        _normalize_instruction_lang(req.instruction_lang),
        ui_lang=_normalize_ui_lang(req.ui_lang),
    )
    try:
        instruction = _generate_demo_instruction(
            req.seed_phrase, model=req.model, lang=instruction_lang, owner_id=actor["id"], settings=settings,
        )
    except ChatGPTError as error:
        raise chatgpt_vision_error(error) from None
    except ProviderFailure as error:
        raise _unexpected_http_error("demo instruction", 502) from error
    except TimeoutError as error:
        detail = ("お手本の文の生成がタイムアウトしました。もう一度お試しください。"
                  if req.ui_lang and req.ui_lang.lower().startswith("ja")
                  else "The demo instruction timed out. Please try again.")
        raise HTTPException(status_code=504, detail=detail) from error
    except (RateLimitUnavailable, RateAccountingUnavailable) as error:
        raise HTTPException(status_code=503, detail="Please try again later.") from error
    except ValueError as error:
        raise HTTPException(status_code=422, detail=str(error)) from error
    except Exception as e:  # noqa: BLE001
        raise _unexpected_http_error("demo instruction", 500) from e
    return DemoInstructionResponse(instruction=instruction)
