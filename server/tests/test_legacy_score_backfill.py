import json
import sqlite3
from types import SimpleNamespace

import pytest

from inku_server.persistence.legacy_score_backfill import DONE_SETTING, migrate


def test_legacy_scores_are_normalized_once_and_originals_preserved(tmp_path):
    path = tmp_path / "scores.db"
    with sqlite3.connect(path) as db:
        db.executescript("""
            CREATE TABLE app_settings(key TEXT PRIMARY KEY, value TEXT, at INTEGER);
            CREATE TABLE history(id TEXT PRIMARY KEY, score TEXT, score_pre_coerce TEXT,
                render_limits TEXT, instruction_lang_resolved TEXT, svg TEXT);
        """)
        def add(ident, version, weight, pre=None):
            raw = json.dumps({"version": version, "instructions": [
                {"primitive": "circle", "weight": weight, "filled": True}
            ]})
            db.execute("INSERT INTO history VALUES(?,?,?,?,?,?)", (ident, raw, pre, None, "ja", "<svg/>"))
            return raw

        hair = add("hair", "0.1.0", "hair")
        old_pre = add("pre", "0.9.0", "pen", "preserved")
        rope = add("rope", "0.1.0", "rope")
        modern = add("modern", "0.10.0", "pen")
        db.commit()
        report = migrate(db)
        assert report["candidates"] == 3
        assert report["rewritten"] == 2
        assert report["refusals"] == [{"id": "rope", "reason": "invalid_weight_rope"}]
        rows = {row[0]: row[1:] for row in db.execute("SELECT id,score,score_pre_coerce,svg FROM history")}
        assert json.loads(rows["hair"][0])["version"] == "0.1.0"
        assert json.loads(rows["hair"][0])["instructions"][0]["weight"] == "silverpoint"
        assert rows["hair"][1] == hair
        assert rows["pre"][1] == "preserved"
        assert rows["pre"][0] != old_pre
        assert rows["rope"] == (rope, None, "<svg/>")
        assert rows["modern"] == (modern, None, "<svg/>")
        assert all(row[2] == "<svg/>" for row in rows.values())
        assert db.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone()
        assert migrate(db) == {"already_done": True}
        assert {row[0]: row[1:] for row in db.execute("SELECT id,score,score_pre_coerce,svg FROM history")} == rows


def test_interrupted_backfill_rolls_back_all_rows_and_marker(tmp_path, monkeypatch):
    from inku_server.persistence import legacy_score_backfill

    with sqlite3.connect(tmp_path / "rollback.db") as db:
        db.executescript("""
            CREATE TABLE app_settings(key TEXT PRIMARY KEY, value TEXT, at INTEGER);
            CREATE TABLE history(id TEXT PRIMARY KEY, score TEXT, score_pre_coerce TEXT,
                render_limits TEXT, instruction_lang_resolved TEXT, svg TEXT);
        """)
        raw = json.dumps({"version": "0.1.0", "instructions": []})
        db.executemany("INSERT INTO history VALUES(?,?,?,?,?,?)", [
            ("first", raw, None, None, "ja", "<svg/>"),
            ("second", raw, None, None, "ja", "<svg/>"),
        ])
        db.commit()
        before = db.execute("SELECT * FROM history ORDER BY id").fetchall()
        original = legacy_score_backfill.coerce_saved_score
        calls = 0

        def fail_second(*args, **kwargs):
            nonlocal calls
            calls += 1
            if calls == 2:
                raise RuntimeError("interrupted")
            return original(*args, **kwargs)

        monkeypatch.setattr(legacy_score_backfill, "coerce_saved_score", fail_second)
        with pytest.raises(RuntimeError, match="interrupted"):
            migrate(db)
        assert db.execute("SELECT * FROM history ORDER BY id").fetchall() == before
        assert db.execute("SELECT 1 FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone() is None


def test_backfill_uses_each_rows_recorded_limits(tmp_path):
    with sqlite3.connect(tmp_path / "limits.db") as db:
        db.executescript("""
            CREATE TABLE app_settings(key TEXT PRIMARY KEY, value TEXT, at INTEGER);
            CREATE TABLE history(id TEXT PRIMARY KEY, score TEXT, score_pre_coerce TEXT,
                render_limits TEXT, instruction_lang_resolved TEXT, svg TEXT);
        """)
        raw = json.dumps({"version": "0.1.0", "instructions": [
            {"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.01, 0.01],
             "arrangement": {"count": 600, "layout": "scatter"}}
        ]})
        db.executemany("INSERT INTO history VALUES(?,?,?,?,?,?)", [
            ("low", raw, None, json.dumps({"represented_count_max": 40}), "ja", "<svg/>"),
            ("high", raw, None, json.dumps({"represented_count_max": 80}), "ja", "<svg/>"),
        ])
        db.commit()
        assert migrate(db)["rewritten"] == 2
        counts = {row[0]: json.loads(row[1])["instructions"][0]["arrangement"]["count"]
                  for row in db.execute("SELECT id,score FROM history")}
        assert counts == {"low": 40, "high": 80}


def test_database_without_legacy_scores_is_marked_done_with_zero_counts(tmp_path):
    with sqlite3.connect(tmp_path / "modern.db") as db:
        db.executescript("""
            CREATE TABLE app_settings(key TEXT PRIMARY KEY, value TEXT, at INTEGER);
            CREATE TABLE history(id TEXT PRIMARY KEY, score TEXT, score_pre_coerce TEXT,
                render_limits TEXT, instruction_lang_resolved TEXT, svg TEXT);
            INSERT INTO history VALUES('modern', '{"version":"0.10.0","instructions":[]}', NULL, NULL, 'ja', '<svg/>');
        """)
        assert migrate(db) == {"candidates": 0, "rewritten": 0, "refused": 0, "refusals": []}
        assert migrate(db) == {"already_done": True}


def test_init_db_completes_legacy_backfill_before_later_startup(monkeypatch):
    from inku_server import db

    order = []
    monkeypatch.setattr(db, "ensure_current_schema", lambda **_: SimpleNamespace(
        fts_enabled=True, mode="current"))
    monkeypatch.setattr(db, "_backfill_legacy_scores", lambda: order.append("legacy"))
    monkeypatch.setattr(db, "_backfill_draw_route", lambda: order.append("route"))
    monkeypatch.setattr(db, "_refresh_planner_statistics", lambda: order.append("statistics"))
    db.init_db()
    assert order == ["legacy", "route", "statistics"]


def test_failed_legacy_backfill_stops_init_before_other_startup(monkeypatch):
    from inku_server import db

    order = []
    monkeypatch.setattr(db, "ensure_current_schema", lambda **_: SimpleNamespace(
        fts_enabled=True, mode="current"))

    def fail():
        raise RuntimeError("backfill failed")

    monkeypatch.setattr(db, "_backfill_legacy_scores", fail)
    monkeypatch.setattr(db, "_backfill_draw_route", lambda: order.append("route"))
    monkeypatch.setattr(db, "_refresh_planner_statistics", lambda: order.append("statistics"))
    with pytest.raises(RuntimeError, match="backfill failed"):
        db.init_db()
    assert order == []


def test_startup_backfill_runs_and_retries_only_if_not_marked(tmp_path, monkeypatch):
    from sqlalchemy import create_engine
    from inku_server import db

    path = tmp_path / "startup.db"
    with sqlite3.connect(path) as connection:
        connection.executescript("""
            CREATE TABLE app_settings(key TEXT PRIMARY KEY, value TEXT, at INTEGER);
            CREATE TABLE history(id TEXT PRIMARY KEY, score TEXT, score_pre_coerce TEXT,
                render_limits TEXT, instruction_lang_resolved TEXT, svg TEXT);
            INSERT INTO history VALUES('old', '{"version":"0.1.0","instructions":[]}', NULL, NULL, 'ja', '<svg/>');
        """)
    engine = create_engine(f"sqlite:///{path}")
    monkeypatch.setattr(db, "engine", engine)
    try:
        db._backfill_legacy_scores()
        with sqlite3.connect(path) as connection:
            before = connection.execute("SELECT * FROM history").fetchall()
            report = json.loads(connection.execute("SELECT value FROM app_settings WHERE key=?", (DONE_SETTING,)).fetchone()[0])
            assert report["rewritten"] == 1
        db._backfill_legacy_scores()
        with sqlite3.connect(path) as connection:
            assert connection.execute("SELECT * FROM history").fetchall() == before
    finally:
        engine.dispose()


def test_startup_backfill_propagates_migration_failure(tmp_path, monkeypatch):
    from sqlalchemy import create_engine
    from inku_server import db
    from inku_server.persistence import legacy_score_backfill

    engine = create_engine(f"sqlite:///{tmp_path / 'failure.db'}")
    monkeypatch.setattr(db, "engine", engine)

    def fail(_connection):
        raise RuntimeError("migration could not finish")

    monkeypatch.setattr(legacy_score_backfill, "migrate", fail)
    try:
        with pytest.raises(RuntimeError, match="migration could not finish"):
            db._backfill_legacy_scores()
    finally:
        engine.dispose()
