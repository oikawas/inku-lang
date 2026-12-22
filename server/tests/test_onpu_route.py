"""`GET /api/history/{item_id}/onpu`: the Onpu (音譜) of a saved work (music-core S4).

The Server makes the Onpu with the shared core; it reads only the columns the
Onpu is made of, keeps the work's seed as it is (none is made for a work
without one, PLAN §10.1), bounds the input, and admits one Onpu per account
and four in all.
"""

from __future__ import annotations

import hashlib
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


def test_a_linked_work_gives_its_saved_macros_for_the_chunks(people, monkeypatch):
    """A linked work's Onpu compiles its DDL again with the Macro definitions
    and locks of its saved context (the one the redraw reads), so the chunks
    of its title lines are read even where a Macro wrote the instructions
    (music-core S2d). Without them the Macro cannot be expanded and the
    chunks are not used."""
    from inku_server.api_core import common
    from inku_server import pipeline_product
    from inku_server.color_catalogs import render_color_map_for_catalog
    from inku_server.limits import DEFAULT_LIMITS, limits_as_dict
    from inku_server.persistence.variation_authority import VariationAuthorityStore
    from inku_server.pipeline_candidate import CandidateExecution, PipelineBinding
    from inku_server.pipeline_defaults import default_manifest
    from inku_server.pipeline_product import ProductPipelineEffects

    headers, user = people("linked")
    binding = PipelineBinding()
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    source = "「葉」\n｛青葉｝。\n「円」\n黒い円を三つ並べる。"
    with monkeypatch.context() as preparation:
        preparation.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
        config, context = effects.prepare(user["id"], "direct_ddl", source,
                                          {"instruction_lang": "ja", "catalog_id": "default", "render_seed": 0}, None)
    store = VariationAuthorityStore(db.engine)
    execution = CandidateExecution(binding, store, owner_id=user["id"], config=config, context=context,
                                   provider=lambda _action: pytest.fail("the work called a provider"))
    execution.start_new({"tag": "direct_ddl", "source": source})
    execution.run_effect()
    snapshot = execution.snapshot()
    assert snapshot["phase"]["tag"] == "score_ready"
    score = snapshot["delivery"]["score"]
    assert len(score["instructions"]) > 2
    item = db.add_item({
        "id": str(uuid.uuid4()), "user_id": user["id"], "at": 1, "input": "linked leaves",
        "ddl": source, "score": score, "svg": "<svg/>", "render_seed": 0, "composition_seed": 17,
        "instruction_lang_resolved": "ja", "render_canvas_aspect_id": "square",
        "render_canvas_aspect_ratio": 1.0, "render_color_map": render_color_map_for_catalog("default"),
        "render_color_catalog_id": "default", "render_limits": limits_as_dict(DEFAULT_LIMITS),
    })
    store.link_history(user["id"], item["id"], snapshot["variation_id"], snapshot["authority"]["revision"],
                       snapshot["delivery"]["source_digest"], snapshot=snapshot, context=context,
                       pipeline_diagnostics={
                           **{key: snapshot["delivery"][key] for key in (
                               "upstream_diagnostics", "downstream_diagnostics", "resource_omissions",
                               "relation_omissions")},
                           "render_diagnostics": None, "resource_execution": None})
    service = get_service()
    native = service.binding.onpu_from_work
    sent = []

    def recording(payload):
        sent.append(json.loads(payload))
        return native(payload)

    monkeypatch.setattr(service.binding, "onpu_from_work", recording)
    answer = _onpu(headers, item["id"])
    assert answer.status_code == 200, answer.text
    # The definitions and locks are the saved context's, as the redraw reads it.
    saved = json.loads(store.read_linked_history(user["id"], item["id"]).usable_context_bytes)
    assert sent[-1]["macro_definitions"] == saved["config"]["definitions"] != []
    assert sent[-1]["macro_locks"] == saved["document"]["macro_locks"] != []
    chunks = {layer["origin"]["chunk"] for layer in answer.json()["layers"]
              if layer["origin"]["instruction_index"] is not None}
    assert chunks == {0, 1}

    monkeypatch.setattr(pipeline_product, "_saved_macro_catalog", lambda _bytes: ([], []))
    without = _onpu(headers, item["id"])
    assert without.status_code == 200, without.text
    assert "macro_definitions" not in sent[-1]
    assert {layer["origin"]["chunk"] for layer in without.json()["layers"]} == {None}
    assert any(diagnostic["detail"] == "chunk_mismatch:count" for diagnostic in without.json()["diagnostics"])


def test_vertical_saved_work_uses_even_rounding(people):
    headers, user = people()
    item = _work(user, name="w12_english_arcs", render_seed=12)
    response = _onpu(headers, item)
    assert response.status_code == 200, response.text
    answer = response.json()
    assert answer["engine_version"] == 12
    assert answer["seed"] == "14315741823210067899"
    # Validate v12 provenance, then compare the frozen v11 content. The mapping
    # gained technical pen; material identity also includes the render version.
    provenance = answer["provenance"]
    assert provenance["render_engine_version"] == "112"
    assert provenance["mapping_asset_sha256"] == "16f9c16beb5cbd5a8cdaf95775f5b716ff40e0104ddbbdcd4833bf12c8190cb4"
    assert provenance["material_digest"] == "cd8f69fb409096d41685f3cce4e28c52f70b6c839f3c0571e2f9b750c2e8ecb5"
    old_provenance = {**provenance, "render_engine_version": "111",
                      "mapping_asset_sha256": "9f47b2109a76864db83f7d72e3c6b6c720f7dd9b3fd3a7c5e44d2eef9a904f3e",
                      "material_digest": "786d4b3e563c7eb47605881bddc2de0217fab16c16bf632c6283868297528d8e"}
    data = json.dumps({**answer, "engine_version": 11, "provenance": old_provenance},
                      ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    digest = hashlib.sha256(b"inku.onpu.v1\0" + len(data).to_bytes(8, "big") + data).hexdigest()
    assert digest == "8d9928034568a2b2854c6f9138e8629dd6f2ec94fcd9f8c37094c5ba7ce132c9"
