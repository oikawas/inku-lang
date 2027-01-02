"""Endpoints for the me group, moved out of api.py unchanged."""

from __future__ import annotations

from typing import Annotated

from fastapi import APIRouter, Depends, HTTPException, Path
from pydantic import BaseModel, Field
from sqlalchemy.exc import IntegrityError
from ... import db as _db
from ...batch_limits import BATCH_LIMITS
from ...error_detail import error_detail
from ...persistence.settings import _SETTINGS_DEFAULTS
from ..common import _unexpected_http_error, _unique_conflict
from ..deps import _admin_user, _current_user, _session_token
from ..models import UserAccountItem


router = APIRouter(dependencies=[Depends(_current_user)])
_TEMPLATE_LIMITS = _SETTINGS_DEFAULTS["limits"]["export_templates"]
_DEMO_DEFAULTS = _SETTINGS_DEFAULTS["demo_settings"]
_DEMO_LIMITS = _SETTINGS_DEFAULTS["limits"]["demo_settings"]


class UserProfileUpdateBody(BaseModel):
    email: str | None = Field(
        default=None,
        min_length=1,
        description="New email address. Null or omitted leaves it unchanged. A whitespace-only value is rejected with 400.",
    )
    password: str | None = Field(
        default=None,
        min_length=8,
        description=(
            "New password, at least 8 characters. Null or omitted leaves the password unchanged. "
            "Changing it requires current_password and signs out the account's other sessions."
        ),
    )
    current_password: str | None = Field(
        default=None,
        min_length=1,
        description="The current password. Required when password is set; a wrong value is rejected with 400.",
    )


class UserSettingsBody(BaseModel):
    ui_theme: str | None = Field(
        default=None,
        description="Interface theme, `light` or `dark`. Null or omitted leaves it unchanged; other values are rejected with 400.",
    )
    ui_mode: str | None = Field(
        default=None,
        description="Interface mode, `simple`, `full` or `custom`. Null or omitted leaves it unchanged; other values are rejected with 400.",
    )
    ui_custom: dict[str, bool] | None = Field(
        default=None,
        description=(
            "Custom interface switches, as a map from area name to true or false. Accepted keys are input_modes, "
            "drawing_settings, ddl_tools, detail_status, work_tools, history and auxiliary. Null or omitted leaves it unchanged."
        ),
    )
    tooltips_enabled: bool | None = Field(
        default=None,
        description="Whether tooltips are shown. Null or omitted leaves it unchanged.",
    )
    download_folder_enabled: bool | None = Field(
        default=None,
        description="Whether downloads are saved into a named folder. Null or omitted leaves it unchanged.",
    )
    download_folder_name: str | None = Field(
        default=None,
        description="Name of the download folder, up to 240 characters. Null or omitted leaves it unchanged.",
    )
    settings_tab: str | None = Field(
        default=None,
        description=(
            "Settings tab to open by default: chatgpt, models, db, plugins, users, export, demo, examples, misc, "
            "server_misc, logs or limits. Null or omitted leaves it unchanged; other values are rejected with 400."
        ),
    )
    model_settings: dict | None = Field(
        default=None,
        description="Model settings for the account. Null or omitted leaves them unchanged.",
    )
    history_strip_fields: list[str] | None = Field(
        default=None,
        description=(
            "Fields printed under each history thumbnail, in display order. Allowed values are generation, model, "
            "engine_version and bytes, at most three, with no repeats. An empty list hides them all. "
            "Null or omitted leaves it unchanged; an invalid list is rejected with 400."
        ),
    )


class BatchPromptHistoryBody(BaseModel):
    items: list[str] = Field(
        default_factory=list,
        description=(
            "Batch prompts to store, replacing the saved list. Each item is trimmed, and blank or repeated items "
            "are dropped. Only the first 50 are kept, and an item longer than 20,000 characters among them is rejected with 400."
        ),
    )


class BatchPromptHistoryResponse(BaseModel):
    items: list[str] = Field(
        default_factory=list,
        description="The saved batch prompts after normalization, in the order they are kept.",
    )


class ExportTemplateItem(BaseModel):
    id: str = Field(
        ...,
        min_length=1,
        max_length=_TEMPLATE_LIMITS["id"],
        description="Template identifier, 1 to 80 characters. A repeated id in the same list is dropped.",
    )
    name: str = Field(..., min_length=1, max_length=_TEMPLATE_LIMITS["name"], description="Display name, 1 to 80 characters.")
    description: str = Field(
        default="",
        max_length=_TEMPLATE_LIMITS["description"],
        description="Optional note about the template, up to 240 characters. Defaults to an empty string.",
    )
    y_px: int = Field(
        ...,
        ge=_TEMPLATE_LIMITS["y_px"]["min"],
        le=_TEMPLATE_LIMITS["y_px"]["max"],
        description="Height of the exported image in pixels, from 64 to 12000.",
    )


class ExportTemplatesBody(BaseModel):
    templates: list[ExportTemplateItem] = Field(
        default_factory=list,
        description=(
            "Export templates. At most 20 are kept, and repeated ids are dropped. "
            "An empty list gives the three built-in PNG templates (1080, 2160 and 4320 px)."
        ),
    )


class ExampleDescriptionsUpdateBody(BaseModel):
    ja: list[str] | None = Field(
        default=None,
        description=(
            "Japanese example descriptions, in the order they are shown: at most 10, each up to 4,096 characters. "
            "Blank ones are dropped and an empty list is kept. Null puts the built-in Japanese examples back; omitted leaves them as they are."
        ),
    )
    en: list[str] | None = Field(
        default=None,
        description="English example descriptions, by the same rules. Null puts the built-in English examples back; omitted leaves them as they are.",
    )


class ExampleDescriptionsResponse(BaseModel):
    ja: list[str] = Field(description="The user's Japanese example descriptions, or the built-in ones where the user changed none.")
    en: list[str] = Field(description="The user's English example descriptions, or the built-in ones where the user changed none.")


class PluginStorageBody(BaseModel):
    storage: dict = Field(
        default_factory=dict,
        description=(
            "Saved plugin data, keyed by plugin id. A plugin id is 1 to 80 characters of letters, digits, "
            "hyphens, underscores or dots, and each value must be an object. The whole map is limited to 20,000 bytes of JSON."
        ),
    )


class PluginValueBody(BaseModel):
    value: dict = Field(
        default_factory=dict,
        description="The data object to store for one plugin. It replaces that plugin's saved data. The whole saved map, including other plugins, must stay within 20,000 bytes of JSON.",
    )


class DemoSettingsBody(BaseModel):
    save_db: bool = Field(default=_DEMO_DEFAULTS["save_db"], description="Whether demo runs save their results to the database. Defaults to false.")
    save_files: bool = Field(default=_DEMO_DEFAULTS["save_files"], description="Whether demo runs save their result files. Defaults to false.")
    prompt_provider: str = Field(
        default=_DEMO_DEFAULTS["prompt_provider"],
        min_length=1,
        description="Provider of the prompt model used by demo runs, such as `nvidia`. Must not be blank.",
    )
    prompt_model: str = Field(
        default=_DEMO_DEFAULTS["prompt_model"],
        min_length=1,
        description=(
            "Prompt model used by demo runs. If the value carries a provider prefix, that prefix is used as the provider."
        ),
    )
    seed_phrase: str = Field(
        default=_DEMO_DEFAULTS["seed_phrase"],
        min_length=1,
        max_length=_DEMO_LIMITS["seed_phrase"],
        description="Seed text that the demo prompt is built from, 1 to 1,000 characters.",
    )
    interval_seconds: int = Field(
        default=_DEMO_DEFAULTS["interval_seconds"],
        ge=_DEMO_LIMITS["interval_seconds"]["min"],
        le=_DEMO_LIMITS["interval_seconds"]["max"],
        description="Seconds between demo runs, from 1 to 3600. Defaults to 30.",
    )
    timeout_seconds: int = Field(
        default=_DEMO_DEFAULTS["timeout_seconds"],
        ge=_DEMO_LIMITS["timeout_seconds"]["min"],
        le=_DEMO_LIMITS["timeout_seconds"]["max"],
        description="Time limit in seconds for a demo run, from 60 to 86400. Defaults to 3600.",
    )


class GroupPeer(BaseModel):
    """A person the caller may name when sharing a work."""

    id: str = Field(description="Account id of a member of the caller's user group.")
    username: str = Field(description="Sign-in name of that member.")


@router.get("/api/auth/me/group-peers", response_model=list[GroupPeer], summary="List user group members for sharing")
def api_me_group_peers(actor: dict = Depends(_current_user)) -> list[GroupPeer]:
    """List the members of the caller's own user group, so a work can be shared by name.

    Any signed-in user may call it. It lists only the caller's user group; the
    whole account list stays with GET /api/users.
    """
    return [GroupPeer(**peer) for peer in _db.list_group_peers(actor["id"])]


@router.get("/api/auth/me", response_model=UserAccountItem, summary="Get the signed-in account")
def api_auth_me(actor: dict = Depends(_current_user)) -> UserAccountItem:
    """Return the account of the signed-in user, with its permission groups and user group.

    Requires a valid session; a missing or unknown session is rejected with 401.
    """
    return UserAccountItem(**actor)


@router.patch("/api/auth/me/settings", response_model=UserAccountItem, summary="Update display settings")
def api_auth_me_settings(body: UserSettingsBody, actor: dict = Depends(_current_user)) -> UserAccountItem:
    """Update the signed-in user's interface and display settings, leaving omitted fields unchanged.

    Returns the updated account. An invalid value is rejected with 400.
    """
    try:
        user = _db.update_user_settings(
            actor["id"],
            ui_theme=body.ui_theme,
            ui_mode=body.ui_mode,
            ui_custom=body.ui_custom,
            tooltips_enabled=body.tooltips_enabled,
            download_folder_enabled=body.download_folder_enabled,
            download_folder_name=body.download_folder_name,
            settings_tab=body.settings_tab,
            model_settings=body.model_settings,
            history_strip_fields=body.history_strip_fields,
        )
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e
    if not user:
        raise HTTPException(status_code=404, detail="user not found")
    return UserAccountItem(**user)


class DrawOptionsForTabBody(BaseModel):
    options: dict = Field(description="A saved work's recorded drawing choices, as the history returns them in `draw_options`. Unknown choices are null.")
    tab: str = Field(description="The input tab the choices go to: `describe`, `image`, `batch_text` or `batch_image`.")


class DrawOptionsForTabResponse(BaseModel):
    options: dict = Field(description="The tab's choices: wild from the signed-in user's tab default (off if absent), other recorded values, off for an unrecorded on/off choice, and the tab default for any other unrecorded choice.")


@router.post("/api/auth/me/draw-options/for-tab", response_model=DrawOptionsForTabResponse,
             summary="Choices to adopt from a saved work")
def api_auth_me_draw_options_for_tab(body: DrawOptionsForTabBody,
                                     actor: dict = Depends(_current_user)) -> DrawOptionsForTabResponse:
    """Return the choices an input tab takes when a saved work is opened.

    An unknown tab is rejected with 400.
    """
    from ...verified_model_catalog import core_catalog
    # The account projection has already normalized the settings, defaults included.
    defaults = (actor.get("model_settings") or {}).get("draw_defaults") or {}
    if body.tab not in defaults:
        raise HTTPException(status_code=400, detail="invalid_tab")
    answer = core_catalog("options_for_recorded", options=body.options, tab=body.tab, defaults=defaults)
    return DrawOptionsForTabResponse(options=answer["options"])


@router.patch("/api/auth/me/profile", response_model=UserAccountItem, summary="Update own email or password", responses={500: {"description": "Unexpected server failure"}})
def api_auth_me_profile(
    body: UserProfileUpdateBody,
    actor: dict = Depends(_current_user),
    token: str = Depends(_session_token),
) -> UserAccountItem:
    """Change the signed-in user's email address and, with the current password, the password.

    A password change signs out the account's other sessions and keeps the session that made the
    request. Returns the updated account. A wrong current password or a whitespace-only email is rejected
    with 400, a password under 8 characters with 422, a duplicate email returns 409, and an
    unexpected failure returns 500.
    """
    try:
        user = _db.update_current_user_profile(
            actor["id"],
            email=body.email,
            password=body.password,
            current_password=body.current_password,
            keep_session_token=token,
        )
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e
    except IntegrityError as e:
        if _unique_conflict(e):
            raise HTTPException(status_code=409, detail="account already exists") from e
        raise _unexpected_http_error("profile update", 500) from e
    except Exception as e:  # noqa: BLE001
        raise _unexpected_http_error("profile update", 500) from e
    if not user:
        raise HTTPException(status_code=404, detail="user not found")
    return UserAccountItem(**user)


@router.get("/api/auth/me/settings-defaults", summary="Get shared settings defaults")
def api_auth_me_settings_defaults() -> dict:
    """Return the core's settings defaults and limits, and the Server's Web batch input limits."""
    return {**_SETTINGS_DEFAULTS, "limits": {**_SETTINGS_DEFAULTS["limits"], "web_batch": BATCH_LIMITS}}


@router.get(
    "/api/auth/me/batch-prompt-history",
    response_model=BatchPromptHistoryResponse,
    summary="Get batch prompt history",
)
def api_auth_me_batch_prompt_history(actor: dict = Depends(_current_user)) -> BatchPromptHistoryResponse:
    """Return the batch prompts saved for the signed-in user."""
    return BatchPromptHistoryResponse(items=_db.get_user_batch_prompt_history(actor["id"]))


@router.put(
    "/api/auth/me/batch-prompt-history",
    response_model=BatchPromptHistoryResponse,
    summary="Replace batch prompt history",
)
def api_auth_me_update_batch_prompt_history(
    body: BatchPromptHistoryBody,
    actor: dict = Depends(_current_user),
) -> BatchPromptHistoryResponse:
    """Replace the signed-in user's saved batch prompts with the list sent, after normalization.

    Returns the stored list. An item that is too long is rejected with 400.
    """
    try:
        items = _db.update_user_batch_prompt_history(actor["id"], body.items)
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e
    if items is None:
        raise HTTPException(status_code=404, detail="user not found")
    return BatchPromptHistoryResponse(items=items)


@router.get("/api/auth/me/export-templates", response_model=ExportTemplatesBody, summary="Get export templates")
def api_auth_me_export_templates(actor: dict = Depends(_current_user)) -> ExportTemplatesBody:
    """Return the export templates saved for the signed-in user."""
    return ExportTemplatesBody(templates=_db.get_user_export_templates(actor["id"]))


@router.put("/api/auth/me/export-templates", response_model=ExportTemplatesBody, summary="Replace export templates")
def api_auth_me_update_export_templates(
    body: ExportTemplatesBody,
    actor: dict = Depends(_current_user),
) -> ExportTemplatesBody:
    """Replace the signed-in user's export templates with the list sent, after normalization.

    Returns the stored list. A template with a field outside the stated ranges or lengths is rejected
    with 422, and another invalid template with 400.
    """
    try:
        templates = _db.update_user_export_templates(
            actor["id"],
            [item.model_dump() for item in body.templates],
        )
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e
    if templates is None:
        raise HTTPException(status_code=404, detail="user not found")
    return ExportTemplatesBody(templates=templates)


@router.get("/api/auth/me/example-descriptions", response_model=ExampleDescriptionsResponse,
            summary="Get example descriptions")
def api_auth_me_example_descriptions(actor: dict = Depends(_current_user)) -> ExampleDescriptionsResponse:
    """Return the example descriptions the signed-in user may start a new work from, in Japanese and English."""
    return ExampleDescriptionsResponse(**_db.get_user_example_descriptions(actor["id"]))


@router.put("/api/auth/me/example-descriptions", response_model=ExampleDescriptionsResponse,
            summary="Replace example descriptions")
def api_auth_me_update_example_descriptions(
    body: ExampleDescriptionsUpdateBody,
    actor: dict = Depends(_current_user),
) -> ExampleDescriptionsResponse:
    """Replace the signed-in user's example descriptions in the languages given, and return both languages.

    A language left out stays as it is, and null puts its built-in examples back. More than 10 in a language, or one over
    4,096 characters, is rejected with 400.
    """
    try:
        return ExampleDescriptionsResponse(**_db.update_user_example_descriptions(actor["id"], body.model_dump(exclude_unset=True)))
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e


@router.get("/api/auth/me/plugin-storage", response_model=PluginStorageBody, summary="Get plugin storage")
def api_auth_me_plugin_storage(actor: dict = Depends(_current_user)) -> PluginStorageBody:
    """Return the plugin data saved for the signed-in user, keyed by plugin id."""
    return PluginStorageBody(storage=_db.get_user_plugin_storage(actor["id"]))


@router.put("/api/auth/me/plugin-storage", response_model=PluginStorageBody, summary="Replace all plugin storage")
def api_auth_me_update_plugin_storage(
    body: PluginStorageBody,
    actor: dict = Depends(_admin_user),
) -> PluginStorageBody:
    """Replace all plugin data saved for the signed-in administrator with the map sent.

    Requires an administrator. Invalid plugin ids, values or total size are rejected with 400.
    """
    try:
        storage = _db.update_user_plugin_storage(actor["id"], body.storage)
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e
    if storage is None:
        raise HTTPException(status_code=404, detail="user not found")
    return PluginStorageBody(storage=storage)


@router.put(
    "/api/auth/me/plugin-storage/{plugin_id}",
    response_model=PluginStorageBody,
    summary="Replace one plugin's data",
)
def api_auth_me_update_plugin_value(
    plugin_id: Annotated[
        str,
        Path(description="Plugin id whose saved data is replaced. Up to 80 characters of letters, digits, hyphens, underscores or dots."),
    ],
    body: PluginValueBody,
    actor: dict = Depends(_admin_user),
) -> PluginStorageBody:
    """Replace the saved data of one plugin for the signed-in administrator, leaving other plugins unchanged.

    Requires an administrator. Returns the whole stored map. An invalid plugin id, value or total
    size is rejected with 400.
    """
    try:
        storage = _db.update_user_plugin_value(actor["id"], plugin_id, body.value)
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e
    if storage is None:
        raise HTTPException(status_code=404, detail="user not found")
    return PluginStorageBody(storage=storage)


@router.get("/api/auth/me/demo-settings", response_model=DemoSettingsBody, summary="Get demo settings")
def api_auth_me_demo_settings(actor: dict = Depends(_current_user)) -> DemoSettingsBody:
    """Return the demo run settings saved for the signed-in user."""
    return DemoSettingsBody(**_db.get_user_demo_settings(actor["id"]))


@router.put("/api/auth/me/demo-settings", response_model=DemoSettingsBody, summary="Replace demo settings")
def api_auth_me_update_demo_settings(
    body: DemoSettingsBody,
    actor: dict = Depends(_current_user),
) -> DemoSettingsBody:
    """Save the demo run settings for the signed-in user and return them after normalization.

    A value outside the stated ranges or lengths is rejected with 422, and another invalid value with 400.
    """
    try:
        settings = _db.update_user_demo_settings(actor["id"], body.model_dump())
    except ValueError as e:
        raise HTTPException(status_code=400, detail=error_detail(e)) from e
    if settings is None:
        raise HTTPException(status_code=404, detail="user not found")
    return DemoSettingsBody(**settings)
