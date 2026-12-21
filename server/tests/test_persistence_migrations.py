"""Focused acceptance for the versioned SQLite startup boundary."""

from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import sqlite3
import subprocess
import sys
from pathlib import Path

import pytest
from sqlalchemy import create_engine, text
from sqlalchemy.exc import OperationalError

import inku_server.persistence.migrations as migrations
from inku_server.persistence import backup
from inku_server.persistence import legacy_v3_migrations as frozen_migrations
from inku_server.persistence import legacy_v3_schema as frozen_schema
from inku_server.persistence.backup import SQLiteSnapshotError, create_sqlite_snapshot
from inku_server.persistence.migrations import (
    ACCEPTED_LEGACY_STATES,
    MIGRATION_CHECKSUM,
    MIGRATION_NAME,
    MIGRATION_VERSION,
    MigrationStateError,
    ensure_current_schema,
    history_fts_state,
    schema_fingerprint,
)


_HISTORY_DDL = """
CREATE TABLE history (
    id TEXT PRIMARY KEY,
    input TEXT NOT NULL DEFAULT '',
    ddl TEXT,
    score TEXT NOT NULL DEFAULT '{}',
    svg TEXT NOT NULL DEFAULT '',
    stage1_model TEXT,
    stage2_model TEXT,
    trashed INTEGER NOT NULL DEFAULT 0,
    catalog_id TEXT,
    render_hash TEXT,
    render_canvas_aspect TEXT,
    note TEXT
)
"""
_REHEARSAL_SCRIPT = Path(__file__).parents[1] / "scripts" / "rehearse_persistence_migration.py"
_DEPLOY_README = Path(__file__).parents[2] / "deploy" / "README.md"
_V175_FINGERPRINT = "01f03f2602e5a98c8fa2129195e0243db1375054cfeedd28265260a0d6d27737"


def _create_v175_database(path: Path) -> None:
    fixture_path = Path(__file__).with_name("test_lineage_migration.py")
    spec = importlib.util.spec_from_file_location("i372_lineage_fixture", fixture_path)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load the existing v175 fixture")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module._create_v175_database(path)


def _engine(path: Path):
    return create_engine(f"sqlite:///{path}", future=True)


def _create_history_schema(connection, *, current=False, v7=False, v8=False, v12=False) -> None:
    connection.exec_driver_sql(_HISTORY_DDL)
    connection.exec_driver_sql("ALTER TABLE history ADD COLUMN source_text TEXT")
    connection.exec_driver_sql("ALTER TABLE history ADD COLUMN instruction_lang_requested VARCHAR")
    connection.exec_driver_sql("ALTER TABLE history ADD COLUMN instruction_lang_resolved VARCHAR")
    connection.exec_driver_sql("ALTER TABLE history ADD COLUMN ddl_source_origin TEXT")
    connection.exec_driver_sql("ALTER TABLE history ADD COLUMN image_provenance TEXT")
    connection.exec_driver_sql("ALTER TABLE history ADD COLUMN image_ddl TEXT")
    if current or v7 or v8:
        for name in migrations.DRAW_OPTIONS_HISTORY_COLUMNS:
            connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} VARCHAR")
    if current or v8:
        for name in migrations.TITLE_HISTORY_COLUMNS:
            connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} TEXT")
    if current or v12:
        for name in migrations.KOTEI_HISTORY_COLUMNS:
            connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} VARCHAR")
    if current:
        for name in migrations.RENDER_PLATFORM_HISTORY_COLUMNS:
            connection.exec_driver_sql(f"ALTER TABLE history ADD COLUMN {name} VARCHAR")
        for ddl in migrations.MODEL_INDEX_SQL:
            connection.exec_driver_sql(ddl)
        connection.exec_driver_sql("CREATE INDEX ix_history_instruction_lang_trashed ON history (instruction_lang_resolved, trashed)")


_MODEL_INDEX_KEYS = {
    "ix_history_stage1_model_value": [(-2, None), "trashed"],
    "ix_history_stage2_model_value": [(-2, None), "trashed"],
}


def test_v14_backfills_only_missing_instruction_languages_once(tmp_path):
    from inku_server.persistence.schema import Base

    path = tmp_path / 'language.db'
    engine = _engine(path)
    def run(create_schema=_no_op):
        return ensure_current_schema(engine=engine, database_path=path, create_schema=create_schema, seed_fresh=_no_op)

    assert run(Base.metadata.create_all).mode == 'fresh'
    samples = [
        ('explicit-ja', 'english', 'ja', None, 0, 'ja'),
        ('explicit-en', '日本語', 'en', None, 0, 'en'),
        ('auto-ja', '日本語', 'auto', None, 0, 'ja'),
        ('auto-en', 'blue sky', 'auto', None, 1, 'en'),
        ('null-en', 'blue sky', None, None, 0, 'en'),
        ('empty', '', None, None, 0, 'ja'),
        ('kept', '日本語', 'ja', 'en', 0, 'en'),
    ]
    with engine.begin() as connection:
        connection.exec_driver_sql('DROP INDEX ix_history_instruction_lang_trashed')
        connection.execute(text('UPDATE schema_migrations SET version=:v, name=:n, checksum=:c'),
                           {'v': migrations._V14_VERSION, 'n': migrations._V14_NAME, 'c': migrations._V14_CHECKSUM})
        for ident, source, requested, resolved, trashed, _ in samples:
            connection.exec_driver_sql(
                "INSERT INTO history (id, at, input, source_text, instruction_lang_requested, instruction_lang_resolved, trashed, score, svg, elapsed_ms, starred, for_revision, for_share, history_visibility) VALUES (?, 123, ?, ?, ?, ?, ?, '{}', '<svg/>', 0, 0, 0, 0, 'normal')",
                (ident, source, source, requested, resolved, trashed),
            )
        before = [dict(row._mapping) for row in connection.exec_driver_sql('SELECT * FROM history ORDER BY id')]
    assert run().mode == 'registered_upgrade'
    with engine.connect() as connection:
        after = [dict(row._mapping) for row in connection.exec_driver_sql('SELECT * FROM history ORDER BY id')]
        for row in before + after:
            row.pop('instruction_lang_resolved')
        assert after == before
        actual = dict(connection.exec_driver_sql('SELECT id, instruction_lang_resolved FROM history').all())
        assert actual == {ident: expected for ident, _, _, _, _, expected in samples}
        assert 'ix_history_instruction_lang_trashed' in str(connection.exec_driver_sql("EXPLAIN QUERY PLAN SELECT id FROM history WHERE instruction_lang_resolved='ja' AND trashed=0").all())
    assert run().mode == 'current'
    with engine.connect() as connection:
        assert dict(connection.exec_driver_sql('SELECT id, instruction_lang_resolved FROM history').all()) == actual
    engine.dispose()


def test_v14_with_missing_model_index_refuses_language_migration(tmp_path):
    from inku_server.persistence.schema import Base

    path = tmp_path / 'broken-v14.db'
    engine = _engine(path)
    def run(create_schema=_no_op):
        return ensure_current_schema(engine=engine, database_path=path, create_schema=create_schema, seed_fresh=_no_op)

    run(Base.metadata.create_all)
    with engine.begin() as connection:
        connection.exec_driver_sql('DROP INDEX ix_history_stage1_model_value')
        connection.exec_driver_sql('DROP INDEX ix_history_instruction_lang_trashed')
        connection.execute(text('UPDATE schema_migrations SET version=:v, name=:n, checksum=:c'),
                           {'v': migrations._V14_VERSION, 'n': migrations._V14_NAME, 'c': migrations._V14_CHECKSUM})
    with pytest.raises(migrations.MigrationExecutionError):
        run()
    with engine.connect() as connection:
        assert migrations._verify_registry(connection) == 'v14'
        assert not connection.exec_driver_sql('PRAGMA index_info("ix_history_instruction_lang_trashed")').all()
    engine.dispose()


def _model_index_keys(connection) -> dict:
    keys = {}
    for name in _MODEL_INDEX_KEYS:
        rows = [row for row in connection.execute(f'PRAGMA index_xinfo("{name}")') if row[5]]
        keys[name] = [(rows[0][1], rows[0][2]), rows[1][2]] if len(rows) == 2 else rows
    return keys


def _drop_model_indexes(connection) -> None:
    for name in _MODEL_INDEX_KEYS:
        connection.exec_driver_sql(f'DROP INDEX "{name}"')


def _no_op(_connection) -> None:
    return None


def _registry_row(engine) -> tuple[int, str, str]:
    with engine.connect() as connection:
        row = connection.exec_driver_sql(
            "SELECT version, name, checksum FROM schema_migrations"
        ).one()
    return int(row[0]), str(row[1]), str(row[2])


@pytest.mark.parametrize("with_indexes", [True, False])
def test_v8_startup_preserves_existing_schema_with_or_without_listing_indexes(tmp_path, with_indexes):
    from inku_server.persistence.schema import Base

    path = tmp_path / "v8.db"
    engine = _engine(path)
    indexes = {
        "history": {
            "ix_history_user_trashed_at",
            "ix_history_user_starred_trashed_at",
            "ix_history_user_for_revision_trashed_at",
            "ix_history_for_share_group",
            "ix_history_user_description_hash",
        },
        # 11-28 review D6: production's database was made without these two.
        "variation_authority": {"ix_variation_authority_parent"},
        "variation_authority_actions": {"ix_variation_authority_actions_variation"},
    }

    def start():
        return ensure_current_schema(engine=engine, database_path=path,
                                     create_schema=Base.metadata.create_all,
                                     seed_fresh=_no_op)

    assert start().mode == "fresh"
    with engine.begin() as connection:
        for table, names in indexes.items():
            present = {row[1] for row in connection.exec_driver_sql(f'PRAGMA index_list("{table}")')}
            assert names <= present
            if not with_indexes:
                for name in names:
                    connection.exec_driver_sql(f'DROP INDEX "{name}"')
        before = connection.exec_driver_sql(
            "SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name"
        ).all()
        registry = connection.exec_driver_sql("SELECT * FROM schema_migrations").all()
    assert _registry_row(engine)[0] == 15
    assert start().mode == "current"
    with engine.connect() as connection:
        assert connection.exec_driver_sql(
            "SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name"
        ).all() == before
        assert connection.exec_driver_sql("SELECT * FROM schema_migrations").all() == registry
    engine.dispose()


def test_a_v7_database_gains_the_work_title_and_keeps_its_works(tmp_path):
    path = tmp_path / "v7.db"
    engine = _engine(path)
    with engine.begin() as connection:
        _create_history_schema(connection, v7=True)
        connection.exec_driver_sql("ALTER TABLE history ADD COLUMN history_visibility TEXT NOT NULL DEFAULT 'normal'")
        connection.exec_driver_sql("INSERT INTO history(id, input, score, svg) VALUES ('kept', '灯台', '{}', '<svg/>')")
        connection.exec_driver_sql(migrations._REGISTRY_DDL)
        connection.execute(text("INSERT INTO schema_migrations VALUES (:version, :name, :checksum, 1)"),
                           {"version": migrations._V7_VERSION, "name": migrations._V7_NAME,
                            "checksum": migrations._V7_CHECKSUM})

    def run():
        return ensure_current_schema(engine=engine, database_path=path, create_schema=_no_op, seed_fresh=_no_op)

    outcome = run()
    assert outcome.mode == "registered_upgrade"
    assert outcome.snapshot is not None and outcome.snapshot.path.exists()
    assert run().mode == "current"
    with sqlite3.connect(path) as current:
        assert current.execute("SELECT input, title FROM history WHERE id='kept'").fetchone() == ("灯台", None)
        assert [row[0] for row in current.execute("SELECT version FROM schema_migrations ORDER BY version")] == [7, 8, 9, 10, 11, 12, 13, 14, 15]
    engine.dispose()


def test_a_v11_database_gains_the_process_words_and_keeps_its_works(tmp_path):
    """P9 (2026-12-06): registry v12 adds one nullable column and rewrites no row."""
    from inku_server.persistence.schema import Base

    path = tmp_path / "v11.db"
    engine = _engine(path)

    def run(create_schema=_no_op):
        return ensure_current_schema(engine=engine, database_path=path, create_schema=create_schema, seed_fresh=_no_op)

    assert run(Base.metadata.create_all).mode == "fresh"
    with engine.begin() as connection:
        # A v11 database: the same tables without the v12 and v13 columns, the v14 indexes and registry rows.
        _drop_model_indexes(connection)
        connection.exec_driver_sql("ALTER TABLE history DROP COLUMN kotei_requested")
        connection.exec_driver_sql("ALTER TABLE history DROP COLUMN render_platform")
        # A fresh v11 database recorded its own version alone.
        connection.execute(text("UPDATE schema_migrations SET version = :version, name = :name, checksum = :checksum"),
                           {"version": migrations._V11_VERSION, "name": migrations._V11_NAME,
                            "checksum": migrations._V11_CHECKSUM})
        connection.exec_driver_sql("INSERT INTO history(id, user_id, at, input, score, svg, elapsed_ms, starred, trashed, "
                                   "for_revision, for_share, history_visibility, composition_requested) "
                                   "VALUES ('kept', NULL, 1, '灯台', '{}', '<svg/>', 0, 0, 0, 0, 0, 'normal', '1')")
    with engine.connect() as connection:
        assert migrations._verify_registry(connection) == "v11"
    outcome = run()
    assert outcome.mode == "registered_upgrade"
    assert outcome.snapshot is not None and outcome.snapshot.path.exists()
    assert run().mode == "current"
    with sqlite3.connect(path) as current:
        assert current.execute("SELECT input, composition_requested, kotei_requested FROM history WHERE id='kept'"
                               ).fetchone() == ("灯台", "1", None)
        assert [row[0] for row in current.execute("SELECT version FROM schema_migrations ORDER BY version")][-5:] == [11, 12, 13, 14, 15]
        column = {row[1]: row for row in current.execute("PRAGMA table_info(history)")}["kotei_requested"]
        assert (column[2], column[3], column[4]) == ("VARCHAR", 0, None)
    engine.dispose()


def test_a_v12_database_gains_the_render_platform_and_fills_only_works_with_a_build(tmp_path):
    """2026-12-07: registry v13 adds render_platform and, once, names the
    Server on the works with a build number; no other value is touched."""
    from inku_server.persistence.schema import Base

    path = tmp_path / "v12.db"
    engine = _engine(path)

    def run(create_schema=_no_op):
        return ensure_current_schema(engine=engine, database_path=path, create_schema=create_schema, seed_fresh=_no_op)

    assert run(Base.metadata.create_all).mode == "fresh"
    with engine.begin() as connection:
        # A v12 database: the same tables without the v13 column, the v14 indexes and registry rows.
        _drop_model_indexes(connection)
        connection.exec_driver_sql("ALTER TABLE history DROP COLUMN render_platform")
        connection.execute(text("UPDATE schema_migrations SET version = :version, name = :name, checksum = :checksum"),
                           {"version": migrations._V12_VERSION, "name": migrations._V12_NAME,
                            "checksum": migrations._V12_CHECKSUM})
        for work_id, build in (("drawn", "1490"), ("drawn-older", "402"), ("imported", None), ("blank", "")):
            connection.execute(text("INSERT INTO history(id, user_id, at, input, score, svg, elapsed_ms, starred, trashed, "
                                    "for_revision, for_share, history_visibility, render_build_number, kotei_requested) "
                                    "VALUES (:id, NULL, 1, '灯台', '{}', '<svg/>', 0, 0, 0, 0, 0, 'normal', :build, '0')"),
                               {"id": work_id, "build": build})
    with engine.connect() as connection:
        assert migrations._verify_registry(connection) == "v12"
    outcome = run()
    assert outcome.mode == "registered_upgrade"
    assert outcome.render_platform_backfilled == 2
    assert outcome.snapshot is not None and outcome.snapshot.path.exists()
    with sqlite3.connect(path) as current:
        rows = dict(current.execute("SELECT id, render_platform FROM history").fetchall())
        assert rows == {"drawn": "server", "drawn-older": "server", "imported": None, "blank": None}
        assert current.execute("SELECT render_build_number, kotei_requested FROM history WHERE id='drawn'"
                               ).fetchone() == ("1490", "0")
        assert [row[0] for row in current.execute("SELECT version FROM schema_migrations ORDER BY version")][-4:] == [12, 13, 14, 15]
        column = {row[1]: row for row in current.execute("PRAGMA table_info(history)")}["render_platform"]
        assert (column[2], column[3], column[4]) == ("VARCHAR", 0, None)
        # A work imported after v13 with a build and no device stays without one.
        current.execute("INSERT INTO history(id, user_id, at, input, score, svg, elapsed_ms, starred, trashed, "
                        "for_revision, for_share, history_visibility, render_build_number) "
                        "VALUES ('later', NULL, 1, '灯台', '{}', '<svg/>', 0, 0, 0, 0, 0, 'normal', '77')")
    assert run().mode == "current"
    with sqlite3.connect(path) as current:
        assert current.execute("SELECT render_platform FROM history WHERE id='later'").fetchone() == (None,)
    engine.dispose()


def test_a_v13_database_gains_the_model_index_and_keeps_its_works(tmp_path):
    """2026-12-08: registry v14 adds the two indexes the library's model filter reads.
    No row and no column changes; a v13 device is not named again."""
    from inku_server.persistence.schema import Base

    path = tmp_path / "v13.db"
    engine = _engine(path)

    def run(create_schema=_no_op):
        return ensure_current_schema(engine=engine, database_path=path, create_schema=create_schema, seed_fresh=_no_op)

    assert run(Base.metadata.create_all).mode == "fresh"
    with sqlite3.connect(path) as fresh:
        # A new database holds the index from the schema itself.
        assert _model_index_keys(fresh) == _MODEL_INDEX_KEYS
    with engine.begin() as connection:
        # A v13 database: the same tables without the v14 indexes and registry row.
        _drop_model_indexes(connection)
        connection.execute(text("UPDATE schema_migrations SET version = :version, name = :name, checksum = :checksum"),
                           {"version": migrations._V13_VERSION, "name": migrations._V13_NAME,
                            "checksum": migrations._V13_CHECKSUM})
        connection.exec_driver_sql("INSERT INTO history(id, user_id, at, input, score, svg, elapsed_ms, starred, trashed, "
                                   "for_revision, for_share, history_visibility, render_build_number, render_platform, "
                                   "stage1_model, stage2_model) VALUES ('kept', NULL, 1, '灯台', '{}', '<svg/>', 0, 0, 0, "
                                   "0, 0, 'normal', '77', NULL, 'gpt-a', 'claude-b')")
    with engine.connect() as connection:
        assert migrations._verify_registry(connection) == "v13"
    outcome = run()
    assert outcome.mode == "registered_upgrade"
    assert outcome.render_platform_backfilled == 0
    assert outcome.snapshot is not None and outcome.snapshot.path.exists()
    assert "pre-v15" in outcome.snapshot.path.name
    assert run().mode == "current"
    with sqlite3.connect(path) as current:
        assert current.execute("SELECT render_platform, stage1_model, stage2_model FROM history WHERE id='kept'"
                               ).fetchone() == (None, "gpt-a", "claude-b")
        assert [row[0] for row in current.execute("SELECT version FROM schema_migrations ORDER BY version")][-3:] == [13, 14, 15]
        assert _model_index_keys(current) == _MODEL_INDEX_KEYS
        # The filter's own statement reads through them, by the same expression.
        plan = " ".join(row[3] for row in current.execute(
            "EXPLAIN QUERY PLAN SELECT count(*) FROM history WHERE trashed = 0 AND ("
            + migrations.model_value_sql("stage1_model") + " IN ('gpt-a') OR "
            + migrations.model_value_sql("stage2_model") + " IN ('gpt-a'))"))
        assert "ix_history_stage1_model_value" in plan and "ix_history_stage2_model_value" in plan
    # A start does not make the indexes: a current registry without them is refused.
    with engine.begin() as connection:
        _drop_model_indexes(connection)
    with pytest.raises(migrations.MigrationStateError, match="model index"):
        run()
    engine.dispose()


_OLDER_REGISTRIES = {
    "single_ddl": (migrations.SINGLE_DDL_VERSION, migrations.SINGLE_DDL_NAME, migrations.SINGLE_DDL_CHECKSUM),
    "image": (migrations.IMAGE_VERSION, migrations.IMAGE_NAME, migrations.IMAGE_CHECKSUM),
    "v6": (migrations._V6_VERSION, migrations._V6_NAME, migrations._V6_CHECKSUM),
    "v7": (migrations._V7_VERSION, migrations._V7_NAME, migrations._V7_CHECKSUM),
    "v8": (migrations._V8_VERSION, migrations._V8_NAME, migrations._V8_CHECKSUM),
    "v9": (migrations._V9_VERSION, migrations._V9_NAME, migrations._V9_CHECKSUM),
    "v10": (migrations._V10_VERSION, migrations._V10_NAME, migrations._V10_CHECKSUM),
    "v11": (migrations._V11_VERSION, migrations._V11_NAME, migrations._V11_CHECKSUM),
    "v12": (migrations._V12_VERSION, migrations._V12_NAME, migrations._V12_CHECKSUM),
    "v13": (migrations._V13_VERSION, migrations._V13_NAME, migrations._V13_CHECKSUM),
}


@pytest.mark.parametrize("state", list(_OLDER_REGISTRIES))
def test_every_registered_v4_to_v13_database_reaches_v14_with_the_model_indexes(tmp_path, state):
    """2026-12-08: the v14 indexes read `trashed`, a pre-registry column, so
    they are made after every registry step and from each older registry."""
    from inku_server.persistence.schema import Base

    path = tmp_path / f"{state}.db"
    engine = _engine(path)

    def run(create_schema=_no_op):
        return ensure_current_schema(engine=engine, database_path=path, create_schema=create_schema, seed_fresh=_no_op)

    assert run(Base.metadata.create_all).mode == "fresh"
    order = list(_OLDER_REGISTRIES)

    def older_than(name):
        return order.index(state) < order.index(name)

    with engine.begin() as connection:
        # Take away, newest first, what each registry step after `state` adds.
        _drop_model_indexes(connection)
        dropped = []
        if older_than("v13"):
            dropped += migrations.RENDER_PLATFORM_HISTORY_COLUMNS
        if older_than("v12"):
            dropped += migrations.KOTEI_HISTORY_COLUMNS
        if older_than("v11"):
            connection.exec_driver_sql("DROP TABLE saved_context_body_refs")
            connection.exec_driver_sql("DROP TABLE saved_context_bodies")
        if older_than("v9"):
            connection.exec_driver_sql("DROP TRIGGER history_search_invalidate_update")
            connection.exec_driver_sql("DROP TRIGGER history_search_invalidate_delete")
            connection.exec_driver_sql("DROP TABLE history_search")
        if older_than("v8"):
            dropped += migrations.TITLE_HISTORY_COLUMNS
        if older_than("v7"):
            dropped += migrations.DRAW_OPTIONS_HISTORY_COLUMNS
        if older_than("image"):
            dropped += migrations.IMAGE_HISTORY_COLUMNS
        for name in dropped:
            connection.exec_driver_sql(f"ALTER TABLE history DROP COLUMN {name}")
        version, name, checksum = _OLDER_REGISTRIES[state]
        connection.execute(text("UPDATE schema_migrations SET version = :version, name = :name, checksum = :checksum"),
                           {"version": version, "name": name, "checksum": checksum})
        connection.exec_driver_sql("INSERT INTO history(id, user_id, at, input, score, svg, elapsed_ms, starred, trashed, "
                                   "for_revision, for_share, history_visibility, stage1_model, stage2_model) "
                                   "VALUES ('kept', NULL, 1, '灯台', '{}', '<svg/>', 0, 0, 1, 0, 0, 'normal', "
                                   "'gpt-a', 'claude-b')")
    with engine.connect() as connection:
        assert migrations._verify_registry(connection) == state
    outcome = run()
    assert outcome.mode == "registered_upgrade" and "pre-v15" in outcome.snapshot.path.name
    assert run().mode == "current"
    with sqlite3.connect(path) as current:
        assert current.execute("SELECT input, trashed, stage1_model, stage2_model FROM history WHERE id='kept'"
                               ).fetchone() == ("灯台", 1, "gpt-a", "claude-b")
        assert [row[0] for row in current.execute("SELECT version FROM schema_migrations ORDER BY version")][-1] == 15
        assert _model_index_keys(current) == _MODEL_INDEX_KEYS
    engine.dispose()


def test_v8_to_v10_removes_fts_and_reconciles_or_rolls_back(tmp_path, monkeypatch):
    from inku_server.persistence import history_search_index

    path = tmp_path / 'v8.db'
    engine = _engine(path)
    with engine.begin() as connection:
        _create_history_schema(connection, v8=True)
        connection.exec_driver_sql("INSERT INTO history(id,input,score,svg) VALUES ('work','Hello','{}','')")
        connection.exec_driver_sql(migrations._REGISTRY_DDL)
        migrations._record_baseline(connection, migrations._V8_VERSION, migrations._V8_NAME, migrations._V8_CHECKSUM)
        assert migrations.install_history_fts(connection, rebuild=True)

    def run():
        return ensure_current_schema(engine=engine, database_path=path, create_schema=_no_op, seed_fresh=_no_op)

    original = history_search_index.shipping_rule
    def fail_text(request):
        if request['action'] == 'library_search_text':
            raise RuntimeError('cannot build search text')
        return original(request)
    monkeypatch.setattr(history_search_index, 'shipping_rule', fail_text)
    with pytest.raises(migrations.MigrationExecutionError):
        run()
    with engine.connect() as connection:
        assert connection.exec_driver_sql('SELECT max(version) FROM schema_migrations').scalar_one() == 8
        assert migrations.history_fts_state(connection) == 'complete'
        assert 'history_search' not in migrations._user_tables(connection)
    monkeypatch.setattr(history_search_index, 'shipping_rule', original)
    assert run().mode == 'registered_upgrade'
    with engine.begin() as connection:
        assert migrations.history_fts_state(connection) == 'absent'
        assert connection.exec_driver_sql('SELECT count(*) FROM history_search').scalar_one() == 1
        connection.exec_driver_sql('DELETE FROM history_search')
    monkeypatch.setattr(history_search_index, 'shipping_rule', fail_text)
    with pytest.raises(RuntimeError, match='cannot build search text'):
        run()
    monkeypatch.setattr(history_search_index, 'shipping_rule', original)
    assert run().mode == 'current'
    with engine.connect() as connection:
        assert history_search_index.stale_ids(connection) == []
    engine.dispose()


def _v5_with_intermediate_works(path: Path):
    engine = _engine(path)
    with engine.begin() as connection:
        _create_history_schema(connection)
        connection.exec_driver_sql("ALTER TABLE history ADD COLUMN history_visibility TEXT NOT NULL DEFAULT 'normal'")
        connection.exec_driver_sql("CREATE TABLE lineage_nodes (id TEXT PRIMARY KEY, state TEXT NOT NULL)")
        connection.exec_driver_sql("CREATE TABLE lineage_edges (id TEXT PRIMARY KEY, parent_id TEXT, child_id TEXT)")
        connection.exec_driver_sql("INSERT INTO history(id, input, score, svg, history_visibility) VALUES "
                                   "('old', 'preserved', '{}', '<svg/>', 'lineage_only'), "
                                   "('normal', 'child', '{}', '<svg/>', 'normal')")
        connection.exec_driver_sql("INSERT INTO lineage_nodes VALUES ('old-node', 'lineage_only'), "
                                   "('normal-node', 'active'), ('deleted-node', 'tombstone')")
        connection.exec_driver_sql("INSERT INTO lineage_edges VALUES ('edge', 'old-node', 'normal-node')")
        connection.exec_driver_sql(migrations._REGISTRY_DDL)
        connection.execute(text("INSERT INTO schema_migrations VALUES (:version, :name, :checksum, 1)"),
                           {"version": migrations.IMAGE_VERSION, "name": migrations.IMAGE_NAME,
                            "checksum": migrations.IMAGE_CHECKSUM})
    return engine


@pytest.mark.parametrize("fail", [False, True])
def test_v5_history_normalization_is_atomic_and_preserves_the_backup(tmp_path, monkeypatch, fail):
    path = tmp_path / "history.db"
    engine = _v5_with_intermediate_works(path)
    if fail:
        monkeypatch.setattr(migrations, "require_integrity", lambda _connection: (_ for _ in ()).throw(RuntimeError("injected")))
    def run():
        return ensure_current_schema(engine=engine, database_path=path, create_schema=_no_op,
                                     seed_fresh=_no_op)
    if fail:
        with pytest.raises(migrations.MigrationExecutionError) as error:
            run()
        snapshot = error.value.snapshot
    else:
        outcome = run()
        snapshot = outcome.snapshot
        assert (outcome.normalized_works, outcome.normalized_nodes) == (1, 1)
        assert run().mode == "current"
    with sqlite3.connect(snapshot.path) as original, sqlite3.connect(path) as current:
        assert original.execute("SELECT history_visibility FROM history WHERE id='old'").fetchone() == ("lineage_only",)
        assert current.execute("SELECT history_visibility FROM history WHERE id='old'").fetchone() == (("lineage_only" if fail else "normal"),)
        assert current.execute("SELECT state FROM lineage_nodes ORDER BY id").fetchall() == [
            ("tombstone",), ("active",), ("lineage_only" if fail else "active",)]
        assert current.execute("SELECT * FROM lineage_edges").fetchall() == [("edge", "old-node", "normal-node")]
        assert current.execute("SELECT input, score, svg FROM history WHERE id='old'").fetchone() == ("preserved", "{}", "<svg/>")
    engine.dispose()


def test_old_history_visibility_field_follows_the_models_extra_policy():
    from pydantic import ValidationError
    from inku_server.api_core.models import HistoryPostBody
    from inku_server.pipeline_product import RunOptions

    body = HistoryPostBody(input="test", score={"instructions": []}, at=1, history_visibility="lineage_only")
    assert "history_visibility" not in body.model_dump()
    with pytest.raises(ValidationError):
        RunOptions(history_visibility="lineage_only")


def test_fresh_database_records_baseline_and_second_start_skips_legacy(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    path = tmp_path / "fresh.db"
    engine = _engine(path)
    calls = {"create": 0, "seed": 0}

    def create_schema(connection) -> None:
        calls["create"] += 1
        _create_history_schema(connection, current=True)

    def seed(connection) -> None:
        calls["seed"] += 1
        connection.execute(
            text("INSERT INTO history(id, input, score, svg) VALUES ('fresh', '', '{}', '')")
        )

    first = ensure_current_schema(
        engine=engine,
        database_path=path,
        create_schema=create_schema,
        seed_fresh=seed,
    )
    monkeypatch.setattr(
        migrations,
        "require_integrity",
        lambda _connection: pytest.fail("current startup replayed the full integrity scan"),
    )
    second = ensure_current_schema(
        engine=engine,
        database_path=path,
        create_schema=create_schema,
        seed_fresh=seed,
    )

    assert first.mode == "fresh"
    assert second.mode == "current"
    assert calls == {"create": 1, "seed": 1}
    assert _registry_row(engine) == (
        MIGRATION_VERSION,
        MIGRATION_NAME,
        MIGRATION_CHECKSUM,
    )
    engine.dispose()


def test_frozen_v3_registered_v2_adds_provider_observations_without_touching_history(
    tmp_path: Path,
) -> None:
    path = tmp_path / "registered-v2.db"
    engine = _engine(path)
    candidate_tables = {
        "variation_authority",
        "variation_authority_actions",
        "pipeline_candidate_executions",
        "pipeline_history_links",
        "provider_observations",
    }
    legacy_tables = [
        table
        for table in frozen_schema.Base.metadata.sorted_tables
        if table.name != "provider_observations"
    ]
    with engine.begin() as connection:
        frozen_schema.Base.metadata.create_all(
            connection, tables=legacy_tables
        )
        connection.exec_driver_sql(migrations._REGISTRY_DDL)
        connection.execute(
            text(
                "INSERT INTO schema_migrations"
                "(version, name, checksum, applied_at) "
                "VALUES (:version, :name, :checksum, 1)"
            ),
            {
                "version": migrations._PREVIOUS_MIGRATION_VERSION,
                "name": migrations._PREVIOUS_MIGRATION_NAME,
                "checksum": migrations._PREVIOUS_MIGRATION_CHECKSUM,
            },
        )
        connection.execute(
            frozen_schema.HistoryRow.__table__.insert().values(
                id="legacy-work",
                at=1,
                input="original description",
                ddl="円を描く。",
                score='{"instructions":[]}',
                svg="<svg/>",
                elapsed_ms=0,
            )
        )

    outcome = frozen_migrations.ensure_current_schema(
        engine=engine,
        database_path=path,
        create_schema=lambda connection: (
            frozen_schema.Base.metadata.create_all(connection)
        ),
        seed_fresh=_no_op,
        apply_legacy=lambda _connection: pytest.fail(
            "registered v2 replayed pre-registry transforms"
        ),
    )

    assert outcome.mode == "registered_upgrade"
    assert outcome.snapshot is not None
    with engine.connect() as connection:
        tables = {
            str(row[0])
            for row in connection.exec_driver_sql(
                "SELECT name FROM sqlite_master WHERE type='table'"
            )
        }
        history = connection.exec_driver_sql(
            "SELECT input, ddl, score, svg FROM history WHERE id='legacy-work'"
        ).one()
        history_link_columns = {
            str(row[1])
            for row in connection.exec_driver_sql(
                "PRAGMA table_info(pipeline_history_links)"
            )
        }
    assert candidate_tables <= tables
    assert {"fork_context_bytes", "fork_context_digest"} <= history_link_columns
    assert history == (
        "original description",
        "円を描く。",
        '{"instructions":[]}',
        "<svg/>",
    )
    assert _registry_row(engine) == (
        frozen_migrations.MIGRATION_VERSION,
        frozen_migrations.MIGRATION_NAME,
        frozen_migrations.MIGRATION_CHECKSUM,
    )
    engine.dispose()


def test_release_compose_stage0_is_a_named_exact_legacy_state() -> None:
    assert ACCEPTED_LEGACY_STATES.get(
        (
            "00182358802ef2a7b522dfff3263eae850d676eb7fc90d10bd0c27d23275de6c",
            "complete",
        )
    ) == "release-compose-stage0"


def test_registry_checksum_mismatch_fails_closed(tmp_path: Path) -> None:
    path = tmp_path / "checksum.db"
    engine = _engine(path)
    ensure_current_schema(
        engine=engine,
        database_path=path,
        create_schema=lambda connection: _create_history_schema(connection, current=True),
        seed_fresh=_no_op,
    )
    with engine.begin() as connection:
        connection.exec_driver_sql("UPDATE schema_migrations SET checksum='wrong'")

    with pytest.raises(MigrationStateError, match="reviewed baseline"):
        ensure_current_schema(
            engine=engine,
            database_path=path,
            create_schema=_create_history_schema,
            seed_fresh=_no_op,
        )
    engine.dispose()


def test_unknown_legacy_schema_fails_before_snapshot_or_mutation(tmp_path: Path) -> None:
    path = tmp_path / "unknown.db"
    with sqlite3.connect(path) as connection:
        connection.execute("CREATE TABLE mystery (id TEXT PRIMARY KEY, value TEXT)")
        connection.execute("INSERT INTO mystery VALUES ('kept', 'unchanged')")
    before = hashlib.sha256(path.read_bytes()).hexdigest()
    engine = _engine(path)

    with pytest.raises(MigrationStateError, match="unrecognized pre-registry"):
        ensure_current_schema(
            engine=engine,
            database_path=path,
            create_schema=_no_op,
            seed_fresh=_no_op,
        )

    assert hashlib.sha256(path.read_bytes()).hexdigest() == before
    assert not (tmp_path / "migration-backups").exists()
    with sqlite3.connect(path) as connection:
        assert connection.execute("SELECT value FROM mystery").fetchone() == ("unchanged",)
        assert connection.execute(
            "SELECT count(*) FROM sqlite_master WHERE name='schema_migrations'"
        ).fetchone() == (0,)
    engine.dispose()


def test_frozen_legacy_failure_rolls_back_source_and_retains_verified_snapshot(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    path = tmp_path / "legacy.db"
    with sqlite3.connect(path) as connection:
        connection.executescript(_HISTORY_DDL)
        connection.execute(
            "INSERT INTO history(id, input, score, svg) VALUES (?, ?, ?, ?)",
            ("work-1", "original", '{"instructions":[]}', "<svg/>")
        )
    engine = _engine(path)
    with engine.connect() as connection:
        fingerprint = schema_fingerprint(connection)
    monkeypatch.setitem(frozen_migrations.ACCEPTED_LEGACY_STATES, (fingerprint, "absent"), "test-legacy")

    def fail_after_write(connection) -> None:
        connection.exec_driver_sql("UPDATE history SET input='mutated'")
        raise RuntimeError("injected migration failure")

    with pytest.raises(frozen_migrations.MigrationExecutionError) as failure:
        frozen_migrations.ensure_current_schema(
            engine=engine,
            database_path=path,
            create_schema=_no_op,
            seed_fresh=_no_op,
            apply_legacy=fail_after_write,
        )

    with sqlite3.connect(path) as connection:
        assert connection.execute("SELECT input FROM history").fetchone() == ("original",)
        assert connection.execute(
            "SELECT count(*) FROM sqlite_master WHERE name='schema_migrations'"
        ).fetchone() == (0,)
    snapshots = list((tmp_path / "migration-backups").glob("*.db"))
    assert len(snapshots) == 1
    assert failure.value.snapshot.path == snapshots[0]
    backup.verify_sqlite_snapshot(snapshots[0])
    engine.dispose()


def test_frozen_legacy_success_preserves_canonical_bytes_and_becomes_v3(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    path = tmp_path / "legacy-success.db"
    payload = ("work-1", "ink\x00text", '{"instructions":[{"n":1}]}', "<svg>墨</svg>")
    with sqlite3.connect(path) as connection:
        connection.executescript(_HISTORY_DDL)
        connection.execute(
            "INSERT INTO history(id, input, score, svg) VALUES (?, ?, ?, ?)",
            payload,
        )
    engine = _engine(path)
    with engine.connect() as connection:
        fingerprint = schema_fingerprint(connection)
    monkeypatch.setitem(frozen_migrations.ACCEPTED_LEGACY_STATES, (fingerprint, "absent"), "test-legacy")

    first = frozen_migrations.ensure_current_schema(
        engine=engine,
        database_path=path,
        create_schema=_no_op,
        seed_fresh=_no_op,
        apply_legacy=_no_op,
    )
    second = frozen_migrations.ensure_current_schema(
        engine=engine,
        database_path=path,
        create_schema=_no_op,
        seed_fresh=_no_op,
        apply_legacy=lambda _connection: pytest.fail("legacy migration replayed"),
    )

    assert first.mode == "legacy"
    assert first.fingerprint_name == "test-legacy"
    assert first.snapshot is not None
    assert second.mode == "current"
    with sqlite3.connect(path) as connection:
        assert connection.execute("SELECT id, input, score, svg FROM history").fetchone() == payload
    engine.dispose()


def test_partial_fts_state_fails_without_guessing_a_repair(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    path = tmp_path / "partial-fts.db"
    with sqlite3.connect(path) as connection:
        connection.executescript(_HISTORY_DDL)
        connection.executescript(
            """
            CREATE TABLE history_fts (value TEXT);
            CREATE TABLE history_fts_config (value TEXT);
            CREATE TABLE history_fts_data (value TEXT);
            CREATE TABLE history_fts_docsize (value TEXT);
            CREATE TABLE history_fts_idx (value TEXT);
            CREATE TRIGGER history_fts_ai AFTER INSERT ON history BEGIN SELECT 1; END;
            CREATE TRIGGER history_fts_ad AFTER DELETE ON history BEGIN SELECT 1; END;
            CREATE TRIGGER history_fts_au AFTER UPDATE ON history BEGIN SELECT 1; END;
            """
        )
    engine = _engine(path)
    with engine.connect() as connection:
        fingerprint = schema_fingerprint(connection)
        assert history_fts_state(connection) == "partial"
    monkeypatch.setitem(ACCEPTED_LEGACY_STATES, (fingerprint, "partial"), "must-not-run")

    with pytest.raises(MigrationStateError, match="internally inconsistent"):
        ensure_current_schema(
            engine=engine,
            database_path=path,
            create_schema=_no_op,
            seed_fresh=_no_op,
        )
    assert not (tmp_path / "migration-backups").exists()
    engine.dispose()


def test_history_fts_only_treats_the_missing_module_as_optional(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr(migrations, "history_fts_state", lambda _connection: "absent")

    class FailingConnection:
        def __init__(self, message: str) -> None:
            self.message = message

        def exec_driver_sql(self, statement: str) -> None:
            raise OperationalError(
                statement,
                (),
                sqlite3.OperationalError(self.message),
            )

    assert migrations.install_history_fts(
        FailingConnection("no such module: fts5"),
        rebuild=False,
    ) is False
    with pytest.raises(MigrationStateError, match="FTS table creation failed"):
        migrations.install_history_fts(
            FailingConnection("database is locked"),
            rebuild=False,
        )


def test_snapshot_failure_has_no_plain_file_fallback(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    source = tmp_path / "source.db"
    destination = tmp_path / "snapshot.db"
    with sqlite3.connect(source) as connection:
        connection.execute("CREATE TABLE kept (id INTEGER PRIMARY KEY, value TEXT)")
        connection.execute("INSERT INTO kept(value) VALUES ('canonical')")
    source_digest = hashlib.sha256(source.read_bytes()).hexdigest()
    real_connect = backup.sqlite3.connect

    def fail_destination(database, *args, **kwargs):
        if Path(database) == destination:
            raise sqlite3.OperationalError("injected destination failure")
        return real_connect(database, *args, **kwargs)

    monkeypatch.setattr(backup.sqlite3, "connect", fail_destination)
    with pytest.raises(SQLiteSnapshotError, match="Backup API failed"):
        create_sqlite_snapshot(source, destination)

    assert not destination.exists()
    assert hashlib.sha256(source.read_bytes()).hexdigest() == source_digest


def test_public_volume_backup_stops_sqlite_writers_while_archiving() -> None:
    instructions = _DEPLOY_README.read_text(encoding="utf-8")
    stop = instructions.index("docker compose stop api")
    archive = instructions.index("busybox tar czf")
    start = instructions.index("docker compose start api")

    assert stop < archive < start
    assert "Do not archive the volume while the API is running." in instructions


def test_rehearsal_cli_requires_marker_guarded_containment(tmp_path: Path) -> None:
    database = tmp_path / "candidate.db"
    _create_v175_database(database)
    env = os.environ.copy()
    env["PYTHONPATH"] = str(Path(__file__).parents[1] / "src")

    completed = subprocess.run(
        [
            sys.executable,
            str(_REHEARSAL_SCRIPT),
            "--run-root",
            str(tmp_path),
            "--database",
            database.name,
            "--expect-fingerprint",
            _V175_FINGERPRINT,
            "--expect-fts-state",
            "absent",
        ],
        check=False,
        capture_output=True,
        text=True,
        env=env,
    )

    assert completed.returncode == 1
    assert json.loads(completed.stdout) == {"error": "RuntimeError", "ok": False}
    with sqlite3.connect(database) as connection:
        assert connection.execute(
            "SELECT count(*) FROM sqlite_master WHERE name='schema_migrations'"
        ).fetchone() == (0,)


def test_legacy_rehearsal_cli_refuses_v4_source_without_mutating_the_copy(tmp_path: Path) -> None:
    database = tmp_path / "candidate.db"
    _create_v175_database(database)
    (tmp_path / ".inku-persistence-rehearsal").write_text(
        "I-372 isolated copy\n",
        encoding="utf-8",
    )
    env = os.environ.copy()
    env["PYTHONPATH"] = str(Path(__file__).parents[1] / "src")

    completed = subprocess.run(
        [
            sys.executable,
            str(_REHEARSAL_SCRIPT),
            "--run-root",
            str(tmp_path),
            "--database",
            database.name,
            "--expect-fingerprint",
            _V175_FINGERPRINT,
            "--expect-fts-state",
            "absent",
        ],
        check=False,
        capture_output=True,
        text=True,
        env=env,
    )

    result = json.loads(completed.stdout)
    assert completed.returncode == 1
    assert result == {"ok": False, "error": "RuntimeError"}
    with sqlite3.connect(database) as connection:
        assert connection.execute("SELECT ddl FROM history").fetchone() == ("円を置く。",)
        assert connection.execute("SELECT count(*) FROM sqlite_master WHERE name='schema_migrations'").fetchone() == (0,)
