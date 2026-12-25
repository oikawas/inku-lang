"""Which works are held by their DDL, so that none is redrawn from its description."""

from __future__ import annotations

import sqlite3

from sqlalchemy import create_engine
from sqlalchemy.orm import Session

from inku_server.persistence.description_lock import keep_holds_below, locked_history_ids, node_is_locked
from inku_server.persistence.schema import (
    HistoryRow,
    LineageEdgeRow,
    LineageNodeRow,
    PipelineHistoryLinkRow,
    VariationAuthorityRow,
)


def _session() -> Session:
    engine = create_engine("sqlite://")
    for table in (HistoryRow, LineageNodeRow, LineageEdgeRow, PipelineHistoryLinkRow, VariationAuthorityRow):
        table.__table__.create(engine)
    return Session(engine)


def _work(session: Session, history_id: str, parent: str | None = None, kind: str | None = None,
          authority: str | None = None, ddl: str | None = None, metadata: str = "{}") -> None:
    if ddl is not None:
        session.add(HistoryRow(id=history_id, at=0, input="", ddl=ddl))
    session.add(LineageNodeRow(id=f"n-{history_id}", user_id="u", history_id=history_id, state="active", at=0))
    if parent is not None:
        session.add(LineageEdgeRow(id=f"e-{history_id}", user_id="u", parent_node_id=f"n-{parent}",
                                   child_node_id=f"n-{history_id}", derivation_kind=kind, metadata_json=metadata, at=0))
    if authority is not None:
        session.add(PipelineHistoryLinkRow(owner_id="u", history_id=history_id, variation_id=f"v-{history_id}",
                                           revision="1", ddl_digest="d", fork_context_bytes=b"", fork_context_digest="d"))
        session.add(VariationAuthorityRow(
            owner_id="u", variation_id=f"v-{history_id}", protocol_version="p", revision="1",
            origin="user_authored_ddl" if authority == "ddl_authoritative" else "stage1_generated",
            authority=authority, source="", document_json="{}", ddl_digest="d", authority_digest="d",
            derivation_kind="new", updated_at=0,
        ))


def test_a_ddl_edit_and_what_keeps_its_ddl_are_locked_and_a_new_reading_is_not():
    session = _session()
    _work(session, "root", authority="description_authoritative")
    _work(session, "edited", "root", "ddl_edit")            # a DDL edit saved before the authority existed
    _work(session, "touched", "edited", "touch_change")    # keeps the edited DDL
    _work(session, "recolored", "touched", "catalog_change")
    _work(session, "reread", "recolored", "reinterpretation")  # back to the words
    _work(session, "reread-touched", "reread", "touch_change")
    _work(session, "authored", authority="ddl_authoritative")  # a DDL-authoritative variation
    _work(session, "sibling", "root", "layout_change")
    session.commit()

    everything = ["root", "edited", "touched", "recolored", "reread", "reread-touched", "authored", "sibling", "unknown"]
    assert locked_history_ids(session, everything) == {"edited", "touched", "recolored", "authored"}
    assert node_is_locked(session, "n-recolored") is True
    assert node_is_locked(session, "n-reread-touched") is False
    assert locked_history_ids(session, []) == set()


def test_a_work_whose_things_were_moved_by_hand_is_held_and_so_is_what_keeps_its_ddl():
    session = _session()
    moved = '{"moves":[{"dx":0.1,"dy":0,"things":[2],"titles":["磯"]}]}'
    _work(session, "root", authority="description_authoritative")
    _work(session, "colored", "root", "color_arrangement_change")
    _work(session, "moved", "colored", "layout_change", metadata=moved)
    _work(session, "touched", "moved", "tool_change")
    _work(session, "reread", "touched", "reinterpretation")
    # Another layout drawn from the words, and a name that only looks like the record.
    _work(session, "composed", "root", "layout_change", metadata='{"recompose_mode":"principled","moves":[{"layer":0}]}')
    _work(session, "other-kind", "root", "color_arrangement_change", metadata=moved)
    session.commit()
    everything = ["root", "colored", "moved", "touched", "reread", "composed", "other-kind"]
    assert locked_history_ids(session, everything) == {"moved", "touched"}
    # Asked for alone, the mark is read from the ancestor's edge.
    assert locked_history_ids(session, ["touched"]) == {"touched"}


def test_a_replay_is_held_by_its_ddl_not_by_its_kind():
    session = _session()
    _work(session, "edited", authority="ddl_authoritative", ddl="Scene:\n  Moon")
    # The Describe tab saved an unchanged description drawn again as a replay:
    # Stage 1 wrote a new DDL, so it went back to the words.
    _work(session, "reread", "edited", "replay", authority="description_authoritative", ddl="Scene:\n  Sun")
    # The same DDL drawn again from the DDL panel: a DDL-authoritative variation
    # with no edit, held because its parent is.
    _work(session, "redrawn", "edited", "replay", authority="ddl_authoritative", ddl="Scene:  Moon")
    _work(session, "plain", authority="description_authoritative", ddl="Scene: Sun")
    _work(session, "plain-redrawn", "plain", "replay", authority="ddl_authoritative", ddl="Scene: Sun")
    _work(session, "plain-redrawn-touched", "plain-redrawn", "touch_change", ddl="Scene: Sun, soft")
    _work(session, "unknown-ddl", "edited", "replay")  # nothing to compare: as before
    session.commit()

    everything = ["edited", "reread", "redrawn", "plain", "plain-redrawn", "plain-redrawn-touched", "unknown-ddl"]
    assert locked_history_ids(session, everything) == {"edited", "redrawn", "unknown-ddl"}
    assert node_is_locked(session, "n-plain-redrawn") is False


def test_transferred_expanded_text_does_not_reclassify_a_historical_replay():
    session = _session()
    _work(session, "edited", authority="ddl_authoritative", ddl="Scene: Moon")
    # Its historical input DDL was absent. The transferred text is not proof
    # that this replay read the description again.
    _work(session, "transferred", "edited", "replay", ddl="Scene: Sun")
    session.query(HistoryRow).filter_by(id="transferred").one().ddl_source_origin = "legacy_expanded"
    _work(session, "known-reread", "edited", "replay", ddl="Scene: Sun")
    session.commit()

    assert locked_history_ids(session, ["transferred", "known-reread"]) == {"transferred"}
    assert session.query(HistoryRow).filter_by(id="transferred").one().ddl == "Scene: Sun"


def test_what_a_deleted_work_held_stays_held_and_what_it_did_not_stays_free():
    def delete(*names):
        keep = keep_holds_below(session, [f"n-{name}" for name in names])
        for name in names:
            session.get(LineageNodeRow, f"n-{name}").history_id = None
            session.query(PipelineHistoryLinkRow).filter_by(history_id=name).delete()
        keep()
        session.commit()

    def edge(name):
        return session.get(LineageEdgeRow, f"e-{name}").metadata_json

    session = _session()
    _work(session, "held", authority="ddl_authoritative", ddl="Scene: Moon")
    _work(session, "colored", "held", "color_arrangement_change")
    _work(session, "touched", "colored", "touch_change")
    _work(session, "touched-again", "touched", "touch_change")
    _work(session, "redrawn", "held", "replay", ddl="Scene: Moon")
    _work(session, "edited", "held", "ddl_edit")
    # Not held: another reading of the words, and what keeps its DDL.
    _work(session, "read", "held", "replay", authority="ddl_authoritative", ddl="Scene: Sun")
    _work(session, "read-colored", "read", "catalog_change")
    session.commit()
    left = ["colored", "touched", "touched-again", "redrawn", "edited", "read", "read-colored"]
    before = {"colored", "touched", "touched-again", "redrawn", "edited"}
    assert locked_history_ids(session, left) == before

    delete("colored")
    assert locked_history_ids(session, left) - {"colored"} == before - {"colored"} and edge("touched") == "{}"
    delete("held")
    # The nearest work left keeps it, also below one deleted earlier; the rest reads on from there.
    assert locked_history_ids(session, left) == before - {"colored"}
    assert edge("touched") == edge("redrawn") == '{"description_locked":true}'
    assert edge("read") == '{"description_locked":false}'
    assert {edge(name) for name in ("colored", "touched-again", "edited", "read-colored")} == {"{}"}
    delete("read", "touched")
    assert locked_history_ids(session, left) == {"touched-again", "redrawn", "edited"}
    # The mark is read only while the parent is deleted.
    session.get(LineageNodeRow, "n-held").history_id = "held"
    session.commit()
    assert locked_history_ids(session, ["redrawn"]) == set()


def test_more_works_than_a_statement_has_variables_stay_held():
    session = _session()
    _work(session, "held", authority="ddl_authoritative")
    children = [f"c{index}" for index in range(1200)]
    for name in children:
        _work(session, name, "held", "color_arrangement_change")
    session.commit()
    session.connection().connection.driver_connection.setlimit(sqlite3.SQLITE_LIMIT_VARIABLE_NUMBER, 1100)
    keep = keep_holds_below(session, ["n-held"])
    session.get(LineageNodeRow, "n-held").history_id = None
    keep()
    session.commit()
    marks = [text for text, in session.query(LineageEdgeRow.metadata_json)]
    assert marks == ['{"description_locked":true}'] * len(children)
