"""Thin host discovery adapter for the shared Rust MacroDefinition registry."""

from __future__ import annotations

import json
from collections.abc import Mapping, Sequence
from typing import Any

from .pipeline_candidate import CandidateHostError
from .plugins import PLUGIN_PACKAGE_MANAGER


def work_plugin_context(*, work_kind: str, language: str, config: Mapping[str, Any],
                        stored_bytes: bytes | None = None, draw_kind: str | None = None,
                        imported: Sequence[Mapping[str, Any]] = (), manifest_config: Mapping[str, Any] | None = None) -> dict:
    """Supply host-owned package data and opaque work bytes to the shared decision."""
    from .saved_work import saved_work

    manager = PLUGIN_PACKAGE_MANAGER
    packages = []
    initial = manifest_config if manifest_config is not None else config
    definitions = initial.get("definitions", [])
    summaries = initial.get("macro_summaries", [])
    if definitions:
        if len(definitions) != len(summaries):
            raise CandidateHostError("macro_catalog_summary_mismatch")
        packages.append({"id": "manifest.definitions", "words": [
            {"definition": definition, "summary": summary}
            for definition, summary in zip(definitions, summaries, strict=True)
        ]})
    installed = manager.packages()
    for package in installed:
        packages.append({"id": package.id, "words": [
            {"definition": word.definition, "summary": word.summary_for(language)} for word in package.words
        ]})
    disabled = [package.id for package in installed if not manager.is_enabled(package.id)]
    if not manager.is_enabled("Nature.leaves"):
        disabled.append("Nature.leaves")
    manifest = {"kind": "description", "language": language, "catalog": {"id": "default", "mode": "fixed"},
                "render_seed": str((config.get("colors") or {}).get("render_seed", "0")),
                "composition_read": True, "route": "stages", "reads_images": False}
    # Retain the server's selected limits and rendering policy. For saved and
    # executing works core replaces this parent with the stored config.
    if isinstance(config.get("compiler"), Mapping):
        manifest["parent"] = {"config": dict(config)}
    request = {"action": "work_plugin_context", "work_kind": work_kind, "language": language,
               "packages": packages, "disabled_packages": disabled, "imported": list(imported),
               "maximum_entries": (config.get("prompt_limits") or {}).get("max_catalog_entries", 64),
               "manifest": manifest}
    if draw_kind is not None:
        request["draw_kind"] = draw_kind
    if stored_bytes is not None:
        field = {"saved": "context_bytes", "execution": "snapshot_bytes", "legacy": "legacy_bytes"}[work_kind]
        request[field] = stored_bytes.decode("utf-8")
    answer = saved_work(request)
    if answer.get("outcome") != "ok":
        # An `invalid` answer names its field in `reason`; any other refusal,
        # such as the manifest's `unknown_canvas_format`, is its `code`.
        code = answer.get("code")
        raise CandidateHostError((code if code != "invalid" else None) or answer.get("reason") or code
                                 or "invalid_macro_catalog_output")
    return answer


def _bytes(value: Mapping[str, Any]) -> bytes:
    return json.dumps(
        value,
        ensure_ascii=False,
        allow_nan=False,
        separators=(",", ":"),
    ).encode()


def resolve_new_work_macro_catalog(
    binding: object, pipeline_config: Mapping[str, Any], imported: Sequence[Mapping[str, Any]] = (),
    *, manifest_config: Mapping[str, Any] | None = None,
) -> dict[str, Any]:
    """Resolve current installed definitions for a new work only.

    Saved configs already contain their exact definitions and must bypass this
    function. Legacy Markdown contributes warning-bearing omissions; its prose
    expansion is never interpreted or reactivated here.
    """

    prompt_limits = pipeline_config.get("prompt_limits")
    if not isinstance(prompt_limits, Mapping):
        raise CandidateHostError("invalid_macro_catalog_source")
    maximum_entries = prompt_limits.get("max_catalog_entries")
    if not isinstance(maximum_entries, int) or isinstance(maximum_entries, bool) or maximum_entries <= 0:
        raise CandidateHostError("invalid_macro_catalog_source")
    language = pipeline_config.get("language", "en")
    output = work_plugin_context(work_kind="new", language=language, config=pipeline_config,
                                 imported=imported, manifest_config=manifest_config)
    return {
        "definitions": output["definitions"], "macro_summaries": output["summaries"],
        "definition_locks": output["locks"], "diagnostics": output["diagnostics"],
        "compiler": output["compiler"],
    }


def _installed_plugin_names() -> tuple[list[str], list[str]]:
    """Visible names and legacy identifiers of enabled and disabled packages."""
    enabled = set(PLUGIN_PACKAGE_MANAGER.visible_names(enabled=True))
    disabled = set(PLUGIN_PACKAGE_MANAGER.visible_names(enabled=False))
    for package in (*PLUGIN_PACKAGE_MANAGER.packages(), PLUGIN_PACKAGE_MANAGER.bundled()[0]):
        target = enabled if PLUGIN_PACKAGE_MANAGER.is_enabled(package.id) else disabled
        target.update(word.qualified_name for word in package.words)
    return sorted(enabled), sorted(disabled)


def installed_plugin_name_entries() -> list[dict[str, object]]:
    entries = []
    for package in (*PLUGIN_PACKAGE_MANAGER.packages(), PLUGIN_PACKAGE_MANAGER.bundled()[0]):
        active = PLUGIN_PACKAGE_MANAGER.is_enabled(package.id)
        for word in package.words:
            entries.extend({"name": name, "qualified_name": word.qualified_name, "enabled": active}
                           for name in word.visible_qualified_names())
    return entries


def plugin_offer_records(config: Mapping[str, Any], extra: Sequence[Mapping[str, Any]] = ()) -> list[dict[str, Any]]:
    """Project the run's saved offers using the definitions saved with it."""
    definitions = {}
    for definition in config.get("definitions", []):
        if not isinstance(definition, Mapping):
            continue
        identifier = f"{definition.get('namespace', '')}.{definition.get('id') or definition.get('heading', '')}"
        names = definition.get("names") or {}
        ja = names.get("ja") or []
        en = names.get("en") or []
        definitions[identifier] = (f"｛{ja[0]}｝" if ja else identifier,
                                   f"{{{en[0]}}}" if en else identifier)
    result = []
    for record in [*(config.get("plugin_offers") or []), *extra]:
        offer = record.get("offer") or {}
        def items(key):
            result_items = []
            for item in offer.get(key, []):
                qualified = item.get("qualified_name", "")
                ja, en = definitions.get(qualified, (qualified, qualified))
                result_items.append({**item, "written_ja": item.get("written_ja") or ja,
                                     "written_en": item.get("written_en") or en})
            return result_items
        result.append({"stage": record.get("stage"), "offered": items("offered"), "omitted": items("omitted")})
    return result


def explain_plugin_diagnostics(
    binding: object, source: str, upstream_diagnostics: Sequence[Any],
    work_plugins: Sequence[str | Mapping[str, str]] = (),
) -> list[dict[str, Any]]:
    """Author-facing reasons for plugin sentences the compiler withheld.

    `work_plugins` are the names this work could use (its saved or imported
    definitions); they count as enabled even when this server lacks them.
    An older native wheel without the shared explainer yields no reasons.
    """
    explainer = getattr(binding, "explain_plugin_diagnostics", None)
    if explainer is None or not upstream_diagnostics:
        return []
    enabled, disabled = _installed_plugin_names()
    plugin_names = installed_plugin_name_entries()
    work_ids = []
    for item in work_plugins:
        if isinstance(item, str):
            work_ids.append(item)
            plugin_names.append({"name": item, "qualified_name": item, "enabled": True})
        elif isinstance(item, Mapping) and isinstance(item.get("name"), str) and isinstance(item.get("qualified_name"), str):
            work_ids.append(item["qualified_name"])
            plugin_names.append({"name": item["name"], "qualified_name": item["qualified_name"], "enabled": True})
    output = json.loads(
        explainer(
            _bytes(
                {
                    "source": source,
                    "upstream_diagnostics": list(upstream_diagnostics),
                    "enabled": sorted(set(enabled) | set(work_ids)),
                    "disabled": disabled,
                    "plugin_names": plugin_names,
                }
            )
        )
    )
    plugins = output.get("plugins")
    return plugins if output.get("schema") == "inku.plugin-diagnostics.v1" and isinstance(plugins, list) else []
