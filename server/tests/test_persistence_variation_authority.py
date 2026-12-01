"""Focused boundary checks for the opt-in variation-authority sidecar."""

from __future__ import annotations

import hashlib
import json
from dataclasses import asdict

import pytest
from sqlalchemy import create_engine, select

from inku_server.persistence.variation_authority import (
    AUTHORITY_PROTOCOL,
    ActionIdentityConflict,
    ExecutionSnapshotConflict,
    VariationAuthoringContext,
    VariationAuthorityAdapterError,
    VariationAuthorityStore,
)
from inku_server.persistence.schema import Base, HistoryRow, PipelineHistoryLinkRow
from inku_server.pipeline_candidate import CandidateExecution


@pytest.mark.parametrize("protection", ["linked", "has_child", "busy", "parent_of_running", "revision_moved"])
def test_discard_protects_reachable_variations(tmp_path, protection) -> None:
    import threading
    from types import SimpleNamespace
    from inku_server.pipeline_api import PipelineService
    from inku_server.persistence.schema import VariationAuthorityRow, PipelineHistoryLinkRow

    engine = create_engine(f"sqlite:///{tmp_path / 'discard.db'}")
    store = VariationAuthorityStore(engine, now_ms=lambda: 100)
    store.install_schema()
    store.commit_effect("owner", _action(action_digit="1", source="circle", expected_revision="0", next_revision="1"), create_if_missing=True)
    table = VariationAuthorityRow.__table__
    with engine.begin() as connection:
        if protection == "linked":
            connection.execute(PipelineHistoryLinkRow.__table__.insert().values(owner_id="owner", history_id="work", variation_id="variation-1", revision="1", ddl_digest="digest", fork_context_bytes=b"x", fork_context_digest="digest"))
        if protection == "has_child":
            row = dict(connection.execute(select(table)).mappings().one())
            row.update(variation_id="child", derivation_kind="description_fork", parent_variation_id="variation-1")
            connection.execute(table.insert().values(**row))
    service = PipelineService.__new__(PipelineService)
    service.store, service._lock, service._starting = store, threading.RLock(), 0
    service._runs, service._jobs = {}, {}
    if protection in {"busy", "parent_of_running"}:
        # The discard reads the state without the run's lock (11-28 review A9):
        # a drawing run holds that lock until its drawing ends.
        run = SimpleNamespace(busy=protection == "busy", context={"parent": {"kind": "variation", "id": "variation-1"}} if protection == "parent_of_running" else {},
                              _snapshot={"variation_id": "child" if protection == "parent_of_running" else "variation-1"},
                              snapshot=lambda: pytest.fail("the discard took the run's lock"))
        service._runs[("owner", "exec")] = run
    result = service.discard_variation("owner", "variation-1", "2" if protection == "revision_moved" else None)
    assert result == {"outcome": "kept", "reason": protection}
    assert store.read("owner", "variation-1") is not None


def test_discard_detaches_the_backup_when_the_write_lock_is_not_granted(tmp_path) -> None:
    """A refused BEGIN IMMEDIATE must not return a connection with the backup attached (11-28 review A3)."""
    import sqlite3

    path = tmp_path / "detach.db"
    engine = create_engine(f"sqlite:///{path}", connect_args={"timeout": 0.1})
    store = VariationAuthorityStore(engine, now_ms=lambda: 100)
    store.install_schema()
    from inku_server.persistence.schema import ProviderObservationRow
    ProviderObservationRow.__table__.create(engine)
    store.commit_effect("owner", _action(action_digit="1", source="circle", expected_revision="0", next_revision="1"), create_if_missing=True)
    backup = tmp_path / "backup.db"
    with sqlite3.connect(path) as source, sqlite3.connect(backup) as target:
        source.backup(target)
    holder = sqlite3.connect(path, timeout=0.1, isolation_level=None)
    holder.execute("BEGIN IMMEDIATE")
    try:
        with pytest.raises(Exception, match="locked"):
            store.discard_unlinked_draft("owner", "variation-1", backup_path=str(backup))
    finally:
        holder.execute("ROLLBACK")
        holder.close()
    # The pooled connection is used again; a leftover attachment would refuse this.
    assert store.discard_unlinked_draft("owner", "variation-1", backup_path=str(backup)) == {"outcome": "discarded"}
    engine.dispose()


def _core_digest(
    value: object,
    *,
    domain: str = AUTHORITY_PROTOCOL,
    sort_keys: bool = False,
) -> str:
    encoded = json.dumps(
        value,
        ensure_ascii=False,
        sort_keys=sort_keys,
        separators=(",", ":"),
    ).encode("utf-8")
    digest = hashlib.sha256()
    digest.update(domain.encode("utf-8"))
    digest.update(len(encoded).to_bytes(8, "big"))
    digest.update(encoded)
    return digest.hexdigest()


def _action(
    *,
    action_digit: str,
    source: str,
    expected_revision: str,
    next_revision: str,
    origin: str = "stage1_generated",
    authority: str = "description_authoritative",
    attempt: int = 1,
    reason: str = "focused_test",
    saijiki: object | None = None,
) -> dict:
    state = {
        "protocol_version": AUTHORITY_PROTOCOL,
        "revision": next_revision,
        "origin": origin,
        "authority": authority,
    }
    document = {"source": source, "language": "ja", "macro_locks": []}
    if saijiki is not None:
        document["saijiki"] = saijiki
    payload = {
        "variation_id": "variation-1",
        "document": document,
        "ddl_digest": hashlib.sha256(source.encode("utf-8")).hexdigest(),
        "authority": {
            "expected_revision": expected_revision,
            "next_state": state,
        },
        "authority_digest": _core_digest(state),
        "reason": reason,
    }
    return {
        "tag": "commit_visible_normalized_ddl",
        "version": 1,
        "identity": {
            "action_id": action_digit * 64,
            "attempt": attempt,
            "request_digest": _core_digest(
                payload,
                domain="inku.pipeline-request.v1",
                sort_keys=True,
            ),
        },
        "timeout_ms": "0",
        "delay_ms": "0",
        "payload": payload,
    }


def test_atomic_authority_commit_replays_ack_and_rejects_stale_tab(
    tmp_path,
) -> None:
    database_url = f"sqlite:///{tmp_path / 'authority.db'}"
    first_engine = create_engine(database_url, future=True)
    second_engine = create_engine(database_url, future=True)
    first_tab = VariationAuthorityStore(
        first_engine, now_ms=lambda: 1_777_777_777
    )
    second_tab = VariationAuthorityStore(
        second_engine, now_ms=lambda: 1_777_777_778
    )
    first_tab.install_schema()

    initial = _action(
        action_digit="1",
        source="赤い円を描く。",
        expected_revision="0",
        next_revision="1",
    )
    first = first_tab.commit_effect(
        "author-1", initial, create_if_missing=True
    )
    retried = json.loads(json.dumps(initial))
    retried["identity"]["attempt"] = 2

    assert first_tab.commit_effect("author-1", retried) == {
        **first,
        "identity": {**first["identity"], "attempt": 2},
    }
    assert first_tab.inventory().action_acknowledgments == 1

    stale_description = _action(
        action_digit="2",
        source="青い円を描く。",
        expected_revision="1",
        next_revision="2",
    )
    locking_edit = _action(
        action_digit="3",
        source="大きな赤い円を描く。",
        expected_revision="1",
        next_revision="2",
        authority="ddl_authoritative",
    )
    assert second_tab.commit_effect("author-1", locking_edit)["tag"] == (
        "visible_normalized_ddl_committed"
    )

    assert first_tab.commit_effect("author-1", stale_description) == {
        "tag": "host_commit_failed",
        "identity": stale_description["identity"],
        "actual_revision": "2",
    }
    saved = first_tab.read("author-1", "variation-1")
    assert saved is not None
    assert saved["document"]["source"] == "大きな赤い円を描く。"
    assert saved["authority"] == {
        "protocol_version": AUTHORITY_PROTOCOL,
        "revision": "2",
        "origin": "stage1_generated",
        "authority": "ddl_authoritative",
    }
    first_engine.dispose()
    second_engine.dispose()


def test_a_document_naming_its_saijiki_edition_commits(tmp_path) -> None:
    # The core writes the edition on every new document (SPEC §3.3); a saved
    # document without the field was written with v1.
    engine = create_engine(f"sqlite:///{tmp_path / 'authority.db'}", future=True)
    store = VariationAuthorityStore(engine)
    store.install_schema()
    named = _action(
        action_digit="1",
        source="赤い円を置く。",
        expected_revision="0",
        next_revision="1",
        saijiki="inku.saijiki.v2",
    )
    assert store.commit_effect("author-1", named, create_if_missing=True)["tag"] == (
        "visible_normalized_ddl_committed"
    )
    for digit, malformed in (("2", ""), ("3", 2)):
        refused = _action(
            action_digit=digit,
            source="青い円を置く。",
            expected_revision="1",
            next_revision="2",
            saijiki=malformed,
        )
        with pytest.raises(VariationAuthorityAdapterError, match="saijiki edition"):
            store.commit_effect("author-1", refused)
    engine.dispose()


def test_origin_and_description_lock_are_immutable(tmp_path) -> None:
    engine = create_engine(f"sqlite:///{tmp_path / 'authority.db'}", future=True)
    store = VariationAuthorityStore(engine)
    store.install_schema()
    store.commit_effect(
        "author-1",
        _action(
            action_digit="1",
            source="円。",
            expected_revision="0",
            next_revision="1",
            authority="ddl_authoritative",
        ),
        create_if_missing=True,
    )

    unlock = _action(
        action_digit="2",
        source="円と線。",
        expected_revision="1",
        next_revision="2",
        authority="description_authoritative",
    )
    with pytest.raises(VariationAuthorityAdapterError, match="cannot be unlocked"):
        store.commit_effect("author-1", unlock)

    changed_origin = _action(
        action_digit="3",
        source="円と線。",
        expected_revision="1",
        next_revision="2",
        origin="user_authored_ddl",
        authority="ddl_authoritative",
    )
    with pytest.raises(VariationAuthorityAdapterError, match="origin is immutable"):
        store.commit_effect("author-1", changed_origin)

    reused_identity = json.loads(json.dumps(unlock))
    reused_identity["identity"]["action_id"] = "1" * 64
    with pytest.raises(ActionIdentityConflict):
        store.commit_effect("author-1", reused_identity)
    engine.dispose()


def test_inventory_keeps_history_explicitly_legacy_unknown_without_reading_text(
    tmp_path,
) -> None:
    engine = create_engine(f"sqlite:///{tmp_path / 'inventory.db'}", future=True)
    with engine.begin() as connection:
        connection.exec_driver_sql(
            "CREATE TABLE history "
            "(id TEXT PRIMARY KEY, input TEXT NOT NULL, ddl TEXT)"
        )
        connection.exec_driver_sql(
            "INSERT INTO history(id, input, ddl) VALUES "
            "('old-description', 'do not classify me', NULL), "
            "('old-ddl', '', '円を描く。')"
        )
    store = VariationAuthorityStore(engine)

    before = store.inventory()
    assert before.history_rows == 2
    assert before.legacy_unknown_history_rows == 2
    assert before.history_authority_columns_present is False
    assert before.candidate_tables_present is False

    store.install_schema()
    after = store.inventory()
    assert after.history_rows == 2
    assert after.legacy_unknown_history_rows == 2
    assert after.candidate_tables_present is True
    assert after.candidate_variations == 0
    assert after.action_acknowledgments == 0
    engine.dispose()


def test_legacy_description_fork_and_execution_resume_keep_provenance(
    tmp_path,
    monkeypatch,
) -> None:
    engine = create_engine(f"sqlite:///{tmp_path / 'fork.db'}", future=True)
    store = VariationAuthorityStore(engine, now_ms=lambda: 1_777_777_777)
    Base.metadata.create_all(engine)
    with engine.begin() as connection:
        connection.execute(
            HistoryRow.__table__.insert().values(
                id="legacy-1",
                user_id="author-1",
                at=1,
                input="古い記述",
                ddl="赤い円を中央に描く。",
                ddl_source_origin="legacy_expanded",
                score='{"instructions":[]}',
                svg="<svg/>",
                elapsed_ms=0,
                catalog_id="default",
                composition_seed="42",
                render_seed="43",
            )
        )

    legacy = store.read_legacy_history("author-1", "legacy-1")
    assert legacy is not None
    assert asdict(legacy) == {
        "history_id": "legacy-1",
        "description": "古い記述",
        "source": "赤い円を中央に描く。",
        "score_json": '{"instructions":[]}',
        "svg": "<svg/>",
        "authority": "legacy_unknown",
        "metadata": {
            "at": 1,
            "catalog_id": "default",
            "render_seed": "43",
            "composition_seed": "42",
            "ddl_source_origin": "legacy_expanded",
        },
    }
    assert store.read_legacy_history("another-author", "legacy-1") is None

    context = VariationAuthoringContext(
        description=legacy.description,
        derivation_kind="legacy_description_fork",
        parent_legacy_history_id=legacy.history_id,
    )
    store.commit_effect(
        "author-1",
        _action(
            action_digit="4",
            source="青い円を描く。",
            expected_revision="0",
            next_revision="1",
            reason="stage1_generated",
        ),
        create_if_missing=True,
        authoring_context=context,
    )
    edited_context = VariationAuthoringContext(
        description="青い円の記述",
        derivation_kind="legacy_description_fork",
        parent_legacy_history_id=legacy.history_id,
    )
    residual_action = _action(
        action_digit="5",
        source="青い円を中央に描く。",
        expected_revision="1",
        next_revision="2",
        reason="stage1_residual_execution",
    )
    host = CandidateExecution(
        None, store, owner_id="author-1", config={},
        provider=lambda _action: pytest.fail("a commit must not call a provider"),
        context={**asdict(edited_context), "committed_description": legacy.description},
    )
    host.restore({"authority": {"revision": "1"}, "action": residual_action})
    # Exercise host context selection and the real SQL CAS, not the Rust compiler.
    monkeypatch.setattr(host, "_advance", lambda payload: payload)
    monkeypatch.setattr(host, "_projection", lambda: {"next": {"kind": "commit"}})
    acknowledgment = host.run_effect()
    assert acknowledgment["result"]["tag"] == "visible_normalized_ddl_committed"
    assert host.context["committed_description"] == edited_context.description
    saved = store.read("author-1", "variation-1")
    assert saved is not None
    assert saved["authority"]["origin"] == "stage1_generated"
    assert saved["context"] == {
        "description": "青い円の記述",
        "derivation_kind": "legacy_description_fork",
        "parent_legacy_history_id": "legacy-1",
        "parent_variation_id": None,
    }

    initial_state = json.dumps(
        {"snapshot": {"sequence": "0"}, "context": {}, "rendered": None},
        ensure_ascii=False,
        separators=(",", ":"),
    ).encode("utf-8")
    created = store.create_execution(
        "author-1",
        "execution-1",
        "variation-1",
        "0",
        initial_state,
    )
    next_state = json.dumps(
        {
            "snapshot": {"sequence": "1"},
            "context": {"language": "ja"},
            "rendered": {"score": {"instructions": []}},
        },
        ensure_ascii=False,
        separators=(",", ":"),
    ).encode("utf-8")
    advanced = store.compare_and_set_execution(
        "author-1",
        "execution-1",
        expected_sequence="0",
        next_sequence="1",
        state_bytes=next_state,
    )
    assert created.sequence == "0"
    assert advanced.sequence == "1"
    assert advanced.state_bytes == next_state
    assert (
        store.read_latest_execution_for_variation(
            "author-1", "variation-1"
        )
        == advanced
    )
    with pytest.raises(ExecutionSnapshotConflict) as stale:
        store.compare_and_set_execution(
            "author-1",
            "execution-1",
            expected_sequence="0",
            next_sequence="1",
            state_bytes=initial_state,
        )
    assert stale.value.actual_sequence == "1"
    engine.dispose()


def test_linked_history_fork_context_is_exact_and_owner_scoped(tmp_path) -> None:
    engine = create_engine(f"sqlite:///{tmp_path / 'linked.db'}", future=True)
    store = VariationAuthorityStore(engine, now_ms=lambda: 1_777_777_777)
    Base.metadata.create_all(engine)
    source = "赤い円を描く。"
    ddl_digest = hashlib.sha256(source.encode("utf-8")).hexdigest()
    with engine.begin() as connection:
        connection.execute(
            HistoryRow.__table__.insert().values(
                id="managed-revision-1",
                user_id="author-1",
                at=1,
                input="最初の記述",
                ddl=source,
                score='{"version":"0.10.0","instructions":[]}',
                svg="<svg>revision-1</svg>",
                elapsed_ms=0,
                catalog_id="catalog-revision-1",
                render_seed="41",
                render_limits='{"max_expanded_primitives":400}',
                lineage_node_id="lineage-revision-1",
            )
        )
    store.commit_effect(
        "author-1",
        _action(
            action_digit="6",
            source=source,
            expected_revision="0",
            next_revision="1",
        ),
        create_if_missing=True,
    )
    from inku_server.pipeline_candidate import PipelineBinding
    from inku_server.pipeline_defaults import default_manifest
    snapshot = {
        "variation_id": "variation-1",
        "authority": {"protocol_version": AUTHORITY_PROTOCOL, "revision": "1", "origin": "stage1_generated",
                      "authority": "description_authoritative"},
        "document": {"source": source, "language": "ja", "macro_locks": []},
        "delivery": {"source_digest": ddl_digest},
        "config": default_manifest(PipelineBinding())["pipeline"],
    }
    context = {
        "host_options": {
            "catalog_id": "catalog-revision-1",
            "render_seed": "41",
        },
        "macro_catalog": {"definition_locks": [], "diagnostics": []},
    }
    pipeline_diagnostics = {
        "upstream_diagnostics": [
            {"owner": {"instruction_index": 0}, "reason": "revision_1_upstream"}
        ],
        "downstream_diagnostics": [
            {"owner": {"instruction_index": 1}, "reason": "revision_1_downstream"}
        ],
        "resource_omissions": [
            {"owner": {"instruction_index": 2}, "reason": "budget_exceeded"}
        ],
        "relation_omissions": [
            {"owner": {"instruction_index": 3}, "reason": "target_omitted"}
        ],
        "render_diagnostics": {
            "rendered_instruction_indices": [0],
            "diagnostics": [
                {"instruction_index": 2, "reason": "fill_clip_limit_exceeded"}
            ],
        },
        "resource_execution": {
            "demand": {"primitive_marks": 1},
            "relation_omissions": [{"instruction_index": 3}],
        },
    }
    store.link_history(
        "author-1",
        "managed-revision-1",
        "variation-1",
        "1",
        ddl_digest,
        snapshot=snapshot,
        context=context,
        pipeline_diagnostics=pipeline_diagnostics,
    )

    # The variation can advance, but this immutable performance keeps the
    # exact config and host values that produced revision 1.
    store.commit_effect(
        "author-1",
        _action(
            action_digit="7",
            source="青い円を描く。",
            expected_revision="1",
            next_revision="2",
        ),
    )
    linked = store.read_linked_history("author-1", "managed-revision-1")
    assert linked is not None
    assert linked.revision == "1"
    assert linked.history.source == source
    assert linked.history.metadata["render_limits"] == (
        '{"max_expanded_primitives":400}'
    )
    assert linked.history.metadata["lineage_node_id"] == "lineage-revision-1"
    assert linked.saved_config == snapshot["config"]
    assert linked.host_options == context["host_options"]
    assert linked.macro_catalog == context["macro_catalog"]
    assert linked.pipeline_diagnostics == pipeline_diagnostics
    assert store.read("author-1", "variation-1")["authority"]["revision"] == "2"
    assert store.read_linked_history("another-author", "managed-revision-1") is None

    with pytest.raises(
        VariationAuthorityAdapterError,
        match="history link identity conflict",
    ):
        store.link_history(
            "author-1",
            "managed-revision-1",
            "variation-1",
            "1",
            ddl_digest,
            snapshot=snapshot,
            context=context,
            pipeline_diagnostics={
                **pipeline_diagnostics,
                "resource_omissions": [],
            },
        )

    # A legacy link must be migrated before the new reader accepts it.
    with engine.begin() as connection:
        stored_link = connection.execute(
            select(PipelineHistoryLinkRow).where(
                PipelineHistoryLinkRow.owner_id == "author-1",
                PipelineHistoryLinkRow.history_id == "managed-revision-1",
            )
        ).mappings().one()
        legacy_payload = json.loads(bytes(stored_link["fork_context_bytes"]))
        legacy_payload = {"protocol_version": "inku.pipeline-history-fork-context.v1"}
        legacy_bytes = json.dumps(
            legacy_payload,
            ensure_ascii=False,
            sort_keys=True,
            separators=(",", ":"),
        ).encode("utf-8")
        connection.execute(
            PipelineHistoryLinkRow.__table__.update()
            .where(
                PipelineHistoryLinkRow.owner_id == "author-1",
                PipelineHistoryLinkRow.history_id == "managed-revision-1",
            )
            .values(
                fork_context_bytes=legacy_bytes,
                fork_context_digest=hashlib.sha256(legacy_bytes).hexdigest(),
            )
        )
    with pytest.raises(VariationAuthorityAdapterError, match="legacy_saved_context"):
        store.read_linked_history("author-1", "managed-revision-1")

    with engine.begin() as connection:
        connection.execute(
            HistoryRow.__table__.update()
            .where(HistoryRow.id == "managed-revision-1")
            .values(ddl="本文を差し替えた。")
        )
    with pytest.raises(
        VariationAuthorityAdapterError,
        match="legacy_saved_context",
    ):
        store.read_linked_history("author-1", "managed-revision-1")
    engine.dispose()
