"""What a permanent deletion leaves of the description lock, by the cases the phones and the Mac read too."""

from __future__ import annotations

import json
from pathlib import Path

import pytest
from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker

from inku_server import db
from inku_server.persistence.schema import (
    Base,
    HistoryRow,
    LineageEdgeRow,
    LineageNodeRow,
    PipelineHistoryLinkRow,
    VariationAuthorityRow,
)

CASES = json.loads((Path(__file__).parents[2] / "persistence/fixtures/description-lock-deletions.json").read_text())["cases"]


def _save(session, owner: str, work: dict) -> None:
    name, authority = work["id"], work.get("authority")
    session.add(HistoryRow(id=name, user_id=owner, at=1, input="", ddl=work.get("ddl"), score="{}", svg="<svg/>",
                           image_ddl="{}" if work.get("image") else None, lineage_node_id=f"n-{name}"))
    if authority:
        session.add(PipelineHistoryLinkRow(owner_id=owner, history_id=name, variation_id=f"v-{name}", revision="1",
                                           ddl_digest="d", fork_context_bytes=b"{}", fork_context_digest="d"))
        session.merge(VariationAuthorityRow(
            owner_id=owner, variation_id=f"v-{name}", protocol_version="p", revision="1", origin="stage1_generated",
            authority=authority, source="s", document_json="{}", ddl_digest="d", authority_digest="d",
            derivation_kind="new", updated_at=0))


@pytest.mark.parametrize(("case", "order"), [
    pytest.param(case, order, id=f"{case['id']}-{index}") for case in CASES for index, order in enumerate(case["orders"])])
def test_what_is_held_stays_held(case, order, tmp_path, monkeypatch) -> None:
    engine = create_engine(f"sqlite:///{tmp_path / 'lock.sqlite'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine, autocommit=False, autoflush=False))
    db._ensure_permission_groups()
    owner = db.add_user("lock", "lock@example.test", "password-1", ["admins"], None)["id"]
    with db.SessionLocal() as session:
        for work in case["works"]:
            name = work["id"]
            _save(session, owner, work)
            session.add(LineageNodeRow(id=f"n-{name}", user_id=owner, history_id=name, state="active", at=1))
            if "parent" in work:
                session.add(LineageEdgeRow(id=f"e-{name}", user_id=owner, parent_node_id=f"n-{work['parent']}", child_node_id=f"n-{name}",
                                           derivation_kind=work["kind"], metadata_json=json.dumps(work.get("metadata", {})), at=1))
        session.commit()
    left = {work["id"]: work for work in case["works"]}
    assert db.description_locked_history_ids(list(left)) == set(case["before"])
    for step in order:
        if isinstance(step, list):
            assert db.delete_items(owner, step) == len(step)
            left = {name: work for name, work in left.items() if name not in step}
            continue
        name = step["restore"]
        left[name] = {**next(work for work in case["works"] if work["id"] == name), "authority": step["authority"]}
        with db.SessionLocal() as session:
            _save(session, owner, left[name])
            node = session.get(LineageNodeRow, f"n-{name}")
            node.history_id, node.state, node.deleted_at = name, "active", None
            session.commit()
    assert db.description_locked_history_ids(list(left)) == set(case["after"])
    with db.SessionLocal() as session:
        edges = {row.child_node_id.removeprefix("n-"): json.loads(row.metadata_json) for row in session.query(LineageEdgeRow)}
    assert {name: kept for name, kept in edges.items() if kept} == case["edges"]
