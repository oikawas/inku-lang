"""Translate between portable refinement records and saved Server fork context."""

import hashlib
import json
import re
from uuid import uuid4

from .persistence.schema import PipelineHistoryLinkRow, VariationAuthorityRow
from .persistence.variation_authority import (
    AUTHORITY_PROTOCOL,
    VariationAuthorityAdapterError,
    _canonical_json,
    _core_value_digest,
    _decode_history_fork_context_payload,
    _history_fork_context_bytes,
)

RECORDS = ("completion_ranges", "laws_layers", "laws_basis", "description_ddl")
OPTIONS = ("catalog_mode", "route", "ui_lang")
LEGACY_SAIJIKI = "inku.saijiki.v1"


def export_refinement(work, link, authority):
    if link is None or authority is None:
        return None
    try:
        document = json.loads(authority.document_json)
        context, _ = _decode_history_fork_context_payload({
            key: getattr(link, key) for key in (
                "variation_id", "revision", "ddl_digest", "fork_context_bytes", "fork_context_digest",
            )
        })
    except (VariationAuthorityAdapterError, TypeError, ValueError):
        return None
    if not isinstance(document, dict) or hashlib.sha256((work.ddl or "").encode()).hexdigest() != link.ddl_digest:
        return None
    locks = []
    for lock in context["macro_catalog"].get("definition_locks", []):
        raw_digest = lock.get("digest") if isinstance(lock, dict) else None
        digest = raw_digest.removeprefix("sha256:") if isinstance(raw_digest, str) else ""
        if not re.fullmatch(r"[a-f0-9]{64}", digest):
            raise ValueError("Work pack contains an invalid definition lock digest")
        locks.append({**lock, "digest": f"sha256:{digest}"})
    options = context["host_options"]
    record = {
        "history_id": work.id, "config": context["config"],
        "saijiki": document.get("saijiki", LEGACY_SAIJIKI),
        "options": {key: options[key] for key in OPTIONS if options.get(key) is not None},
        "authority": {"authority": authority.authority, "origin": authority.origin},
        **{key: context[key] for key in RECORDS if context.get(key) is not None},
    }
    if locks:
        record["definition_locks"] = locks
    if work.image_ddl is not None:
        record["image_ddl"] = json.loads(work.image_ddl)
    if work.image_provenance is not None:
        record["image_provenance"] = work.image_provenance
    return record


def import_refinement(session, work, record):
    config, options = record["config"], record["options"]
    locks = record.get("definition_locks", [])
    # Retain a null saved DDL in history. The authority document still has a
    # string source, empty when the portable work has no saved DDL.
    source = work.ddl or ""
    document = {
        "source": source, "language": work.instruction_lang_resolved or config.get("language") or "ja",
        "macro_locks": locks,
    }
    if record["saijiki"] != LEGACY_SAIJIKI:
        document["saijiki"] = record["saijiki"]
    variation_id = str(uuid4())
    state = {
        "protocol_version": AUTHORITY_PROTOCOL, "revision": "1",
        "origin": record["authority"]["origin"], "authority": record["authority"]["authority"],
    }
    ddl_digest = hashlib.sha256(source.encode()).hexdigest()
    compiler = config.get("compiler")
    compiler_host = compiler.get("host") if isinstance(compiler, dict) else None
    host = {
        "stage1_model": work.stage1_model, "stage2_model": work.stage2_model,
        "catalog_id": work.catalog_id, "render_seed": work.render_seed,
        "composition_seed": work.composition_seed, "instruction_lang": work.instruction_lang_requested,
        "instruction_lang_resolved": work.instruction_lang_resolved,
        "canvas_aspect": work.render_canvas_aspect_id or work.render_canvas_aspect,
        "wild": None if work.render_wild is None else work.render_wild == "1",
        "sketch": {"off": "off", "fine": "on", "coarse": "on", "fallback": "on"}.get(work.sketch_state),
        "canvas_fit": compiler_host.get("canvas_fit") if isinstance(compiler_host, dict) else None,
        **{key: options[key] for key in OPTIONS if key in options},
    }
    diagnostics = {
        "upstream_diagnostics": [], "downstream_diagnostics": [], "resource_omissions": [],
        "relation_omissions": [], "render_diagnostics": None, "resource_execution": None,
    }
    encoded, digest = _history_fork_context_bytes(
        {
            "variation_id": variation_id, "authority": state, "config": config, "document": document,
            "delivery": {"source_digest": ddl_digest},
            **{key: record[key] for key in RECORDS if key in record},
        },
        {"host_options": {key: value for key, value in host.items() if value is not None},
         "macro_catalog": {"definition_locks": locks, "diagnostics": []}},
        variation_id=variation_id, revision=state["revision"], ddl_digest=ddl_digest,
        pipeline_diagnostics=diagnostics,
    )
    session.add(VariationAuthorityRow(
        owner_id=work.user_id, variation_id=variation_id, **state, source=source,
        document_json=_canonical_json(document, sort_keys=True), ddl_digest=ddl_digest,
        authority_digest=_core_value_digest(AUTHORITY_PROTOCOL, state),
        description=work.source_text or work.input, updated_at=work.at,
    ))
    session.add(PipelineHistoryLinkRow(
        owner_id=work.user_id, history_id=work.id, variation_id=variation_id, revision=state["revision"],
        ddl_digest=ddl_digest, fork_context_bytes=encoded, fork_context_digest=digest,
    ))
