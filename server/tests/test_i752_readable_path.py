"""R keeps the previous readable set through each history consumer."""

import uuid

from sqlalchemy import or_, select, true
from sqlalchemy.orm import aliased
from sqlalchemy.dialects import sqlite

from inku_server import db
from inku_server.persistence import access
from inku_server.persistence.schema import HistoryAclRow, HistoryRow, LineageNodeRow


def old_readable(actor, owner_column, acl_history_id=None):
    if access.has_permission_group(actor, "admins"):
        return true()
    if access.has_permission_group(actor, "leaders") and actor.get("group_id"):
        scope = or_(owner_column == actor["id"], owner_column.in_(access._same_org_group(actor)))
    else:
        scope = owner_column == actor["id"]
    if acl_history_id is None:
        return scope
    ways = [scope, acl_history_id.in_(access._acl_grants(actor, access.ACL_PERMISSIONS))]
    if actor.get("group_id"):
        ways.append(acl_history_id.in_(access._shared_with_group(actor)))
    return or_(*ways)


def sql(expression, column=HistoryRow.id):
    return " ".join(str(select(column).where(expression).compile(
        dialect=sqlite.dialect(), compile_kwargs={"literal_binds": True})).split())


def test_history_shape_and_exact_unaliased_dispatch():
    actor = {"id": "me", "group_id": "circle", "permission_groups": ["leaders"]}
    statement = sql(access._readable_by(actor, HistoryRow.user_id, HistoryRow.id))
    assert "history.rowid IN (SELECT own_p.rowid" in statement
    assert "history.rowid IN (SELECT org_p.rowid" in statement
    assert "JOIN history AS org_p ON org_p.user_id = user_accounts.id" in statement
    assert "history.user_id =" not in statement and "history.user_id IN" not in statement
    node = sql(access._readable_by(actor, LineageNodeRow.user_id, LineageNodeRow.history_id), LineageNodeRow.id)
    assert node == sql(old_readable(actor, LineageNodeRow.user_id, LineageNodeRow.history_id), LineageNodeRow.id)
    assert sql(access._readable_by(actor, HistoryRow.user_id)) == sql(old_readable(actor, HistoryRow.user_id))
    alias = aliased(HistoryRow)
    assert sql(access._readable_by(actor, alias.user_id, alias.id), alias.id) == sql(
        old_readable(actor, alias.user_id, alias.id), alias.id)
    assert "rowid" not in sql(access._readable_by(actor, alias.user_id, alias.id), alias.id)


def test_old_and_new_predicates_agree_on_edge_cases_and_consumers(monkeypatch):
    db.init_db()
    tag = uuid.uuid4().hex[:10]
    group = db.add_user_group("i752-a-" + tag)["id"]
    other_group = db.add_user_group("i752-b-" + tag)["id"]
    def user(label, gid):
        return db.add_user(username=f"i752-{label}-{tag}", email=f"{label}-{tag}@example.test",
                           password="password-123", permission_groups=["users"], group_id=gid)["id"]
    me, member, outsider = user("me", group), user("member", group), user("outside", other_group)
    names = ("mine", "member", "outside", "orphan", "user_read", "user_write", "group_read",
             "group_write", "other_acl", "share_group", "share_other", "share_bit", "share_destination", "trash")
    works = {}
    for i, name in enumerate(names):
        owner = me if name == "mine" else member if name == "member" else outsider
        works[name] = db.add_item({"id": str(uuid.uuid4()), "user_id": owner, "at": 1000 + i,
            "input": "i752 " + name, "source_text": "i752 " + name, "ddl": "背景を白で埋める。",
            "score": {"canvas": "square", "instructions": []}, "svg": "<svg/>", "history_visibility": "normal"})
    with db.SessionLocal.begin() as session:
        session.get(HistoryRow, works["orphan"]["id"]).user_id = None
        for name, share, destination in (("share_group", True, group), ("share_other", True, other_group),
                                         ("share_bit", True, None), ("share_destination", False, group)):
            row = session.get(HistoryRow, works[name]["id"])
            row.for_share, row.share_group_id = share, destination
        session.get(HistoryRow, works["trash"]["id"]).trashed = True
        for name, kind, subject, permission in (
            ("user_read", "user", me, "read"), ("user_write", "user", me, "write"),
            ("group_read", "org_group", group, "read"), ("group_write", "org_group", group, "write"),
            ("other_acl", "user", member, "read")):
            session.add(HistoryAclRow(id=str(uuid.uuid4()), history_id=works[name]["id"],
                subject_type=kind, subject_id=subject, permission=permission, at=1))
    actors = [
        {"id": me, "group_id": group, "permission_groups": ["admins"]},
        {"id": me, "group_id": group, "permission_groups": ["leaders"]},
        {"id": me, "group_id": None, "permission_groups": ["leaders"]},
        {"id": me, "group_id": group, "permission_groups": ["users"]},
        {"id": me, "group_id": None, "permission_groups": ["users"]},
    ]
    ids = [works[name]["id"] for name in names]
    candidate = access._readable_by
    for actor in actors:
        monkeypatch.setattr(db, "_actor_of", lambda _id, a=actor: a)
        answers = []
        for predicate in (old_readable, candidate):
            monkeypatch.setattr(access, "_readable_by", predicate)
            with db.SessionLocal() as session:
                visible = {r[0] for r in session.execute(select(HistoryRow.id).where(
                    predicate(actor, HistoryRow.user_id, HistoryRow.id), HistoryRow.id.in_(ids)))}
            def listing(trashed):
                return [x["id"] for x in db.list_items(me, 0, 100, trashed=trashed, include_svg=False)[0]]

            def groups(fn):
                result = fn(me, 0, 100, include_svg=False)
                return [(g["representative"]["id"], g["item_count"]) for g in result[0]], result[1]
            graph = db.get_lineage(me, works["mine"]["lineage_node_id"], include_svg=False)
            answers.append((visible, listing(False), listing(True), db.list_state(me),
                [db.item_position(me, x) for x in ids], [db.can_read_history_item(me, x) for x in ids],
                [x["id"] for x in db.get_items(me, ids)],
                [db.readable_history_fields(me, x, ("render_hash",)) for x in ids],
                groups(db.list_lineage_groups), groups(db.list_description_groups), graph))
        assert answers[0] == answers[1], actor
        assert works["mine"]["id"] in answers[1][0]
        if "admins" in actor["permission_groups"]:
            assert works["orphan"]["id"] in answers[1][0]
        if actor["permission_groups"] == ["users"] and actor["group_id"] is None:
            assert works["user_read"]["id"] in answers[1][0]
            assert works["group_read"]["id"] not in answers[1][0]
            assert works["share_group"]["id"] not in answers[1][0]
        if actor["permission_groups"] == ["users"] and actor["group_id"]:
            assert works["group_write"]["id"] in answers[1][0]
            assert works["share_group"]["id"] in answers[1][0]
            assert works["share_bit"]["id"] not in answers[1][0]
            assert works["share_destination"]["id"] not in answers[1][0]
    monkeypatch.setattr(access, "_readable_by", candidate)
