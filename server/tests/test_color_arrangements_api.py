"""Linux native gate: saving an arrangement must replay its selected colors."""

import uuid
from xml.etree import ElementTree

import pytest
from fastapi.testclient import TestClient

from inku_server import db
from inku_server.api import app
from inku_server.saved_variants import ask as saved_variants
from inku_server.color_catalogs import render_color_map_for_catalog
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.pipeline_candidate import CandidateExecution, PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_product import ProductPipelineEffects


def test_saved_zero_performance_seed_is_preserved(monkeypatch):
    from contextlib import nullcontext
    from types import SimpleNamespace

    from inku_server.api_core import rendering

    received = []

    class Engine:
        def render(self, _score, **options):
            received.append(options["render_seed"])
            return SimpleNamespace(svg="<svg/>", metadata={})

    monkeypatch.setattr(rendering, "current_render_engine", lambda: Engine())
    monkeypatch.setattr(rendering, "_render_capacity", lambda _owner: nullcontext())
    monkeypatch.setattr(rendering, "_generated_svg_limit_bytes", lambda: 10_000)
    _, metadata = rendering._render_with_metadata(
        SimpleNamespace(), {"render_seed": 0, "render_color_map": {"black": "#000000"}}
    )
    assert received == [0]
    assert metadata["render_seed"] == 0


def test_retired_catalog_arrangement_render_save_and_replay(monkeypatch):
    from inku_server.api_core import common, rendering

    monkeypatch.setattr(rendering, "_submit_thumbnail_build", lambda _item: None)
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"arrange-{suffix}")
    user = db.add_user(username=f"arrange-{suffix}", email=f"arrange-{suffix}@example.test",
                       password="password-123", permission_groups=["users"], group_id=group["id"])
    token = db.create_session(user["id"])
    headers = {"Authorization": f"Bearer {token}"}
    client = TestClient(app)
    try:
        binding = PipelineBinding()
        effects = ProductPipelineEffects(binding, default_manifest(binding))
        source = "｛青葉｝。"
        # The complete built-in macro needs no provider, but prepare still
        # checks the user's model catalog. Isolate that fixture preflight;
        # restore the production gate before exercising any API request.
        with monkeypatch.context() as preparation:
            preparation.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
            config, context = effects.prepare(user["id"], "direct_ddl", source,
                {"instruction_lang": "ja", "catalog_id": "default", "render_seed": 77, "composition_seed": 17}, None)
        context.update(description="saved leaves", committed_description="saved leaves", derivation_kind="new")
        run = CandidateExecution(binding, VariationAuthorityStore(db.engine), owner_id=user["id"],
            config=config, context=context, provider=lambda _action: pytest.fail("recolor called a provider"))
        run.start_new({"tag": "direct_ddl", "source": source})
        run.run_effect()
        snapshot = run.snapshot()
        assert snapshot["phase"]["tag"] == "score_ready"
        score = snapshot["delivery"]["score"]
        assert score["version"] == "0.24.0"
        colors = render_color_map_for_catalog("default")
        retired = "retired-arrangement-fixture"
        initial = {"id": str(uuid.uuid4()), "user_id": user["id"], "at": 1, "input": "saved leaves",
                   "ddl": source, "score": score, "svg": "<svg/>", "render_color_map": colors,
                   "catalog_id": retired, "render_color_catalog_id": retired,
                   "render_color_catalog_name": "Retired palette", "render_color_catalog_sub": "saved",
                   "render_seed": 77, "composition_seed": 17, "render_wild": True,
                   "render_canvas_aspect_id": "hd_monitor"}
        from inku_server.pipeline_runtime import get_service
        baseline = get_service().replay_for(user["id"], {"score": score, "render_seed": 77,
            "composition_seed": 17, "wild": True, "canvas_aspect": "hd_monitor"}, initial)
        parent = db.add_item({**initial, **baseline})
        plan_response = client.post("/api/color-arrangements/plan", json={"work_id": parent["id"]}, headers=headers)
        assert plan_response.status_code == 200, plan_response.text
        plan = plan_response.json()
        assert len(plan["entries"]) == 8
        index = plan["entries"][0]["index"]
        for supplied in ({}, {"wild": None}, {"wild": False}):
            response = client.post("/api/render-color-arrangement", json={"work_id": parent["id"], "index": index, **supplied}, headers=headers)
            assert response.status_code == 200, response.text
            assert response.json()["render_wild"] is False
        selected_response = client.post("/api/render-color-arrangement", json={"work_id": parent["id"], "index": index, "wild": True}, headers=headers)
        assert selected_response.status_code == 200, selected_response.text
        selected = selected_response.json()
        assert selected["render_color_source"] == "color_arrangement"
        assert selected["render_color_catalog_id"] == retired
        assert selected["render_seed"] == "77" and selected["composition_seed"] == "17"
        assert selected["render_wild"] is True
        assert selected["render_canvas_aspect_id"] == "hd_monitor"
        # The shared core's assignment for this index: each recolored original names its new color.
        recolored = saved_variants("color_render", svg=parent["svg"], color_map=colors, work_id=parent["id"],
                                   index=index, catalog_id=retired)["color_map"]
        assert selected["render_color_map"] == recolored
        substitution = {key.removeprefix("recolor:"): value for key, value in recolored.items() if key.startswith("recolor:")}

        def normalized_hex(value):
            value = value.strip().lower()
            if len(value) == 4 and value.startswith("#"):
                return "#" + "".join(character * 2 for character in value[1:])
            return value

        before, after = ElementTree.fromstring(parent["svg"]), ElementTree.fromstring(selected["svg"])
        assert len(list(before.iter())) == len(list(after.iter()))
        changed = False
        for left, right in zip(before.iter(), after.iter(), strict=True):
            assert left.tag == right.tag
            assert left.text == right.text and left.tail == right.tail
            expected = {key: substitution.get(normalized_hex(value), value) for key, value in left.attrib.items()}
            actual = dict(right.attrib)
            if left.attrib.get("class") == "brush-dark-bands-v1":
                # Since render engine 88, a brush fill derives this darker
                # pigment from its assigned color. It is not a catalog entry
                # to substitute literally; the render owner checks its shade.
                # This API gate still checks the assignment, every other
                # attribute, saving, and exact replay of the selected SVG.
                pigment = actual.pop("fill")
                assert len(pigment) == 7 and pigment.startswith("#")
                int(pigment[1:], 16)
                expected.pop("fill")
            assert actual == expected
            changed |= left.attrib != right.attrib
        assert changed
        save = client.post("/api/history", json={
            "input": "untrusted replacement", "ddl": "untrusted replacement", "score": {}, "at": 2,
            "catalog_id": "untrusted catalog", "render_color_map": {"black": "#000000"},
            "render_seed": 999, "render_wild": True, "save_artifacts": False,
            "stage1_model": "selected-model", "stage2_model": "selected-model",
            "lineage_parent_node_id": parent["lineage_node_id"], "derivation_kind": "color_arrangement_change",
            "derivation_metadata": {"color_arrangement_index": index},
        }, headers=headers)
        assert save.status_code == 200, save.text
        child = save.json()
        assert parent["stage1_model"] is None and parent["stage2_model"] is None
        assert child.get("stage1_model") is None and child.get("stage2_model") is None
        stored = db.get_items(user["id"], [child["id"]])[0]
        assert stored["stage1_model"] is None and stored["stage2_model"] is None
        assert child["input"] == parent["input"] and child["ddl"] == parent["ddl"]
        assert child["score"] == score
        assert child["svg"] == selected["svg"]
        assert child["render_color_map"] == selected["render_color_map"]
        assert child["render_limits"] == selected["render_limits"]
        # The record is rebuilt from the parent by the shared core (2026-10-17), not taken as sent.
        assert child["derivation_metadata"] == {"color_arrangement_index": index, "catalog_id": retired}
        replay = client.post("/api/render-score", json={"work_id": child["id"], "score": child["score"],
            "render_seed": child["render_seed"], "composition_seed": child["composition_seed"], "wild": child["render_wild"]}, headers=headers)
        assert replay.status_code == 200, replay.text
        assert replay.json()["svg"] == selected["svg"]
        assert replay.json()["render_color_map"] == selected["render_color_map"]
    finally:
        db.delete_session(token)
        db.delete_user(user["id"], cascade=True)
        db.delete_user_group(group["id"])
