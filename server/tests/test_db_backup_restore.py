"""A restore writes only a verified copy of the same shape, and never without a safety copy."""

from __future__ import annotations

import sqlite3
from pathlib import Path

import pytest

from inku_server.persistence.backup import (
    BackupNotFoundError,
    BackupSchemaMismatchError,
    BackupService,
    SQLiteSnapshotError,
)


def test_restore_safety_backup_does_not_run_cleanup(tmp_path, monkeypatch):
    from inku_server import db
    service = _service(tmp_path, [1_700_000_000_000])
    backup = service.create_backup(manual=True)
    monkeypatch.setattr(db, "_backup_service", lambda: service)
    monkeypatch.setattr(db, "_cleanup_after_db_backup", lambda _backup: pytest.fail("cleanup during restore"))
    monkeypatch.setattr(db._history_search_index, "reconcile", lambda _connection: 0)
    # The safety copy must have a distinct timestamp.
    object.__setattr__(service, "now_ms", lambda: 1_700_000_002_000)
    result = db.restore_db_backup("manual", Path(backup["path"]).name)
    assert result["restored"] == Path(backup["path"]).name


def test_restore_rebuilds_invalidated_search_rows(tmp_path, monkeypatch):
    from sqlalchemy import create_engine
    from inku_server import db
    from inku_server.persistence import history_search_index
    from inku_server.persistence.schema import HistoryRow

    live = tmp_path / 'live.db'
    engine = create_engine(f'sqlite:///{live}')
    HistoryRow.__table__.create(engine)
    with engine.begin() as connection:
        history_search_index.install_schema(connection)
        connection.execute(HistoryRow.__table__.insert().values(id='one', user_id='owner', at=1,
                                                                input='Restored', score='{}', svg=''))
        assert history_search_index.stale_ids(connection) == ['one']
    clock = [1_700_000_000_000]
    service = BackupService(backup_dir=tmp_path / 'backups', dialect_name='sqlite', database_path=lambda: live,
                            now_ms=lambda: clock[0], read_setting=lambda _: None, write_setting=lambda *_: None)
    name = Path(service.create_backup(manual=True)['path']).name
    clock[0] += 2000
    monkeypatch.setattr(db, 'engine', engine)
    monkeypatch.setattr(db, '_backup_service', lambda: service)
    db.restore_db_backup('manual', name)
    with engine.connect() as connection:
        assert history_search_index.stale_ids(connection) == []
        assert 'restored' in connection.exec_driver_sql('SELECT text FROM history_search').scalar_one()
    engine.dispose()


def _service(tmp_path: Path, clock: list[int]) -> BackupService:
    live = tmp_path / "live.db"
    with sqlite3.connect(live) as connection:
        connection.execute("CREATE TABLE works (id TEXT PRIMARY KEY)")
        connection.execute("INSERT INTO works VALUES ('before')")
    settings: dict = {}
    return BackupService(
        backup_dir=tmp_path / "backups",
        dialect_name="sqlite",
        database_path=lambda: live,
        now_ms=lambda: clock[0],
        read_setting=settings.get,
        write_setting=lambda key, value: settings.__setitem__(key, value) or value,
    )


def _works(path: Path) -> list[str]:
    with sqlite3.connect(path) as connection:
        return [row[0] for row in connection.execute("SELECT id FROM works ORDER BY id")]


def test_restore_replaces_the_contents_after_saving_them(tmp_path):
    clock = [1_700_000_000_000]
    service = _service(tmp_path, clock)
    name = Path(service.create_backup(manual=True)["path"]).name
    with sqlite3.connect(service.database_path()) as connection:
        connection.execute("INSERT INTO works VALUES ('after')")
    clock[0] += 2000
    result = service.restore_backup("manual", name)
    assert _works(service.database_path()) == ["before"]
    assert _works(service.backup_dir / "manual" / result["safety_backup"]) == ["after", "before"]


def test_restore_refuses_another_shape_and_a_broken_copy_before_touching_anything(tmp_path):
    clock = [1_700_000_000_000]
    service = _service(tmp_path, clock)
    name = Path(service.create_backup(manual=True)["path"]).name
    with sqlite3.connect(service.backup_dir / "manual" / name) as connection:
        connection.execute("CREATE TABLE extra (id INTEGER)")
    with pytest.raises(BackupSchemaMismatchError):
        service.restore_backup("manual", name)
    (service.backup_dir / "manual" / name).write_bytes(b"not a database")
    with pytest.raises(SQLiteSnapshotError):
        service.restore_backup("manual", name)
    assert [p.name for p in (service.backup_dir / "manual").iterdir()] == [name]
    assert _works(service.database_path()) == ["before"]


@pytest.mark.parametrize(("kind", "name"), [
    ("manual", "../live.db"), ("manual", "inku-auto-20231114-221320.db"), ("other", "inku-other-20231114-221320.db"),
    ("manual", "inku-manual-20231114-221320.db"),
])
def test_only_a_listed_copy_can_be_named(tmp_path, kind, name):
    service = _service(tmp_path, [1_700_000_000_000])
    with pytest.raises(BackupNotFoundError):
        service.delete_backup(kind, name)
