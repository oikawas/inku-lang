"""A work keeps the time each stage took (SPEC §12.5): the drawing response's
`elapsed_stage1_ms` and `elapsed_stage2_ms`, as the shared core counts them,
are kept in the saved context's host as `elapsed_stage`, returned when the work
is read, and returned again when the paint is sent again with its
Idempotency-Key (2026-12-10). A work saved without them has neither (null), and
a child saved from its parent without a run does not take its parent's."""

from __future__ import annotations

import json
import uuid

import pytest
from fastapi.testclient import TestClient

from inku_server import db
from inku_server.api_core.routers.render import PaintResponse
from inku_server.persistence.schema import HistoryRow, PipelineHistoryLinkRow

from .test_work_token_usage import DDL, POEM, host  # noqa: F401  (fixture)

ELAPSED = ("elapsed_stage1_ms", "elapsed_stage2_ms")
# The fixture's sends, timed under the sketch (Stage 1 by the core's sum) and
# under hole completion (Stage 2), each taking its own time.
STAGE_OF = {"write_description_ddl": "sketch", "review_description_ddl": "stage2"}
TIME_OF = {"write_description_ddl": "1200", "review_description_ddl": "700"}


@pytest.fixture
def timed(host, monkeypatch):  # noqa: F811  (the imported fixture)
    from inku_server import pipeline_compat, pipeline_product

    _client, service = host
    sent = pipeline_product.SingleAttemptProvider

    class Timed(sent):
        def __call__(self, action):
            return {**super().__call__(action), "elapsed_ms": TIME_OF[action["tag"]]}

    monkeypatch.setattr(pipeline_product, "SingleAttemptProvider", Timed)
    monkeypatch.setattr(pipeline_product, "provider_stage_record", lambda tag: STAGE_OF[tag])
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    return service


def _paint_data() -> dict:
    return {"description": POEM, "stage1_model": "openai:fixture-vision", "route": "read_and_draw",
            "save_artifacts": False, "save_history": True}


def _saved_host(history_id: str) -> dict:
    from inku_server.persistence.variation_authority import VariationAuthorityStore

    with db.SessionLocal() as session:
        link = session.get(PipelineHistoryLinkRow, ("owner", history_id))
        assert link is not None
    linked = VariationAuthorityStore(db.engine).read_linked_history("owner", history_id)
    return json.loads(linked.usable_context_bytes)["host"]


def test_a_new_work_keeps_its_stage_times(timed):
    from inku_server import pipeline_compat

    first = pipeline_compat.paint("owner", _paint_data(), "elapsed-key")
    # The core's sum: Stage 1 holds the sketch; Stage 2 is hole completion.
    assert (first["elapsed_stage1_ms"], first["elapsed_stage2_ms"]) == (1200, 700)
    assert _saved_host(first["history_id"])["elapsed_stage"] == {"stage1_ms": 1200, "stage2_ms": 700}
    item = db.get_items("owner", [first["history_id"]])[0]
    assert {name: item[name] for name in ELAPSED} == {name: first[name] for name in ELAPSED}
    assert "elapsed_stage" not in item


def test_a_resent_paint_returns_the_same_stage_times(timed, monkeypatch):
    from inku_server import pipeline_compat

    data = _paint_data()
    first = pipeline_compat.paint("owner", data, "elapsed-resend")
    assert (first["elapsed_stage1_ms"], first["elapsed_stage2_ms"]) == (1200, 700)
    monkeypatch.setattr(pipeline_compat, "_service", lambda: pytest.fail("a replay must not start a run"))
    again = pipeline_compat.paint("owner", data, "elapsed-resend")
    assert again["history_id"] == first["history_id"]
    assert {name: again[name] for name in ELAPSED} == {name: first[name] for name in ELAPSED}
    shown = PaintResponse.model_validate(again).model_dump(exclude_none=True)
    assert {name: shown[name] for name in ELAPSED} == {name: first[name] for name in ELAPSED}
    events = list(pipeline_compat.paint_events("owner", data, "elapsed-resend"))
    assert [event["event"] for event in events] == ["done"]
    assert {name: events[0][name] for name in ELAPSED} == {name: first[name] for name in ELAPSED}


def test_a_resent_paint_of_a_work_without_stage_times_has_none(host, monkeypatch):  # noqa: F811
    from inku_server import pipeline_compat

    with db.engine.begin() as connection:
        connection.execute(HistoryRow.__table__.insert().values(
            id="untimed", user_id="owner", at=1, input=POEM, ddl=DDL, score="{}", svg="<svg/>",
            elapsed_ms=4200, tokens_in=500, tokens_out=60, idempotency_key="untimed-key"))
    item = db.get_items("owner", ["untimed"])[0]
    assert {name: item.get(name) for name in ELAPSED} == dict.fromkeys(ELAPSED)
    monkeypatch.setattr(pipeline_compat, "_service", lambda: pytest.fail("a replay must not start a run"))
    data = {"description": POEM, "save_history": True}
    answer = pipeline_compat.paint("owner", data, "untimed-key")
    assert {name: answer[name] for name in ELAPSED} == dict.fromkeys(ELAPSED)
    assert answer["elapsed_total_ms"] == 4200
    # /api/paint leaves out what is null; the stream's done carries the nulls.
    shown = PaintResponse.model_validate(answer).model_dump(exclude_none=True)
    assert not set(ELAPSED) & set(shown)
    done = next(pipeline_compat.paint_events("owner", data, "untimed-key"))
    assert {name: done[name] for name in ELAPSED} == dict.fromkeys(ELAPSED)


def test_a_replay_child_does_not_take_its_parents_stage_times(monkeypatch):
    from inku_server.api import app
    from inku_server.api_core import common, rendering
    from inku_server.color_catalogs import render_color_map_for_catalog
    from inku_server.limits import DEFAULT_LIMITS, limits_as_dict
    from inku_server.persistence.variation_authority import VariationAuthorityStore
    from inku_server.pipeline_candidate import CandidateExecution, PipelineBinding
    from inku_server.pipeline_defaults import default_manifest
    from inku_server.pipeline_product import ProductPipelineEffects

    monkeypatch.setattr(rendering, "_submit_thumbnail_build", lambda _item: None)
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"elapsed-{suffix}")
    user = db.add_user(username=f"elapsed-{suffix}", email=f"elapsed-{suffix}@example.test",
                       password="password-123", permission_groups=["users"], group_id=group["id"])
    token = db.create_session(user["id"])
    headers = {"Authorization": f"Bearer {token}"}
    client = TestClient(app)
    try:
        binding = PipelineBinding()
        effects = ProductPipelineEffects(binding, default_manifest(binding))
        source = "｛青葉｝。"
        with monkeypatch.context() as preparation:
            preparation.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
            config, context = effects.prepare(user["id"], "direct_ddl", source,
                {"instruction_lang": "ja", "catalog_id": "default", "render_seed": 0}, None)
        store = VariationAuthorityStore(db.engine)
        execution = CandidateExecution(binding, store, owner_id=user["id"], config=config,
            context=context, provider=lambda _action: pytest.fail("replay called a provider"))
        execution.start_new({"tag": "direct_ddl", "source": source})
        execution.run_effect()
        snapshot = execution.snapshot()
        assert snapshot["phase"]["tag"] == "score_ready"
        usage = {"stage1": {"input_tokens": 1, "sends": 1, "unreported_sends": 0}}
        context["provider_usage"] = usage
        context["elapsed_stage"] = {"stage1_ms": 1200, "stage2_ms": 700}
        parent = db.add_item({
            "id": str(uuid.uuid4()), "user_id": user["id"], "at": 1, "input": "timed leaves",
            "ddl": source, "score": snapshot["delivery"]["score"], "svg": "<svg/>",
            "render_seed": 0, "render_wild": False, "composition_seed": 17,
            "render_canvas_aspect_id": "square", "render_canvas_aspect_ratio": 1.0,
            "render_color_map": render_color_map_for_catalog("default"),
            "render_color_catalog_id": "default", "render_limits": limits_as_dict(DEFAULT_LIMITS),
            "elapsed_ms": 1900,
        })
        store.link_history(user["id"], parent["id"], snapshot["variation_id"],
            snapshot["authority"]["revision"], snapshot["delivery"]["source_digest"],
            snapshot=snapshot, context=context, pipeline_diagnostics={
                **{key: snapshot["delivery"][key] for key in (
                    "upstream_diagnostics", "downstream_diagnostics", "resource_omissions", "relation_omissions",
                )}, "render_diagnostics": None, "resource_execution": None,
            })
        parent = db.get_items(user["id"], [parent["id"]])[0]
        assert (parent["elapsed_stage1_ms"], parent["elapsed_stage2_ms"]) == (1200, 700)
        preview = client.post("/api/render-score", json={
            "work_id": parent["id"], "score": parent["score"], "render_seed": 0, "composition_seed": 17,
            "wild": False, "replay_saved_work": True}, headers=headers)
        assert preview.status_code == 200, preview.text
        saved = client.post("/api/history", json={
            "input": "ignored", "score": {}, "at": 2, "save_artifacts": False, "derivation_kind": "replay",
            "lineage_parent_node_id": parent["lineage_node_id"], "replay_work_id": parent["id"],
            "replay_render_hash": preview.json()["render_hash"],
            "replay_svg_sha256": preview.json()["svg_sha256"]}, headers=headers)
        assert saved.status_code == 200, saved.text
        child = saved.json()
        assert child["pipeline_variation_id"] == parent["pipeline_variation_id"]
        # The child keeps its parent's tokens by stage, but not its stage times.
        assert child["provider_usage"] == parent["provider_usage"]
        assert not set(ELAPSED) & set(child)
        read = db.get_items(user["id"], [child["id"]])[0]
        assert {name: read.get(name) for name in ELAPSED} == dict.fromkeys(ELAPSED)
        assert read["provider_usage"] == parent["provider_usage"]
        child_host = json.loads(store.read_linked_history(user["id"], child["id"]).usable_context_bytes)["host"]
        assert "elapsed_stage" not in child_host
        assert child_host["provider_usage"] == usage
        # The history API names the parent's times and leaves the child's out.
        listed = client.get("/api/history", params={"include_svg": "false", "limit": 10}, headers=headers)
        assert listed.status_code == 200, listed.text
        by_id = {work["id"]: work for work in listed.json()["items"]}
        assert (by_id[parent["id"]]["elapsed_stage1_ms"], by_id[parent["id"]]["elapsed_stage2_ms"]) == (1200, 700)
        assert not set(ELAPSED) & set(by_id[child["id"]])
    finally:
        db.delete_session(token)
        db.delete_user(user["id"], cascade=True)
        db.delete_user_group(group["id"])
