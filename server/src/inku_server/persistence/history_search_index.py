"""Maintain the derived, versioned search text without reading artwork blobs."""

from __future__ import annotations

from functools import lru_cache

from sqlalchemy import event, inspect, select, text

from .schema import HistoryRow
from ..saved_work import shipping_rule


@lru_cache(maxsize=1)
def search_contract() -> dict:
    plan = shipping_rule({"action": "library_search_plan", "query": ""})
    if not isinstance(plan.get("rule_version"), str) or not isinstance(plan.get("fields"), list):
        raise RuntimeError("library search contract is incomplete")
    return plan


def _source_columns() -> dict[tuple[str, str], object]:
    columns = {}
    for field in search_contract()["fields"]:
        record = field["record"]
        for key in field["keys"]:
            if record == "history":
                column = HistoryRow.__table__.columns.get(key)
            elif record == "annotation" and key == "note":
                column = HistoryRow.note
            else:
                raise RuntimeError(f"unsupported library search record/key: {record}/{key}")
            if column is None:
                raise RuntimeError(f"library search column is missing: {record}/{key}")
            columns[(record, key)] = column
    return columns


def _update_trigger_sql() -> str:
    columns = _source_columns()
    changed_columns = sorted({column.key for column in columns.values()})
    if not all(name.replace("_", "").isalnum() for name in changed_columns):
        raise RuntimeError("invalid search source column")
    watched = ", ".join(f'"{name}"' for name in changed_columns)
    return f"CREATE TRIGGER history_search_invalidate_update AFTER UPDATE OF {watched} ON history BEGIN DELETE FROM history_search WHERE history_id = old.id; END"


def refresh_update_trigger(connection) -> None:
    expected = _update_trigger_sql()
    existing = connection.exec_driver_sql("SELECT sql FROM sqlite_master WHERE type='trigger' AND name='history_search_invalidate_update'").scalar_one_or_none()
    if existing != expected:
        connection.exec_driver_sql("DROP TRIGGER IF EXISTS history_search_invalidate_update")
        connection.exec_driver_sql(expected)


def install_schema(connection) -> None:
    connection.exec_driver_sql("CREATE TABLE history_search (id INTEGER PRIMARY KEY, history_id TEXT NOT NULL UNIQUE, rule_version TEXT NOT NULL, text TEXT NOT NULL)")
    refresh_update_trigger(connection)
    connection.exec_driver_sql("CREATE TRIGGER history_search_invalidate_delete AFTER DELETE ON history BEGIN DELETE FROM history_search WHERE history_id = old.id; END")


def stale_ids(connection) -> list[str]:
    version = search_contract()["rule_version"]
    return list(connection.execute(text(
        "SELECT h.id FROM history h LEFT JOIN history_search s ON s.history_id=h.id "
        "WHERE s.history_id IS NULL OR s.rule_version != :version ORDER BY h.id"
    ), {"version": version}).scalars())


def sync_ids(connection, ids: list[str]) -> int:
    """Read only contract columns in small batches and upsert the core's text."""
    source = _source_columns()
    select_columns = [HistoryRow.id.label("_search_id")]
    select_columns.extend(column.label(f"source_{index}") for index, column in enumerate(source.values()))
    version = search_contract()["rule_version"]
    count = 0
    for start in range(0, len(ids), 128):
        rows = connection.execute(select(*select_columns).where(HistoryRow.id.in_(ids[start:start + 128]))).mappings()
        updates = []
        for row in rows:
            records: dict[str, dict] = {"history": {}, "annotation": {}}
            for index, (record, key) in enumerate(source):
                records[record][key] = row[f"source_{index}"]
            answer = shipping_rule({"action": "library_search_text", **records})
            if answer.get("rule_version") != version or not isinstance(answer.get("text"), str):
                raise RuntimeError("library search text version mismatch")
            updates.append({"history_id": row["_search_id"], "rule_version": version, "text": answer["text"]})
        if updates:
            connection.execute(text("INSERT INTO history_search(history_id,rule_version,text) VALUES (:history_id,:rule_version,:text) "
                                    "ON CONFLICT(history_id) DO UPDATE SET rule_version=excluded.rule_version,text=excluded.text"), updates)
            count += len(updates)
    return count


def reconcile(connection) -> int:
    ids = stale_ids(connection)
    written = sync_ids(connection, ids)
    if stale_ids(connection):
        raise RuntimeError("library search index remains incomplete")
    return written


def repair_before_search(session) -> None:
    """Repair raw-SQL invalidations before a search can omit those works."""
    if reconcile(session.connection()):
        session.commit()


def register_session_hooks(session_factory) -> None:
    @event.listens_for(session_factory, "after_flush")
    def update_search_after_flush(session, _flush_context):
        names = {column.key for column in _source_columns().values()}
        changed = []
        for row in session.new.union(session.dirty):
            if not isinstance(row, HistoryRow):
                continue
            state = inspect(row)
            if row in session.new or any(state.attrs[name].history.has_changes() for name in names):
                changed.append(row.id)
        if changed:
            sync_ids(session.connection(), list(dict.fromkeys(changed)))
