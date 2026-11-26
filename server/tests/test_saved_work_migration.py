import hashlib
import json
import os
import sqlite3
import subprocess
import sys
from pathlib import Path

import pytest
from sqlalchemy import create_engine
from sqlalchemy.orm import Session

from inku_server.persistence.saved_work_migration import migrate, plan
from inku_server.persistence.schema import Base, HistoryRow, PipelineHistoryLinkRow, VariationAuthorityRow


def _database(tmp_path, *, broken=False):
    fixture = Path(__file__).resolve().parents[2] / "persistence/fixtures/saved-context/upgrade-server-v3-imported.request.json"
    request = json.loads(fixture.read_text())
    facts, old = request["facts"], request["context"]
    path = tmp_path / "migration.sqlite"
    engine = create_engine(f"sqlite:///{path}")
    Base.metadata.create_all(engine)
    link, history, variation = facts["link"], facts["history"], facts["variation"]
    raw = json.dumps(old, ensure_ascii=False, separators=(",", ":")).encode()
    with Session(engine) as session, session.begin():
        session.add(HistoryRow(id="work", user_id="owner", at=1, input="work", score="{}", svg="",
                               **history))
        session.add(VariationAuthorityRow(owner_id="owner", variation_id=link["variation_id"],
            protocol_version="inku.variation-authority.v1", revision=variation["revision"], origin=variation["origin"],
            authority=variation["authority"], source=history["ddl"], document_json=variation["document_json"],
            ddl_digest=link["ddl_digest"], authority_digest="a" * 64, description="work", updated_at=1))
        session.add(PipelineHistoryLinkRow(owner_id="owner", history_id="work", **link,
            fork_context_bytes=raw, fork_context_digest="0" * 64 if broken else hashlib.sha256(raw).hexdigest()))
    engine.dispose()
    return sqlite3.connect(path), facts["render_defaults"]


def test_imported_context_rewrite_fills_and_acknowledges(tmp_path):
    connection, defaults = _database(tmp_path)
    with connection:
        report, writes = plan(connection, defaults)
        assert report["refused"] == {} and report["total"] == len(writes) == 1
        assert report["host_options"]["route"] == 1
        report = migrate(connection, defaults)
        context = json.loads(connection.execute("SELECT fork_context_bytes FROM pipeline_history_links").fetchone()[0])
        assert context["schema"] == "inku.saved-work-context.v1"
        assert connection.execute("SELECT revision FROM variation_authority_actions").fetchone()[0] == "1"
        with pytest.raises(ValueError, match="already_done"):
            migrate(connection, defaults)
    connection.close()


def test_refusal_rolls_back_all_writes(tmp_path):
    connection, defaults = _database(tmp_path, broken=True)
    with connection:
        report, _ = plan(connection, defaults)
        assert report["refused"] == {"digest_mismatch": 1}
        with pytest.raises(ValueError, match="migration_refused"):
            migrate(connection, defaults)
        assert connection.execute("SELECT count(*) FROM variation_authority_actions").fetchone()[0] == 0
        assert connection.execute("SELECT count(*) FROM app_settings").fetchone()[0] == 0
    connection.close()


def test_cutover_backup_and_recovery_status(tmp_path):
    connection, _ = _database(tmp_path)
    connection.close()
    database, backup = tmp_path / "migration.sqlite", tmp_path / "before.sqlite"
    script = Path(__file__).resolve().parents[1] / "scripts/migrate_saved_work_context.py"
    applied = subprocess.run([sys.executable, str(script), "apply", str(database), str(backup)],
                             capture_output=True, text=True)
    assert applied.returncode == 0, applied.stderr
    assert json.loads(applied.stdout)["refused"] == {}
    with sqlite3.connect(backup) as saved:
        old = json.loads(saved.execute("SELECT fork_context_bytes FROM pipeline_history_links").fetchone()[0])
        assert old["protocol_version"] == "inku.pipeline-history-fork-context.v3"
    checked = subprocess.run([sys.executable, str(script), "recover", str(database), str(backup)],
                             capture_output=True, text=True)
    assert checked.returncode == 0 and checked.stdout.strip() == "committed"
    repeated = subprocess.run([sys.executable, str(script), "apply", str(database), str(backup)],
                              capture_output=True, text=True)
    assert repeated.returncode != 0


@pytest.mark.parametrize("wild", [False, True])
def test_rehearsal_compares_three_works_on_a_copy(tmp_path, wild):
    baseline = os.environ.get("INKU_SAVED_WORK_BASELINE_CHECKOUT")
    if not baseline:
        pytest.skip("requires the pre-migration Server checkout")
    connection, _ = _database(tmp_path)
    path = tmp_path / "migration.sqlite"
    old = json.loads(connection.execute("SELECT fork_context_bytes FROM pipeline_history_links").fetchone()[0])
    old["host_options"].update(sketch="on", composition="off", canvas_aspect="square")
    raw = json.dumps(old, ensure_ascii=False, separators=(",", ":")).encode()
    connection.execute("UPDATE pipeline_history_links SET fork_context_bytes=?, fork_context_digest=?",
                       (raw, hashlib.sha256(raw).hexdigest()))
    fixture = Path(__file__).resolve().parents[2] / "persistence/fixtures/saved-context/import-mac-b409.request.json"
    history = json.loads(fixture.read_text())["history"]
    fields = {row[1] for row in connection.execute("PRAGMA table_info(history)")}
    updates = {k: v for k, v in history.items() if k in fields and k not in {"id", "user_id", "ddl", "at"}}
    updates["render_wild"] = int(wild)
    connection.execute("UPDATE history SET " + ", ".join(f"{k}=?" for k in updates), tuple(updates.values()))
    columns = [row[1] for row in connection.execute("PRAGMA table_info(history)")]
    for index in (2, 3):
        connection.execute("INSERT INTO history SELECT " + ", ".join("?" if k == "id" else "NULL" if k == "lineage_node_id" else k for k in columns)
                           + " FROM history WHERE id='work'", (f"work-{index}",))
        connection.execute("INSERT INTO pipeline_history_links SELECT owner_id, ?, variation_id, revision, ddl_digest, "
                           "fork_context_bytes, fork_context_digest FROM pipeline_history_links WHERE history_id='work'",
                           (f"work-{index}",))
    connection.commit()
    connection.close()
    from inku_server.persistence.schema import UserAccountRow
    engine = create_engine(f"sqlite:///{path}")
    with Session(engine) as session, session.begin():
        session.add(UserAccountRow(id="owner", username="owner", email="owner@example.test",
                                   password_hash="unused", role="user", at=1))
    engine.dispose()
    before = hashlib.sha256(path.read_bytes()).hexdigest()
    script = Path(__file__).resolve().parents[1] / "scripts/rehearse_saved_work_context.py"
    completed = subprocess.run([sys.executable, str(script), str(path), "--baseline-checkout", baseline,
                                "--work", "work", "--work", "work-2", "--work", "work-3"],
                               capture_output=True, text=True)
    assert completed.returncode in (0, 1), completed.stderr
    report = json.loads(completed.stdout)
    assert report["refused"] == {}
    assert set(report["comparisons"]) == {"work", "work-2", "work-3"}
    assert all(row["svg_sha256"] for row in report["comparisons"].values()), report["comparisons"]
    if wild:
        assert all(not row["selected_sha256"] and row["different_selected_fields"] == ["wild"]
                   for row in report["comparisons"].values())
    else:
        assert all(row["selected_sha256"] for row in report["comparisons"].values()), report["comparisons"]
    assert hashlib.sha256(path.read_bytes()).hexdigest() == before
