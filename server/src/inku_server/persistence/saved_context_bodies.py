"""Storage-only saved context bodies; all transformations are done by core."""

from collections import defaultdict

from sqlalchemy import select, tuple_
from sqlalchemy.dialects.sqlite import insert

from ..saved_work import saved_work
from .schema import SavedContextBodyRefRow, SavedContextBodyRow


def compact(raw):
    answer = saved_work({"action": "compact", "bytes": raw})
    if answer.get("outcome") != "ok":
        raise ValueError(f"saved context compact refused: {answer.get('code')}")
    return answer


def write_bodies(connection, owner, history_id, bodies):
    for body in bodies:
        connection.execute(insert(SavedContextBodyRow).values(owner_id=owner, sha256=body["sha256"],
                           text=body["text"]).on_conflict_do_nothing())
        connection.execute(insert(SavedContextBodyRefRow).values(owner_id=owner, history_id=history_id,
                           sha256=body["sha256"]).on_conflict_do_nothing())


def bodies_for_links(connection, keys):
    """Fetch bodies of a page, including its ancestors, in one query."""
    result = defaultdict(list)
    if not keys:
        return result
    refs, bodies = SavedContextBodyRefRow.__table__, SavedContextBodyRow.__table__
    rows = connection.execute(select(refs.c.owner_id, refs.c.history_id, bodies.c.sha256, bodies.c.text)
        .select_from(refs.join(bodies, (refs.c.owner_id == bodies.c.owner_id) & (refs.c.sha256 == bodies.c.sha256)))
        .where(tuple_(refs.c.owner_id, refs.c.history_id).in_(keys)))
    for owner, history_id, sha256, text in rows:
        result[(owner, history_id)].append({"sha256": sha256, "text": text})
    return result


def prune_unreferenced(connection):
    from sqlalchemy import text
    connection.execute(text("DELETE FROM saved_context_bodies WHERE NOT EXISTS ("
        "SELECT 1 FROM saved_context_body_refs r WHERE r.owner_id=saved_context_bodies.owner_id "
        "AND r.sha256=saved_context_bodies.sha256)"))
