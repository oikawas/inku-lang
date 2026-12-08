"""The library's model filter and the counts its choices come from (2026-12-08).

A work is listed for a model when its instruction step (stage1_model) or its
drawing step (stage2_model), without surrounding blank space, is one of the
values sent. `model_unrecorded` lists the works with neither recorded. Sent
together, a work that meets either is listed. Every listing path takes the
same filter: the plain list and its position, the lineage groups, their members
and their position, the description groups, their members and their position.
"""

from __future__ import annotations

import uuid

from fastapi.testclient import TestClient
from sqlalchemy import create_engine, text
from sqlalchemy.orm import sessionmaker

from inku_server import db
from inku_server.api import app
from inku_server.persistence import history_search_index, search
from inku_server.persistence.model_filter import ModelFilter
from inku_server.persistence.schema import HistoryRow


client = TestClient(app)
TEXT = "静かな湖に月が映る"


def _item(user_id: str, at: int, stage1: str | None, stage2: str | None, text: str = TEXT, **extra) -> dict:
    return {
        "id": str(uuid.uuid4()),
        "user_id": user_id,
        "at": at,
        "input": text,
        "source_text": text,
        "ddl": "背景を白で塗る。",
        "score": {"canvas": "square", "instructions": []},
        "svg": "<svg xmlns='http://www.w3.org/2000/svg'/>",
        "history_visibility": "normal",
        "stage1_model": stage1,
        "stage2_model": stage2,
        **extra,
    }


def _user(prefix: str) -> tuple[dict, dict[str, str], str, str]:
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"{prefix}-group-{suffix}")
    user = db.add_user(
        username=f"{prefix}-{suffix}",
        email=f"{prefix}-{suffix}@example.test",
        password="password-123",
        permission_groups=["users"],
        group_id=group["id"],
    )
    token = db.create_session(user["id"])
    return user, {"Authorization": f"Bearer {token}"}, token, group["id"]


def _cleanup(user: dict, token: str, group_id: str) -> None:
    db._history.HistoryOwnedDataPurgeWriter(db.SessionLocal, db._owner_actor, db._delete_acl_for_histories).delete_all(user["id"])
    db.delete_session(token)
    db.delete_user(user["id"])
    db.delete_user_group(group_id)


def _works(user_id: str) -> dict[str, dict]:
    """Five works in one lineage, all of one description, newest last."""
    root = db.add_item(_item(user_id, 1000, "openai:gpt-a", "openai:gpt-a"))
    parent = root["lineage_node_id"]

    def child(at: int, stage1, stage2) -> dict:
        return db.add_item(_item(user_id, at, stage1, stage2, lineage_parent_node_id=parent, derivation_kind="touch_change"))

    return {
        "root": root,                                  # gpt-a for both steps
        "split": child(2000, " gpt-a ", "claude-b"),   # the bare ref, padded, and another model
        "drawn": child(3000, None, "claude-b"),        # drawing step only
        "none": child(4000, None, None),               # no record
        "blank": child(5000, "  ", ""),                # blank counts as no record
    }


def _ids(response) -> list[str]:
    assert response.status_code == 200, response.text
    return [item["id"] for item in response.json()["items"]]


def test_the_plain_listing_and_its_position_take_the_model_filter():
    user, headers, token, group_id = _user("model-filter-list")
    try:
        works = _works(user["id"])

        def newest_first(*names):
            return [works[name]["id"] for name in sorted(names, key=lambda n: -works[n]["at"])]

        assert _ids(client.get("/api/history", params={"model": "claude-b"}, headers=headers)) == newest_first("split", "drawn")
        # Either step: the bare ref matches the split work's padded instruction step.
        assert _ids(client.get("/api/history", params={"model": "gpt-a"}, headers=headers)) == newest_first("split")
        # Several values are alternatives (one display name, several refs).
        assert _ids(client.get(
            "/api/history", params=[("model", "openai:gpt-a"), ("model", "gpt-a")], headers=headers,
        )) == newest_first("root", "split")
        assert _ids(client.get("/api/history", params={"model_unrecorded": "true"}, headers=headers)) == newest_first("none", "blank")
        # Both at once: a work that meets either.
        assert _ids(client.get(
            "/api/history", params={"model": "openai:gpt-a", "model_unrecorded": "true"}, headers=headers,
        )) == newest_first("root", "none", "blank")
        # A blank value narrows nothing; an unknown one finds nothing.
        assert len(_ids(client.get("/api/history", params={"model": "  "}, headers=headers))) == 5
        assert _ids(client.get("/api/history", params={"model": "nobody"}, headers=headers)) == []
        # With the marks: all of them, as the marks already combine.
        db.set_item_starred(user["id"], works["drawn"]["id"], True)
        assert _ids(client.get("/api/history", params={"model": "claude-b", "starred": "true"}, headers=headers)) == newest_first("drawn")
        # The search path keeps the filter.
        assert _ids(client.get("/api/history", params={"model": "claude-b", "q": "月が映る"}, headers=headers)) == newest_first("split", "drawn")
        # The position counts within the filtered listing.
        page = client.get(
            "/api/history",
            params={"model": "claude-b", "limit": 1, "anchor_id": works["split"]["id"]},
            headers=headers,
        ).json()
        assert page["offset"] == 1 and page["total"] == 2
        assert [item["id"] for item in page["items"]] == [works["split"]["id"]]
        assert db.item_position(user["id"], works["split"]["id"], model_filter=ModelFilter.of(["claude-b"])) == 1
        assert db.item_position(user["id"], works["root"]["id"], model_filter=ModelFilter.of(["claude-b"])) is None
    finally:
        _cleanup(user, token, group_id)


def test_the_groups_their_members_and_their_positions_take_the_model_filter():
    user, headers, token, group_id = _user("model-filter-groups")
    try:
        works = _works(user["id"])
        other = db.add_item(_item(user["id"], 9000, "gpt-a", None, text="別の記述で鳥が飛ぶ"))
        root_node = works["root"]["lineage_node_id"]

        lineage = client.get("/api/history/lineage-groups", params={"model": "claude-b"}, headers=headers).json()
        assert lineage["total"] == 1
        assert lineage["groups"][0]["item_count"] == 2
        assert lineage["groups"][0]["representative"]["id"] == works["drawn"]["id"]
        members = client.get(f"/api/history/lineage-groups/{root_node}/items", params={"model_unrecorded": "true"}, headers=headers)
        assert _ids(members) == [works["blank"]["id"], works["none"]["id"]]
        assert db.lineage_group_position(user["id"], other["id"], model_filter=ModelFilter.of(["gpt-a"])) == 0
        assert db.lineage_group_position(user["id"], works["split"]["id"], model_filter=ModelFilter.of(["gpt-a"])) == 1
        assert db.lineage_group_position(user["id"], works["drawn"]["id"], model_filter=ModelFilter.of(["gpt-a"])) is None
        anchored = client.get(
            "/api/history/lineage-groups", params={"model": "gpt-a", "anchor_id": works["split"]["id"], "limit": 1}, headers=headers,
        ).json()
        assert anchored["offset"] == 1

        described = client.get("/api/history/description-groups", params={"model": "gpt-a"}, headers=headers).json()
        assert described["total"] == 2
        assert [group["item_count"] for group in described["groups"]] == [1, 1]
        key = next(group["key"] for group in described["groups"] if group["representative"]["id"] == works["split"]["id"])
        group_members = client.get(
            f"/api/history/description-groups/{key}/items",
            params=[("model", "openai:gpt-a"), ("model", "gpt-a")], headers=headers,
        )
        assert _ids(group_members) == [works["split"]["id"], works["root"]["id"]]
        unrecorded = client.get(f"/api/history/description-groups/{key}/items", params={"model_unrecorded": "true"}, headers=headers)
        assert _ids(unrecorded) == [works["blank"]["id"], works["none"]["id"]]
        assert db.description_group_position(user["id"], works["split"]["id"], model_filter=ModelFilter.of(["gpt-a"])) == 1
        assert db.description_group_position(user["id"], works["drawn"]["id"], model_filter=ModelFilter.of(["gpt-a"])) is None
        anchored = client.get(
            "/api/history/description-groups", params={"model": "gpt-a", "anchor_id": works["split"]["id"], "limit": 1}, headers=headers,
        ).json()
        assert anchored["offset"] == 1
    finally:
        _cleanup(user, token, group_id)


def test_the_counts_cover_the_readable_live_works_whatever_the_marks():
    user, headers, token, group_id = _user("model-filter-counts")
    stranger, _stranger_headers, stranger_token, stranger_group = _user("model-filter-stranger")
    try:
        works = _works(user["id"])
        trashed = db.add_item(_item(user["id"], 6000, "claude-b", "trashed-only"))
        db.trash_items(user["id"], [trashed["id"]])
        db.add_item(_item(stranger["id"], 7000, "private-model", "private-model"))
        db.set_item_starred(user["id"], works["root"]["id"], True)

        response = client.get("/api/history/models", headers=headers)
        assert response.status_code == 200, response.text
        # gpt-a and openai:gpt-a stay apart: the Web joins them by display name.
        # The root names one model for both steps and counts once; the split
        # work counts once under each of its two models.
        assert response.json() == {
            "models": [
                {"model": "claude-b", "count": 2},
                {"model": "gpt-a", "count": 1},
                {"model": "openai:gpt-a", "count": 1},
            ],
            "unrecorded_count": 2,
        }
        assert client.get("/api/history/models").status_code == 401
    finally:
        _cleanup(stranger, stranger_token, stranger_group)
        _cleanup(user, token, group_id)


def test_a_filter_too_long_is_refused():
    user, headers, token, group_id = _user("model-filter-limits")
    try:
        assert client.get("/api/history", params={"model": "m" * 201}, headers=headers).status_code == 422
        assert client.get("/api/history", params=[("model", f"m{index}") for index in range(51)], headers=headers).status_code == 422
        assert client.get("/api/history", params=[("model", f"m{index}") for index in range(50)], headers=headers).status_code == 200
    finally:
        _cleanup(user, token, group_id)


def test_the_full_text_path_takes_the_same_filter(tmp_path) -> None:
    engine = create_engine(f"sqlite:///{tmp_path / 'model-filter.sqlite3'}")
    HistoryRow.__table__.create(engine)
    sessions = sessionmaker(bind=engine)
    with engine.begin() as connection:
        history_search_index.install_schema(connection)
    rows = [
        ("a", "openai:gpt-a", "openai:gpt-a"),
        ("b", " gpt-a\t", "claude-b"),
        ("c", None, "claude-b"),
        ("d", None, None),
        ("e", " ", ""),
    ]
    with sessions() as session:
        session.add_all([
            HistoryRow(id=work_id, user_id="reader", at=index + 1, input="quiet lake", score="{}", svg="<svg/>",
                       stage1_model=stage1, stage2_model=stage2)
            for index, (work_id, stage1, stage2) in enumerate(rows)
        ])
        session.commit()
    with engine.begin() as connection:
        connection.execute(text("CREATE VIRTUAL TABLE history_fts USING fts5(input, ddl, stage1_model, stage2_model, catalog_id, tokenize='trigram')"))
        connection.execute(text("INSERT INTO history_fts(rowid, input, ddl, stage1_model, stage2_model, catalog_id) SELECT rowid, input, ddl, stage1_model, stage2_model, catalog_id FROM history"))
    service = search.HistorySearchService(
        fts_enabled=True,
        dialect_name="sqlite",
        session_factory=sessions,
        actor_of=lambda user_id: {"id": user_id},
        readable_by=lambda actor, owner, history_id: owner == actor["id"],
        readable_sql=lambda actor, owner, history_id: (f"{owner} = :reader", {"reader": actor["id"]}),
        rows_to_dicts_with_lineage=lambda session, rows, actor: [{"id": row.id} for row in rows],
    )
    cases = (
        (ModelFilter.of(["claude-b"]), ["c", "b"]),
        (ModelFilter.of(["gpt-a", "openai:gpt-a"]), ["b", "a"]),
        (ModelFilter.of([], True), ["e", "d"]),
        (ModelFilter.of(["openai:gpt-a"], True), ["e", "d", "a"]),
    )
    try:
        for model_filter, expected in cases:
            with sessions() as session:
                items, total = service.list_items_with_fts(
                    session, {"id": "reader"}, 0, 10, False, "quiet", False, model_filter=model_filter,
                )
            assert [item["id"] for item in items] == expected, model_filter
            assert total == len(expected), model_filter
            # The ordinary path agrees.
            items, total = service.list_items("reader", model_filter=model_filter)
            assert [item["id"] for item in items] == expected, model_filter
    finally:
        engine.dispose()


def test_nothing_asked_is_no_filter():
    assert ModelFilter.of(None) is None
    assert ModelFilter.of(["", "  "]) is None
    assert ModelFilter.of([" a ", "a", "b"]) == ModelFilter(("a", "b"), False)
    assert ModelFilter.of([], True) == ModelFilter((), True)
