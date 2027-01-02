"""Direct ownership coverage for the default organisation-group seed."""

from __future__ import annotations

from inku_server import db
from inku_server.persistence import groups
from inku_server.persistence.schema import UserGroupRow


def test_db_default_user_group_seeder_forwards_the_argument(monkeypatch) -> None:
    calls = []

    class Delegate:
        def ensure(self, value):
            calls.append(value)
            return value

    monkeypatch.setattr(db, "_default_user_group_seeder", lambda: Delegate())
    marker = object()
    assert db._ensure_default_user_group(marker) is marker
    assert calls == [marker]


def test_default_seed_factory_receives_runtime_dependencies(monkeypatch) -> None:
    received = []

    class Recording:
        def __init__(self, *args):
            received.append(args)

    markers = [object(), object(), object()]
    monkeypatch.setattr(db._groups, "DefaultUserGroupSeeder", Recording)
    monkeypatch.setattr(db, "SessionLocal", markers[0])
    monkeypatch.setattr(db.uuid, "uuid4", markers[1])
    monkeypatch.setattr(db, "_now_ms", markers[2])
    db._default_user_group_seeder()
    assert received == [tuple(markers)]


class _Session:
    def __init__(self, existing=None):
        self.existing = existing
        self.added = []
        self.commits = 0
        self.flushes = 0

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        return None

    def query(self, row_type):
        assert row_type is UserGroupRow
        return self

    def first(self):
        return self.existing

    def add(self, row):
        self.added.append(row)

    def commit(self):
        self.commits += 1

    def flush(self):
        self.flushes += 1


def test_default_seed_preserves_existing_group_short_circuit() -> None:
    session = _Session(existing=object())
    groups.DefaultUserGroupSeeder(lambda: session, lambda: "id", lambda: 9).ensure(session)
    assert session.added == []
    assert (session.commits, session.flushes) == (0, 0)


def test_default_seed_preserves_exact_row_and_session_finish_behavior() -> None:
    owned = _Session()
    borrowed = _Session()
    ids = iter(["owned-id", "borrowed-id"])
    seeder = groups.DefaultUserGroupSeeder(lambda: owned, lambda: next(ids), lambda: 123)

    seeder.ensure()
    seeder.ensure(borrowed)

    assert [(row.id, row.name, row.at) for row in owned.added] == [
        ("owned-id", "default", 123)
    ]
    assert [(row.id, row.name, row.at) for row in borrowed.added] == [
        ("borrowed-id", "default", 123)
    ]
    assert (owned.commits, owned.flushes) == (1, 0)
    assert (borrowed.commits, borrowed.flushes) == (0, 1)
