"""`GET /api/history/{item_id}/onpu`: the Onpu (音譜) of a saved work (music-core S4).

The Server makes the Onpu with the shared core; it reads only the columns the
Onpu is made of, keeps the work's seed as it is (none is made for a work
without one, PLAN §10.1), bounds the input, and admits one Onpu per account
and four in all.
"""

from __future__ import annotations

import json
import threading
import uuid
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

from inku_server import db
from inku_server.api import app
from inku_server.api_core import onpu as onpu_module
from inku_server.pipeline_runtime import get_service

client = TestClient(app)

WORKS = Path(__file__).resolve().parents[2] / "core" / "crates" / "inku-onpu-compose" / "tests" / "fixtures" / "works"


def _fixture(name: str = "w01_black_pen_circles") -> dict:
    return json.loads((WORKS / f"{name}.json").read_text(encoding="utf-8"))


@pytest.fixture
def people():
    made = []

    def person(name: str = "onpu") -> tuple[dict, dict]:
        suffix = uuid.uuid4().hex[:8]
        group = db.add_user_group(f"{name}-{suffix}")
        user = db.add_user(username=f"{name}-{suffix}", email=f"{name}-{suffix}@example.test",
                           password="password-123", permission_groups=["users"], group_id=group["id"])
        token = db.create_session(user["id"])
        made.append((token, user, group))
        return {"Authorization": f"Bearer {token}"}, user

    yield person
    for token, user, group in made:
        db.delete_session(token)
        db.delete_user(user["id"], cascade=True)
        db.delete_user_group(group["id"])


def _work(user: dict, *, render_seed: int | None = 9007199254740993, name: str = "w01_black_pen_circles",
          score: object = None, ddl: str | None = None) -> str:
    fixture = _fixture(name)
    item = {
        "id": str(uuid.uuid4()), "user_id": user["id"], "at": 1, "input": "onpu",
        "ddl": fixture["ddl"] if ddl is None else ddl,
        "score": fixture["request"]["score"] if score is None else score,
        "svg": "<svg/>", "catalog_id": "default", "instruction_lang_resolved": fixture["language"],
        "render_canvas_aspect_id": fixture["request"]["options"]["canvas_aspect_id"],
    }
    if render_seed is not None:
        item["render_seed"] = str(render_seed)
    return db.add_item(item)["id"]


def _onpu(headers: dict, item_id: str):
    return client.get(f"/api/history/{item_id}/onpu", headers=headers)


def test_a_work_answers_its_onpu_the_same_every_time_and_is_not_cached(people):
    headers, user = people()
    item_id = _work(user)
    first = _onpu(headers, item_id)
    assert first.status_code == 200, first.text
    assert first.headers["cache-control"] == "no-store"
    assert first.headers["content-type"].startswith("application/json")
    onpu = first.json()
    assert onpu["schema"] == "inku.onpu.v1"
    assert onpu["provenance"]["score_digest"]
    assert _onpu(headers, item_id).content == first.content


def test_a_work_without_a_seed_is_given_none(people):
    import inku_render

    headers, user = people()
    unseeded = _work(user, render_seed=None)
    answer = _onpu(headers, unseeded)
    assert answer.status_code == 200, answer.text
    # A seed made for the work would differ from call to call.
    assert _onpu(headers, unseeded).content == answer.content
    # The Onpu's seed is the one of no performance seed, not of the fixture's.
    fixture = _fixture()
    fixture["request"]["options"]["render_seed"] = None
    no_seed = json.loads(inku_render.onpu_from_work(json.dumps(fixture).encode()))
    seeded = _onpu(headers, _work(user)).json()
    assert answer.json()["seed"] == no_seed["seed"] != seeded["seed"]
    assert db.get_items(user["id"], [unseeded])[0].get("render_seed") is None


def test_only_a_reader_of_the_work_gets_its_onpu(people):
    headers, user = people("owner")
    other_headers, _ = people("other")
    item_id = _work(user)
    assert _onpu(other_headers, item_id).status_code == 404
    assert _onpu(headers, str(uuid.uuid4())).status_code == 404
    db.trash_items(user["id"], [item_id])
    assert _onpu(headers, item_id).status_code == 404


def test_a_work_no_onpu_can_be_made_of_answers_422(people, monkeypatch):
    headers, user = people()
    unreadable = _work(user, score={"version": "0.10.0", "instructions": "three circles"})
    answer = _onpu(headers, unreadable)
    assert answer.status_code == 422, answer.text
    assert answer.json()["detail"] == {"code": "onpu_unavailable", "reason": "score_unreadable"}
    assert answer.headers["cache-control"] == "no-store"

    # Past the bounds, refused before anything is parsed.
    long_ddl = _work(user, ddl="円。" * (onpu_module.ONPU_MAX_DDL_CHARACTERS // 2 + 1))
    assert _onpu(headers, long_ddl).json()["detail"]["reason"] == "input_budget_exceeded"
    monkeypatch.setattr(onpu_module, "ONPU_MAX_SCORE_BYTES", 100)
    assert _onpu(headers, _work(user)).json()["detail"]["reason"] == "input_budget_exceeded"


def test_only_the_columns_of_the_onpu_are_read(people, monkeypatch):
    headers, user = people()
    item_id = _work(user)
    asked = []
    read = db.readable_history_fields

    def fields(user_id, item, names):
        asked.append(names)
        return read(user_id, item, names)

    def refuse(*_args, **_kwargs):
        raise AssertionError("the whole work was read")

    monkeypatch.setattr(db, "readable_history_fields", fields)
    monkeypatch.setattr(db, "get_items", refuse)
    from inku_server.persistence.variation_authority import VariationAuthorityStore
    monkeypatch.setattr(VariationAuthorityStore, "read_linked_history", refuse)
    monkeypatch.setattr(VariationAuthorityStore, "read_legacy_history", refuse)
    assert _onpu(headers, item_id).status_code == 200
    assert asked == [onpu_module.ONPU_COLUMNS] and "svg" not in asked[0]


def test_one_onpu_per_account_and_four_in_all_held_until_each_is_made(people, monkeypatch):
    service = get_service()
    make = service.onpu_for
    release = threading.Event()
    entered = threading.Semaphore(0)

    def slow(owner, work, linked):
        entered.release()
        release.wait(30)
        return make(owner, work, linked)

    monkeypatch.setattr(service, "onpu_for", slow)
    accounts = [people(f"busy{n}") for n in range(5)]
    works = [_work(user) for _, user in accounts]
    answers: dict[int, object] = {}

    def ask(n: int) -> None:
        # The core is not stopped by its caller leaving: the slot is the
        # route's until the Onpu is made, whatever became of the request.
        answers[n] = _onpu(accounts[n][0], works[n])

    threads = [threading.Thread(target=ask, args=(n,)) for n in range(4)]
    try:
        for thread in threads:
            thread.start()
        for _ in threads:
            assert entered.acquire(timeout=30)
        assert onpu_module.onpu_admission.active == 4
        again = _onpu(accounts[0][0], works[0])
        assert again.status_code == 429, again.text
        assert again.json()["detail"]["code"] == "onpu_busy"
        assert again.headers["retry-after"] == "1" and again.headers["cache-control"] == "no-store"
        fifth = _onpu(accounts[4][0], works[4])
        assert fifth.status_code == 429
    finally:
        release.set()
        for thread in threads:
            thread.join(30)
    assert [answers[n].status_code for n in range(4)] == [200] * 4
    assert onpu_module.onpu_admission.active == 0
    assert _onpu(accounts[4][0], works[4]).status_code == 200


def test_the_admission_counts_each_account_and_the_whole():
    admission = onpu_module.OnpuAdmission(1, 2)
    assert admission.try_enter("a") and not admission.try_enter("a")
    assert admission.try_enter("b") and not admission.try_enter("c")
    admission.leave("a")
    assert admission.try_enter("c") and admission.active == 2
    admission.leave("b")
    admission.leave("c")
    assert admission.active == 0 and admission.try_enter("a")
