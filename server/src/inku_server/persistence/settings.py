"""Persistence-owned storage for generic application settings."""

from __future__ import annotations

import json
import os
import threading
from copy import deepcopy
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Callable

from sqlalchemy.orm import Session

from ..model_settings import update_user_model_settings
from ..saved_work import saved_work
from .schema import AppSettingRow, UserAccountRow, UserGroupRow

LEGACY_CANVAS_STORAGE_KEY = "canvas-aspect"


SETTINGS_TABS = {
    "chatgpt",
    "models",
    "db",
    "plugins",
    "users",
    "export",
    "demo",
    "examples",
    "misc",
    "server_misc",
    "logs",
    "limits",
}
UI_MODES = {"simple", "full", "custom"}
UI_CUSTOM_KEYS = {
    "input_modes",
    "drawing_settings",
    "ddl_tools",
    "detail_status",
    "work_tools",
    "history",
    "auxiliary",
}
# What the history strip prints under each thumbnail. The order is the order the
# strip reads them in, so it is a list here rather than a set; at most
# HISTORY_STRIP_FIELD_LIMIT of them, and an empty list is a choice, not an
# absence. The web half of this pair is web/src/lib/historyStripFields.ts.
_SETTINGS_DEFAULTS = saved_work({"action": "settings_defaults"})
HISTORY_STRIP_FIELDS = tuple(_SETTINGS_DEFAULTS["limits"]["history_strip_fields"]["allowed"])
HISTORY_STRIP_FIELD_LIMIT = _SETTINGS_DEFAULTS["limits"]["history_strip_fields"]["count"]
HISTORY_STRIP_FIELDS_DEFAULT = _SETTINGS_DEFAULTS["history_strip_fields"]
# The core bounds past batch prompts on both read and write; the picker uses
# the normalized list the Server returns.
BATCH_PROMPT_HISTORY_LIMIT = _SETTINGS_DEFAULTS["limits"]["batch_prompt_history"]["count"]
BATCH_PROMPT_HISTORY_MAX_TEXT = _SETTINGS_DEFAULTS["limits"]["batch_prompt_history"]["text"]
DEMO_DEFAULT_SETTINGS = _SETTINGS_DEFAULTS["demo_settings"]
EXPORT_TEMPLATE_LIMIT = _SETTINGS_DEFAULTS["limits"]["export_templates"]["count"]
EXPORT_TEMPLATE_DEFAULTS = _SETTINGS_DEFAULTS["export_templates"]
EXAMPLE_DESCRIPTIONS_KEY_PREFIX = "example-descriptions:"
PLUGIN_STORAGE_MAX_BYTES = 20_000
OUTPUT_SAVE_SETTINGS_KEY = "output_save_settings"
OUTPUT_SAVE_DEFAULT_SETTINGS = {
    "enabled": True,
    "output_dir": str(
        Path(
            os.getenv(
                "INKU_OUTPUT_DIR",
                str(Path.home() / ".local" / "share" / "inku" / "outputs"),
            )
        )
    ),
    "png_size": int(os.getenv("INKU_OUTPUT_PNG_SIZE", "2160")),
}
RENDER_CONCURRENCY_SETTINGS_KEY = "render_concurrency_settings"
# INKU_RENDER_CONCURRENCY / INKU_CLIENT_FANOUT_LIMIT seed the first value only;
# once stored, the DB row is the source of truth (admin settings screen).
RENDER_CONCURRENCY_DEFAULT_SETTINGS = {
    "server_limit": int(os.getenv("INKU_RENDER_CONCURRENCY", "2")),
    "client_limit": int(os.getenv("INKU_CLIENT_FANOUT_LIMIT", "4")),
}
RENDER_CONCURRENCY_MIN = 1
RENDER_CONCURRENCY_MAX = 16
RENDER_LIMIT_SETTINGS_KEY = "render_limit_settings"
# Whether the description meter judges Japanese verse forms (the Server counts
# sounds) and English forms (the Server counts syllables). Both on by default.
DESCRIPTION_METER_SETTINGS_KEY = "description_meter_settings"
DESCRIPTION_METER_DEFAULT_SETTINGS = {"japanese": True, "english": True}
# Whether the Web warns, once after each sign-in, that painting from a picture
# sends the picture to the chosen model's provider (author, 2026-10-25). On by
# default; an administrator turns it off for everyone.
IMAGE_UPLOAD_NOTICE_SETTINGS_KEY = "image_upload_notice_settings"
IMAGE_UPLOAD_NOTICE_DEFAULT_SETTINGS = {"enabled": True}
# While locked, the Server refuses every request that would write (an
# administrator's switch, 2026-09-30: the saved records hold still while a copy
# of the database is counted and until the service stops for a migration).
DB_WRITE_LOCK_SETTINGS_KEY = "db_write_lock"
DB_WRITE_LOCK_DEFAULT_SETTINGS = {"locked": False}
THUMBNAIL_SETTINGS_KEY = "thumbnail_settings"
# Off by default: the second size doubles the rebuild and roughly quadruples the
# stored bytes, and is worth neither until someone is looking at the listing on
# a HiDPI screen.
# The parallelism is the administrator's to enter: nothing here reads the core
# count, and in a container the host's count is the wrong answer anyway.
THUMBNAIL_DEFAULT_SETTINGS = {
    "hidpi": False,
    "workers": 4,
}
THUMBNAIL_WORKERS_MIN = 1
THUMBNAIL_WORKERS_MAX = 16
LOG_RETENTION_SETTINGS_KEY = "log_retention_settings"
LOG_RETENTION_DEFAULT_SETTINGS = {
    "enabled": True,
    "retention_days": int(os.getenv("INKU_LOG_RETENTION_DAYS", "90")),
    "rotate": os.getenv("INKU_LOG_ROTATE", "daily"),
    "compress": True,
}
MODEL_SETTINGS_KEY = "model_connection_settings"
AUTH_SETTINGS_KEY = "auth_settings"
AUTH_DEFAULT_SETTINGS = {
    "local_enabled": True,
}
SINGLE_USER_SETTINGS_KEY = "single_user"


_SETTINGS_ERRORS = {
    "export_templates_not_list": "export templates must be a list",
    "export_template_not_object": "export template must be an object",
    "export_template_id_required": "export template id is required",
    "export_template_name_required": "export template name is required",
    "export_template_description_not_string": "export template description must be a string",
    "export_template_y_px_not_integer": "export template y_px must be an integer",
    "export_template_y_px_out_of_range": "export template y_px must be between 64 and 12000",
    "batch_prompt_history_not_list": "batch prompt history must be a list",
    "batch_prompt_history_not_string": "batch prompt history must contain strings",
    "batch_prompt_history_too_long": "batch prompt history item is too long",
    "example_descriptions_not_object": "example descriptions must be an object",
    "example_descriptions_not_list": "example descriptions must be a list",
    "example_description_not_string": "example descriptions must be strings",
    "example_description_too_long": "example description is too long",
    "example_descriptions_too_many": "too many example descriptions",
    "demo_settings_not_object": "demo settings must be an object",
    "demo_prompt_provider_required": "demo prompt provider is required",
    "demo_prompt_model_required": "demo prompt model is required",
    "demo_seed_phrase_not_string": "demo seed phrase must be a string",
    "demo_seed_phrase_required": "demo seed phrase is required",
    "demo_seed_phrase_too_long": "demo seed phrase is too long",
    "demo_interval_not_integer": "demo interval must be an integer",
    "demo_interval_out_of_range": "demo interval must be between 1 and 3600 seconds",
    "demo_timeout_not_integer": "demo timeout must be an integer",
    "demo_timeout_out_of_range": "demo timeout must be between 60 and 86400 seconds",
}


def _settings_rule(action: str, **fields) -> dict:
    answer = saved_work({"action": action, **fields})
    if answer.get("outcome") != "ok":
        raise ValueError(_SETTINGS_ERRORS.get(answer.get("code"), answer.get("reason", "invalid settings")))
    return answer


def normalize_history_strip_fields(value, *, mode: str = "refuse") -> list[str]:
    """The ordered fields the core permits, with an empty list preserved."""
    return _settings_rule("normalize_history_strip_fields", value=value)["fields"]


def normalize_batch_prompt_history(items: list[str], *, mode: str = "refuse") -> list[str]:
    return _settings_rule("normalize_batch_prompt_history", items=items, mode=mode)["items"]


@dataclass(frozen=True)
class UserBatchPromptHistoryStore:
    """Read and write one user's normalized batch prompt history."""

    session_factory: Callable[[], Session]

    def get(self, user_id: str) -> list[str]:
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return []
            try:
                parsed = json.loads(row.batch_prompt_history or "[]")
            except json.JSONDecodeError:
                return []
            return normalize_batch_prompt_history(parsed, mode="round")

    def update(self, user_id: str, items: list[str]) -> list[str] | None:
        prompts = normalize_batch_prompt_history(items)
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            row.batch_prompt_history = json.dumps(prompts, ensure_ascii=False)
            session.commit()
            return prompts


def normalize_demo_settings(settings: dict, *, mode: str = "refuse") -> dict:
    clean = _settings_rule("normalize_demo_settings", settings=settings, mode=mode)["settings"]
    # Values stored before prompt_provider existed carry the provider inside
    # prompt_model. Read both shapes, write the pair.
    from ..model_settings import split_model_ref

    prompt_prefix, prompt_bare = split_model_ref(str(clean["prompt_model"]), None)
    if prompt_prefix:
        clean["prompt_provider"] = prompt_prefix
        clean["prompt_model"] = prompt_bare
    return clean


@dataclass(frozen=True)
class UserDemoSettingsStore:
    """Read and write one user's normalized demo settings."""

    session_factory: Callable[[], Session]

    def get(self, user_id: str) -> dict:
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return dict(DEMO_DEFAULT_SETTINGS)
            try:
                parsed = json.loads(row.demo_settings or "{}")
            except json.JSONDecodeError:
                return dict(DEMO_DEFAULT_SETTINGS)
            return normalize_demo_settings(parsed, mode="round")

    def update(self, user_id: str, settings: dict) -> dict | None:
        clean = normalize_demo_settings(settings)
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            row.demo_settings = json.dumps(clean, ensure_ascii=False)
            session.commit()
            return clean


def normalize_export_templates(items: list[dict], *, mode: str = "refuse") -> list[dict]:
    return _settings_rule("normalize_export_templates", items=items, mode=mode)["items"]


@dataclass(frozen=True)
class UserExportTemplateStore:
    """Read and write one user's normalized export templates."""

    session_factory: Callable[[], Session]

    def get(self, user_id: str) -> list[dict]:
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return [dict(item) for item in EXPORT_TEMPLATE_DEFAULTS]
            try:
                parsed = json.loads(row.export_templates or "[]")
            except json.JSONDecodeError:
                return [dict(item) for item in EXPORT_TEMPLATE_DEFAULTS]
            return normalize_export_templates(parsed, mode="round")

    def update(self, user_id: str, items: list[dict]) -> list[dict] | None:
        clean = normalize_export_templates(items)
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            row.export_templates = json.dumps(clean, ensure_ascii=False)
            session.commit()
            return clean


def example_descriptions_key(user_id: str) -> str:
    """The app setting that holds one user's own example descriptions."""
    return f"{EXAMPLE_DESCRIPTIONS_KEY_PREFIX}{user_id}"


@dataclass(frozen=True)
class UserExampleDescriptionsStore:
    """Read and write one user's example descriptions, in Japanese and English.

    Only the languages the user changed are stored, so the others keep the
    texts the release ships.
    """

    app_settings: AppSettingsStore

    def get(self, user_id: str) -> dict[str, list[str]]:
        stored = self.app_settings.read(example_descriptions_key(user_id)) or {}
        return _settings_rule("normalize_example_descriptions", examples=stored, mode="round")["examples"]

    def update(self, user_id: str, examples: dict) -> dict[str, list[str]]:
        """Change only the languages given; None puts one back to the texts the release ships."""

        def change(stored: dict | None) -> dict:
            kept = _settings_rule("normalize_example_descriptions", examples=stored or {}, mode="round")["saved"]
            return _settings_rule("normalize_example_descriptions", examples={**kept, **examples}, mode="refuse")["saved"]

        self.app_settings.update(example_descriptions_key(user_id), change)
        return self.get(user_id)


def normalize_plugin_storage(storage: dict) -> dict:
    if not isinstance(storage, dict):
        raise ValueError("plugin storage must be an object")
    normalized: dict[str, dict] = {}
    for plugin_id, value in storage.items():
        if not isinstance(plugin_id, str) or not plugin_id:
            raise ValueError("plugin id must be a non-empty string")
        if len(plugin_id) > 80 or not all(ch.isalnum() or ch in "-_." for ch in plugin_id):
            raise ValueError("plugin id contains unsupported characters")
        if not isinstance(value, dict):
            raise ValueError("plugin storage values must be objects")
        normalized[plugin_id] = value
    raw = json.dumps(normalized, ensure_ascii=False)
    if len(raw.encode("utf-8")) > PLUGIN_STORAGE_MAX_BYTES:
        raise ValueError("plugin storage is too large")
    return normalized


def normalize_output_save_settings(settings: dict | None) -> dict:
    clean = dict(OUTPUT_SAVE_DEFAULT_SETTINGS)
    if not isinstance(settings, dict):
        return clean
    if "enabled" in settings:
        clean["enabled"] = bool(settings["enabled"])
    if "output_dir" in settings:
        raw_path = str(settings["output_dir"] or "").strip()
        if not raw_path:
            raise ValueError("output directory must not be empty")
        path = Path(raw_path).expanduser()
        if not path.is_absolute():
            raise ValueError("output directory must be an absolute path")
        clean["output_dir"] = str(path)
    if "png_size" in settings:
        try:
            png_size = int(settings["png_size"])
        except (TypeError, ValueError) as exc:
            raise ValueError("PNG size must be 1080 or 2160") from exc
        if png_size not in {1080, 2160}:
            raise ValueError("PNG size must be 1080 or 2160")
        clean["png_size"] = png_size
    return clean


def clamped_concurrency(value: object, key: str) -> int:
    try:
        number = int(value)  # type: ignore[arg-type]
    except (TypeError, ValueError) as exc:
        raise ValueError(f"{key} must be an integer") from exc
    if number < RENDER_CONCURRENCY_MIN or number > RENDER_CONCURRENCY_MAX:
        raise ValueError(
            f"{key} must be between {RENDER_CONCURRENCY_MIN} and "
            f"{RENDER_CONCURRENCY_MAX}"
        )
    return number


def normalize_render_concurrency_settings(settings: dict | None) -> dict:
    clean = dict(RENDER_CONCURRENCY_DEFAULT_SETTINGS)
    for key in ("server_limit", "client_limit"):
        clean[key] = clamped_concurrency(clean[key], key)
    if not isinstance(settings, dict):
        return clean
    for key in ("server_limit", "client_limit"):
        if key in settings:
            clean[key] = clamped_concurrency(settings[key], key)
    return clean


def normalize_description_meter_settings(settings: dict | None) -> dict:
    clean = dict(DESCRIPTION_METER_DEFAULT_SETTINGS)
    if isinstance(settings, dict):
        for key in clean:
            if isinstance(settings.get(key), bool):
                clean[key] = settings[key]
    return clean


def normalize_image_upload_notice_settings(settings: dict | None) -> dict:
    clean = dict(IMAGE_UPLOAD_NOTICE_DEFAULT_SETTINGS)
    if isinstance(settings, dict) and isinstance(settings.get("enabled"), bool):
        clean["enabled"] = settings["enabled"]
    return clean


def normalize_db_write_lock_settings(settings: dict | None) -> dict:
    clean = dict(DB_WRITE_LOCK_DEFAULT_SETTINGS)
    if isinstance(settings, dict) and isinstance(settings.get("locked"), bool):
        clean["locked"] = settings["locked"]
    return clean


def normalize_thumbnail_settings(settings: dict | None) -> dict:
    clean = dict(THUMBNAIL_DEFAULT_SETTINGS)
    if not isinstance(settings, dict):
        return clean
    if "hidpi" in settings:
        clean["hidpi"] = bool(settings["hidpi"])
    if "workers" in settings:
        try:
            workers = int(settings["workers"])
        except (TypeError, ValueError):
            workers = clean["workers"]
        clean["workers"] = max(
            THUMBNAIL_WORKERS_MIN, min(THUMBNAIL_WORKERS_MAX, workers)
        )
    return clean


def normalize_log_retention_settings(settings: dict | None) -> dict:
    clean = dict(LOG_RETENTION_DEFAULT_SETTINGS)
    if clean["rotate"] not in {"daily", "weekly", "monthly"}:
        clean["rotate"] = "daily"
    if clean["retention_days"] < 1:
        clean["retention_days"] = 90
    if not isinstance(settings, dict):
        return clean
    if "enabled" in settings:
        clean["enabled"] = bool(settings["enabled"])
    if "retention_days" in settings:
        try:
            retention_days = int(settings["retention_days"])
        except (TypeError, ValueError) as exc:
            raise ValueError("log retention days must be an integer") from exc
        if retention_days < 1 or retention_days > 3650:
            raise ValueError("log retention days must be between 1 and 3650")
        clean["retention_days"] = retention_days
    if "rotate" in settings:
        rotate = str(settings["rotate"] or "").strip().lower()
        if rotate not in {"daily", "weekly", "monthly"}:
            raise ValueError("log rotate must be daily, weekly, or monthly")
        clean["rotate"] = rotate
    if "compress" in settings:
        clean["compress"] = bool(settings["compress"])
    return clean


def normalize_auth_settings(
    settings: dict | None, defaults: dict | None = None
) -> dict:
    clean = dict(AUTH_DEFAULT_SETTINGS if defaults is None else defaults)
    if not isinstance(settings, dict):
        return clean
    if "local_enabled" in settings:
        clean["local_enabled"] = bool(settings["local_enabled"])
    return clean


def auth_defaults_from_env(getenv: Callable[[str, str], str]) -> dict:
    return {
        "local_enabled": getenv("INKU_AUTH_LOCAL_ENABLED", "true").lower()
        in ("true", "1", "yes"),
    }


@dataclass(frozen=True)
class UserPluginStorageStore:
    """Read and write one user's validated plugin storage."""

    session_factory: Callable[[], Session]

    def get(self, user_id: str) -> dict:
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return {}
            try:
                parsed = json.loads(row.plugin_storage or "{}")
            except json.JSONDecodeError:
                return {}
            if not isinstance(parsed, dict):
                return {}
            try:
                return normalize_plugin_storage(parsed)
            except ValueError:
                return {}

    def update(self, user_id: str, storage: dict) -> dict | None:
        clean = normalize_plugin_storage(storage)
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            row.plugin_storage = json.dumps(clean, ensure_ascii=False)
            session.commit()
            return clean

    def update_value(self, user_id: str, plugin_id: str, value: dict) -> dict | None:
        with self.session_factory() as session:
            session.connection().exec_driver_sql("BEGIN IMMEDIATE")
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            try:
                current = normalize_plugin_storage(json.loads(row.plugin_storage or "{}"))
            except (ValueError, TypeError) as error:
                raise ValueError("stored plugin storage is invalid") from error
            current[plugin_id] = value
            clean = normalize_plugin_storage(current)
            row.plugin_storage = json.dumps(clean, ensure_ascii=False)
            session.commit()
            return clean


@dataclass(frozen=True)
class AppSettingsStore:
    """Read and write JSON object settings through explicit runtime dependencies."""

    session_factory: Callable[[], Session]
    now_ms: Callable[[], int]

    def read(self, key: str) -> dict | None:
        with self.session_factory() as session:
            row = session.get(AppSettingRow, key)
            if not row:
                return None
            try:
                value = json.loads(row.value or "{}")
            except json.JSONDecodeError:
                return None
            return value if isinstance(value, dict) else None

    def write(self, key: str, value: dict) -> dict:
        with self.session_factory() as session:
            self._put(session, session.get(AppSettingRow, key), key, value)
            session.commit()
            return value

    def update(self, key: str, change: Callable[[dict | None], dict]) -> dict:
        """Read, change and write one setting under the SQLite write lock.

        A plain read followed by ``write`` loses whatever another writer stored
        in between; ``change`` gets the value as stored now and returns the value
        to store.
        """
        with self.session_factory() as session:
            if session.get_bind().dialect.name == "sqlite":
                session.connection().exec_driver_sql("BEGIN IMMEDIATE")
            row = session.get(AppSettingRow, key)
            try:
                current = json.loads(row.value or "{}") if row else None
            except json.JSONDecodeError:
                current = None
            value = change(current if isinstance(current, dict) else None)
            self._put(session, row, key, value)
            session.commit()
            return value

    def _put(self, session: Session, row: AppSettingRow | None, key: str, value: dict) -> None:
        if row:
            row.value = json.dumps(value, ensure_ascii=False)
            now = self.now_ms()
            row.at = max(now, (row.at or 0) + 1) if key == MODEL_SETTINGS_KEY else now
        else:
            session.add(AppSettingRow(
                key=key,
                value=json.dumps(value, ensure_ascii=False),
                at=self.now_ms(),
            ))


@dataclass(frozen=True)
class ModelSettingsStore:
    """Read and write model settings through their established transformations."""

    app_settings: AppSettingsStore
    normalize: Callable[[dict | None], dict]
    storage: Callable[[dict], dict]

    def get(self) -> dict:
        if not isinstance(self.app_settings, AppSettingsStore):
            return self.normalize(self.app_settings.read(MODEL_SETTINGS_KEY))
        from ..model_settings import _settings_environment
        factory = self.app_settings.session_factory
        with factory() as session:
            version = session.query(AppSettingRow.at).filter(AppSettingRow.key == MODEL_SETTINGS_KEY).scalar()
        key = (factory.kw.get("bind"), version, tuple(sorted(_settings_environment().items())))
        with _model_cache_lock:
            if key in _model_cache:
                return deepcopy(_model_cache[key])
        value = self.normalize(self.app_settings.read(MODEL_SETTINGS_KEY))
        with _model_cache_lock:
            _model_cache.clear()
            _model_cache[key] = deepcopy(value)
        return value

    def update(self, settings: dict) -> dict:
        stored = self.storage(settings)
        self.app_settings.write(MODEL_SETTINGS_KEY, stored)
        invalidate_model_cache()
        return self.normalize(stored)

    def change(self, change: Callable[[dict], dict]) -> dict:
        """Apply ``change`` to the settings as stored now, under the write lock.

        A caller that read the settings before slow work (a provider's model
        list) would otherwise write that old copy back over another
        administrator's change made meanwhile.
        """
        stored = self.app_settings.update(MODEL_SETTINGS_KEY, lambda current: self.storage(change(self.normalize(current))))
        invalidate_model_cache()
        return self.normalize(stored)


_model_cache_lock = threading.Lock()
_model_cache: dict[tuple, dict] = {}


def invalidate_model_cache() -> None:
    from ..model_settings import invalidate_model_settings_cache
    with _model_cache_lock:
        _model_cache.clear()
    invalidate_model_settings_cache()


@dataclass(frozen=True)
class AuthSettingsStore:
    """Read and write authentication switches with environment-seeded defaults."""

    app_settings: AppSettingsStore
    getenv: Callable[[str, str], str]

    def get(self) -> dict:
        defaults = auth_defaults_from_env(self.getenv)
        stored = self.app_settings.read(AUTH_SETTINGS_KEY)
        return normalize_auth_settings(stored, defaults)

    def update(self, local_enabled: bool) -> dict:
        clean = {"local_enabled": bool(local_enabled)}
        return self.app_settings.write(AUTH_SETTINGS_KEY, clean)


@dataclass(frozen=True)
class SingleUserPinStore:
    """Read and merge-write the account pinned by single-user mode."""

    app_settings: AppSettingsStore

    def get(self) -> str | None:
        return (self.app_settings.read(SINGLE_USER_SETTINGS_KEY) or {}).get("user_id")

    def update(self, user_id: str) -> str:
        stored = self.app_settings.read(SINGLE_USER_SETTINGS_KEY) or {}
        self.app_settings.write(
            SINGLE_USER_SETTINGS_KEY, {**stored, "user_id": user_id}
        )
        return user_id


@dataclass(frozen=True)
class OutputSaveSettingsStore:
    """Read and write normalized output-save settings."""

    app_settings: AppSettingsStore

    def get(self) -> dict:
        return normalize_output_save_settings(
            self.app_settings.read(OUTPUT_SAVE_SETTINGS_KEY)
        )

    def update(self, enabled: bool, output_dir: str, png_size: int) -> dict:
        clean = normalize_output_save_settings(
            {
                "enabled": enabled,
                "output_dir": output_dir,
                "png_size": png_size,
            }
        )
        return self.app_settings.write(OUTPUT_SAVE_SETTINGS_KEY, clean)


@dataclass(frozen=True)
class RenderConcurrencySettingsStore:
    """Read and write normalized render-concurrency settings."""

    app_settings: AppSettingsStore

    def get(self) -> dict:
        return normalize_render_concurrency_settings(
            self.app_settings.read(RENDER_CONCURRENCY_SETTINGS_KEY)
        )

    def update(self, server_limit: int, client_limit: int) -> dict:
        clean = normalize_render_concurrency_settings(
            {"server_limit": server_limit, "client_limit": client_limit}
        )
        return self.app_settings.write(RENDER_CONCURRENCY_SETTINGS_KEY, clean)


@dataclass(frozen=True)
class DescriptionMeterSettingsStore:
    """Read and write whether the description meter judges each language."""

    app_settings: AppSettingsStore

    def get(self) -> dict:
        return normalize_description_meter_settings(
            self.app_settings.read(DESCRIPTION_METER_SETTINGS_KEY)
        )

    def update(self, japanese: bool, english: bool) -> dict:
        clean = normalize_description_meter_settings({"japanese": japanese, "english": english})
        return self.app_settings.write(DESCRIPTION_METER_SETTINGS_KEY, clean)


@dataclass(frozen=True)
class ImageUploadNoticeSettingsStore:
    """Read and write whether the Web warns before painting from a picture."""

    app_settings: AppSettingsStore

    def get(self) -> dict:
        return normalize_image_upload_notice_settings(
            self.app_settings.read(IMAGE_UPLOAD_NOTICE_SETTINGS_KEY)
        )

    def update(self, enabled: bool) -> dict:
        clean = normalize_image_upload_notice_settings({"enabled": enabled})
        return self.app_settings.write(IMAGE_UPLOAD_NOTICE_SETTINGS_KEY, clean)


@dataclass(frozen=True)
class DbWriteLockSettingsStore:
    """Read and write whether the Server refuses every request that would write."""

    app_settings: AppSettingsStore

    def get(self) -> dict:
        return normalize_db_write_lock_settings(self.app_settings.read(DB_WRITE_LOCK_SETTINGS_KEY))

    def update(self, locked: bool) -> dict:
        return self.app_settings.write(DB_WRITE_LOCK_SETTINGS_KEY, normalize_db_write_lock_settings({"locked": locked}))


@dataclass(frozen=True)
class RenderLimitSettingsStore:
    """Read and merge-write normalized render-limit settings."""

    app_settings: AppSettingsStore
    normalize: Callable[[object], dict[str, int]]

    def get(self) -> dict[str, int]:
        return self.normalize(self.app_settings.read(RENDER_LIMIT_SETTINGS_KEY))

    def update(self, settings: dict) -> dict:
        """Merge a partial update over what is stored and normalize the result.

        Rounding happens before the write, so what comes back is what took effect --
        a caller that sent a self-contradicting set gets the corrected one, not its
        own input echoed.
        """
        def change(stored: dict | None) -> dict:
            current = self.normalize(stored)
            if isinstance(settings, dict):
                current.update(
                    {key: value for key, value in settings.items() if key in current}
                )
            return self.normalize(current)

        return self.app_settings.update(RENDER_LIMIT_SETTINGS_KEY, change)


@dataclass(frozen=True)
class ThumbnailSettingsStore:
    """Read and write normalized thumbnail settings."""

    app_settings: AppSettingsStore

    def get(self) -> dict:
        return normalize_thumbnail_settings(
            self.app_settings.read(THUMBNAIL_SETTINGS_KEY)
        )

    def update(self, hidpi: bool, workers: int) -> dict:
        clean = normalize_thumbnail_settings({"hidpi": hidpi, "workers": workers})
        return self.app_settings.write(THUMBNAIL_SETTINGS_KEY, clean)


@dataclass(frozen=True)
class LogRetentionSettingsStore:
    """Read and write normalized log-retention settings."""

    app_settings: AppSettingsStore

    def get(self) -> dict:
        return normalize_log_retention_settings(
            self.app_settings.read(LOG_RETENTION_SETTINGS_KEY)
        )

    def update(
        self,
        enabled: bool,
        retention_days: int,
        rotate: str,
        compress: bool,
    ) -> dict:
        clean = normalize_log_retention_settings(
            {
                "enabled": enabled,
                "retention_days": retention_days,
                "rotate": rotate,
                "compress": compress,
            }
        )
        return self.app_settings.write(LOG_RETENTION_SETTINGS_KEY, clean)


@dataclass(frozen=True)
class UserSettingsUpdater:
    session_factory: Callable[[], Any]
    user_to_dict_fn: Callable[[UserAccountRow, str | None], dict]
    model_settings_fn: Callable[[], dict] | None = None

    def update_user_theme(self, user_id: str, ui_theme: str) -> dict | None:
        if ui_theme not in {"light", "dark"}:
            raise ValueError("invalid ui theme")
        with self.session_factory() as session:
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            row.ui_theme = ui_theme
            session.commit()
            session.refresh(row)
            group_name = session.get(UserGroupRow, row.group_id).name if row.group_id else None
            return self.user_to_dict_fn(row, group_name)

    def update_user_settings(
        self,
        user_id: str,
        ui_theme: str | None = None,
        ui_mode: str | None = None,
        ui_custom: dict | None = None,
        tooltips_enabled: bool | None = None,
        download_folder_enabled: bool | None = None,
        download_folder_name: str | None = None,
        settings_tab: str | None = None,
        model_settings: dict | None = None,
        history_strip_fields: list | None = None,
    ) -> dict | None:
        if ui_theme is not None and ui_theme not in {"light", "dark"}:
            raise ValueError("invalid ui theme")
        if ui_mode is not None and ui_mode not in UI_MODES:
            raise ValueError("invalid ui mode")
        if ui_custom is not None and (
            not isinstance(ui_custom, dict)
            or any(
                key not in UI_CUSTOM_KEYS or not isinstance(value, bool)
                for key, value in ui_custom.items()
            )
        ):
            raise ValueError("invalid custom ui settings")
        if tooltips_enabled is not None and not isinstance(tooltips_enabled, bool):
            raise ValueError("invalid tooltips enabled setting")
        if download_folder_enabled is not None and not isinstance(download_folder_enabled, bool):
            raise ValueError("invalid download folder setting")
        if download_folder_name is not None and len(download_folder_name) > 240:
            raise ValueError("download folder name is too long")
        if settings_tab is not None and settings_tab not in SETTINGS_TABS:
            raise ValueError("invalid settings tab")
        # Refused rather than quietly trimmed: a caller asking for a fifth field or
        # for three at once has misread the control, and silently storing two of the
        # three would put a choice on screen that nobody made.
        if history_strip_fields is not None and (
            not isinstance(history_strip_fields, list)
            or any(field not in HISTORY_STRIP_FIELDS for field in history_strip_fields)
            or len(set(history_strip_fields)) != len(history_strip_fields)
            or len(history_strip_fields) > HISTORY_STRIP_FIELD_LIMIT
        ):
            raise ValueError("invalid history strip fields")
        providers = self.model_settings_fn().get("providers", {}) if model_settings is not None and self.model_settings_fn else None
        with self.session_factory() as session:
            if model_settings is not None and session.get_bind().dialect.name == "sqlite":
                # The model settings are merged into the stored ones; read and
                # write them under one write lock so a concurrent save is kept.
                session.connection().exec_driver_sql("BEGIN IMMEDIATE")
            row = session.get(UserAccountRow, user_id)
            if not row:
                return None
            if ui_theme is not None:
                row.ui_theme = ui_theme
            if ui_mode is not None:
                row.ui_mode = ui_mode
            if ui_custom is not None:
                row.ui_custom = json.dumps(ui_custom, ensure_ascii=False, sort_keys=True)
            if history_strip_fields is not None:
                # Stored in the declared order, not the order they were ticked, so
                # the strip reads the same however the reader got there.
                row.history_strip_fields = json.dumps(
                    normalize_history_strip_fields(history_strip_fields), ensure_ascii=False
                )
            if tooltips_enabled is not None:
                row.tooltips_enabled = tooltips_enabled
            if download_folder_enabled is not None:
                row.download_folder_enabled = download_folder_enabled
            if download_folder_name is not None:
                # An empty name clears it: the user dropped the folder.
                row.download_folder_name = download_folder_name.strip() or None
            if settings_tab is not None:
                row.settings_tab = settings_tab
            if model_settings is not None:
                try:
                    current_model_settings = json.loads(row.model_settings or "{}")
                except json.JSONDecodeError:
                    current_model_settings = {}
                # The old per-user canvas (plugin storage) is not carried into the
                # drawing defaults; it is dropped the next time settings are saved
                # (author, 2026-11-05).
                try:
                    plugin_storage = json.loads(getattr(row, "plugin_storage", None) or "{}")
                except (json.JSONDecodeError, TypeError):
                    plugin_storage = {}
                if isinstance(plugin_storage, dict) and LEGACY_CANVAS_STORAGE_KEY in plugin_storage:
                    plugin_storage.pop(LEGACY_CANVAS_STORAGE_KEY)
                    row.plugin_storage = json.dumps(plugin_storage, ensure_ascii=False)
                row.model_settings = json.dumps(
                    update_user_model_settings(current_model_settings, model_settings, providers=providers),
                    ensure_ascii=False,
                )
            session.commit()
            if model_settings is not None:
                from ..model_settings import invalidate_model_settings_cache
                invalidate_model_settings_cache()
            session.refresh(row)
            group_name = session.get(UserGroupRow, row.group_id).name if row.group_id else None
            return self.user_to_dict_fn(row, group_name)
