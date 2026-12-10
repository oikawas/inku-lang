"""Server-side model provider settings.

API keys are stored only in server app settings and are never returned to the
browser. The UI receives masked status fields.
"""

from __future__ import annotations

import os
import json
from copy import deepcopy
from functools import lru_cache
from typing import Any

from .secrets import decrypt_secret, encrypt_secret
from .verified_model_catalog import core_catalog

# Metadata field sets come from the same core that normalizes and refreshes models.
_PROVIDER_METADATA = core_catalog("provider_metadata")
MODEL_RECOMMENDATION_KEYS = tuple(_PROVIDER_METADATA["recommendation"])
MODEL_METADATA_KEYS = tuple(_PROVIDER_METADATA["metadata"])


PROVIDER_DEFINITIONS: list[dict[str, Any]] = core_catalog("providers", host="server")["providers"]

BUILTIN_PROVIDER_IDS = {str(provider["id"]) for provider in PROVIDER_DEFINITIONS}

# Providers withdrawn from the catalog. Dropping the definition is not enough to
# remove one from an installation: a provider id the builtin list does not know
# is kept as though the operator had added it by hand (see the fallback branch in
# normalize_model_settings), and the metadata refresh that MODEL_CONFIG_VERSION
# triggers sits inside `if builtin`, so it never reaches it either. So a withdrawn
# id has to be named here and dropped on the way in.
#
# ovms (Intel OpenVINO Model Server) was the local OpenAI-compatible backend
# until 2026-07-30. Its endpoint had stopped serving models while still answering
# /health, and the models it offered are reachable through Ollama instead.
RETIRED_PROVIDER_IDS = {provider["id"] for provider in core_catalog("retired_providers")["providers"]}
def _normalize_models(models: Any) -> list[dict[str, Any]]:
    return core_catalog("normalize_models", models=models)["models"]


def chatgpt_assessments(settings: dict[str, Any] | None) -> dict[str, dict[str, Any]]:
    """The shared assessment of each Sign in with ChatGPT model, by model id.

    The catalog's `chatgpt` entries, with what an administrator changed since the catalog last
    changed laid over them (see normalize_model_settings).
    """
    entries = normalize_model_settings(settings)["chatgpt_models"]
    return {model["id"]: model for model in entries}


def _settings_environment() -> dict[str, str]:
    names = {str(p[key]) for p in PROVIDER_DEFINITIONS for key in ("api_key_env", "base_url_env")}
    return {name: os.environ[name] for name in names if name in os.environ}


def _ordered_settings(result: dict[str, Any]) -> dict[str, Any]:
    settings = result["settings"]
    providers = settings["providers"]
    settings["providers"] = {key: providers[key] for key in result["order"] if key in providers}
    return settings


def default_model_settings() -> dict[str, Any]:
    return _ordered_settings(core_catalog("default_settings", env=_settings_environment()))


def default_user_model_settings() -> dict[str, Any]:
    return core_catalog("user_defaults")["settings"]


def normalize_model_settings(settings: dict[str, Any] | None) -> dict[str, Any]:
    return deepcopy(_cached_model_settings(json.dumps(settings, ensure_ascii=False),
                                           json.dumps(_settings_environment(), sort_keys=True)))


@lru_cache(maxsize=32)
def _cached_model_settings(serialized: str, environment: str) -> dict[str, Any]:
    settings = json.loads(serialized)
    incoming = settings.get("providers") if isinstance(settings, dict) else None
    order = list(incoming) if isinstance(incoming, dict) else []
    return _ordered_settings(core_catalog("normalize_settings", settings=settings, order=order, env=json.loads(environment)))


def _host_providers() -> dict[str, Any] | None:
    """The server's providers as the core's drawing defaults read them.

    Only ids and model ids leave: a tab's default on a provider the
    administrator added (one the built-in catalog does not list) is kept rather
    than replaced with the legacy setting's model (2026-11-05). Without a
    database to read (a bare unit test), the field is left out and the core
    behaves as before.
    """
    try:
        from .db import get_model_settings
        providers = get_model_settings().get("providers") or {}
    except Exception:
        return None
    return {
        str(provider_id): {"models": [{"id": model["id"]} for model in row.get("models") or []
                                      if isinstance(model, dict) and model.get("id")]}
        for provider_id, row in providers.items() if isinstance(row, dict)
    }


def _user_catalog_context(providers: dict[str, Any] | None = None) -> dict[str, Any]:
    from .color_catalogs import DEFAULT_COLOR_CATALOG_ID, color_catalog_ids
    context: dict[str, Any] = {"color_ids": sorted(color_catalog_ids()), "default_color": DEFAULT_COLOR_CATALOG_ID}
    if providers is None:
        providers = _host_providers()
    else:
        providers = {str(provider_id): {"models": [{"id": model["id"]} for model in row.get("models") or []
                                                     if isinstance(model, dict) and model.get("id")]}
                     for provider_id, row in providers.items() if isinstance(row, dict)}
    if providers is not None:
        context["providers"] = providers
    return context


def normalize_user_model_settings(settings: dict[str, Any] | None, *, providers: dict[str, Any] | None = None) -> dict[str, Any]:
    context = _user_catalog_context(providers)
    return deepcopy(_cached_user_settings(json.dumps(settings, ensure_ascii=False), json.dumps(context, ensure_ascii=False)))


@lru_cache(maxsize=512)
def _cached_user_settings(serialized: str, context: str) -> dict[str, Any]:
    return core_catalog("normalize_user", settings=json.loads(serialized), **json.loads(context))["settings"]


def invalidate_model_settings_cache() -> None:
    _cached_model_settings.cache_clear()
    _cached_user_settings.cache_clear()


def release_draw_defaults() -> dict[str, Any]:
    """The per-tab drawing defaults the release ships to a user who saved none."""
    return core_catalog("release_defaults")["release"]["tabs"]


def update_user_model_settings(current: dict[str, Any] | None, patch: dict[str, Any], *, providers=None) -> dict[str, Any]:
    return core_catalog("update_user", settings=current, patch=patch, **_user_catalog_context(providers))["settings"]


def model_provider_catalog(
    settings: dict[str, Any] | None = None,
    *,
    include_disabled: bool = True,
    include_developer: bool = True,
    purpose: str | None = None,
) -> list[dict[str, Any]]:
    clean = normalize_model_settings(settings)
    rows = core_catalog("provider_catalog", settings=clean, order=list(clean["providers"]),
                        include_disabled=include_disabled, include_developer=include_developer,
                        purpose=purpose)["providers"]
    if purpose is None:
        return rows
    providers, keys = routing_context(settings or {}, normalized_settings=clean)
    result = core_catalog("model_choices", host="server", operation="vision_advice" if purpose == "vision" else "pipeline",
                          effect="generate_normalized_ddl", stage="vision" if purpose == "vision" else "stage1",
                          providers=providers, keys=keys, user_settings={}, sign_in={}, language="en")
    chosen = {provider_id: {model["id"]: model for model in group["models"]}
              for provider_id, group in result["groups"].items()}
    return [{**row, "models": [{**model, "routing_available": chosen[row["id"]][model["id"]]["available"],
                                "routing_reason": chosen[row["id"]][model["id"]]["reason"]}
                               for model in row["models"] if model["id"] in chosen.get(row["id"], {})]}
            for row in rows if row["id"] in chosen]


def model_is_offered(
    provider_id: str,
    model_id: str,
    settings: dict[str, Any] | None,
    *,
    purpose: str,
    normalized_settings: dict[str, Any] | None = None,
) -> bool:
    """Whether an active provider lists this model for `purpose` and it is switched on.

    Developer mode is not asked: it decides what the lists show, never which
    model may be called (see model_provider_catalog), and the built-in Stage
    defaults sit with a provider that only developer mode shows.
    """
    clean = normalized_settings if normalized_settings is not None else normalize_model_settings(settings)
    return core_catalog("model_offered", settings=clean, order=list(clean["providers"]),
                        provider=provider_id, model=model_id, purpose=purpose)["offered"]


def mask_secret(value: str | None) -> str | None:
    return core_catalog("mask_secret", secret=value)["masked"]


def storage_model_settings(settings: dict[str, Any]) -> dict[str, Any]:
    clean = normalize_model_settings(settings)
    stored = deepcopy(clean)
    for provider in stored.get("providers", {}).values():
        provider["api_key"] = encrypt_secret(str(provider.get("api_key") or ""))
    return stored


def public_model_settings(
    settings: dict[str, Any],
    *,
    include_developer: bool = True,
) -> dict[str, Any]:
    clean = normalize_model_settings(settings)
    providers = clean["providers"]
    visible = core_catalog("provider_catalog", settings=clean, order=list(providers),
                           include_disabled=True, include_developer=include_developer, purpose=None)["providers"]
    keys = {provider["id"]: decrypt_secret(str(providers[provider["id"]].get("api_key") or ""))
            for provider in visible}
    result = core_catalog("public_settings", settings=clean, order=list(providers), keys=keys,
                          include_developer=include_developer)["settings"]
    result["providers"] = {key: result["providers"][key] for key in providers if key in result["providers"]}
    return result


def update_model_settings(current: dict[str, Any], patch: dict[str, Any]) -> dict[str, Any]:
    providers = current.get("providers") if isinstance(current, dict) else None
    changes = patch.get("providers") if isinstance(patch, dict) else None
    return _ordered_settings(core_catalog("update_settings", settings=current, patch=patch,
        order=list(providers) if isinstance(providers, dict) else [],
        patch_order=list(changes) if isinstance(changes, dict) else [], env=_settings_environment()))


def _known_provider_ids(settings: dict[str, Any] | None) -> set[str]:
    """Provider ids the reference may be qualified with.

    A dict carrying "providers" is taken as a catalog and read directly rather
    than normalized: normalize_model_settings() deep-copies the whole catalog,
    and splitting a reference only needs the keys.

    Retired ids are recognised too, so "ovms:gemma3-4b-api" -- five artworks carry
    that exact string -- splits into a provider and a model rather than being read
    as one long model id. Recognising the prefix is not offering the provider:
    connection_for() then raises for it, which says what is actually wrong instead
    of asking NVIDIA for a model named "ovms:gemma3-4b-api".
    """
    if isinstance(settings, dict) and isinstance(settings.get("providers"), dict):
        return {str(provider_id) for provider_id in settings["providers"]} | RETIRED_PROVIDER_IDS | {"chatgpt"}
    return set(BUILTIN_PROVIDER_IDS) | RETIRED_PROVIDER_IDS | {"chatgpt"}


def catalog_provider_ids() -> frozenset[str]:
    """Every provider id the core catalog names: built in, retired and sign-in."""
    return frozenset(_known_provider_ids(None))


def routing_context(settings: dict[str, Any], *, normalized_settings: dict[str, Any] | None = None) -> tuple[dict, dict]:
    """Translate stored rows to the core contract; credentials never cross it."""
    clean = normalized_settings if normalized_settings is not None else normalize_model_settings(settings)
    allowed = ("id", "label", "kind", "active", "base_url", "default_base_url", "requires_api_key",
               "models", "enabled_models", "rate_limits")
    providers, keys = {}, {}
    for provider_id, row in clean.get("providers", {}).items():
        providers[provider_id] = {key: row[key] for key in allowed if key in row}
        secret = decrypt_secret(str(row.get("api_key") or "")) or os.getenv(str(row.get("api_key_env") or ""), "")
        keys[provider_id] = bool(secret)
    return providers, keys


def send_target(ref: str | None, *, stage: str, settings: dict[str, Any], operation: str = "pipeline",
                effect: str = "generate_normalized_ddl", user_settings: dict | None = None,
                sign_in: dict | None = None, normalized_settings: dict | None = None,
                inspection_kind: str | None = None) -> dict:
    providers, keys = routing_context(settings, normalized_settings=normalized_settings)
    user = user_settings if user_settings is not None else normalize_user_model_settings(settings, providers=providers)
    return core_catalog("send_target", host="server", operation=operation, effect=effect,
                        inspection_kind=inspection_kind, stage=stage, ref=ref or "", providers=providers,
                        keys=keys, user_settings=user, sign_in=sign_in or {})


def chatgpt_routing_context(owner: str, *, profile_id: str | None = None, generation: int | None = None,
                           refresh: bool = True, invalid_response: bool = False) -> dict:
    """Gather the pinned publication and its current owner/session for core."""
    import asyncio
    import time
    import httpx
    from .chatgpt_provider import catalog, pin, transport_error

    active_profile, active_generation = pin(owner)
    profile_id = profile_id or active_profile
    generation = generation if generation is not None else active_generation
    models = []
    if profile_id == active_profile and generation == active_generation:
        try:
            if refresh:
                models = asyncio.run(catalog(owner, profile_id, generation, time.monotonic() + 15, _admission=True))
            else:
                from .chatgpt_models import saved_publication
                models = saved_publication(owner, profile_id, generation)["models"]
        except (TimeoutError, httpx.TimeoutException):
            raise transport_error("timeout") from None
        except (ValueError, KeyError, TypeError):
            if invalid_response:
                from .chatgpt_store import ChatGPTError
                raise ChatGPTError("chatgpt_response_invalid") from None
            raise transport_error("unavailable") from None
        except httpx.HTTPError:
            raise transport_error("unavailable") from None
    return {"connected": True, "eligible": True, "owner": owner, "active_owner": owner,
            "profile_id": profile_id, "active_profile_id": active_profile,
            "generation": generation, "active_generation": active_generation, "models": models}


def chatgpt_routing_error(reason: str | None) -> str:
    """Keep the existing Server/UI error vocabulary for an unpublished model."""
    return "chatgpt_model_not_offered" if reason in (None, "chatgpt_unpublished") else reason


def split_model_ref(ref: str, settings: dict[str, Any] | None) -> tuple[str | None, str]:
    """Split "provider:model"; return (None, ref) when it is not qualified.

    _normalize_provider_id keeps only [a-z0-9_-], so a provider id can never
    contain ":". The first colon is therefore the only possible split point and
    the model id is free to carry as many colons as it likes -- "gpt-oss:20b"
    and "qwen3.5:4b-q4_K_M" both survive the round trip.
    """
    result = core_catalog("split_ref", ref=str(ref or ""), providers={key: {} for key in _known_provider_ids(settings)})
    return result["provider"], result["model"]


def qualify_model_ref(provider: str, ref: str, settings: dict[str, Any] | None) -> str:
    """Prefix the provider unless the reference is already qualified.

    The test is "qualified by a known provider", not "starts with my own id",
    so passing a reference that names a different provider leaves it alone
    instead of producing "ollama:ollama-cloud:gemma4:31b".
    """
    return core_catalog("qualify_ref", provider=str(provider or ""), ref=str(ref or ""),
                        providers={key: {} for key in _known_provider_ids(settings)})["ref"]


def provider_for_model(model: str | None, *, stage: str, settings: dict[str, Any],
                       normalized_user: dict[str, Any] | None = None,
                       normalized_settings: dict[str, Any] | None = None,
                       operation: str = "pipeline", effect: str = "generate_normalized_ddl") -> tuple[str, str]:
    """Resolve a model reference to (provider, model). Three rules, no guessing.

    1. explicit qualification wins
    2. sole ownership -- exactly one configured provider lists this model id
    3. the stage default

    Rule 2 must be *exactly* one: "gpt-oss:20b" is offered by both ollama and
    ollama-cloud, so nothing in the string can decide between them and the
    reference falls to rule 3 rather than being guessed. There is deliberately no
    default landing provider: the rules that preceded these sent everything
    unrecognised to one, and it went on answering /health long after it had
    stopped serving models, so an unresolvable reference looked like a working
    one.
    """
    defaults = normalized_user if normalized_user is not None else normalize_user_model_settings(settings)
    catalog = normalized_settings if normalized_settings is not None else normalize_model_settings(settings)
    result = send_target(model, stage=stage, settings=settings, user_settings=defaults, normalized_settings=catalog,
                         operation=operation, effect=effect)
    return result["provider"], result["model"]


def provider_concurrency_limit(provider_id: str) -> int:
    return core_catalog("provider_concurrency", provider=provider_id)["limit"]


def connection_for(provider_id: str, settings: dict[str, Any], *, normalized_settings: dict[str, Any] | None = None) -> dict[str, Any]:
    clean = normalized_settings if normalized_settings is not None else normalize_model_settings(settings)
    if provider_id not in clean["providers"]:
        raise ValueError("provider_not_found")
    answer = send_target(f"{provider_id}:_connection_probe", stage="stage1", settings=settings,
                         normalized_settings=clean)
    if answer.get("connection") is None or not answer["connection"].get("base_url"):
        raise ValueError(answer.get("reason") or "provider_not_found")
    provider = clean["providers"][provider_id]
    answer["connection"]["api_key"] = decrypt_secret(str(provider.get("api_key") or "")) or os.getenv(str(provider["api_key_env"]), "")
    return answer["connection"]
