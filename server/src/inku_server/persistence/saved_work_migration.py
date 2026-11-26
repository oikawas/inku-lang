"""Plan and atomically apply the Server saved-work-context rewrite."""

from __future__ import annotations

import hashlib
import json
import time
from collections import Counter

from ..saved_work import saved_work
from ..workpack_saved_work import import_ack_values
from .variation_authority import AUTHORITY_PROTOCOL, _core_value_digest

DONE_SETTING = "saved_work_context_v1"
_FILL_FIELDS = frozenset({"draw_route", "catalog_mode", "sketch_requested", "composition_requested"})


class MigrationRefused(ValueError):
    def __init__(self, report):
        super().__init__("saved_work_migration_refused")
        self.report = report


def plan(connection, render_defaults):
    """Read all links and return proposed writes; no record is changed."""
    from ..pipeline_product import RunOptions

    connection.row_factory = __import__("sqlite3").Row
    counts, refused, writes, examples = Counter(), Counter(), [], {}
    rows = connection.execute("""SELECT l.owner_id AS link_owner, l.history_id AS link_history,
        l.variation_id AS link_variation, l.revision AS link_revision, l.ddl_digest AS link_ddl,
        l.fork_context_bytes, l.fork_context_digest, h.*, v.revision AS variation_revision,
        v.origin AS variation_origin, v.authority AS variation_authority,
        v.document_json AS variation_document, v.authority_digest AS variation_authority_digest
        FROM pipeline_history_links l LEFT JOIN history h ON h.id=l.history_id AND h.user_id=l.owner_id
        LEFT JOIN variation_authority v ON v.owner_id=l.owner_id AND v.variation_id=l.variation_id""")
    total = 0
    for row in rows:
        total += 1
        data = dict(row)
        raw = bytes(data["fork_context_bytes"])
        if hashlib.sha256(raw).hexdigest() != data["fork_context_digest"]:
            refused["digest_mismatch"] += 1
            continue
        try:
            old = json.loads(raw)
        except (ValueError, UnicodeDecodeError):
            refused["invalid_context"] += 1
            continue
        options = old.get("host_options") if isinstance(old, dict) else None
        if isinstance(options, dict):
            counts.update(options.keys())
        protocol = old.get("protocol_version") if isinstance(old, dict) else None
        origin = {f"inku.pipeline-history-fork-context.v{n}": f"server_v{n}" for n in (1, 2, 3)}.get(protocol)
        if origin is None or data.get("id") is None or data["variation_revision"] is None:
            refused["invalid_link"] += 1
            continue
        acknowledged = connection.execute("""SELECT 1 FROM variation_authority_actions WHERE owner_id=?
            AND variation_id=? AND revision=? AND ddl_digest=? LIMIT 1""",
            (data["link_owner"], data["link_variation"], data["link_revision"], data["link_ddl"])).fetchone()
        imported = acknowledged is None
        history = {name: data.get(name) for name in ("ddl", "draw_route", "catalog_mode", "sketch_requested",
                   "composition_requested", "sketch_state", "image_ddl", "image_provenance",
                   "render_canvas_aspect_id", "render_canvas_aspect", "render_canvas_aspect_ratio")}
        facts = {"link": {"variation_id": data["link_variation"], "revision": data["link_revision"],
                          "ddl_digest": data["link_ddl"]}, "history": history,
                 "variation": {"revision": data["variation_revision"], "origin": data["variation_origin"],
                               "authority": data["variation_authority"], "document_json": data["variation_document"]},
                 "render_defaults": render_defaults, "fill": imported}
        answer = saved_work({"action": "upgrade", "from": origin, "context": old, "facts": facts})
        if answer.get("outcome") != "ok":
            code = answer.get("code", "unknown")
            refused[code] += 1
            examples.setdefault(code, {"history_id": data["link_history"], "reason": answer.get("reason")})
            continue
        fill = {k: v for k, v in answer.get("history_fill", {}).items()
                if k in _FILL_FIELDS and data.get(k) is None and v is not None}
        writes.append({"owner": data["link_owner"], "history_id": data["link_history"],
                       "variation_id": data["link_variation"], "revision": data["link_revision"],
                       "ddl_digest": data["link_ddl"], "old_digest": data["fork_context_digest"],
                       "bytes": answer["bytes"].encode("utf-8"), "digest": answer["digest"],
                       "fill": fill, "imported": imported,
                       "authority_digest": _core_value_digest(AUTHORITY_PROTOCOL, json.loads(answer["bytes"])["authority"]),
                       "at": data["at"]})
    unknown = {k: v for k, v in counts.items() if k not in RunOptions.model_fields}
    return {"total": total, "refused": dict(refused), "refusal_examples": examples,
            "host_options": dict(sorted(counts.items())), "unknown_options": dict(sorted(unknown.items()))}, writes


def migrate(connection, render_defaults):
    """Caller must stop every writer; one transaction writes all or none."""
    connection.execute("BEGIN IMMEDIATE")
    try:
        if connection.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone():
            raise ValueError("saved_work_migration_already_done")
        report, writes = plan(connection, render_defaults)
        if report["refused"]:
            raise MigrationRefused(report)
        for item in writes:
            changed = connection.execute("""UPDATE pipeline_history_links SET fork_context_bytes=?, fork_context_digest=?
                WHERE owner_id=? AND history_id=? AND fork_context_digest=?""",
                (item["bytes"], item["digest"], item["owner"], item["history_id"], item["old_digest"])).rowcount
            if changed != 1:
                raise ValueError("saved_work_migration_changed")
            for field, value in item["fill"].items():
                connection.execute(f"UPDATE history SET {field}=? WHERE user_id=? AND id=? AND {field} IS NULL",
                                   (value, item["owner"], item["history_id"]))
            if item["imported"]:
                values = import_ack_values(item["owner"], item["history_id"], item["variation_id"],
                    item["revision"], item["ddl_digest"], item["authority_digest"], item["at"])
                columns = ", ".join(values)
                connection.execute(f"INSERT INTO variation_authority_actions ({columns}) VALUES ({', '.join('?' for _ in values)})",
                                   tuple(values.values()))
        connection.execute("INSERT INTO app_settings(key,value,at) VALUES (?,?,?)",
                           (DONE_SETTING, json.dumps({"total": report["total"]}), int(time.time() * 1000)))
        connection.commit()
        return report
    except BaseException:
        connection.rollback()
        raise
