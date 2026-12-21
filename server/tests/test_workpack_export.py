import hashlib
import json
import os
import sqlite3
from pathlib import Path

import pytest
from fastapi import FastAPI
from fastapi.testclient import TestClient
from sqlalchemy import create_engine, event
from sqlalchemy.orm import sessionmaker
from sqlalchemy.pool import StaticPool

from inku_server.persistence.engine import CANONICAL_SQLITE_PRAGMAS, create_sqlite_engine
from inku_server.persistence.schema import (
    Base, HistoryAclRow, HistoryRow, LineageEdgeRow, LineageNodeRow, OkugakiRow,
)
from inku_server.workpack_export import export_workpack


@pytest.fixture
def pack_db():
    engine = create_engine("sqlite://", connect_args={"check_same_thread": False}, poolclass=StaticPool)
    Base.metadata.create_all(engine)
    factory = sessionmaker(bind=engine)
    records = _seed(factory)
    yield factory, records
    engine.dispose()


def _seed(factory) -> list[dict]:
    """The minimal fixture's works, lineage and colophon, plus another user's work and a trashed one."""
    fixture = Path(__file__).resolve().parents[2] / "persistence/fixtures/workpack-minimal.inkupack"
    records = [json.loads(line) for line in fixture.read_text().splitlines()]
    classes = {"history": HistoryRow, "lineage_node": LineageNodeRow, "lineage_edge": LineageEdgeRow}
    with factory.begin() as session:
        for record in records[1:]:
            row = dict(record)
            kind = row.pop("kind")
            if kind in classes:
                row["user_id"] = "owner"
                if kind == "history":
                    row["elapsed_ms"] = row["elapsed_ms"] or 0
                    row["render_wild"] = {"work-0": "1", "work-1": "0", "work-2": None}[row["id"]]
                session.add(classes[kind](**row))
            elif kind == "annotation":
                pass
            elif kind == "colophon":
                for key in ("generated_body", "adopted_body", "signature"):
                    row.pop(key, None)
                row["branch_snapshot_json"] = row.pop("branch_snapshot")
                session.add(OkugakiRow(user_id="owner", **row))
        session.flush()
        annotation = next(row for row in records if row.get("kind") == "annotation")
        work = session.get(HistoryRow, annotation["history_id"])
        work.note, work.for_revision = annotation["note"], annotation["for_revision"]
        session.add(HistoryRow(id="other", user_id="other", at=1, input="", score="{}", svg="<svg/>", elapsed_ms=0))
        session.add(HistoryRow(id="trash", user_id="owner", at=1, input="", score="{}", svg="<svg/>", elapsed_ms=0, trashed=1))
    return records


def test_the_pack_is_the_same_read_a_work_at_a_time_and_without_a_copy(pack_db, monkeypatch):
    """11-28 review D7: works are read a few at a time and the header goes in front."""
    from inku_server import workpack_export

    factory, _ = pack_db
    actor = {"id": "owner", "permission_groups": []}
    ids = ["work-2", "work-0", "work-1"]
    monkeypatch.setattr(workpack_export.time, "time", lambda: 1795800000.0)
    whole = export_workpack(factory, actor, ids, app_version="test", build=1)
    monkeypatch.setattr(workpack_export, "_WORK_CHUNK", 1)
    view = workpack_export.export_workpack_view(factory, actor, ids, app_version="test", build=1)
    assert isinstance(view, memoryview) and bytes(view) == whole
    # A header longer than the room in front is still written in front.
    monkeypatch.setattr(workpack_export, "_HEADER_ROOM", 8)
    assert bytes(workpack_export.export_workpack_view(factory, actor, ids, app_version="test", build=1)) == whole


def test_fixture_records_and_rejections(pack_db):
    factory, fixture = pack_db
    actor = {"id": "owner", "permission_groups": []}
    data = export_workpack(factory, actor, ["work-0", "work-1", "work-2", "work-1"], app_version="test", build=1)
    if target := os.getenv("INKU_WORKPACK_EVIDENCE"):
        Path(target).write_bytes(data)
    records = [json.loads(line) for line in data.splitlines()]
    assert records[0]["counts"] == fixture[0]["counts"]
    assert [row["kind"] for row in records[1:]] == [row["kind"] for row in fixture[1:]]
    for actual, expected in zip(records[1:], fixture[1:]):
        expected = {k: v for k, v in expected.items() if k not in ("generated_body", "adopted_body", "signature")}
        if expected["kind"] == "history":
            expected["elapsed_ms"] = 0
            expected["render_wild"] = {"work-0": 1, "work-1": 0, "work-2": None}[expected["id"]]
        assert actual == expected
    assert records[1]["render_seed"] == "18446744073709551615"
    assert records[1]["score"] == fixture[1]["score"]
    for rejected in ("trash", "other", "missing"):
        with pytest.raises(LookupError):
            export_workpack(factory, actor, ["work-0", rejected], app_version="test", build=1)
    with factory.begin() as session:
        session.add(OkugakiRow(id="private-colophon", user_id="other", target_node_id="node-0", at=1,
                                model="model", language="ja", body="private"))
    private_check = export_workpack(factory, actor, ["work-0"], app_version="test", build=1)
    assert b"private-colophon" not in private_check


def test_route_returns_attachment(pack_db, monkeypatch):
    from inku_server.api_core.routers import history
    from inku_server.api_core.deps import _current_user

    factory, _ = pack_db
    monkeypatch.setattr(history._db, "SessionLocal", factory)
    app = FastAPI()
    app.include_router(history.router)
    app.dependency_overrides[_current_user] = lambda: {"id": "owner", "permission_groups": []}
    response = TestClient(app).post("/api/history/export-workpack", json={"ids": ["work-0"]})
    assert response.status_code == 200
    assert response.headers["content-disposition"].endswith('.inkupack"')
    assert json.loads(response.content.splitlines()[0])["counts"]["history"] == 1


def test_export_matches_legacy_fixture_bytes(pack_db, monkeypatch):
    from inku_server import workpack_export

    factory, _ = pack_db
    # Timestamp and SHA-256 from the pre-core fixture export on 2026-11-20.
    monkeypatch.setattr(workpack_export.time, "time", lambda: 1795132150.761)
    with factory.begin() as session:
        session.get(HistoryRow, "work-0").note = " \t "
        annotated = session.get(HistoryRow, "work-1")
        annotated.note = " \t" + annotated.note + "\n "
    data = export_workpack(factory, {"id": "owner", "permission_groups": []},
                           ["work-0", "work-1", "work-2"], app_version="test", build=1)
    # The producer's schema version moved; the work content is unchanged.
    assert data.count(b'"schema_version":15') == 1
    before_title = data.replace(b'"schema_version":15', b'"schema_version":7', 1)
    assert hashlib.sha256(before_title).hexdigest() == "aa0c6918c9252d46ebf8cf3b823d65df6c1f3788f3917f287652621578522eb7"


def test_limits_and_nonfinite_values_are_refused(pack_db, monkeypatch):
    import inku_render
    from inku_server import workpack_export

    factory, _ = pack_db
    actor = {"id": "owner", "permission_groups": []}
    with monkeypatch.context() as patch:
        patch.setattr(inku_render, "pipeline_workpack_encode_line", lambda _: {
            "line": None, "error": b'{"outcome":"refused","code":"too_large","reason":"too_large"}',
        })
        with pytest.raises(ValueError, match="64 MiB"):
            export_workpack(factory, actor, ["work-0"], app_version="test", build=1)
    monkeypatch.setattr(workpack_export, "MAX_PACK", 32)
    with pytest.raises(ValueError, match="256 MiB"):
        export_workpack(factory, actor, ["work-0"], app_version="test", build=1)
    monkeypatch.setattr(workpack_export, "MAX_PACK", 256 * 1024 * 1024)
    with factory.begin() as session:
        session.get(HistoryRow, "work-0").render_canvas_aspect_ratio = float("inf")
    with pytest.raises(ValueError, match="invalid value"):
        export_workpack(factory, actor, ["work-0"], app_version="test", build=1)


def test_colophons_follow_the_selection_order_and_keep_their_time_order(pack_db, monkeypatch):
    """Review item 7 (12-11): the colophons are sorted into their nodes once.

    The SHA-256 is the pack the double loop wrote at c80cab085: the selection is
    reversed, node-1 has no colophon, node-0 holds two at the same moment, and
    node-0's colophons are older than node-2's, so the order by node and the
    order by time differ.
    """
    from inku_server import workpack_export

    factory, _ = pack_db
    with factory.begin() as session:
        for colophon_id, node_id, at in (
            ("colophon-same-b", "node-0", 1794000000000), ("colophon-same-a", "node-0", 1794000000000),
            ("colophon-early", "node-2", 1795000000002),
        ):
            session.add(OkugakiRow(id=colophon_id, user_id="owner", target_node_id=node_id, at=at,
                                   branch_snapshot_json=json.dumps([node_id]), model="model", language="ja",
                                   body=colophon_id))
        session.add(OkugakiRow(id="private-colophon", user_id="other", target_node_id="node-1", at=1,
                               model="model", language="ja", body="private"))
    monkeypatch.setattr(workpack_export.time, "time", lambda: 1795800000.0)
    data = export_workpack(factory, {"id": "owner", "permission_groups": []},
                           ["work-2", "work-1", "work-0"], app_version="test", build=1)
    colophons = [row for row in map(json.loads, data.splitlines()) if row.get("kind") == "colophon"]
    assert [(row["id"], row["target_node_id"]) for row in colophons] == [
        ("colophon-early", "node-2"), ("colophon-1", "node-2"),
        ("colophon-same-a", "node-0"), ("colophon-same-b", "node-0"),
    ]
    assert data.count(b'"schema_version":15') == 1
    before_version = data.replace(b'"schema_version":15', b'"schema_version":14', 1)
    assert hashlib.sha256(before_version).hexdigest() == "0fb94707a310dc1732371a33c31fb5748a2768f8a6c4d2e37560fdf09b52d479"


# Review item 2 (12-11): the pack reads every row at one moment. These need a
# file database in the product's WAL mode and a second connection, which the
# in-memory StaticPool fixture above cannot give.

_OWNER = {"id": "owner", "permission_groups": []}
_GUEST = {"id": "guest", "permission_groups": []}


@pytest.fixture
def wal_pack_db(tmp_path, monkeypatch):
    from inku_server import workpack_export

    path = tmp_path / "pack.db"
    # Seeded without foreign keys, as pack_db is: the fixture's owners have no accounts.
    seeding = create_engine(f"sqlite:///{path}")
    Base.metadata.create_all(seeding)
    _seed(sessionmaker(bind=seeding))
    with sessionmaker(bind=seeding).begin() as session:
        session.get(HistoryRow, "work-0").input = "old"
        session.query(LineageNodeRow).filter_by(id="node-0").update({"at": 100})
        session.add(HistoryAclRow(id="acl-guest", history_id="work-0", subject_type="user", subject_id="guest",
                                  permission="read", at=1))
    seeding.dispose()
    engine = create_sqlite_engine(f"sqlite:///{path}", setting="INKU_DB_URL", pragmas=CANONICAL_SQLITE_PRAGMAS)
    with engine.connect() as connection:
        assert connection.exec_driver_sql("PRAGMA journal_mode").scalar() == "wal"
    monkeypatch.setattr(workpack_export.time, "time", lambda: 1795800000.0)
    yield engine, sessionmaker(bind=engine), path
    engine.dispose()


def _commit(path, *statements) -> str:
    """Another connection's transaction; 'committed' or the error it met."""
    connection = sqlite3.connect(path, timeout=1.0, isolation_level=None)
    try:
        connection.execute("BEGIN IMMEDIATE")
        for statement in statements:
            connection.execute(statement)
        connection.execute("COMMIT")
        return "committed"
    except sqlite3.OperationalError as error:
        return f"error: {error}"
    finally:
        connection.close()


def _before_the_body_read(engine, action) -> list:
    """Run `action` once, just before the SELECT that reads the works' bodies."""
    results = []

    @event.listens_for(engine, "before_cursor_execute")
    def before(_conn, _cursor, statement, _parameters, _context, _executemany):
        if not results and statement.lstrip().upper().startswith("SELECT") and "history.svg" in statement:
            results.append(action())

    return results


def _no_transaction_left(engine) -> bool:
    with engine.connect() as connection:
        return not connection.connection.driver_connection.in_transaction


@pytest.mark.parametrize(("actor", "statements"), [
    pytest.param(_OWNER, ("UPDATE history SET input = 'new' WHERE id = 'work-0'",
                          "UPDATE lineage_nodes SET at = 200 WHERE id = 'node-0'"), id="title-and-lineage"),
    pytest.param(_OWNER, ("UPDATE history SET trashed = 1 WHERE id = 'work-0'",), id="trashed"),
    pytest.param(_OWNER, ("DELETE FROM history WHERE id = 'work-0'",), id="deleted"),
    pytest.param(_GUEST, ("DELETE FROM history_acl WHERE id = 'acl-guest'",), id="unshared"),
])
def test_a_write_during_the_export_does_not_reach_the_pack(wal_pack_db, actor, statements):
    engine, factory, path = wal_pack_db
    ids = ["work-0", "work-1"] if actor is _OWNER else ["work-0"]
    before = export_workpack(factory, actor, ids, app_version="test", build=1)
    writes = _before_the_body_read(engine, lambda: _commit(path, *statements))
    during = export_workpack(factory, actor, ids, app_version="test", build=1)
    # The writer was not held back by the read, and the pack is the moment the read began.
    assert writes == ["committed"]
    assert during == before
    assert _no_transaction_left(engine)


def test_the_pack_after_a_write_is_the_new_commit_whole(wal_pack_db):
    engine, factory, path = wal_pack_db
    assert _commit(path, "UPDATE history SET input = 'new' WHERE id = 'work-0'",
                   "UPDATE lineage_nodes SET at = 200 WHERE id = 'node-0'") == "committed"
    records = [json.loads(line) for line in export_workpack(factory, _OWNER, ["work-0"], app_version="test", build=1)
               .splitlines()]
    work = next(row for row in records if row.get("kind") == "history")
    node = next(row for row in records if row.get("kind") == "lineage_node")
    assert (work["input"], node["at"]) == ("new", 200)


@pytest.mark.parametrize("statement", [
    "UPDATE history SET trashed = 1 WHERE id = 'work-0'",
    "DELETE FROM history_acl WHERE id = 'acl-guest'",
])
def test_a_work_out_of_reach_when_the_read_begins_is_refused(wal_pack_db, statement):
    engine, factory, path = wal_pack_db
    assert _commit(path, statement) == "committed"
    actor = _GUEST if "history_acl" in statement else _OWNER
    with pytest.raises(LookupError):
        export_workpack(factory, actor, ["work-0"], app_version="test", build=1)
    # The refused read leaves nothing open; a writer still commits.
    assert _no_transaction_left(engine)
    assert _commit(path, "UPDATE history SET note = 'after' WHERE id = 'work-1'") == "committed"
