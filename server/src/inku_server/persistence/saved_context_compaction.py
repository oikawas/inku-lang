"""One stopped-writer, all-or-nothing compaction of saved-work contexts."""

import hashlib
import json
import time
from collections import Counter

from ..saved_work import saved_work
from .saved_work_migration import DONE_SETTING as V1_DONE, MigrationRefused

DONE_SETTING = "saved_work_context_v2"


def migrate(connection):
    connection.execute("PRAGMA foreign_keys=ON")
    connection.execute("BEGIN IMMEDIATE")
    try:
        if not connection.execute("SELECT 1 FROM app_settings WHERE key=?", (V1_DONE,)).fetchone():
            raise ValueError("saved_work_context_v1_required")
        if connection.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone():
            raise ValueError("saved_work_context_v2_already_done")
        if not connection.execute("SELECT 1 FROM schema_migrations WHERE version=11").fetchone():
            raise ValueError("schema_v11_required")
        counts, refused = Counter(), Counter()
        rows = connection.execute("""SELECT l.owner_id,l.history_id,l.variation_id,l.revision,l.ddl_digest,
            l.fork_context_bytes,l.fork_context_digest,h.id,h.ddl FROM pipeline_history_links l
            LEFT JOIN history h ON h.id=l.history_id AND h.user_id=l.owner_id""")
        for owner, history_id, variation, revision, ddl_digest, raw, digest, work_id, ddl in rows:
            counts["total"] += 1
            if work_id is None:
                counts["orphan"] += 1
                continue
            try:
                encoded = bytes(raw).decode("utf-8")
                value = json.loads(encoded)
            except (TypeError, UnicodeDecodeError, ValueError):
                counts["non_v1"] += 1
                continue
            if not isinstance(value, dict) or value.get("schema") != "inku.saved-work-context.v1":
                counts["non_v1"] += 1
                continue
            if hashlib.sha256(bytes(raw)).hexdigest() != digest:
                refused["digest_mismatch"] += 1
                continue
            answer = saved_work({"action": "read", "bytes": encoded, "expected": {
                "digest": digest, "variation_id": variation, "revision": revision,
                "ddl_digest": ddl_digest, "ddl": ddl}})
            if answer.get("outcome") != "ok":
                refused[answer.get("code", "read_refused")] += 1
                continue
            compacted = saved_work({"action": "compact", "bytes": encoded})
            if compacted.get("outcome") != "ok":
                refused[compacted.get("code", "compact_refused")] += 1
                continue
            changed = connection.execute("""UPDATE pipeline_history_links
                SET fork_context_bytes=?,fork_context_digest=?
                WHERE owner_id=? AND history_id=? AND fork_context_digest=?""",
                (compacted["bytes"].encode("utf-8"), compacted["digest"], owner, history_id, digest)).rowcount
            if changed != 1:
                raise ValueError("saved_work_context_changed")
            for body in compacted["bodies"]:
                connection.execute("INSERT OR IGNORE INTO saved_context_bodies(owner_id,sha256,text) VALUES(?,?,?)",
                                   (owner, body["sha256"], body["text"]))
                connection.execute("INSERT OR IGNORE INTO saved_context_body_refs(owner_id,history_id,sha256) VALUES(?,?,?)",
                                   (owner, history_id, body["sha256"]))
            counts["migrated"] += 1
        report = {**counts, "refused": dict(refused)}
        if refused:
            raise MigrationRefused(report)
        connection.execute("INSERT INTO app_settings(key,value,at) VALUES(?,?,?)",
                           (DONE_SETTING, json.dumps(report), int(time.time() * 1000)))
        connection.commit()
        return report
    except BaseException:
        connection.rollback()
        raise
