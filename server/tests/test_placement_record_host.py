"""Placement APIs use owned inputs, without scheduling work or sending a prompt."""
from types import SimpleNamespace

import pytest
from fastapi import FastAPI, Header
from fastapi.testclient import TestClient

from inku_server.pipeline_api import PipelineService, pipeline_router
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


def test_owned_placement_editor_uses_core_and_never_starts():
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
            saved.placement_record = record
            edited = {**body, "source": source.replace("moon", "sun")}
            row = client.post(states, headers=headers, json=edited).json()["placements"][0]
            assert row["state"] == "words_changed" and row["recorded"]["by"] == "author"
            move = {**bind, "operation": "move", "numbers": ["0", "1/2", "0", "1"]}
            assert client.post(rewrite, headers=headers, json=move).json()["source"] == source.replace("1,", "1/2,")
            assert not service._runs
    finally:
        service.close()
