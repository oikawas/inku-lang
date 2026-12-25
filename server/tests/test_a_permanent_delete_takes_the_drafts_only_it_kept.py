"""A permanent deletion takes the drafts its works were the last trace of.

The author's decision (2026-09-26): deleting a work for good used to leave the
draft it was saved from -- the description and DDL -- until the account was
deleted. A draft is shared, though, and may still be in use, so it goes only
when nothing else reaches or needs it. One that only its forks keep stays as an
empty row: its description and DDL go at once (2026-12-25).
"""

from __future__ import annotations

import sqlite3
import uuid

import pytest
from sqlalchemy import create_engine, event
from sqlalchemy.orm import sessionmaker

from inku_server import db
from inku_server.persistence.schema import (
    Base,
    HistoryAclRow,
    HistoryRow,
    LineageEdgeRow,
    LineageNodeRow,
    PipelineCandidateExecutionRow,
    PipelineHistoryLinkRow,
    ProviderObservationRow,
    VariationAuthorityActionRow,
    VariationAuthorityRow,
)


DOCUMENT = '{"source":"背景を白で塗る。"}'


@pytest.fixture
def fresh_db(tmp_path, monkeypatch):
    engine = create_engine(f"sqlite:///{tmp_path / 'drafts.sqlite'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine, autocommit=False, autoflush=False))
    db._ensure_permission_groups()


def _work(owner: str, at: int) -> str:
    return db.add_item({
        "id": str(uuid.uuid4()), "user_id": owner, "at": at, "input": "松", "source_text": "松",
        "ddl": "背景を白で塗る。", "score": {"canvas": "square", "instructions": []},
        "svg": "<svg xmlns='http://www.w3.org/2000/svg'/>", "history_visibility": "normal",
    })["id"]


def _draft(session, owner: str, variation: str, revision: str, parent: str | None = None) -> None:
    session.add(VariationAuthorityRow(
        owner_id=owner, variation_id=variation, protocol_version="inku.variation-authority.v1",
        revision=revision, origin="stage1_generated", authority="description_authoritative",
        source="背景を白で塗る。", document_json=DOCUMENT, ddl_digest="d", authority_digest="a",
        description="松", derivation_kind="description_fork" if parent else "new",
        parent_variation_id=parent, updated_at=1,
    ))


def _written(session, owner: str) -> dict[str, bool]:
    """Whether each draft of the owner still holds its text; one that does not holds none of it."""
    rows = session.query(VariationAuthorityRow).filter_by(owner_id=owner).all()
    for row in rows:
        held = {row.source, row.description, row.ddl_digest, row.authority_digest, row.document_json}
        assert held == {"背景を白で塗る。", "松", "d", "a", DOCUMENT} or held == {"", "{}"}
    return {row.variation_id: bool(row.source) for row in rows}


def _saved(session, owner: str, work: str, variation: str, revision: str) -> None:
    session.add(PipelineHistoryLinkRow(
        owner_id=owner, history_id=work, variation_id=variation, revision=revision,
        ddl_digest="d", fork_context_bytes=b"{}", fork_context_digest="f",
    ))


def test_a_draft_goes_only_when_nothing_else_reaches_it(fresh_db) -> None:
    owner = db.add_user("drafts", "drafts@example.test", "password-1", ["admins"], None)["id"]
    alone, moved_on, shared, shared_twin, forked = (_work(owner, at) for at in range(1, 6))
    with db.SessionLocal() as session:
        _draft(session, owner, "alone", "2")
        _saved(session, owner, alone, "alone", "2")
        session.add(PipelineCandidateExecutionRow(
            owner_id=owner, execution_id="run", variation_id="alone", sequence="1",
            state_bytes=b"x", state_digest="s", created_at=1, updated_at=1,
        ))
        session.add(ProviderObservationRow(
            owner_id=owner, execution_id="run", action_id="act", request_digest="r", action_tag="t",
            stage="stage1", provider_id="p", model="m", attempt=1, timeout_ms=1, request_body="{}",
            created_at=1, updated_at=1,
        ))
        session.add(VariationAuthorityActionRow(
            owner_id=owner, action_id="act", variation_id="alone", request_digest="r",
            action_fingerprint="f", context_fingerprint="c", ddl_digest="d", revision="2",
            authority_digest="a", committed_at=1,
        ))
        # Written on after the save: the page may still be authoring it.
        _draft(session, owner, "moved-on", "3")
        _saved(session, owner, moved_on, "moved-on", "1")
        # Two works drawn from one draft; one of them stays.
        _draft(session, owner, "shared", "1")
        _saved(session, owner, shared, "shared", "1")
        _saved(session, owner, shared_twin, "shared", "1")
        # Another draft was forked from this one and names it as its parent.
        _draft(session, owner, "forked", "1")
        _saved(session, owner, forked, "forked", "1")
        _draft(session, owner, "child", "1", parent="forked")
        session.commit()

    assert db.delete_items(owner, [alone, moved_on, shared, forked]) == 4

    with db.SessionLocal() as session:
        assert _written(session, owner) == {"moved-on": True, "shared": True, "forked": False, "child": True}
        assert session.query(PipelineCandidateExecutionRow).filter_by(owner_id=owner).count() == 0
        assert session.query(ProviderObservationRow).filter_by(owner_id=owner).count() == 0
        assert session.query(VariationAuthorityActionRow).filter_by(owner_id=owner).count() == 0
        assert [row.history_id for row in session.query(PipelineHistoryLinkRow)] == [shared_twin]


@pytest.mark.parametrize("order", [("a", "b", "c"), ("c", "b", "a"), ("abc",)], ids=["parent first", "child first", "together"])
def test_a_line_of_drafts_goes_with_its_last_work_in_any_order(fresh_db, monkeypatch, order) -> None:
    """A draft that only its fork kept goes when the fork does, up the line."""
    owner = db.add_user("line", "line@example.test", "password-1", ["admins"], None)["id"]
    works = {name: _work(owner, at) for at, name in enumerate("abc", 1)}
    going = _work(owner, 9)
    with db.SessionLocal() as session:
        # `open` was never saved: its page still has the run to go on with.
        _draft(session, owner, "open", "1")
        _draft(session, owner, "going", "1")
        _saved(session, owner, going, "going", "1")
        for name, parent in (("a", "open"), ("b", "a"), ("c", "b")):
            _draft(session, owner, name, "1", parent=parent)
            _saved(session, owner, works[name], name, "1")
        for name in ("open", "a"):
            session.add(PipelineCandidateExecutionRow(
                owner_id=owner, execution_id=f"run-{name}", variation_id=name, sequence="1",
                state_bytes=b"x", state_digest="s", created_at=1, updated_at=1,
            ))
        session.commit()
    # A run that has not committed yet will name this one as its parent.
    monkeypatch.setattr("inku_server.pipeline_runtime.variation_in_use",
                        lambda _owner, variation, *, forks=True: forks and variation == "going")

    deleted: set[str] = set()
    for names in order:
        assert db.delete_items(owner, [works[name] for name in names]) == len(names)
        deleted.update(names)
        with db.SessionLocal() as session:
            written = _written(session, owner)
            assert {name for name in "abc" if written.get(name)} == set("abc") - deleted
    assert db.delete_items(owner, [going]) == 1

    with db.SessionLocal() as session:
        assert _written(session, owner) == {"open": True, "going": False}
        assert [row.variation_id for row in session.query(PipelineCandidateExecutionRow).filter_by(owner_id=owner)] == ["open"]


def test_the_statements_do_not_grow_with_the_works(fresh_db) -> None:
    """The deletion holds the write lock, so it does not ask for each draft by itself."""
    from inku_server.persistence.variation_authority import drop_drafts_left_by_deleted_works

    asked: list[str] = []
    event.listen(db.engine, "before_cursor_execute", lambda _c, _cursor, statement, *_rest: asked.append(statement))
    counts = []
    for number in (10, 300):
        with db.SessionLocal() as session:
            for index in range(number):
                _draft(session, "owner", f"d{index}", "1", parent=f"d{index - 1}" if index % 10 else None)
            session.commit()
            asked.clear()
            assert drop_drafts_left_by_deleted_works(session, [("owner", f"d{index}", "1") for index in range(number)]) == number
            counts.append(len(asked))
            session.commit()
    assert counts[0] == counts[1]


def test_more_works_than_a_statement_has_variables_are_deleted(fresh_db) -> None:
    owner = db.add_user("many", "many@example.test", "password-1", ["admins"], None)["id"]
    names = [f"w{index}" for index in range(1200)]
    with db.SessionLocal() as session:
        for name in names:
            session.add(HistoryRow(id=name, user_id=owner, at=1, input="松", score="{}", svg="<svg/>", trashed=1,
                                   lineage_node_id=f"n-{name}"))
            session.add(LineageNodeRow(id=f"n-{name}", user_id=owner, history_id=name, state="active", at=1))
            session.add(LineageEdgeRow(id=f"e-{name}", user_id=owner, parent_node_id=f"n-{name}", child_node_id=f"c-{name}",
                                       derivation_kind="layout_change", metadata_json='{"place":{}}', at=1))
            session.add(HistoryAclRow(id=f"a-{name}", history_id=name, subject_type="user", subject_id="guest",
                                      permission="read", at=1))
            _draft(session, owner, name, "1")
            _saved(session, owner, name, name, "1")
        # Two works stay: one held through its deleted parent, one by its own moves.
        session.flush()
        session.get(HistoryRow, "w0").image_ddl = "{}"
        moves = '{"moves":[{"dx":0.1,"dy":0,"things":[1],"titles":["松"]}]}'
        for name, parent, kind, metadata in (("colored", "w0", "tool_change", "{}"), ("moved", "w1", "layout_change", moves)):
            session.add(HistoryRow(id=name, user_id=owner, at=1, input="松", score="{}", svg="<svg/>", lineage_node_id=f"n-{name}"))
            session.add(LineageNodeRow(id=f"n-{name}", user_id=owner, history_id=name, state="active", at=1))
            session.add(LineageEdgeRow(id=f"e-{name}", user_id=owner, parent_node_id=f"n-{parent}", child_node_id=f"n-{name}",
                                       derivation_kind=kind, metadata_json=metadata, at=1))
        session.commit()
    assert db.description_locked_history_ids(["colored", "moved"]) == {"colored", "moved"}
    db.engine.dispose()
    event.listen(db.engine, "connect", lambda connection, _record: connection.setlimit(
        sqlite3.SQLITE_LIMIT_VARIABLE_NUMBER, 1100))
    assert db.delete_items(owner, names, require_trashed=True) == len(names)
    with db.SessionLocal() as session:
        for table in (HistoryAclRow, PipelineHistoryLinkRow, VariationAuthorityRow):
            assert session.query(table).count() == 0
        assert {name for name, in session.query(HistoryRow.id)} == {"colored", "moved"}
        assert session.query(LineageNodeRow).filter_by(state="tombstone").count() == len(names)
        left = {row.id: row.metadata_json for row in session.query(LineageEdgeRow) if row.metadata_json != "{}"}
        assert left == {"e-colored": '{"description_locked":true}', "e-moved": moves}
    assert db.description_locked_history_ids(["colored", "moved"]) == {"colored", "moved"}


def test_a_variation_a_run_needs_is_in_use() -> None:
    from types import SimpleNamespace

    from inku_server.pipeline_api import PipelineService

    def run(variation, revision, *, busy=False, parent=None):
        return SimpleNamespace(_snapshot={"variation_id": variation, "authority": {"revision": revision}}, busy=busy,
                               context={"parent": parent and {"kind": "variation", "id": parent}})

    service = SimpleNamespace(_starting=0, _jobs={}, _runs={
        ("me", "1"): run("drawing", "1", busy=True), ("me", "2"): run("drawn", "1", parent="old"),
        ("me", "3"): run("new", "0", parent="source"), ("you", "4"): run("yours", "1", busy=True)})
    used = {name for name in ("drawing", "drawn", "old", "source", "yours") if PipelineService.variation_in_use(service, "me", name)}
    assert used == {"drawing", "source"}
    # A fork names its parent and reads nothing in it.
    assert not PipelineService.variation_in_use(service, "me", "source", forks=False)
    assert PipelineService.variation_in_use(service, "me", "drawing", forks=False)
    # A run that is starting may name any parent, and is nobody's own yet.
    service._starting = 1
    assert PipelineService.variation_in_use(service, "me", "old")
    assert not PipelineService.variation_in_use(service, "me", "old", forks=False)


def test_a_draft_its_own_run_is_writing_keeps_its_text(fresh_db, monkeypatch) -> None:
    owner = db.add_user("writing", "writing@example.test", "password-1", ["admins"], None)["id"]
    work = _work(owner, 1)
    with db.SessionLocal() as session:
        _draft(session, owner, "written", "1")
        _saved(session, owner, work, "written", "1")
        _draft(session, owner, "fork", "1", parent="written")
        session.commit()
    monkeypatch.setattr("inku_server.pipeline_runtime.variation_in_use",
                        lambda _owner, variation, *, forks=True: variation == "written")
    assert db.delete_items(owner, [work]) == 1
    with db.SessionLocal() as session:
        assert _written(session, owner) == {"written": True, "fork": True}


def test_a_parent_stays_empty_for_a_run_that_has_not_committed(fresh_db, monkeypatch) -> None:
    """Its saved fork goes with it, but a run still names it for its first commit."""
    owner = db.add_user("running", "running@example.test", "password-1", ["admins"], None)["id"]
    parent, fork = _work(owner, 1), _work(owner, 2)
    with db.SessionLocal() as session:
        _draft(session, owner, "parent", "1")
        _saved(session, owner, parent, "parent", "1")
        _draft(session, owner, "fork", "1", parent="parent")
        _saved(session, owner, fork, "fork", "1")
        session.commit()
    monkeypatch.setattr("inku_server.pipeline_runtime.variation_in_use",
                        lambda _owner, variation, *, forks=True: forks and variation == "parent")
    assert db.delete_items(owner, [parent, fork]) == 2
    with db.SessionLocal() as session:
        assert _written(session, owner) == {"parent": False}
