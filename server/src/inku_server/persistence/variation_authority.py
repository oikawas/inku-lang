"""Persistence adapter for shared variation-authority commit effects.

The ordinary Server pipeline service (`pipeline_runtime.py`) keeps variation
authority, action acknowledgments, execution snapshots, and history links here.
History rows themselves stay in the existing history store; a link ties one
immutable performance to the authoring revision that produced it.
"""

from __future__ import annotations

import hashlib
import json
import time
from contextlib import nullcontext
from collections.abc import Callable, Iterator, Mapping
from dataclasses import dataclass
from functools import lru_cache
from itertools import batched
from typing import Any

from sqlalchemy import (
    and_,
    func,
    inspect,
    select,
    tuple_,
    update,
)
from sqlalchemy.engine import Engine
from sqlalchemy.exc import IntegrityError

from .composition_rules import kinds_with
from .schema import (
    Base,
    HistoryRow,
    LineageEdgeRow,
    PipelineCandidateExecutionRow,
    PipelineHistoryLinkRow,
    ProviderObservationRow,
    VariationAuthorityActionRow,
    VariationAuthorityRow,
)


AUTHORITY_PROTOCOL = "inku.variation-authority.v1"
COMMIT_ACTION_TAG = "commit_visible_normalized_ddl"
# The derivations the Server draws from the parent without a run to link: the
# color arrangement, the support, the touches, and a redraw of such a work. Their
# child keeps the parent's laws record on its lineage edge (2026-10-20). The
# Server writes these edges' metadata itself, so only they are read for it. A
# layout child and a catalog change child are saved as the screen drew them, and
# the Server writes their records (the catalog change from 2026-10-21).
LAWS_RECORD_DERIVATIONS = kinds_with("carries_laws_record")
# The laws records a work keeps: the layers the laws placed, and the composed
# document and answer they were applied by, from which the AI refinement's laws
# move applies other laws (2026-10-20).
LAWS_RECORD_KEYS = ("laws_layers", "laws_basis")


def laws_records_on(edge) -> dict[str, dict]:
    """The laws records a lineage edge keeps for its child, by key, or none."""
    if edge.derivation_kind not in LAWS_RECORD_DERIVATIONS:
        return {}
    try:
        metadata = json.loads(edge.metadata_json or "{}")
    except json.JSONDecodeError:
        return {}
    if not isinstance(metadata, dict):
        return {}
    return {key: metadata[key] for key in LAWS_RECORD_KEYS if isinstance(metadata.get(key), dict)}

# The snapshot's records a saved work keeps beside its config, each only when
# the run made it. Read and draw's record (SPEC §12.6.7) joined them 2026-10-26.
# The host's records a saved work keeps, each only when the run made it: the
# tokens its sends used by stage (2026-10-26), and the time each stage took as
# the drawing response gave it, `{"stage1_ms", "stage2_ms"}` (2026-12-10).
_OPTIONAL_HOST_CONTEXT_KEYS = ("provider_usage", "chunk_plugin_offers", "elapsed_stage")
# The host records a child saved from its parent without a run does not take:
# the time of stages it did not run (2026-12-10). It keeps the parent's tokens.
_HOST_RECORDS_NOT_INHERITED = ("elapsed_stage",)
# The drawing response's token columns a saved work's reading also carries.
TOKEN_COLUMNS_BY_STAGE = ("tokens_in_stage1", "tokens_out_stage1", "tokens_in_stage2", "tokens_out_stage2")
_U64_MAX = (1 << 64) - 1
_ORIGINS = frozenset({"stage1_generated", "user_authored_ddl"})
_AUTHORITIES = frozenset(
    {"description_authoritative", "ddl_authoritative", "legacy_unknown"}
)
_DERIVATION_KINDS = frozenset(
    {
        "new",
        "legacy_ddl_fork",
        "legacy_description_fork",
        "description_fork",
        "variation_ddl_fork",
    }
)

candidate_metadata = Base.metadata
variation_authority = VariationAuthorityRow.__table__
variation_authority_actions = VariationAuthorityActionRow.__table__
pipeline_candidate_executions = PipelineCandidateExecutionRow.__table__
pipeline_history_links = PipelineHistoryLinkRow.__table__


class VariationAuthorityAdapterError(ValueError):
    """A core commit action does not satisfy the candidate host contract."""


class ActionIdentityConflict(VariationAuthorityAdapterError):
    """A reused action identity carries different logical action bytes."""


class ExecutionSnapshotConflict(VariationAuthorityAdapterError):
    """An execution snapshot CAS observed another tab's revision."""

    def __init__(self, actual_sequence: str | None) -> None:
        super().__init__("execution snapshot sequence conflict")
        self.actual_sequence = actual_sequence


@dataclass(frozen=True)
class VariationAuthoringContext:
    """Host-owned authoring provenance stored beside the core authority."""

    description: str = ""
    derivation_kind: str = "new"
    parent_legacy_history_id: str | None = None
    parent_variation_id: str | None = None

    def __post_init__(self) -> None:
        if not isinstance(self.description, str):
            raise VariationAuthorityAdapterError("description must be text")
        if self.derivation_kind not in _DERIVATION_KINDS:
            raise VariationAuthorityAdapterError("unknown derivation kind")
        legacy_parent = bool(self.parent_legacy_history_id)
        variation_parent = bool(self.parent_variation_id)
        valid = (
            self.derivation_kind == "new"
            and not legacy_parent
            and not variation_parent
        ) or (
            self.derivation_kind
            in {"legacy_ddl_fork", "legacy_description_fork"}
            and legacy_parent
            and not variation_parent
        ) or (
            self.derivation_kind in {"description_fork", "variation_ddl_fork"}
            and not legacy_parent
            and variation_parent
        )
        if not valid:
            raise VariationAuthorityAdapterError(
                "derivation kind does not match its parent"
            )


@dataclass(frozen=True)
class LegacyHistoryRecord:
    """Exact owner-scoped legacy inputs projected without authority inference."""

    history_id: str
    description: str
    source: str | None
    score_json: str
    svg: str
    authority: str
    metadata: dict[str, object]


@dataclass(frozen=True)
class PipelineExecutionRecord:
    """Opaque host wrapper bytes and their adapter-local CAS identity."""

    execution_id: str
    variation_id: str
    sequence: str
    state_bytes: bytes
    state_digest: str
    created_at: int
    updated_at: int


@dataclass(frozen=True)
class LinkedHistoryForkRecord:
    """Exact immutable history and trusted context for a managed fork."""

    history: LegacyHistoryRecord
    variation_id: str
    revision: str
    ddl_digest: str
    saved_config: dict[str, object]
    host_options: dict[str, object]
    macro_catalog: dict[str, object]
    pipeline_diagnostics: dict[str, object] | None
    usable_context_bytes: bytes = b""
    placement_record: object | None = None
    completion_ranges: object | None = None
    # The layers the laws stage placed, which "change the layout" keeps (2026-10-20).
    laws_layers: object | None = None
    # The composed document and answer the laws were applied by (2026-10-20).
    laws_basis: object | None = None
    # Read and draw's record: the reading, its rounds and the drawing seen (2026-10-26).
    description_ddl: object | None = None


@dataclass(frozen=True)
class VariationAuthorityInventory:
    """Aggregate-only evidence; no source, description, or DDL bytes are read."""

    history_table_present: bool
    history_rows: int
    history_authority_columns_present: bool
    legacy_unknown_history_rows: int
    candidate_tables_present: bool
    candidate_variations: int
    description_authoritative: int
    ddl_authoritative: int
    explicit_legacy_unknown: int
    action_acknowledgments: int
    candidate_executions: int


@dataclass(frozen=True)
class _Commit:
    owner_id: str
    variation_id: str
    action_id: str
    attempt: int
    request_digest: str
    expected_revision: str
    next_revision: str
    origin: str
    authority: str
    source: str
    document_json: str
    ddl_digest: str
    authority_digest: str
    action_fingerprint: str
    reason: str


def _canonical_json(value: object, *, sort_keys: bool = False) -> str:
    return json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=sort_keys,
        separators=(",", ":"),
    )


def _is_digest(value: object) -> bool:
    return (
        isinstance(value, str)
        and len(value) == 64
        and all(character in "0123456789abcdef" for character in value)
    )


def _decimal_u64(value: object, field: str) -> tuple[str, int]:
    if (
        not isinstance(value, str)
        or not value
        or not value.isascii()
        or not value.isdecimal()
        or (len(value) > 1 and value.startswith("0"))
    ):
        raise VariationAuthorityAdapterError(
            f"{field} must be a canonical unsigned decimal string"
        )
    parsed = int(value)
    if parsed > _U64_MAX:
        raise VariationAuthorityAdapterError(f"{field} exceeds u64")
    return value, parsed


def _mapping(
    value: object,
    field: str,
    *,
    keys: frozenset[str],
) -> Mapping[str, Any]:
    if not isinstance(value, Mapping) or frozenset(value) != keys:
        raise VariationAuthorityAdapterError(f"{field} has an unexpected shape")
    return value


def _core_value_digest(
    domain: str, value: object, *, sort_keys: bool = False
) -> str:
    encoded = _canonical_json(value, sort_keys=sort_keys).encode("utf-8")
    digest = hashlib.sha256()
    digest.update(domain.encode("utf-8"))
    digest.update(len(encoded).to_bytes(8, "big"))
    digest.update(encoded)
    return digest.hexdigest()


def _parse_commit(owner_id: str, action: Mapping[str, Any]) -> _Commit:
    if not owner_id:
        raise VariationAuthorityAdapterError("owner_id must not be empty")
    action = _mapping(
        action,
        "action",
        keys=frozenset(
            {"tag", "version", "identity", "timeout_ms", "delay_ms", "payload"}
        ),
    )
    if action["tag"] != COMMIT_ACTION_TAG or action["version"] != 1:
        raise VariationAuthorityAdapterError("expected commit action version 1")

    identity = _mapping(
        action["identity"],
        "identity",
        keys=frozenset({"action_id", "attempt", "request_digest"}),
    )
    action_id = identity["action_id"]
    request_digest = identity["request_digest"]
    attempt = identity["attempt"]
    if not _is_digest(action_id) or not _is_digest(request_digest):
        raise VariationAuthorityAdapterError(
            "action identity digests must be lowercase sha256"
        )
    if not isinstance(attempt, int) or isinstance(attempt, bool) or attempt < 1:
        raise VariationAuthorityAdapterError(
            "action attempt must be a positive integer"
        )

    payload = _mapping(
        action["payload"],
        "payload",
        keys=frozenset(
            {
                "variation_id",
                "document",
                "ddl_digest",
                "authority",
                "authority_digest",
                "reason",
            }
        ),
    )
    variation_id = payload["variation_id"]
    if not isinstance(variation_id, str) or not variation_id:
        raise VariationAuthorityAdapterError("variation_id must not be empty")
    if not isinstance(payload["reason"], str) or not payload["reason"]:
        raise VariationAuthorityAdapterError("commit reason must not be empty")
    reason = payload["reason"]
    if (
        _core_value_digest(
            "inku.pipeline-request.v1", payload, sort_keys=True
        )
        != request_digest
    ):
        raise VariationAuthorityAdapterError(
            "request_digest does not identify the commit payload"
        )

    # A document written with the current Saijiki names its edition; a saved one without
    # the field was written with v1 (SPEC §3.3), and the core refuses it until migrated.
    document_keys = frozenset({"source", "language", "macro_locks"})
    if isinstance(payload["document"], Mapping) and "saijiki" in payload["document"]:
        document_keys |= {"saijiki"}
    document = _mapping(payload["document"], "document", keys=document_keys)
    if "saijiki" in document and (
        not isinstance(document["saijiki"], str) or not document["saijiki"]
    ):
        raise VariationAuthorityAdapterError("document saijiki edition must be a name")
    source = document["source"]
    if not isinstance(source, str):
        raise VariationAuthorityAdapterError("document source must be UTF-8 text")
    if not isinstance(document["language"], str) or not isinstance(
        document["macro_locks"], list
    ):
        raise VariationAuthorityAdapterError(
            "document metadata has an unexpected shape"
        )
    document_json = _canonical_json(document, sort_keys=True)

    ddl_digest = payload["ddl_digest"]
    if (
        not _is_digest(ddl_digest)
        or hashlib.sha256(source.encode("utf-8")).hexdigest() != ddl_digest
    ):
        raise VariationAuthorityAdapterError(
            "ddl_digest does not identify exact source bytes"
        )

    proposal = _mapping(
        payload["authority"],
        "authority proposal",
        keys=frozenset({"expected_revision", "next_state"}),
    )
    expected_revision, expected = _decimal_u64(
        proposal["expected_revision"], "expected_revision"
    )
    next_state = _mapping(
        proposal["next_state"],
        "next authority state",
        keys=frozenset({"protocol_version", "revision", "origin", "authority"}),
    )
    if next_state["protocol_version"] != AUTHORITY_PROTOCOL:
        raise VariationAuthorityAdapterError("authority protocol mismatch")
    next_revision, following = _decimal_u64(
        next_state["revision"], "next revision"
    )
    if expected == _U64_MAX or following != expected + 1:
        raise VariationAuthorityAdapterError(
            "next revision must increment expected revision"
        )
    origin = next_state["origin"]
    authority = next_state["authority"]
    if origin not in _ORIGINS or authority not in _AUTHORITIES:
        raise VariationAuthorityAdapterError("unknown origin or authority")

    authority_digest = payload["authority_digest"]
    if not _is_digest(authority_digest):
        raise VariationAuthorityAdapterError(
            "authority_digest must be lowercase sha256"
        )
    ordered_state = {
        "protocol_version": AUTHORITY_PROTOCOL,
        "revision": next_revision,
        "origin": origin,
        "authority": authority,
    }
    if _core_value_digest(AUTHORITY_PROTOCOL, ordered_state) != authority_digest:
        raise VariationAuthorityAdapterError(
            "authority_digest does not identify the proposed next state"
        )

    logical_action = {
        "tag": action["tag"],
        "version": action["version"],
        "action_id": action_id,
        "request_digest": request_digest,
        "payload": payload,
    }
    action_fingerprint = hashlib.sha256(
        _canonical_json(logical_action, sort_keys=True).encode("utf-8")
    ).hexdigest()
    return _Commit(
        owner_id=owner_id,
        variation_id=variation_id,
        action_id=action_id,
        attempt=attempt,
        request_digest=request_digest,
        expected_revision=expected_revision,
        next_revision=next_revision,
        origin=origin,
        authority=authority,
        source=source,
        document_json=document_json,
        ddl_digest=ddl_digest,
        authority_digest=authority_digest,
        action_fingerprint=action_fingerprint,
        reason=reason,
    )


def _context_payload(context: VariationAuthoringContext) -> dict[str, object]:
    return {
        "description": context.description,
        "derivation_kind": context.derivation_kind,
        "parent_legacy_history_id": context.parent_legacy_history_id,
        "parent_variation_id": context.parent_variation_id,
    }


def _context_fingerprint(context: VariationAuthoringContext) -> str:
    return hashlib.sha256(
        _canonical_json(_context_payload(context), sort_keys=True).encode("utf-8")
    ).hexdigest()


def _context_from_row(row: Mapping[str, Any]) -> VariationAuthoringContext:
    return VariationAuthoringContext(
        description=str(row["description"]),
        derivation_kind=str(row["derivation_kind"]),
        parent_legacy_history_id=row["parent_legacy_history_id"],
        parent_variation_id=row["parent_variation_id"],
    )


def _resolved_context(
    current: Mapping[str, Any],
    commit: _Commit,
    proposed: VariationAuthoringContext | None,
) -> VariationAuthoringContext:
    stored = _context_from_row(current)
    if proposed is None:
        return stored
    if (
        proposed.derivation_kind != stored.derivation_kind
        or proposed.parent_legacy_history_id
        != stored.parent_legacy_history_id
        or proposed.parent_variation_id != stored.parent_variation_id
    ):
        raise VariationAuthorityAdapterError(
            "variation derivation and parent are immutable"
        )
    if proposed.description == stored.description:
        return stored
    if (
        commit.reason in {"stage1_generated", "stage1_residual_execution"}
        and current["authority"] == "description_authoritative"
        and commit.authority == "description_authoritative"
    ):
        return proposed
    raise VariationAuthorityAdapterError(
        "description can change only during an authoritative Stage 1 commit"
    )


def _validate_initial_context(
    connection,
    commit: _Commit,
    context: VariationAuthoringContext,
) -> None:
    required_pair = {
        "legacy_ddl_fork": ("user_authored_ddl", "ddl_authoritative"),
        "legacy_description_fork": (
            "stage1_generated",
            "description_authoritative",
        ),
        "description_fork": ("stage1_generated", "description_authoritative"),
    }.get(context.derivation_kind)
    if required_pair is not None and required_pair != (
        commit.origin,
        commit.authority,
    ):
        raise VariationAuthorityAdapterError(
            "fork kind does not match its initial origin and authority"
        )
    if context.parent_legacy_history_id is not None:
        parent = connection.execute(
            select(HistoryRow.id).where(
                and_(
                    HistoryRow.user_id == commit.owner_id,
                    HistoryRow.id == context.parent_legacy_history_id,
                    HistoryRow.trashed == 0,
                )
            )
        ).scalar_one_or_none()
        if parent is None:
            raise VariationAuthorityAdapterError(
                "owned legacy parent was not found"
            )
    if context.parent_variation_id is not None:
        parent = connection.execute(
            select(variation_authority.c.variation_id).where(
                and_(
                    variation_authority.c.owner_id == commit.owner_id,
                    variation_authority.c.variation_id
                    == context.parent_variation_id,
                )
            )
        ).scalar_one_or_none()
        if parent is None:
            raise VariationAuthorityAdapterError(
                "owned candidate parent was not found"
            )


# The core owns the rule (`authority_commit_check`); the host keeps the error
# wording. The compare of the expected revision with the stored one stays here.
_COMMIT_REFUSALS = {
    "initial_transition_invalid": "new candidate variation has an invalid initial transition",
    "protocol_mismatch": "stored authority protocol mismatch",
    "origin_immutable": "variation origin is immutable",
    "description_authority_transition_invalid": "invalid description authority transition",
    "ddl_authority_locked": "DDL authority cannot be unlocked",
    "legacy_unknown_needs_decision": (
        "legacy_unknown requires an author-approved compatibility decision"
    ),
    "stored_authority_unknown": "stored authority is unknown",
}


def _check_commit(
    current: Mapping[str, Any] | None, commit: _Commit, create_if_missing: bool
) -> str:
    from ..saved_work import saved_work

    answer = saved_work(
        {
            "action": "authority_commit_check",
            "current": None
            if current is None
            else {
                "protocol_version": current["protocol_version"],
                "origin": current["origin"],
                "authority": current["authority"],
            },
            "commit": {
                "origin": commit.origin,
                "authority": commit.authority,
                "expected_revision": commit.expected_revision,
            },
            "create_if_missing": create_if_missing,
        }
    )
    if answer.get("outcome") == "ok":
        return answer["step"]
    code = answer.get("code")
    if answer.get("outcome") == "refused" and code in _COMMIT_REFUSALS:
        raise VariationAuthorityAdapterError(_COMMIT_REFUSALS[code])
    raise VariationAuthorityAdapterError(f"authority commit check failed: {answer!r}")


def _transition_allowed(current: Mapping[str, Any], commit: _Commit) -> None:
    _check_commit(current, commit, False)


def _committed_result(commit: _Commit) -> dict[str, object]:
    return {
        "tag": "visible_normalized_ddl_committed",
        "identity": {
            "action_id": commit.action_id,
            "attempt": commit.attempt,
            "request_digest": commit.request_digest,
        },
        "ddl_digest": commit.ddl_digest,
        "revision": commit.next_revision,
        "authority_digest": commit.authority_digest,
    }


def _failed_result(commit: _Commit, actual_revision: str | None) -> dict[str, object]:
    return {
        "tag": "host_commit_failed",
        "identity": {
            "action_id": commit.action_id,
            "attempt": commit.attempt,
            "request_digest": commit.request_digest,
        },
        "actual_revision": actual_revision,
    }


class _OwnedExecutionState(bytes):
    """A wrapper constructed by the host from its own state, not client bytes."""

    def __new__(cls, snapshot: dict, context: dict, rendered: dict | None):
        wrapper = {"snapshot": snapshot, "context": context, "rendered": rendered}
        if set(wrapper) != {"snapshot", "context", "rendered"}:
            raise VariationAuthorityAdapterError("invalid execution state wrapper")
        return super().__new__(cls, json.dumps(wrapper, ensure_ascii=False, allow_nan=False,
                                               separators=(",", ":")).encode())


def _validated_state_bytes(value: bytes) -> tuple[bytes, str]:
    if type(value) is _OwnedExecutionState:
        return bytes(value), hashlib.sha256(value).hexdigest()
    if not isinstance(value, bytes):
        raise VariationAuthorityAdapterError(
            "execution state must be owned bytes"
        )
    try:
        wrapper = json.loads(value.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise VariationAuthorityAdapterError(
            "execution state must be a UTF-8 JSON wrapper"
        ) from exc
    if not isinstance(wrapper, dict) or set(wrapper) != {
        "snapshot",
        "context",
        "rendered",
    }:
        raise VariationAuthorityAdapterError(
            "execution state wrapper must contain snapshot, context, and rendered"
        )
    return value, hashlib.sha256(value).hexdigest()


def _read_saved_context(row: Mapping[str, Any]) -> tuple[dict[str, Any], dict[str, object] | None, bytes]:
    from ..saved_work import saved_work

    try:
        encoded = bytes(row["fork_context_bytes"]).decode("utf-8")
    except (TypeError, UnicodeDecodeError) as error:
        raise VariationAuthorityAdapterError("stored history fork context is not UTF-8") from error
    answer = saved_work({"action": "read", "bytes": encoded, "bodies": row.get("bodies", []),
                         "expected": {"digest": row["fork_context_digest"],
                                      "variation_id": row["variation_id"], "revision": row["revision"],
                                      "ddl_digest": row["ddl_digest"]}})
    if answer.get("outcome") != "ok":
        raise VariationAuthorityAdapterError(f"saved work context refused: {answer.get('code')}")
    shared = answer["context"]
    host = shared["host"]
    projected = {**shared, "host_options": host.get("host_options", {}),
                 "macro_catalog": {"definition_locks": shared["document"].get("macro_locks", []),
                                   "diagnostics": host.get("macro_catalog_diagnostics", host.get("macro_catalog", {}).get("diagnostics", []))}}
    for key in _OPTIONAL_HOST_CONTEXT_KEYS:
        if key in host:
            projected[key] = host[key]
    return projected, answer.get("diagnostics"), answer.get("bytes", encoded).encode("utf-8")


@lru_cache(maxsize=8)
def _project_notation(mode: str) -> str | None:
    from ..verified_model_catalog import core_catalog
    record = {"draw_route": "read_and_draw", "placement": mode}
    return core_catalog("options_of_work", record=record)["options"]["placement"]


def saved_notation(config: dict) -> str | None:
    description = config.get("description_ddl")
    mode = description.get("placement") if isinstance(description, dict) else None
    return _project_notation(mode) if isinstance(mode, str) else None


def history_notations(session, keys: list[tuple[str, str]]) -> dict[tuple[str, str], str]:
    """Read frozen notation for the visible lineage, including compact contexts."""
    from .saved_context_bodies import bodies_for_links

    if not keys:
        return {}
    links = PipelineHistoryLinkRow.__table__
    query = select(links).where(tuple_(links.c.owner_id, links.c.history_id).in_(keys))
    bodies = bodies_for_links(session, keys)
    modes = {}
    for link in session.execute(query).mappings():
        key = (link["owner_id"], link["history_id"])
        try:
            context, _, _ = _read_saved_context({**link, "bodies": bodies[key]})
        except VariationAuthorityAdapterError:
            continue
        if mode := saved_notation(context["config"]):
            modes[key] = mode
    return modes


def history_link_facts(
    row: Mapping[str, Any],
) -> tuple[dict[str, object] | None, dict[str, object], str | None, str | None]:
    """The diagnostics and the optional records (read and draw's, the tokens by
    stage with the drawing response's four token columns read from them, the
    time by stage as `elapsed_stage1_ms` and `elapsed_stage2_ms`)
    frozen on one history link, each record only when it was kept, and
    the catalog mode the run resolved (`config.compiler.host.catalog_mode`,
    such as `auto_fallback_default` when an automatic choice fell back to the
    default; I-730). The mode and explicit position notation only mark the drawing options."""
    payload, pipeline_diagnostics, _ = _read_saved_context(row)
    records = {key: payload[key] for key in ("description_ddl", "catalog_reading", "provider_usage") if payload.get(key) is not None}
    # The drawing response's four token columns, read from the tokens by stage
    # as the core sums them for a drawing (SPEC §12.5, 2026-12-10).
    if payload.get("provider_usage") is not None:
        from ..pipeline_product import usage_result

        totals = usage_result(payload["provider_usage"])
        records.update({name: totals[name] for name in TOKEN_COLUMNS_BY_STAGE})
    # The time each stage took, as the drawing response gave it (2026-12-10).
    elapsed = payload.get("elapsed_stage")
    if isinstance(elapsed, Mapping):
        records["elapsed_stage1_ms"] = elapsed.get("stage1_ms")
        records["elapsed_stage2_ms"] = elapsed.get("stage2_ms")
    from ..macro_catalog import plugin_offer_records
    offers = plugin_offer_records(payload["config"], payload.get("chunk_plugin_offers", []))
    if offers:
        records["plugin_offers"] = offers
    host = ((payload.get("config") or {}).get("compiler") or {}).get("host") or {}
    mode = host.get("catalog_mode")
    return pipeline_diagnostics, records, mode if isinstance(mode, str) else None, saved_notation(payload["config"])


def history_link_records(
    row: Mapping[str, Any],
) -> tuple[dict[str, object] | None, dict[str, object]]:
    """The diagnostics and the optional records of `history_link_facts`."""
    pipeline_diagnostics, records, _, _ = history_link_facts(row)
    return pipeline_diagnostics, records


def _linked_history_from_context(
    row: Mapping[str, Any], history: LegacyHistoryRecord
) -> LinkedHistoryForkRecord:
    payload, pipeline_diagnostics, usable_bytes = _read_saved_context(row)
    # An imported work with a null DDL still has an empty authority document.
    if hashlib.sha256((history.source or "").encode("utf-8")).hexdigest() != row["ddl_digest"]:
        raise VariationAuthorityAdapterError(
            "history source does not match its committed revision"
        )
    return LinkedHistoryForkRecord(
        history=history,
        variation_id=str(row["variation_id"]),
        revision=str(row["revision"]),
        ddl_digest=str(row["ddl_digest"]),
        saved_config=payload["config"],
        host_options=payload["host_options"],
        macro_catalog=payload["macro_catalog"],
        pipeline_diagnostics=pipeline_diagnostics,
        usable_context_bytes=usable_bytes,
        placement_record=payload.get("placement_record"),
        completion_ranges=payload.get("completion_ranges"),
        laws_layers=payload.get("laws_layers"),
        laws_basis=payload.get("laws_basis"),
        description_ddl=payload.get("description_ddl"),
    )


def _execution_record(row: Mapping[str, Any]) -> PipelineExecutionRecord:
    state_bytes = bytes(row["state_bytes"])
    state_digest = hashlib.sha256(state_bytes).hexdigest()
    if state_digest != row["state_digest"]:
        raise VariationAuthorityAdapterError(
            "stored execution state bytes failed integrity validation"
        )
    return PipelineExecutionRecord(
        execution_id=str(row["execution_id"]),
        variation_id=str(row["variation_id"]),
        sequence=str(row["sequence"]),
        state_bytes=state_bytes,
        state_digest=state_digest,
        created_at=int(row["created_at"]),
        updated_at=int(row["updated_at"]),
    )


@dataclass(frozen=True)
class VariationAuthorityStore:
    """Atomic owner-scoped storage for shared-core commit effects."""

    engine: Engine
    now_ms: Callable[[], int] = lambda: int(time.time() * 1000)

    def migration_placement(self, owner: str, history_id: str):
        with self.engine.connect() as connection:
            if not connection.exec_driver_sql(
                "SELECT 1 FROM sqlite_master WHERE type='table' AND name='saijiki_v5_placement'"
            ).first():
                return None
            row = connection.exec_driver_sql(
                "SELECT detail,consumed FROM saijiki_v5_placement WHERE owner_id=? AND history_id=?",
                (owner, history_id),
            ).first()
            if row:
                detail = json.loads(row.detail)
                if detail.get("words") or detail.get("legacy_redraw"):
                    return {"words": detail["words"], "consumed": bool(row.consumed),
                            **({"legacy_redraw": True} if detail.get("legacy_redraw") else {})}
        return None

    def discard_unlinked_draft(self, owner_id: str, variation_id: str, *, revision: str | None = None,
                               before_ms: int | None = None, backup_path: str | None = None) -> dict:
        """Remove one unreachable authority and its records under the SQLite write lock."""
        mine = (variation_authority.c.owner_id == owner_id,
                variation_authority.c.variation_id == variation_id)
        with self.engine.connect() as connection:
            attached = False
            try:
                if backup_path is not None:
                    connection.exec_driver_sql("ATTACH DATABASE ? AS cleanup_backup", (backup_path,))
                    attached = True
                if connection.dialect.name == "sqlite":
                    connection.exec_driver_sql("BEGIN IMMEDIATE")
                else:
                    connection.begin()
                row = connection.execute(select(variation_authority).where(*mine)).mappings().one_or_none()
                if row is None:
                    return {"outcome": "absent"}
                if connection.execute(select(pipeline_history_links.c.history_id).where(
                    pipeline_history_links.c.owner_id == owner_id,
                    pipeline_history_links.c.variation_id == variation_id).limit(1)).first():
                    return {"outcome": "kept", "reason": "linked"}
                if connection.execute(select(variation_authority.c.variation_id).where(
                    variation_authority.c.owner_id == owner_id,
                    variation_authority.c.parent_variation_id == variation_id).limit(1)).first():
                    return {"outcome": "kept", "reason": "has_child"}
                if revision is not None and str(row["revision"]) != revision:
                    return {"outcome": "kept", "reason": "revision_moved"}
                executions = connection.execute(select(pipeline_candidate_executions.c.execution_id,
                    pipeline_candidate_executions.c.updated_at).where(
                    pipeline_candidate_executions.c.owner_id == owner_id,
                    pipeline_candidate_executions.c.variation_id == variation_id)).all()
                if before_ms is not None and (row["updated_at"] >= before_ms or
                        any(item.updated_at >= before_ms for item in executions)):
                    return {"outcome": "kept", "reason": "too_recent"}
                if backup_path is not None:
                    # Timestamps alone cannot prove that an independently written
                    # observation was present in the snapshot. Compare every row
                    # to be removed while the live database write lock is held.
                    where = "owner_id = ? AND variation_id = ?"
                    for table in ("variation_authority", "variation_authority_actions", "pipeline_candidate_executions"):
                        sql = (f"SELECT * FROM main.{table} WHERE {where} EXCEPT "
                               f"SELECT * FROM cleanup_backup.{table} WHERE {where} LIMIT 1")
                        if connection.exec_driver_sql(sql, (owner_id, variation_id, owner_id, variation_id)).first():
                            return {"outcome": "kept", "reason": "too_recent"}
                    observed = ("owner_id = ? AND execution_id IN (SELECT execution_id FROM "
                                "main.pipeline_candidate_executions WHERE owner_id = ? AND variation_id = ?)")
                    sql = (f"SELECT * FROM main.provider_observations WHERE {observed} EXCEPT "
                           f"SELECT * FROM cleanup_backup.provider_observations WHERE {observed} LIMIT 1")
                    args = (owner_id, owner_id, variation_id) * 2
                    if connection.exec_driver_sql(sql, args).first():
                        return {"outcome": "kept", "reason": "too_recent"}
                ids = [item.execution_id for item in executions]
                if ids:
                    observations = ProviderObservationRow.__table__
                    connection.execute(observations.delete().where(observations.c.owner_id == owner_id,
                                       observations.c.execution_id.in_(ids)))
                    connection.execute(pipeline_candidate_executions.delete().where(
                        pipeline_candidate_executions.c.owner_id == owner_id,
                        pipeline_candidate_executions.c.variation_id == variation_id))
                connection.execute(variation_authority_actions.delete().where(
                    variation_authority_actions.c.owner_id == owner_id,
                    variation_authority_actions.c.variation_id == variation_id))
                connection.execute(variation_authority.delete().where(*mine))
                connection.commit()
                return {"outcome": "discarded"}
            finally:
                if connection.in_transaction():
                    connection.rollback()
                if attached:
                    # A pooled connection that kept the backup attached would
                    # refuse the next cleanup's ATTACH ("already in use").
                    connection.exec_driver_sql("DETACH DATABASE cleanup_backup")

    def install_schema(self) -> None:
        """Install only the candidate tables, primarily for isolated harnesses."""
        candidate_metadata.create_all(
            self.engine,
            tables=[
                variation_authority,
                variation_authority_actions,
                pipeline_candidate_executions,
                pipeline_history_links,
            ],
        )

    def read(self, owner_id: str, variation_id: str) -> dict[str, object] | None:
        """Read one candidate sidecar without touching legacy history."""
        with self.engine.connect() as connection:
            row = connection.execute(
                select(variation_authority).where(
                    and_(
                        variation_authority.c.owner_id == owner_id,
                        variation_authority.c.variation_id == variation_id,
                    )
                )
            ).mappings().one_or_none()
        if row is None:
            return None
        return {
            "variation_id": row["variation_id"],
            "document": json.loads(row["document_json"]),
            "ddl_digest": row["ddl_digest"],
            "authority": {
                "protocol_version": row["protocol_version"],
                "revision": row["revision"],
                "origin": row["origin"],
                "authority": row["authority"],
            },
            "authority_digest": row["authority_digest"],
            "context": _context_payload(_context_from_row(row)),
        }

    def read_legacy_history(
        self, owner_id: str, history_id: str, *, include_svg: bool = True
    ) -> LegacyHistoryRecord | None:
        """Read an owned, non-trashed legacy work without classifying its origin.

        Without `include_svg` its picture, which can be megabytes, is not read and `svg` is empty."""
        columns = [column for column in HistoryRow.__table__.columns if include_svg or column.name != "svg"]
        with self.engine.connect() as connection:
            row = connection.execute(
                select(*columns).where(
                    and_(
                        HistoryRow.user_id == owner_id,
                        HistoryRow.id == history_id,
                        HistoryRow.trashed == 0,
                    )
                )
            ).mappings().one_or_none()
        if row is None:
            return None
        metadata_fields = (
            "at",
            "title",
            "catalog_id",
            "catalog_mode",
            "draw_route",
            "sketch_requested",
            "composition_requested",
            "kotei_requested",
            "ddl_version",
            "ddl_engine_version",
            "stage1_model",
            "stage2_model",
            "render_platform",
            "render_build_number",
            "render_engine_id",
            "render_engine_version",
            "render_color_profile",
            "render_color_catalog_id",
            "render_color_catalog_name",
            "render_color_catalog_sub",
            "render_color_catalog",
            "render_color_map",
            "render_canvas_aspect",
            "render_canvas_aspect_id",
            "render_canvas_aspect_ratio",
            "instruction_lang_requested",
            "instruction_lang_resolved",
            "ui_lang",
            "render_seed",
            "render_wild",
            "composition_seed",
            "variation_amplitude",
            "variation_seed",
            "interpretation_seed",
            "seed_text",
            "render_limits",
            "lineage_node_id",
            "ddl_source_origin",
            "image_provenance",
            "image_ddl",
        )
        # A historical schema can lack a later optional column. The read remains
        # faithful by omitting that key rather than manufacturing a default.
        metadata = {
            field: row[field]
            for field in metadata_fields
            if field in row and row[field] is not None
        }
        if "image_ddl" in metadata:
            metadata["image_ddl"] = json.loads(metadata["image_ddl"])
        if "render_color_map" in metadata:
            try:
                metadata["render_color_map"] = json.loads(metadata["render_color_map"])
            except (TypeError, ValueError):
                metadata["render_color_map"] = None
        return LegacyHistoryRecord(
            history_id=str(row["id"]),
            description=str(row["input"] or ""),
            source=row["ddl"],
            score_json=str(row["score"] or "{}"),
            svg=str(row["svg"] or "") if include_svg else "",
            authority="legacy_unknown",
            metadata=metadata,
        )

    def read_derived_laws_records(
        self, owner_id: str, history_id: str
    ) -> dict[str, dict]:
        """The laws records a work drawn from its parent without a run keeps on
        its lineage edge, by key, or none (2026-10-20)."""
        with self.engine.connect() as connection:
            row = connection.execute(
                select(LineageEdgeRow.derivation_kind, LineageEdgeRow.metadata_json)
                .join(HistoryRow, HistoryRow.lineage_node_id == LineageEdgeRow.child_node_id)
                .where(
                    HistoryRow.id == history_id,
                    HistoryRow.user_id == owner_id,
                    LineageEdgeRow.user_id == owner_id,
                )
            ).one_or_none()
        return laws_records_on(row) if row is not None else {}

    def inventory(self) -> VariationAuthorityInventory:
        """Count compatible state without reading any authored text."""
        inspector = inspect(self.engine)
        history_present = inspector.has_table("history")
        candidate_present = inspector.has_table(
            variation_authority.name
        ) and inspector.has_table(
            variation_authority_actions.name
        ) and inspector.has_table(pipeline_candidate_executions.name)
        history_rows = 0
        history_has_authority = False
        candidate_counts = {
            "candidate_variations": 0,
            "description_authoritative": 0,
            "ddl_authoritative": 0,
            "explicit_legacy_unknown": 0,
            "action_acknowledgments": 0,
            "candidate_executions": 0,
        }
        with self.engine.connect() as connection:
            if history_present:
                history_columns = {
                    column["name"] for column in inspector.get_columns("history")
                }
                history_has_authority = {
                    "variation_id",
                    "variation_origin",
                    "authoring_authority",
                    "authoring_revision",
                }.issubset(history_columns)
                history_rows = int(
                    connection.exec_driver_sql(
                        "SELECT count(*) FROM history"
                    ).scalar_one()
                )
            if candidate_present:
                candidate_counts["candidate_variations"] = int(
                    connection.execute(
                        select(func.count()).select_from(variation_authority)
                    ).scalar_one()
                )
                for authority in _AUTHORITIES:
                    key = (
                        "explicit_legacy_unknown"
                        if authority == "legacy_unknown"
                        else authority
                    )
                    candidate_counts[key] = int(
                        connection.execute(
                            select(func.count())
                            .select_from(variation_authority)
                            .where(variation_authority.c.authority == authority)
                        ).scalar_one()
                    )
                candidate_counts["action_acknowledgments"] = int(
                    connection.execute(
                        select(func.count()).select_from(
                            variation_authority_actions
                        )
                    ).scalar_one()
                )
                candidate_counts["candidate_executions"] = int(
                    connection.execute(
                        select(func.count()).select_from(
                            pipeline_candidate_executions
                        )
                    ).scalar_one()
                )
        return VariationAuthorityInventory(
            history_table_present=history_present,
            history_rows=history_rows,
            history_authority_columns_present=history_has_authority,
            # Current history has none of the four authority fields. Every such
            # row stays explicitly unclassified; no input/DDL resemblance is read.
            legacy_unknown_history_rows=(
                history_rows if not history_has_authority else 0
            ),
            candidate_tables_present=candidate_present,
            **candidate_counts,
        )

    def build_history_context(self, *, snapshot, context, pipeline_diagnostics, render=None,
                              parent_context=None, row_input=None, changes=None):
        """Build one work's saved context, or derive it from its parent's.

        `changes` are what a child derived from `parent_context` changes beside
        its render, its diagnostics and the host records it does not inherit.
        """
        from ..saved_work import saved_work
        if parent_context is not None:
            changes = {**(changes or {}), "diagnostics": dict(pipeline_diagnostics)}
            if render is not None:
                changes["render"] = dict(render)
            parent_host = json.loads(parent_context)["host"]
            if any(key in parent_host for key in _HOST_RECORDS_NOT_INHERITED):
                changes["host"] = {key: value for key, value in parent_host.items()
                                   if key not in _HOST_RECORDS_NOT_INHERITED}
            request = {"action": "derive", "parent": parent_context.decode("utf-8"), "changes": changes}
        else:
            if render is None:
                from ..pipeline_candidate import PipelineBinding
                from ..pipeline_defaults import default_manifest
                defaults = default_manifest(PipelineBinding())["render"]
                render = {"canvas": context.get("performance_options", {}).get("canvas", defaults["options"]["canvas"]),
                          "clip": defaults["clip"]}
            host = {"host_options": context.get("host_options", {}),
                    "macro_catalog_diagnostics": context.get("macro_catalog", {}).get("diagnostics", [])}
            for key in _OPTIONAL_HOST_CONTEXT_KEYS:
                if context.get(key) is not None:
                    host[key] = context[key]
            shared_snapshot = dict(snapshot)
            if shared_snapshot.get("description_ddl") is None and context.get("description_ddl") is not None:
                shared_snapshot["description_ddl"] = context["description_ddl"]
            if shared_snapshot.get("image_ddl") is None and context.get("image_ddl") is not None:
                shared_snapshot["image_ddl"] = context["image_ddl"]
            request = {"action": "build", "snapshot": shared_snapshot, "render": dict(render),
                       "host": host}
            if pipeline_diagnostics is not None:
                request["diagnostics"] = dict(pipeline_diagnostics)
            if context.get("image_provenance") is not None:
                request["image_provenance"] = context["image_provenance"]
        if row_input is not None:
            request["row_input"] = row_input
        answer = saved_work(request)
        if answer.get("outcome") != "ok":
            raise VariationAuthorityAdapterError(f"saved work context refused: {answer.get('code')}: {answer.get('reason')}")
        return answer

    def link_history(
        self,
        owner_id: str,
        history_id: str,
        variation_id: str,
        revision: str,
        ddl_digest: str,
        *,
        snapshot: Mapping[str, Any],
        context: Mapping[str, Any],
        pipeline_diagnostics: Mapping[str, Any],
        render: Mapping[str, Any] | None = None,
        parent_context: bytes | None = None,
        built_context: Mapping[str, Any] | None = None,
        connection=None,
    ) -> None:
        revision, _ = _decimal_u64(revision, "history revision")
        if built_context is not None:
            answer = built_context
        else:
            answer = self.build_history_context(snapshot=snapshot, context=context,
                                                pipeline_diagnostics=pipeline_diagnostics,
                                                render=render, parent_context=parent_context)
        if (answer["variation_id"], answer["revision"], answer["ddl_digest"]) != (variation_id, revision, ddl_digest):
            raise VariationAuthorityAdapterError("saved work context identity mismatch")
        from .saved_context_bodies import compact, write_bodies
        stored = compact(answer["bytes"])
        context_bytes, context_digest = stored["bytes"].encode("utf-8"), stored["digest"]
        values = dict(owner_id=owner_id, history_id=history_id, variation_id=variation_id,
                      revision=revision, ddl_digest=ddl_digest,
                      fork_context_bytes=context_bytes,
                      fork_context_digest=context_digest)
        with (self.engine.begin() if connection is None else nullcontext(connection)) as connection:
            owned_source = connection.execute(select(HistoryRow.ddl).where(
                HistoryRow.id == history_id, HistoryRow.user_id == owner_id,
            )).scalar_one_or_none()
            acknowledged = connection.execute(select(variation_authority_actions.c.action_id).where(
                variation_authority_actions.c.owner_id == owner_id,
                variation_authority_actions.c.variation_id == variation_id,
                variation_authority_actions.c.revision == revision,
                variation_authority_actions.c.ddl_digest == ddl_digest,
            ).limit(1)).scalar_one_or_none()
            if (
                owned_source is None
                or hashlib.sha256(owned_source.encode("utf-8")).hexdigest()
                != ddl_digest
                or acknowledged is None
            ):
                raise VariationAuthorityAdapterError("history link requires owned history and committed source")
            existing = connection.execute(select(pipeline_history_links).where(
                pipeline_history_links.c.owner_id == owner_id,
                pipeline_history_links.c.history_id == history_id,
            )).mappings().one_or_none()
            if existing is not None:
                if dict(existing) != values:
                    raise VariationAuthorityAdapterError("history link identity conflict")
                return
            connection.execute(pipeline_history_links.insert().values(**values))
            write_bodies(connection, owner_id, history_id, stored["bodies"])

    def history_link(self, owner_id: str, history_id: str, *, connection=None) -> dict | None:
        with (self.engine.connect() if connection is None else nullcontext(connection)) as connection:
            row = connection.execute(select(pipeline_history_links).where(
                pipeline_history_links.c.owner_id == owner_id,
                pipeline_history_links.c.history_id == history_id,
            )).mappings().one_or_none()
        if row is None:
            return None
        return {
            key: row[key]
            for key in ("owner_id", "history_id", "variation_id", "revision", "ddl_digest")
        }

    def read_linked_history(
        self, owner_id: str, history_id: str, *, include_svg: bool = True
    ) -> LinkedHistoryForkRecord | None:
        """Read one exact managed-history fork without consulting latest state."""
        history = self.read_legacy_history(owner_id, history_id, include_svg=include_svg)
        if history is None:
            return None
        with self.engine.connect() as connection:
            row = connection.execute(
                select(pipeline_history_links).where(
                    pipeline_history_links.c.owner_id == owner_id,
                    pipeline_history_links.c.history_id == history_id,
                )
            ).mappings().one_or_none()
            if row is None:
                return None
            from .saved_context_bodies import bodies_for_links
            bodies = bodies_for_links(connection, [(owner_id, history_id)])
            return _linked_history_from_context({**row, "bodies": bodies[(owner_id, history_id)]}, history)

    def read_history_link_context(
        self, owner_id: str, history_id: str, source: str | None
    ) -> tuple[str, bytes] | None:
        """The variation and the usable saved context of one linked work, or None.

        Reads the link and its context bodies only, not the work's row: the
        caller has the work's DDL (`source`) already, and the row holds its SVG.
        The same checks as `read_linked_history`: the context's digests, and
        the DDL against the committed revision.
        """
        with self.engine.connect() as connection:
            row = connection.execute(
                select(pipeline_history_links).where(
                    pipeline_history_links.c.owner_id == owner_id,
                    pipeline_history_links.c.history_id == history_id,
                )
            ).mappings().one_or_none()
            if row is None:
                return None
            from .saved_context_bodies import bodies_for_links
            bodies = bodies_for_links(connection, [(owner_id, history_id)])
        _, _, usable_bytes = _read_saved_context({**row, "bodies": bodies[(owner_id, history_id)]})
        if hashlib.sha256((source or "").encode("utf-8")).hexdigest() != row["ddl_digest"]:
            raise VariationAuthorityAdapterError(
                "history source does not match its committed revision"
            )
        return str(row["variation_id"]), usable_bytes

    def create_execution(
        self,
        owner_id: str,
        execution_id: str,
        variation_id: str,
        sequence: str,
        state_bytes: bytes,
    ) -> PipelineExecutionRecord:
        """Persist the first complete host wrapper for a minted execution."""
        if not owner_id or not execution_id or not variation_id:
            raise VariationAuthorityAdapterError(
                "execution owner and identities must not be empty"
            )
        sequence, _ = _decimal_u64(sequence, "execution sequence")
        state_bytes, state_digest = _validated_state_bytes(state_bytes)
        now = self.now_ms()
        try:
            with self.engine.begin() as connection:
                existing = connection.execute(
                    select(pipeline_candidate_executions).where(
                        and_(
                            pipeline_candidate_executions.c.owner_id
                            == owner_id,
                            pipeline_candidate_executions.c.execution_id
                            == execution_id,
                        )
                    )
                ).mappings().one_or_none()
                if existing is not None:
                    record = _execution_record(existing)
                    if (
                        record.variation_id == variation_id
                        and record.sequence == sequence
                        and record.state_digest == state_digest
                    ):
                        return record
                    raise ExecutionSnapshotConflict(record.sequence)
                connection.execute(
                    pipeline_candidate_executions.insert().values(
                        owner_id=owner_id,
                        execution_id=execution_id,
                        variation_id=variation_id,
                        sequence=sequence,
                        state_bytes=state_bytes,
                        state_digest=state_digest,
                        created_at=now,
                        updated_at=now,
                    )
                )
        except IntegrityError as exc:
            existing = self.read_execution(owner_id, execution_id)
            if (
                existing is not None
                and existing.variation_id == variation_id
                and existing.sequence == sequence
                and existing.state_digest == state_digest
            ):
                return existing
            raise ExecutionSnapshotConflict(
                None if existing is None else existing.sequence
            ) from exc
        # The row was just written in this transaction; build the record from
        # the written values instead of reading it back and hashing the state
        # again on every save (11-28 review D3).
        return PipelineExecutionRecord(
            execution_id=execution_id,
            variation_id=variation_id,
            sequence=sequence,
            state_bytes=state_bytes,
            state_digest=state_digest,
            created_at=now,
            updated_at=now,
        )

    def read_execution(
        self,
        owner_id: str,
        execution_id: str | None = None,
        *,
        variation_id: str | None = None,
    ) -> PipelineExecutionRecord | None:
        """Read by execution id, or route a variation id to its latest save."""
        if (execution_id is None) == (variation_id is None):
            raise VariationAuthorityAdapterError(
                "exactly one execution or variation identity is required"
            )
        if variation_id is not None:
            return self.read_latest_execution_for_variation(
                owner_id, variation_id
            )
        with self.engine.connect() as connection:
            row = connection.execute(
                select(pipeline_candidate_executions).where(
                    and_(
                        pipeline_candidate_executions.c.owner_id == owner_id,
                        pipeline_candidate_executions.c.execution_id
                        == execution_id,
                    )
                )
            ).mappings().one_or_none()
        return None if row is None else _execution_record(row)

    def execution_sequence(self, owner_id: str, execution_id: str) -> str | None:
        """The saved sequence of an execution, without loading its snapshot."""
        with self.engine.connect() as connection:
            return connection.execute(
                select(pipeline_candidate_executions.c.sequence)
                .where(and_(pipeline_candidate_executions.c.owner_id == owner_id,
                            pipeline_candidate_executions.c.execution_id == execution_id))
            ).scalar_one_or_none()

    def read_latest_execution_for_variation(
        self, owner_id: str, variation_id: str
    ) -> PipelineExecutionRecord | None:
        """Read the most recently persisted execution for one owned variation."""
        with self.engine.connect() as connection:
            row = (
                connection.execute(
                    select(pipeline_candidate_executions)
                    .where(
                        and_(
                            pipeline_candidate_executions.c.owner_id
                            == owner_id,
                            pipeline_candidate_executions.c.variation_id
                            == variation_id,
                        )
                    )
                    .order_by(
                        pipeline_candidate_executions.c.updated_at.desc(),
                        pipeline_candidate_executions.c.execution_id.desc(),
                    )
                    .limit(1)
                )
                .mappings()
                .one_or_none()
            )
        return None if row is None else _execution_record(row)

    def read_latest_execution_id(self, owner_id: str, variation_id: str) -> str | None:
        """Find a variation's last execution without loading its snapshot."""
        with self.engine.connect() as connection:
            return connection.execute(
                select(pipeline_candidate_executions.c.execution_id)
                .where(and_(pipeline_candidate_executions.c.owner_id == owner_id,
                            pipeline_candidate_executions.c.variation_id == variation_id))
                .order_by(pipeline_candidate_executions.c.updated_at.desc(),
                          pipeline_candidate_executions.c.execution_id.desc())
                .limit(1)
            ).scalar_one_or_none()

    def record_render_refusal(
        self, owner_id: str, execution_id: str, *, expected_sequence: str, detail: dict,
    ) -> None:
        """Record host refusal only; retain the exact core state and legal SVG.

        The digest CAS also protects host-only updates at the same core sequence.
        No refused rendering or forged core transition enters this wrapper.
        """
        from ..limits import SVG_MIB, SVG_LIMIT_MIN_MIB, SVG_LIMIT_MAX_MIB

        size = detail.get("limit_bytes")
        if (detail.get("reason") != "svg_output_too_large" or type(size) is not int
                or not SVG_LIMIT_MIN_MIB * SVG_MIB <= size <= SVG_LIMIT_MAX_MIB * SVG_MIB
                or size % SVG_MIB or detail.get("measured") not in {"final", "intermediate"}):
            raise VariationAuthorityAdapterError("invalid SVG refusal detail")
        safe = {"reason": "svg_output_too_large", "limit_bytes": size, "measured": detail["measured"]}
        expected_sequence, _ = _decimal_u64(expected_sequence, "expected execution sequence")
        with self.engine.begin() as connection:
            row = connection.execute(select(pipeline_candidate_executions).where(
                pipeline_candidate_executions.c.owner_id == owner_id,
                pipeline_candidate_executions.c.execution_id == execution_id,
            )).mappings().one_or_none()
            if row is None or row["sequence"] != expected_sequence:
                raise ExecutionSnapshotConflict(None if row is None else row["sequence"])
            wrapper = json.loads(row["state_bytes"])
            wrapper["context"]["svg_refusal"] = safe
            state_bytes, digest = _validated_state_bytes(json.dumps(
                wrapper, ensure_ascii=False, allow_nan=False, separators=(",", ":"),
            ).encode())
            changed = connection.execute(update(pipeline_candidate_executions).where(
                pipeline_candidate_executions.c.owner_id == owner_id,
                pipeline_candidate_executions.c.execution_id == execution_id,
                pipeline_candidate_executions.c.sequence == expected_sequence,
                pipeline_candidate_executions.c.state_digest == row["state_digest"],
            ).values(state_bytes=state_bytes, state_digest=digest, updated_at=self.now_ms()))
            if changed.rowcount != 1:
                raise ExecutionSnapshotConflict(expected_sequence)

    def mark_provider_send(self, owner_id: str, execution_id: str, *, expected_sequence: str) -> None:
        """Durably claim one provider attempt before any external send."""
        expected_sequence, _ = _decimal_u64(expected_sequence, "expected execution sequence")
        with self.engine.begin() as connection:
            row = connection.execute(select(pipeline_candidate_executions).where(
                pipeline_candidate_executions.c.owner_id == owner_id,
                pipeline_candidate_executions.c.execution_id == execution_id,
            )).mappings().one_or_none()
            if row is None or row["sequence"] != expected_sequence:
                raise ExecutionSnapshotConflict(None if row is None else row["sequence"])
            wrapper = json.loads(row["state_bytes"])
            if wrapper["context"].get("send_mark"):
                raise ExecutionSnapshotConflict(expected_sequence)
            # Claim the migrated work in the same transaction as the send.
            original = wrapper["context"].get("migration_parent")
            if original and (wrapper["snapshot"].get("placing") or {}).get("migration"):
                changed = connection.exec_driver_sql(
                    "UPDATE saijiki_v5_placement SET consumed=1 WHERE owner_id=? AND history_id=? AND consumed=0",
                    (owner_id, original),
                )
                if changed.rowcount != 1:
                    raise ExecutionSnapshotConflict(expected_sequence)
            wrapper["context"]["send_mark"] = True
            state_bytes, digest = _validated_state_bytes(json.dumps(
                wrapper, ensure_ascii=False, allow_nan=False, separators=(",", ":"),
            ).encode())
            changed = connection.execute(update(pipeline_candidate_executions).where(
                pipeline_candidate_executions.c.owner_id == owner_id,
                pipeline_candidate_executions.c.execution_id == execution_id,
                pipeline_candidate_executions.c.sequence == expected_sequence,
                pipeline_candidate_executions.c.state_digest == row["state_digest"],
            ).values(state_bytes=state_bytes, state_digest=digest, updated_at=self.now_ms()))
            if changed.rowcount != 1:
                raise ExecutionSnapshotConflict(expected_sequence)

    def compare_and_set_execution(
        self,
        owner_id: str,
        execution_id: str,
        *,
        expected_sequence: str,
        next_sequence: str,
        state_bytes: bytes,
    ) -> PipelineExecutionRecord:
        """Advance one opaque host wrapper exactly once across shared tabs."""
        expected_sequence, expected = _decimal_u64(
            expected_sequence, "expected execution sequence"
        )
        next_sequence, following = _decimal_u64(
            next_sequence, "next execution sequence"
        )
        if expected == _U64_MAX or following != expected + 1:
            raise VariationAuthorityAdapterError(
                "next execution sequence must increment expected sequence"
            )
        state_bytes, state_digest = _validated_state_bytes(state_bytes)
        now = self.now_ms()
        with self.engine.begin() as connection:
            changed = connection.execute(
                update(pipeline_candidate_executions)
                .where(
                    and_(
                        pipeline_candidate_executions.c.owner_id == owner_id,
                        pipeline_candidate_executions.c.execution_id
                        == execution_id,
                        pipeline_candidate_executions.c.sequence
                        == expected_sequence,
                    )
                )
                .values(
                    sequence=next_sequence,
                    state_bytes=state_bytes,
                    state_digest=state_digest,
                    updated_at=now,
                )
                .returning(
                    pipeline_candidate_executions.c.variation_id,
                    pipeline_candidate_executions.c.created_at,
                )
            )
            written = changed.first()
            if written is None:
                actual = connection.execute(
                    select(pipeline_candidate_executions.c.sequence).where(
                        and_(
                            pipeline_candidate_executions.c.owner_id
                            == owner_id,
                            pipeline_candidate_executions.c.execution_id
                            == execution_id,
                        )
                    )
                ).scalar_one_or_none()
                raise ExecutionSnapshotConflict(
                    None if actual is None else str(actual)
                )
        return PipelineExecutionRecord(
            execution_id=execution_id,
            variation_id=str(written.variation_id),
            sequence=next_sequence,
            state_bytes=state_bytes,
            state_digest=state_digest,
            created_at=int(written.created_at),
            updated_at=now,
        )

    def commit_effect(
        self,
        owner_id: str,
        action: Mapping[str, Any],
        *,
        create_if_missing: bool = False,
        authoring_context: VariationAuthoringContext | None = None,
    ) -> dict[str, object]:
        """Apply one core commit action and return its typed effect result.

        create_if_missing is an explicit candidate-host assertion that this is a
        new variation. It must never be enabled merely because no sidecar exists:
        an absent legacy sidecar is not evidence of a new variation.
        """
        commit = _parse_commit(owner_id, action)
        try:
            return self._commit_once(
                commit,
                create_if_missing=create_if_missing,
                authoring_context=authoring_context,
            )
        except IntegrityError:
            # A concurrent transaction may have installed the same action ack or
            # won the initial insert. Re-read durable state instead of retrying
            # the mutation under a fresh interpretation.
            return self._recover_after_integrity_conflict(
                commit, authoring_context
            )

    def _commit_once(
        self,
        commit: _Commit,
        *,
        create_if_missing: bool,
        authoring_context: VariationAuthoringContext | None,
    ) -> dict[str, object]:
        now = self.now_ms()
        with self.engine.begin() as connection:
            acknowledged = connection.execute(
                select(variation_authority_actions).where(
                    and_(
                        variation_authority_actions.c.owner_id == commit.owner_id,
                        variation_authority_actions.c.action_id == commit.action_id,
                    )
                )
            ).mappings().one_or_none()
            if acknowledged is not None:
                return self._replay_ack(
                    commit, acknowledged, authoring_context
                )

            current = connection.execute(
                select(variation_authority).where(
                    and_(
                        variation_authority.c.owner_id == commit.owner_id,
                        variation_authority.c.variation_id == commit.variation_id,
                    )
                )
            ).mappings().one_or_none()
            if current is None:
                if not create_if_missing:
                    return _failed_result(commit, None)
                _check_commit(None, commit, True)
                resolved_context = (
                    authoring_context or VariationAuthoringContext()
                )
                _validate_initial_context(
                    connection, commit, resolved_context
                )
                connection.execute(
                    variation_authority.insert().values(
                        owner_id=commit.owner_id,
                        variation_id=commit.variation_id,
                        protocol_version=AUTHORITY_PROTOCOL,
                        revision=commit.next_revision,
                        origin=commit.origin,
                        authority=commit.authority,
                        source=commit.source,
                        document_json=commit.document_json,
                        ddl_digest=commit.ddl_digest,
                        authority_digest=commit.authority_digest,
                        description=resolved_context.description,
                        derivation_kind=resolved_context.derivation_kind,
                        parent_legacy_history_id=(
                            resolved_context.parent_legacy_history_id
                        ),
                        parent_variation_id=(
                            resolved_context.parent_variation_id
                        ),
                        updated_at=now,
                    )
                )
            else:
                if current["revision"] != commit.expected_revision:
                    return _failed_result(commit, str(current["revision"]))
                _transition_allowed(current, commit)
                resolved_context = _resolved_context(
                    current, commit, authoring_context
                )
                changed = connection.execute(
                    update(variation_authority)
                    .where(
                        and_(
                            variation_authority.c.owner_id == commit.owner_id,
                            variation_authority.c.variation_id == commit.variation_id,
                            variation_authority.c.revision
                            == commit.expected_revision,
                        )
                    )
                    .values(
                        revision=commit.next_revision,
                        authority=commit.authority,
                        source=commit.source,
                        document_json=commit.document_json,
                        ddl_digest=commit.ddl_digest,
                        authority_digest=commit.authority_digest,
                        description=resolved_context.description,
                        updated_at=now,
                    )
                )
                if changed.rowcount != 1:
                    actual = connection.execute(
                        select(variation_authority.c.revision).where(
                            and_(
                                variation_authority.c.owner_id == commit.owner_id,
                                variation_authority.c.variation_id
                                == commit.variation_id,
                            )
                        )
                    ).scalar_one_or_none()
                    return _failed_result(
                        commit, None if actual is None else str(actual)
                    )

            connection.execute(
                variation_authority_actions.insert().values(
                    owner_id=commit.owner_id,
                    action_id=commit.action_id,
                    variation_id=commit.variation_id,
                    request_digest=commit.request_digest,
                    action_fingerprint=commit.action_fingerprint,
                    context_fingerprint=_context_fingerprint(
                        resolved_context
                    ),
                    ddl_digest=commit.ddl_digest,
                    revision=commit.next_revision,
                    authority_digest=commit.authority_digest,
                    committed_at=now,
                )
            )
        return _committed_result(commit)

    def _recover_after_integrity_conflict(
        self,
        commit: _Commit,
        authoring_context: VariationAuthoringContext | None,
    ) -> dict[str, object]:
        with self.engine.connect() as connection:
            acknowledged = connection.execute(
                select(variation_authority_actions).where(
                    and_(
                        variation_authority_actions.c.owner_id == commit.owner_id,
                        variation_authority_actions.c.action_id == commit.action_id,
                    )
                )
            ).mappings().one_or_none()
            if acknowledged is not None:
                return self._replay_ack(
                    commit, acknowledged, authoring_context
                )
            actual = connection.execute(
                select(variation_authority.c.revision).where(
                    and_(
                        variation_authority.c.owner_id == commit.owner_id,
                        variation_authority.c.variation_id == commit.variation_id,
                    )
                )
            ).scalar_one_or_none()
        return _failed_result(commit, None if actual is None else str(actual))

    @staticmethod
    def _replay_ack(
        commit: _Commit,
        acknowledged: Mapping[str, Any],
        authoring_context: VariationAuthoringContext | None,
    ) -> dict[str, object]:
        if (
            acknowledged["variation_id"] != commit.variation_id
            or acknowledged["request_digest"] != commit.request_digest
            or acknowledged["action_fingerprint"] != commit.action_fingerprint
            or acknowledged["ddl_digest"] != commit.ddl_digest
            or acknowledged["revision"] != commit.next_revision
            or acknowledged["authority_digest"] != commit.authority_digest
            or (
                authoring_context is not None
                and acknowledged["context_fingerprint"]
                != _context_fingerprint(authoring_context)
            )
        ):
            raise ActionIdentityConflict(
                "action_id was already acknowledged for different commit bytes"
            )
        return _committed_result(commit)


def drop_drafts_left_by_deleted_works(session, saved_from: list[tuple[str, str, str]],
                                      in_use: Callable[..., bool] = lambda _owner, _variation, forks=True: False) -> int:
    """Delete the drafts that permanently deleted works were the last trace of.

    `saved_from` is the (owner, variation, revision) each deleted work was
    saved from, read from its fork link before that link went. A draft goes
    only when nothing else can still reach or need it:

    - no remaining work was saved from it (one draft can underlie several works),
    - no run that is going on uses it (`in_use`),
    - no other draft was forked from it (the fork names it as its parent), and
    - its current revision is the one the deleted works were saved at. A draft
      that moved on after the save holds writing no deleted work captured --
      the page may still be authoring it -- and stays.

    Its commit acknowledgments, resumable executions and their captured
    provider I/O go with it. When only a fork keeps it, a saved one or one a run
    is still drawing, they go now with its description and DDL (the author's
    decision, 2026-12-25): a fork carries its own text and asks of its parent
    only that the row is there. The row follows once its last fork has gone:
    every draft that goes frees the one it was forked from. That one is a
    deleted work's when nothing is left to resume it; one that still has an
    execution was never saved, and the page may be writing it. Runs inside the
    deletion's transaction.
    """
    saved_at: dict[tuple[str, str], int] = {}
    for owner_id, variation_id, revision in saved_from:
        key = (owner_id, variation_id)
        saved_at[key] = max(saved_at.get(key, -1), int(revision))
    dropped = 0
    # Read and deleted a few hundred at a time: this holds the write lock. Each
    # draft is judged once; one that only forks keep waits for the last of them.
    judged: set[tuple[str, str]] = set()
    parents: dict[tuple[str, str], str | None] = {}
    forks: dict[tuple[str, str], int] = {}
    waiting = set(saved_at)
    while waiting:
        judged |= waiting
        free = []
        for owner_id, variation_ids in _few_hundred_by_owner(waiting):
            for variation_id, parent in _drafts_nothing_uses(session, owner_id, variation_ids, saved_at, in_use):
                parents[owner_id, variation_id] = parent
        for owner_id, variation_ids in _few_hundred_by_owner(waiting & parents.keys()):
            _drop_draft_records(session, owner_id, variation_ids)
            counted = dict(session.query(VariationAuthorityRow.parent_variation_id, func.count()).filter(
                VariationAuthorityRow.owner_id == owner_id, VariationAuthorityRow.parent_variation_id.in_(variation_ids),
            ).group_by(VariationAuthorityRow.parent_variation_id).all())
            kept = []
            for variation_id in variation_ids:
                forks[owner_id, variation_id] = counted.get(variation_id, 0)
                if variation_id in counted or in_use(owner_id, variation_id):
                    kept.append(variation_id)
                else:
                    free.append((owner_id, variation_id))
            if kept:
                _empty_drafts(session, owner_id, kept)
        waiting, gone = set(), []
        while free:
            key = free.pop()
            gone.append(key)
            if parents[key] is None:
                continue
            parent = (key[0], parents[key])
            if parent in forks:
                forks[parent] -= 1
                if forks[parent] == 0 and not in_use(*parent):
                    free.append(parent)
            elif parent not in judged:
                waiting.add(parent)
        for owner_id, variation_ids in _few_hundred_by_owner(gone):
            session.query(VariationAuthorityRow).filter(
                VariationAuthorityRow.owner_id == owner_id, VariationAuthorityRow.variation_id.in_(variation_ids),
            ).delete(synchronize_session=False)
        dropped += len(gone)
    return dropped


def _few_hundred_by_owner(keys) -> Iterator[tuple[str, tuple[str, ...]]]:
    by_owner: dict[str, list[str]] = {}
    for owner_id, variation_id in keys:
        by_owner.setdefault(owner_id, []).append(variation_id)
    for owner_id, variation_ids in by_owner.items():
        for some in batched(variation_ids, 500):
            yield owner_id, some


def _drafts_nothing_uses(session, owner_id: str, variation_ids: tuple[str, ...], saved_at: dict[tuple[str, str], int],
                         in_use: Callable[..., bool]) -> list[tuple[str, str | None]]:
    """Of the drafts, those no work, no run of their own and no writing needs, each with the draft it was forked from.

    Drafts forked from them, saved or being drawn, are not looked at here."""
    def with_a(table) -> set[str]:
        return {variation_id for variation_id, in session.query(table.variation_id).filter(
            table.owner_id == owner_id, table.variation_id.in_(variation_ids)).distinct()}

    linked, resumable = with_a(PipelineHistoryLinkRow), with_a(PipelineCandidateExecutionRow)
    unused = []
    for variation_id, revision, parent in session.query(
        VariationAuthorityRow.variation_id, VariationAuthorityRow.revision, VariationAuthorityRow.parent_variation_id,
    ).filter(VariationAuthorityRow.owner_id == owner_id, VariationAuthorityRow.variation_id.in_(variation_ids)):
        if variation_id in linked or in_use(owner_id, variation_id, forks=False):
            continue
        saved = saved_at.get((owner_id, variation_id))
        written_on = variation_id in resumable if saved is None else int(revision) != saved
        if not written_on:
            unused.append((variation_id, parent))
    return unused


def _empty_drafts(session, owner_id: str, variation_ids: list[str]) -> None:
    """Take the description and DDL out of drafts whose rows stay for their forks."""
    session.query(VariationAuthorityRow).filter(
        VariationAuthorityRow.owner_id == owner_id, VariationAuthorityRow.variation_id.in_(variation_ids),
    ).update({"source": "", "document_json": "{}", "description": "", "ddl_digest": "", "authority_digest": ""},
             synchronize_session=False)


def _drop_draft_records(session, owner_id: str, variation_ids: tuple[str, ...]) -> None:
    """Delete the drafts' acknowledgments, resumable executions and captured provider I/O."""
    executions = session.query(PipelineCandidateExecutionRow.execution_id).filter(
        PipelineCandidateExecutionRow.owner_id == owner_id, PipelineCandidateExecutionRow.variation_id.in_(variation_ids))
    session.query(ProviderObservationRow).filter(
        ProviderObservationRow.owner_id == owner_id, ProviderObservationRow.execution_id.in_(executions.scalar_subquery()),
    ).delete(synchronize_session=False)
    for table in (PipelineCandidateExecutionRow, VariationAuthorityActionRow):
        session.query(table).filter(table.owner_id == owner_id, table.variation_id.in_(variation_ids),
                                    ).delete(synchronize_session=False)
