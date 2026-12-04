"""One-time normalization of pre-0.10 saved Scores before API startup.

Server initialization calls this after its registered schema migrations and
before accepting requests. The explicit CLI is also available for a stopped
database after a backup; this module does not run merely on import.
"""
from __future__ import annotations

import json
import os
import sqlite3
import time
from collections import Counter

from pydantic import ValidationError

from ..limits import Limits, limits_from_settings, normalize_limits
from ..render_engines.host import canonical_score_payload
from ._legacy_score_normalizer import coerce_saved_score

DONE_SETTING = "legacy_score_backfill_v1"


def _older_than_compact(score: object) -> bool:
    if not isinstance(score, dict):
        return False
    version = score.get("version")
    if not isinstance(version, str):
        return False
    parts = version.split(".")
    return len(parts) == 3 and all(part.isdecimal() for part in parts) and tuple(map(int, parts)) < (0, 10, 0)


def _refusal(error: ValidationError) -> str:
    issues = error.errors(include_url=False)
    if any(issue.get("input") == "rope" and issue.get("loc", ())[-1:] == ("weight",) for issue in issues):
        return "invalid_weight_rope"
    return "validation_error:" + ",".join(sorted({str(issue.get("type")) for issue in issues}))


def migrate(connection: sqlite3.Connection) -> dict:
    connection.execute("BEGIN IMMEDIATE")
    try:
        if connection.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone():
            connection.rollback()
            return {"already_done": True}
        setting = connection.execute("SELECT value FROM app_settings WHERE key=?", ("render_limit_settings",)).fetchone()
        try:
            settings = json.loads(setting[0]) if setting and setting[0] else None
        except (TypeError, ValueError):
            settings = None
        settings_limits = limits_from_settings(settings)
        counts: Counter[str] = Counter({"candidates": 0, "rewritten": 0, "refused": 0})
        refused = []
        rows = connection.execute("SELECT id,score,score_pre_coerce,render_limits,instruction_lang_resolved FROM history").fetchall()
        for row_id, raw, pre, stored_limits, lang in rows:
            try:
                payload = json.loads(raw)
            except (TypeError, ValueError):
                continue
            if not _older_than_compact(payload):
                continue
            counts["candidates"] += 1
            try:
                recorded = json.loads(stored_limits) if stored_limits else None
            except (TypeError, ValueError):
                recorded = None
            limits = Limits(**normalize_limits(recorded)) if isinstance(recorded, dict) and recorded else settings_limits
            try:
                # The retired schema validator used this alias before the
                # compatibility function saw the score. Keep it in the
                # one-time migration only, without changing the saved original.
                migrated = dict(payload)
                if isinstance(payload.get("instructions"), list):
                    migrated["instructions"] = [
                        {**item, "weight": "silverpoint"}
                        if isinstance(item, dict) and item.get("weight") == "hair" else item
                        for item in payload["instructions"]
                    ]
                score = coerce_saved_score(migrated, limits=limits, lang=lang)
            except ValidationError as error:
                reason = _refusal(error)
                counts["refused"] += 1
                counts[reason] += 1
                refused.append({"id": row_id, "reason": reason})
                continue
            normalized = canonical_score_payload(score)
            if normalized.get("version") != payload.get("version"):
                raise ValueError(f"Score version changed for {row_id}")
            encoded = json.dumps(normalized, ensure_ascii=False, separators=(",", ":"))
            connection.execute(
                "UPDATE history SET score=?, score_pre_coerce=? WHERE id=?",
                (encoded, raw if pre is None or pre == "" else pre, row_id),
            )
            counts["rewritten"] += 1
        report = {**dict(counts), "refusals": refused}
        connection.execute("INSERT INTO app_settings(key,value,at) VALUES(?,?,?)",
                           (DONE_SETTING, json.dumps(report, ensure_ascii=False), int(time.time() * 1000)))
        connection.commit()
        return report
    except BaseException:
        connection.rollback()
        raise


def main() -> None:
    from .config import CANONICAL_DB_ENV, PERSISTENCE_CONFIG, sqlite_database_path

    if not os.environ.get(CANONICAL_DB_ENV):
        raise RuntimeError("INKU_DB_URL must explicitly name the stopped-writer database")
    path = sqlite_database_path(PERSISTENCE_CONFIG.canonical_url, setting=CANONICAL_DB_ENV)
    if path is None or not path.is_file():
        raise RuntimeError("An existing SQLite database is required")
    with sqlite3.connect(str(path), isolation_level=None) as connection:
        print(json.dumps(migrate(connection), ensure_ascii=False))


if __name__ == "__main__":
    main()
