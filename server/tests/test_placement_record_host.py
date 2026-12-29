"""Placement APIs use owned inputs, without scheduling work or sending a prompt."""
import json
from pathlib import Path
from types import SimpleNamespace

import pytest
from fastapi import FastAPI, Header
from fastapi.testclient import TestClient

from inku_server.pipeline_api import PipelineService, PlacementStatesBody, pipeline_router
from inku_server.pipeline_candidate import PipelineBinding
from inku_server.pipeline_product import _performance_idempotency


def actor(x_owner: str = Header(...)):
    return {"id": x_owner}


def test_new_record_changes_saved_identity():
    snapshot = {"variation_id": "v", "authority": {"revision": "1"}}
    options = {"request_idempotency_key": "request"}
    assert _performance_idempotency(options, snapshot, "render") == "request"
    snapshot["placement_record"] = {"schema": "inku.placement-record.v1", "placements": []}
    assert _performance_idempotency(options, snapshot, "render") != "request"


def test_owned_placement_editor_uses_core_and_never_starts(monkeypatch):
    monkeypatch.setenv("INKU_SECRET_KEY", "placement-test-only")
    source = 'place one red circle in "moon" (horizontal 0 to 1, vertical 0 to 1).'
    old = {"schema": "inku.completion-ranges.v1", "ranges": [
        {"words": '"moon"', "horizontal": ["0", "1"], "vertical": ["0", "1"], "sentence": "old"}]}
    saved = SimpleNamespace(saved_config=None, completion_ranges=old, placement_record=None,
                            description_ddl=None, laws_basis=None)
    store = SimpleNamespace(
        read_linked_history=lambda owner, key: saved if (owner, key) == ("owner", "work") else None,
        read_legacy_history=lambda *_: None, read_execution=lambda *_: None,
    )
    service = PipelineService(
        PipelineBinding(), store, config_for=lambda *_: {}, provider_for=lambda *_: pytest.fail("no calls"),
        render_for=None, max_workers=1, max_effect_steps=1, max_retained_runs=16,
    )
    app = FastAPI()
    app.include_router(pipeline_router(service, actor))
    headers = {"x-owner": "owner"}
    body = {"history_id": "work", "source": source}
    states = "/api/pipeline/placement-states"
    rewrite = "/api/pipeline/placement-rewrite"
    try:
        with TestClient(app) as client:
            bind = {**body, "operation": "bind", "index": 0}
            for path, data in [(states, body), (rewrite, bind)]:
                assert client.post(path, json=data).status_code == 422
                assert client.post(path, headers={"x-owner": "other"}, json=data).status_code == 404
                assert client.post(path, headers=headers, json={**data, "execution_id": "run"}).status_code == 422
            row = client.post(states, headers=headers, json=body).json()["placements"][0]
            assert row["state"] == "placed" and row["recorded"]["by"] == "completion"
            record = client.post(rewrite, headers=headers, json=bind).json()["placement_record"]
            assert record["placements"][0]["by"] == "author"
            token = client.post(rewrite, headers=headers, json=bind).json()["placement_draft"]
            draft = {"source": source, "placement_draft": token}
            assert client.post(states, headers=headers, json={**draft,"placement_draft":token+" "}).status_code == 409
            assert not hasattr(service, "_placement_drafts")
            assert client.post(states, headers={"x-owner": "other"}, json=draft).status_code == 409
            assert client.post(states, headers=headers, json=draft).json()["placements"][0]["recorded"]["by"] == "author"
            assert saved.placement_record is None
            saved.placement_record = record
            edited = {**body, "source": source.replace("moon", "sun")}
            row = client.post(states, headers=headers, json=edited).json()["placements"][0]
            assert row["state"] == "words_changed" and row["recorded"]["by"] == "author"
            move = {**bind, "operation": "move", "numbers": ["0", "1/2", "0", "1"]}
            assert client.post(rewrite, headers=headers, json=move).json()["source"] == source.replace("1,", "0.5,")
            original = "place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
            typed = original.replace("2/3 to 1", "0 to 1/3")
            view = client.post(states, headers=headers, json={**body, "source": typed}).json()
            assert view["pending"] == 0 and not view["ranges"][0]["matches_name"]
            edit = {**bind, "source": typed, "opened_source": original, "operation": "move"}
            result = client.post(rewrite, headers=headers, json=edit).json()
            assert result["source"] == typed.replace("bottom right", "top left")
            saved.placement_record = None
            saved.saved_config = json.loads((Path(__file__).resolve().parents[2] /
                "persistence/fixtures/saved-context/derive-config.request.json").read_bytes())["changes"]["config"]
            saved.saved_config["language"] = "en"
            saved.completion_ranges = {"schema": "inku.completion-ranges.v1", "ranges": [{
                "words": "the bottom right", "horizontal": ["2/3", "1"], "vertical": ["2/3", "1"], "sentence": "old"}]}
            for text, expected, count in [(original, "placed", 0), (typed, "numbers_changed", 0),
                                          (original.replace("bottom right", "top left"), "words_changed", 1)]:
                current = client.post(states, headers=headers, json={**body, "source": text}).json()
                assert current["placements"][0]["state"] == expected and current["pending"] == count
            marked = original.replace("the bottom", "the [composition] bottom")
            current = client.post(states, headers=headers, json={**body, "source": marked}).json()
            row = current["ranges"][0]
            assert row["matches_name"]
            for key, text in [("marker_span", "[composition] "), ("name_span", "bottom right")]:
                span = row[key]
                assert marked[span["utf16_start"]:span["utf16_end"]] == text
            for bounds, label in [("0 to 1/3", "top left"), ("0.2 to 0.4", "chosen place")]:
                changed = marked.replace("2/3 to 1", bounds)
                request = {**edit, "source": changed, "opened_source": marked, "index": row["index"]}
                result = client.post(rewrite, headers=headers, json=request).json()
                assert result["source"] == changed.replace("bottom right", label)
                updated = {**body, "source": result["source"], "placement_draft": result["placement_draft"]}
                assert client.post(states, headers=headers, json=updated).json()["pending"] == 0
            assert not service._runs
    finally:
        service.close()


def test_editor_reads_owned_migration_budget_for_history_and_execution(monkeypatch):
    from inku_server import macro_catalog

    marker = {"words": ["above"], "consumed": True}
    snapshot = {"config": {"language": "en"}, "migration_placement": {**marker, "consumed": False}}
    linked = SimpleNamespace(saved_config=snapshot["config"], placement_record=None,
                             completion_ranges=None, description_ddl=None, laws_basis=None)
    context = {"migration_parent": "work"}
    store = SimpleNamespace(
        read_linked_history=lambda *_: linked,
        migration_placement=lambda owner, key: marker if (owner, key) == ("owner", "work") else None,
        read_execution=lambda *_: SimpleNamespace(state_bytes=json.dumps({"snapshot":snapshot,"context":context})),
    )
    service = PipelineService(
        SimpleNamespace(placement_states=lambda data: data), store,
        config_for=lambda *_: {"compiler":{}}, provider_for=lambda *_: pytest.fail("no calls"),
        render_for=None, max_workers=1, max_effect_steps=1, max_retained_runs=16,
    )
    monkeypatch.setattr(macro_catalog, "work_plugin_context",
                        lambda **_: {"definitions": [], "summaries": [], "compiler": {}})
    source = 'place one red circle at "above" ().'
    def query(**params):
        return service.placement("owner", PlacementStatesBody(source=source, **params))
    try:
        assert query(history_id="work")["migration_placement"] == marker
        assert query(execution_id="stored")["migration_placement"] == marker
        service._runs["owner", "live"] = SimpleNamespace(snapshot=lambda: snapshot, context=context)
        assert query(execution_id="live")["migration_placement"] == marker
        monkeypatch.setattr(service, "_draft", lambda *_: {"placements":[]})
        new = query(placement_draft="draft")
        assert "migration_placement" not in new
        assert new["config"]["language"] == "en" and new["placement_record"] == {"placements":[]}
    finally:
        service._runs.clear()
        service.close()


def test_reposition_child(tmp_path, monkeypatch, caplog):
    import json
    from sqlalchemy import create_engine
    from sqlalchemy.orm import sessionmaker
    from inku_server import db, pipeline_product, pipeline_runtime, pipeline_compat
    from inku_server.api_core import common, rendering, thumbnails
    from inku_server.persistence.schema import Base, UserAccountRow

    engine = create_engine(f"sqlite:///{tmp_path / 'placement.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    monkeypatch.setattr(rendering, "_submit_history_artifact_save", lambda _: None)
    monkeypatch.setattr(thumbnails, "submit_thumbnail_build", lambda _: None)
    with engine.begin() as connection:
        connection.execute(UserAccountRow.__table__.insert().values(
            id="author", username="author", email="author@example.test", password_hash="unused", role="user", at=1))
    calls = []
    refs = []

    class Script:
        def __init__(self, *args, **kwargs):
            pass

        def __call__(self, action):
            calls.append(action)
            if action["tag"] == "write_description_ddl":
                words = "13. 位置は言葉と半角小数を一緒に書く。" in action["payload"]["prompt"]["system"]
                place = "「左」（横0.41、縦0.5）" if words else "画面の横0.41、縦0.5の位置"
                return {"tag": "description_ddl_written", "identity": action["identity"], "elapsed_ms": "1",
                        "response": json.dumps({"ddl": place + "に、赤い円を1個置く。", "figures": []})}
            assert action["tag"] == "place_words"
            return {"tag": "words_placed", "identity": action["identity"], "elapsed_ms": "1",
                    "response": json.dumps({"placements": [{"id": 1, "kind": "point", "numbers": [0.3, 0.6], "refs": refs}]})}

    monkeypatch.setattr(pipeline_product, "SingleAttemptProvider", Script)
    pipeline_runtime.shutdown()
    try:
        service = pipeline_runtime.get_service()
        from inku_server import model_settings
        send_target = model_settings.send_target

        def without_review(*args, **kwargs):
            if kwargs.get("operation") == "vision_advice":
                return {"offered": False}
            return send_target(*args, **kwargs)

        monkeypatch.setattr(model_settings, "send_target", without_review)
        for mode in ["numbers", "words"]:
            drawn = pipeline_compat.paint("author", {
                "description": "左に赤い円", "route": "read_and_draw", "placement": mode, "instruction_lang": "ja",
                "stage1_model": "fixture-model", "catalog_id": "default", "catalog_mode": "fixed",
                "count_generation": False, "save_history": False, "sketch": "off",
            }, None)
            assert [c["tag"] for c in calls] == ["write_description_ddl"]
            assert ("「左」" in drawn["ddl"]) == (mode == "words")
            calls.clear()
        placed = pipeline_compat._settled("author", service.start(
            "author", "direct_ddl", "「左」（）に、赤い円を1個置く。",
            options={"save_history": False, "save_artifacts": False, "count_generation": False,
                     "instruction_lang": "ja", "stage1_model": "fixture-model"}),
            perform=True)["result"]
        assert [call["tag"] for call in calls] == ["place_words"]
        assert "横0.3、縦0.6" in placed["ddl"]
        calls.clear()
        source = "「左」（横0.41、縦0.5）に、赤い円を1個置く。"
        parent = pipeline_compat._settled("author", service.start(
            "author", "direct_ddl", source, options={"save_history": True, "save_artifacts": False,
            "count_generation": False, "instruction_lang": "ja", "stage1_model": "fixture-model"}),
            perform=True)["result"]
        assert not calls
        app = FastAPI()
        app.include_router(pipeline_router(service, actor))
        with TestClient(app) as client:
            path = f"/api/pipeline/history/{parent['history_id']}/reposition"
            assert client.post(path, headers={"x-owner": "other"}, json={}).status_code == 404
            response = client.post(path, headers={"x-owner": "author"}, json={"indices": [0]})
            assert response.status_code == 200, response.text[:500]
            child = response.json()
            assert child["derivation_kind"] == "placement_change"
            assert child["lineage_parent_node_id"] == parent["lineage_node_id"]
            assert "横0.3、縦0.6" in child["ddl"]
            saved = service.store.read_linked_history("author", child["history_id"])
            assert saved.placement_record["placements"][0]["stage"] == "place"
            assert len(calls) == 1
            assert saved.history.source == child["ddl"]
            assert pipeline_product.provider_stage_record("place_words") == "placement"
            assert "0.41" not in calls[0]["payload"]["prompt"]["message"]
            # A reference to the target's own sentence is refused twice, and the
            # log says why without the instructions or the answer.
            refs.append(1)
            calls.clear()
            caplog.clear()
            with caplog.at_level("INFO"):
                refused = client.post(path, headers={"x-owner": "author"}, json={"indices": [0]})
            assert refused.status_code != 200 or not refused.json().get("history_id")
            assert [call["tag"] for call in calls] == ["place_words", "place_words"]
            lines = [r.getMessage() for r in caplog.records if r.getMessage().startswith("placement_refused ")]
            assert len(lines) == 1
            logged = json.loads(lines[0].removeprefix("placement_refused "))
            assert logged.pop("execution_id")
            assert logged == {"refused": [{"id": 1, "code": "reference_not_placed"}], "targets": 1}
            assert "赤い円" not in caplog.text and "「左」" not in caplog.text and "0.41" not in caplog.text
            # A reference to a sentence without a position does not refuse it.
            grounded = pipeline_compat._settled("author", service.start(
                "author", "direct_ddl", "背景を白で埋める。\n「左」（）に、赤い円を1個置く。",
                options={"save_history": False, "save_artifacts": False, "count_generation": False,
                         "instruction_lang": "ja", "stage1_model": "fixture-model"}),
                perform=True)["result"]
            assert "横0.3、縦0.6" in grounded["ddl"]
            refs.clear()
            # The stroke limit is the request's own: a work drawn with it lifted
            # does not hand that on, and the request can name it.
            drawn_with = []
            render_with_context = service.render_with_context

            def seen(*args):
                render = render_with_context(*args)
                drawn_with.append(render["options"]["wild"])
                return render

            monkeypatch.setattr(service, "render_with_context", seen)
            lifted = pipeline_compat._settled("author", service.start(
                "author", "direct_ddl", source, options={"save_history": True, "save_artifacts": False,
                "count_generation": False, "instruction_lang": "ja", "stage1_model": "fixture-model", "wild": True}),
                perform=True)["result"]
            path = f"/api/pipeline/history/{lifted['history_id']}/reposition"
            for asked, expected in [({}, False), ({"wild": None}, False), ({"wild": False}, False), ({"wild": True}, True)]:
                drawn_with.clear()
                response = client.post(path, headers={"x-owner": "author"}, json={"indices": [0], **asked})
                assert response.status_code == 200, response.text[:500]
                saved = db.get_items("author", [response.json()["history_id"]])[0]
                assert (drawn_with, saved["render_wild"], saved["draw_options"]["wild"]) == (
                    [expected], expected, "on" if expected else "off"), asked
    finally:
        pipeline_runtime.shutdown()
        engine.dispose()
