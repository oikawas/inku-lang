"""Helpers shared by more than one router group: language, build and model naming."""

from __future__ import annotations

import importlib.metadata
import os
from pathlib import Path
from fastapi import HTTPException
from ..build_info import build_number
from ..error_detail import MODEL_NOT_OFFERED_DETAIL  # noqa: F401  (re-exported to the routes)
from ..languages import SUPPORTED_INSTRUCTION_LANGS, normalize_instruction_lang, resolve_instruction_lang
from ..verified_model_catalog import core_catalog
from .. import db as _db
from .deps import _logger


# The build this process started as. Every drawing used to read the file again,
# so during a deploy a work drawn by the old code could be stamped with the new
# number (11-28 review D9). A deploy restarts the process, which reads it anew.
_BUILD_NUMBER = build_number()


def _build_number() -> str | None:
    """The build number this process started with; api.py and the pipeline modules import it from here."""
    return _BUILD_NUMBER


def _app_version() -> str:
    """Read the application version from web/APP_VERSION, the single source.

    The same file feeds the UI (through the vite define) and the CLI, so the
    version shown on screen and the version reported by /api/info cannot drift.
    This is the development version of the running tree; the released
    distribution version is a different thing and lives in _release_version.
    """
    # Same depth as _build_number: api_core/common.py -> inku_server -> src ->
    # server -> repository root.
    path = Path(__file__).resolve().parents[4] / "web" / "APP_VERSION"
    try:
        return path.read_text(encoding="utf-8").strip() or "unknown"
    except OSError:
        return "unknown"


def _release_version() -> str:
    """Report the installed distribution version, which pyproject.toml owns.

    This moves only when a release is tagged, so it lags the application version
    on purpose while releases are on hold.
    """
    try:
        return importlib.metadata.version("inku-server")
    except importlib.metadata.PackageNotFoundError:
        return "0.0.0+unknown"


_APP_VERSION = _app_version()
_RELEASE_VERSION = _release_version()


def _unexpected_http_error(operation: str, status_code: int) -> HTTPException:
    _logger.exception("%s failed", operation)
    detail = f"{operation} failed"
    return HTTPException(status_code=status_code, detail=detail)


def _unique_conflict(error: Exception) -> bool:
    original = getattr(error, "orig", error)
    code = getattr(original, "sqlite_errorcode", None)
    return code in (1555, 2067) or getattr(original, "sqlstate", None) == "23505" or getattr(original, "pgcode", None) == "23505"


def _normalize_instruction_lang(value: str | None, *, default: str = "ja") -> str:
    try:
        return normalize_instruction_lang(value, default=default)
    except ValueError:
        raise HTTPException(status_code=422, detail=f"unsupported instruction language: {value}")


def _resolve_instruction_lang(text: str, requested: str, *, ui_lang: str | None = None) -> str:
    fallback = ui_lang if ui_lang in SUPPORTED_INSTRUCTION_LANGS else "ja"
    return resolve_instruction_lang(text, requested, fallback=fallback)


def _normalize_ui_lang(value: str | None) -> str | None:
    lang = (value or "").strip().lower()
    if not lang:
        return None
    return lang[:32]


def _resolved_vision_model(model: str | None, actor: dict | None = None) -> str:
    """Keep explicit references for the resolver; qualify only the actor's default."""
    if model:
        return str(model).strip()
    return _resolved_default_model("vision", actor)


def _resolved_default_model(stage: str, actor: dict | None, *, model_settings: dict | None = None) -> str:
    settings = (actor or {}).get("model_settings") or {}
    return core_catalog("resolve_stage_default", stage=stage, user_settings=settings,
                        providers=(model_settings if model_settings is not None else _db.get_model_settings()).get("providers", {}))["ref"]


def _model_metadata(*, stage1_model: str | None = None, stage2_model: str | None = None) -> dict[str, str]:
    metadata: dict[str, str] = {}
    if stage1_model:
        metadata["stage1_model"] = stage1_model
    if stage2_model:
        metadata["stage2_model"] = stage2_model
    return metadata


def _env_flag(name: str, default: bool = False) -> bool:
    value = os.getenv(name)
    if value is None:
        return default
    return value.strip().lower() in {"1", "true", "yes", "on"}


# What every route that calls a model answers when the model is withheld; the
# Web says it in the page's language.
# A redraw from the description of a work its edited DDL holds would throw the
# edits away; the pipeline's fork from the description is the way back.
DESCRIPTION_LOCKED_DETAIL = {
    "code": "description_locked",
    "message": "The parent work is held by its edited DDL; start a new variation from its description instead.",
}



def _model_offered_to(actor: dict | None, model_ref: str | None, *, stage: str, purpose: str, settings: dict, operation: str | None = None,
                      resolved: tuple[str, str] | None = None, normalized_settings: dict | None = None) -> bool:
    """Whether the server will call this model with its own credentials for `actor`.

    Administrators may name any configured model: they choose what to offer
    and try a model before offering it. Everyone else gets the models an
    active provider lists and the administrator has left switched on. Switching
    a model off used to take it out of the menus only, so a request that named
    it -- or named a model no provider lists -- still reached the provider, on
    the server's account.
    """
    from ..model_settings import chatgpt_routing_context, send_target
    reference = f"{resolved[0]}:{resolved[1]}" if resolved else model_ref
    kwargs = {"stage": stage, "settings": settings, "normalized_settings": normalized_settings,
              "operation": {"vision": "vision_advice", None: "pipeline"}.get(operation, operation),
              "effect": "write_image_ddl" if purpose == "vision" else "generate_normalized_ddl"}
    target = send_target(reference, **kwargs)
    if target["provider"] == "chatgpt":
        if actor is None:
            return False
        from ..chatgpt_store import ChatGPTError
        try:
            sign_in = chatgpt_routing_context(actor["id"], profile_id=settings.get("chatgpt_profile_id"),
                                              generation=settings.get("chatgpt_generation"))
        except ChatGPTError as error:
            if error.code == "chatgpt_not_connected":
                return False
            raise
        target = send_target(reference, sign_in=sign_in, **kwargs)
        return target["offered"]
    if (target.get("reason") in {"provider_selection_required", "provider_not_found", "provider_url_invalid", "provider_configuration_invalid"}
            or (target.get("connection") is not None and not target["connection"].get("base_url"))):
        return False
    if actor is not None and _db.has_permission_group(actor, "admins"):
        return True
    return target["offered"]
