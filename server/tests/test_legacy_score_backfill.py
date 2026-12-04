import json
import sqlite3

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
