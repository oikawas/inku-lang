import json
import sqlite3
from pathlib import Path

from sqlalchemy import create_engine

from inku_server.persistence.draw_route_backfill import DONE_SETTING, migrate
from inku_server.persistence.schema import Base, HistoryRow, PipelineHistoryLinkRow

FIXTURE = Path(__file__).resolve().parents[2] / "persistence/fixtures/saved-context/v2-compact.request.json"


def _db(tmp_path):
    raw = json.loads(FIXTURE.read_text())["bytes"]
    context = json.loads(raw)
    path = tmp_path / "route.db"
    engine = create_engine(f"sqlite:///{path}")
    Base.metadata.create_all(engine)

    def add(conn, work, route, with_description, trashed=0, body=None):
        value = dict(context)
        if with_description:
            value["description_ddl"] = {"state": "ok"}
        else:
            value.pop("description_ddl", None)
        data = (body if body is not None else json.dumps(value)).encode()
        conn.execute(HistoryRow.__table__.insert().values(id=work, user_id="owner", at=1, input="", score="{}",
                     svg="", ddl="", draw_route=route, trashed=trashed, title="t"))
        conn.execute(PipelineHistoryLinkRow.__table__.insert().values(owner_id="owner", history_id=work,
            variation_id=context["variation_id"] + work, revision=context["revision"],
            ddl_digest=context["ddl_digest"], fork_context_bytes=data, fork_context_digest="d" + work))

    with engine.begin() as conn:
        add(conn, "read-null", None, True)
        add(conn, "read-empty", "", True)
        add(conn, "read-trashed", None, True, trashed=1)
        add(conn, "plain-null", None, False)
        add(conn, "stages", "stages", True)
        add(conn, "already", "read_and_draw", True)
        add(conn, "broken", None, True, body="not json")
    engine.dispose()
    return path


def _routes(conn):
    return dict(conn.execute("SELECT id, draw_route FROM history"))


def test_backfill_read_and_draw_route_matches_core_rule_and_is_idempotent(tmp_path):
    # Same rule as core saved_work.rs upgrade: no route + description_ddl => read_and_draw.
    path = _db(tmp_path)
    with sqlite3.connect(path) as conn:
        before = conn.execute("SELECT id, title, ddl, svg, trashed FROM history ORDER BY id").fetchall()
        links = conn.execute("SELECT * FROM pipeline_history_links ORDER BY history_id").fetchall()
        report = migrate(conn)
        assert report["filled"] == 3
        assert _routes(conn) == {
            "read-null": "read_and_draw", "read-empty": "read_and_draw", "read-trashed": "read_and_draw",
            "plain-null": None, "stages": "stages", "already": "read_and_draw", "broken": None}
        assert conn.execute("SELECT id, title, ddl, svg, trashed FROM history ORDER BY id").fetchall() == before
        assert conn.execute("SELECT * FROM pipeline_history_links ORDER BY history_id").fetchall() == links
        assert conn.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone()
        routes = _routes(conn)
        assert migrate(conn) == {"already_done": True}
        assert _routes(conn) == routes
