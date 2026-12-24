"""Persist work-pack imports produced by the shared saved-work core."""

import hashlib
import json
import os
from pathlib import Path
from uuid import uuid4

from .persistence.schema import PipelineHistoryLinkRow, VariationAuthorityActionRow, VariationAuthorityRow
from .persistence.variation_authority import _canonical_json
from .saved_work import saved_work


def configured_render_defaults():
    from .pipeline_candidate import PipelineBinding
    from .pipeline_defaults import default_manifest

    path = os.environ.get("INKU_PIPELINE_CONFIG")
    manifest = json.loads(Path(path).read_bytes()) if path else default_manifest(PipelineBinding())
    render = manifest["render"]
    return {"canvas_height": render["options"]["canvas"]["height"], "clip": render["clip"]}


def export_refinement(work, link, bodies=()):
    if link is None:
        return None
    try:
        raw = bytes(link.fork_context_bytes).decode("utf-8")
    except (TypeError, UnicodeDecodeError):
        return None
    verified = saved_work({"action": "read", "bytes": raw, "bodies": list(bodies),
        "expected": {"digest": link.fork_context_digest, "variation_id": link.variation_id,
                     "revision": link.revision, "ddl_digest": link.ddl_digest, "ddl": work.ddl}})
    if verified.get("outcome") != "ok":
        if verified.get("code") in {"definition_missing", "definition_mismatch"}:
            raise ValueError(f"saved work export refused: {verified['code']}")
        return None
    answer = saved_work({"action": "export_refinement", "bytes": verified.get("bytes", raw),
        "history": {"id": work.id, "catalog_mode": work.catalog_mode,
                    "draw_route": work.draw_route, "ui_lang": work.ui_lang}})
    return answer.get("record") if answer.get("outcome") == "ok" else None


def import_ack_values(owner_id, history_id, variation_id, revision, ddl_digest, authority_digest, at, *,
                      kind="workpack_import"):
    """The acknowledgment of a revision saved without a commit; `kind` names what saved it.

    Its IDs occupy a separate namespace from commits."""
    identity = _canonical_json({"kind": kind, "owner_id": owner_id,
                                "history_id": history_id, "variation_id": variation_id,
                                "revision": revision, "ddl_digest": ddl_digest}, sort_keys=True)
    def fingerprint(label):
        return hashlib.sha256(f"inku.workpack.import.{label}\0{identity}".encode("utf-8")).hexdigest()
    return {"owner_id": owner_id, "action_id": fingerprint("action"), "variation_id": variation_id,
            "request_digest": fingerprint("request"), "action_fingerprint": fingerprint("action-fingerprint"),
            "context_fingerprint": fingerprint("context"), "ddl_digest": ddl_digest,
            "revision": revision, "authority_digest": authority_digest, "committed_at": at}


def import_work(session, work, history, refinement, render_defaults):
    variation_id = str(uuid4())
    answer = saved_work({"action": "import_work", "history": history, "refinement": refinement,
                         "variation_id": variation_id, "render_defaults": render_defaults})
    if answer.get("outcome") != "ok":
        raise ValueError("saved work import refused")
    for name, value in answer["history"].items():
        if name == "image_ddl" and value is not None:
            value = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
        setattr(work, name, value)
    context = answer.get("context")
    if "migration_placement" in answer:
        save_migration(session, work, answer["migration_placement"])
    if context is None:
        import logging
        logging.getLogger(__name__).info("saved work import context skipped: %s %s",
                                         answer.get("context_skipped"), answer.get("context_skipped_reason"))
        return
    variation = answer["variation"]
    from .persistence.saved_context_bodies import compact, write_bodies
    stored = compact(context["bytes"])
    session.add(VariationAuthorityRow(owner_id=work.user_id, **variation,
                description=work.source_text or work.input, updated_at=work.at))
    session.add(PipelineHistoryLinkRow(owner_id=work.user_id, history_id=work.id,
                variation_id=variation_id, revision=context["revision"], ddl_digest=context["ddl_digest"],
                fork_context_bytes=stored["bytes"].encode("utf-8"), fork_context_digest=stored["digest"]))
    session.add(VariationAuthorityActionRow(**import_ack_values(
        work.user_id, work.id, variation_id, variation["revision"], variation["ddl_digest"],
        variation["authority_digest"], work.at)))
    session.flush()
    write_bodies(session, work.user_id, work.id, stored["bodies"])

def save_migration(session, work, record):
    connection = session.connection()
    connection.exec_driver_sql(
        "CREATE TABLE IF NOT EXISTS saijiki_v5_placement(owner_id TEXT, history_id TEXT,"
        "ddl_digest TEXT,kind TEXT,detail BLOB,consumed INTEGER,PRIMARY KEY(owner_id,history_id))"
    )
    connection.exec_driver_sql(
        "INSERT INTO saijiki_v5_placement VALUES (?,?,?,?,?,?)",
        (work.user_id, work.id, hashlib.sha256((work.ddl or "").encode()).hexdigest(),
         "U" if record["words"] else "N",
         json.dumps({"words": record["words"], "legacy_redraw": record.get("legacy_redraw", False)},
                    ensure_ascii=False).encode(), int(record["consumed"])),
    )
