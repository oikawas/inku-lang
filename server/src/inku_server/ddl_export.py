"""Portable v2 DDL export with the definitions selected by saved locks."""

from __future__ import annotations

from collections.abc import Callable, Mapping, Sequence
import json
from typing import Any

DDL_EXPORT_SCHEMA = "inku.ddl-export.v2"


def migrate_v2_export(source: str, language: str, plugins: list[dict[str, Any]], *,
                      saijiki: str = "inku.saijiki.v2",
                      include_details: bool = False,
                      journal: Callable[[dict[str, Any]], None] | None = None) -> dict[str, Any]:
    """Migrate one portable export with locks derived from its own definitions."""
    from .saved_work import saved_work

    answer = saved_work({"action": "migrate_ddl_v2_export", "source": source,
                         "language": language, "plugins": plugins, "saijiki": saijiki,
                         "include_details": include_details})
    for entry in answer.get("journal", []):
        if journal:
            journal(entry)
    if answer.get("outcome") != "ok" or answer.get("error"):
        raise ValueError(answer.get("error") or answer.get("reason") or "saijiki_export_migration_refused")
    result = answer["response"]
    # Keep the established JSON member order as well as the values.
    keys = ("ddl", "plugins", "edits", "approximated_words",
            "edit_details", "unassociated_tools", "unassociated_sweeps")
    return {key: result[key] for key in keys if key in result}


def build_ddl_export(
    source: str | None,
    language: str,
    definitions: Sequence[Mapping[str, Any]] = (),
    summaries: Sequence[str] = (),
    exported_from: Mapping[str, Any] | None = None,
    *,
    locks: Sequence[Mapping[str, Any]] = (),
    ddl_source_origin: str | None = None,
) -> dict[str, Any]:
    """Carry only the exact definitions the work locked, independent of spelling."""
    from .saved_work import saved_work
    answer = saved_work({"action": "ddl_export", "ddl": source, "language": language,
                         "definitions": list(definitions), "summaries": list(summaries),
                         "locks": list(locks), "exported_from": dict(exported_from or {}),
                         "ddl_source_origin": ddl_source_origin})
    if answer.get("outcome") != "ok":
        raise ValueError(answer.get("reason") or answer.get("code") or "ddl_export_invalid")
    return answer["file"]


def import_ddl(text: str, language: str | None = None) -> dict[str, Any]:
    from .saved_work import saved_work
    request = {"action": "ddl_import", "text": text}
    if language is not None:
        request["language"] = language
    answer = saved_work(request)
    if answer.get("outcome") != "ok":
        raise ValueError(answer.get("reason") or answer.get("code") or "ddl_export_invalid")
    return answer
