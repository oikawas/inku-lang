"""Derived search rows follow transactions, raw writes and core's contract."""

import json
from pathlib import Path

import pytest
from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker

from inku_server.persistence import history_search_index as index
from inku_server.persistence.schema import HistoryRow


@pytest.fixture
def store(tmp_path):
    engine = create_engine(f"sqlite:///{tmp_path / 'index.db'}")
    HistoryRow.__table__.create(engine)
    with engine.begin() as connection:
        index.install_schema(connection)
    factory = sessionmaker(bind=engine)
    index.register_session_hooks(factory)
    yield engine, factory
    engine.dispose()


def _entry(connection):
    return connection.exec_driver_sql("SELECT id, rule_version, text FROM history_search WHERE history_id='a'").one()


def test_fixture_text_written_from_core(store):
    engine, factory = store
    path = Path(__file__).resolve().parents[2] / 'persistence/fixtures/library-search-cases.json'
    data = json.loads(path.read_text())
    with factory.begin() as session:
        for item in data['items']:
            session.add(HistoryRow(**item['history'], user_id='reader', at=1,
                                   note=item['annotation']['note'], score='{}', svg=''))
    with engine.connect() as connection:
        for item in data['items']:
            row = connection.exec_driver_sql('SELECT text, rule_version FROM history_search WHERE history_id=?',
                                             (item['history']['id'],)).one()
            assert row.text == item['text']
            assert row.rule_version == item['rule_version']


def test_save_update_invalidate_repair_and_upsert(store):
    engine, factory = store
    with factory.begin() as session:
        session.add(HistoryRow(id='a', user_id='u', at=1, input='Before', note='Old note', score='{}', svg=''))
    with factory.begin() as session:
        row = session.get(HistoryRow, 'a')
        row.input = 'After'
        row.note = 'New note'
    with engine.begin() as connection:
        before = _entry(connection)
        assert 'after' in before.text and 'new note' in before.text
        connection.exec_driver_sql('PRAGMA recursive_triggers=ON')
        connection.exec_driver_sql('CREATE TABLE observed_delete (n INTEGER)')
        connection.exec_driver_sql('CREATE TRIGGER detect_replace AFTER DELETE ON history_search BEGIN INSERT INTO observed_delete VALUES (1); END')
        index.sync_ids(connection, ['a'])
        assert _entry(connection).id == before.id
        assert connection.exec_driver_sql('SELECT count(*) FROM observed_delete').scalar_one() == 0
        connection.exec_driver_sql("UPDATE history SET note='Raw change' WHERE id='a'")
        assert connection.exec_driver_sql('SELECT count(*) FROM history_search').scalar_one() == 0
    with factory() as session:
        index.repair_before_search(session)
    with engine.begin() as connection:
        assert 'raw change' in _entry(connection).text
        connection.exec_driver_sql("UPDATE history_search SET rule_version='obsolete'")
        assert index.reconcile(connection) == 1
        assert _entry(connection).rule_version == index.search_contract()['rule_version']
        connection.exec_driver_sql("DELETE FROM history WHERE id='a'")
        assert connection.exec_driver_sql('SELECT count(*) FROM history_search').scalar_one() == 0


def test_reconcile_fails_when_core_fails(store, monkeypatch):
    engine, factory = store
    with factory.begin() as session:
        session.add(HistoryRow(id='a', user_id='u', at=1, input='x', score='{}', svg=''))
    with engine.begin() as connection:
        connection.exec_driver_sql('DELETE FROM history_search')
    def fail(_request):
        raise RuntimeError('core unavailable')
    monkeypatch.setattr(index, 'shipping_rule', fail)
    with pytest.raises(RuntimeError, match='core unavailable'), engine.begin() as connection:
        index.reconcile(connection)
    with engine.connect() as connection:
        assert connection.exec_driver_sql('SELECT count(*) FROM history_search').scalar_one() == 0
