import json
import sqlite3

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
