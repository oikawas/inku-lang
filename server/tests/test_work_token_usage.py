"""A work keeps the tokens its sends used (SPEC §12.5): each send's usage, read
alike for every provider by the shared core, is added under the stage it is
timed under and saved with the work, as a total and by stage."""

from __future__ import annotations

import json
import time

import httpx
import pytest
from fastapi import FastAPI, Header
from fastapi.testclient import TestClient
from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker

from inku_server import db
from inku_server.persistence.schema import Base, UserAccountRow
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.pipeline_api import PipelineService, pipeline_router, register_pipeline_errors
from inku_server.pipeline_candidate import PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_product import ProductPipelineEffects, usage_result
from inku_server.pipeline_provider import ProviderOptions, SingleAttemptProvider


def _action() -> dict:
    return {
        "tag": "generate_normalized_ddl",
        "identity": {"action_id": "a", "attempt": 1, "request_digest": "b"},
        "timeout_ms": "1000",
        "payload": {"prompt": {
            "system": "s", "message": "m", "action_name": "generate_normalized_ddl",
            "response_schema": {"type": "object", "properties": {"normalized_ddl": {"type": "string"}}},
        }},
    }


def test_a_send_keeps_its_usage_even_when_its_answer_was_cut(monkeypatch):
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", lambda *args, **kwargs: ("openai", "gpt-4.1"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "openai", "kind": "openai_compatible", "base_url": "https://api.openai.com/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    answers = [
        httpx.Response(200, json={"status": "completed", "output": [
            {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "submit_pipeline_response",
             "arguments": '{"normalized_ddl":"x"}', "status": "completed"},
        ], "usage": {"input_tokens": 120, "output_tokens": 30, "input_tokens_details": {"cached_tokens": 100}}}),
        httpx.Response(200, json={"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"},
                                  "output": [], "usage": {"input_tokens": 12, "output_tokens": 256}}),
        httpx.Response(500, json={"error": "fixture"}),
    ]

    async def request(_):
        return answers.pop(0)

    provider = SingleAttemptProvider(ProviderOptions({}, "m", "m", 256, 8192), transport=httpx.MockTransport(request))
    assert provider(_action())["tag"] == "normalized_ddl_generated"
    assert provider.usage == {"input_tokens": 120, "output_tokens": 30, "cached_input_tokens": 100}
    assert provider(_action())["failure"] == "malformed_payload"
    assert provider.usage == {"input_tokens": 12, "output_tokens": 256, "cached_input_tokens": None}
    assert provider(_action())["failure"] == "transport_unavailable"
    assert provider.usage is None


def test_hole_completion_is_stage_2_and_every_other_send_stage_1():
    def entry(sends, tokens_in, tokens_out, unreported=0):
        return {"sends": sends, "unreported_sends": unreported, "input_tokens": tokens_in,
                "output_tokens": tokens_out, "cached_input_tokens": None}
    record = {"stage1": entry(2, 1000, 200), "laws": entry(1, 300, 40), "stage2": entry(1, 50, 5)}
    result = usage_result(record)
    assert (result["tokens_in"], result["tokens_out"]) == (1350, 245)
    assert (result["tokens_in_stage1"], result["tokens_out_stage1"]) == (1300, 240)
    assert (result["tokens_in_stage2"], result["tokens_out_stage2"]) == (50, 5)
    assert result["provider_usage"] == record
    # A work that sent nothing used nothing; one whose sends reported nothing is unknown.
    nothing = usage_result({})
    assert (nothing["tokens_in"], nothing["tokens_out"], nothing["provider_usage"]) == (0, 0, None)
    assert usage_result({"stage1": entry(1, None, None, unreported=1)})["tokens_in"] is None


POEM = "紫のにほへる妹を憎くあらば人妻ゆゑに我恋ひめやも"
DDL = "背景を黄で埋める。\n画面の横0.3、縦0.7の位置に、直径0.1の赤の塗りの円を1個置く。"
ANSWERS = {
    "write_description_ddl": ("description_ddl_written", {"ddl": DDL, "figures": []}),
    "review_description_ddl": ("description_ddl_reviewed", {"ddl": DDL, "figures": []}),
}
USAGE = {
    "write_description_ddl": {"input_tokens": 4000, "output_tokens": 900, "cached_input_tokens": 3000},
    "review_description_ddl": None,
}


@pytest.fixture
def host(tmp_path, monkeypatch):
    from inku_server import model_settings, pipeline_product
    from inku_server.api_core import common, rendering, thumbnails
    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'tokens.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(rendering, "_submit_history_artifact_save", lambda _: None)
    monkeypatch.setattr(thumbnails, "submit_thumbnail_build", lambda _: None)

    def offered(provider, model, settings, *, purpose, normalized_settings=None):
        return provider == "openai" and model == "fixture-vision"

    monkeypatch.setattr(model_settings, "model_is_offered", offered)
    monkeypatch.setattr(common, "_model_offered_to", lambda actor, model, *, purpose, **kwargs: (
        model == "openai:fixture-vision"
    ))
    send_target = model_settings.send_target

    def fixture_target(model, **kwargs):
        result = send_target(model, **kwargs)
        if kwargs.get("operation") == "vision_advice":
            return {**result, "offered": model == "openai:fixture-vision"}
        return result

    monkeypatch.setattr(model_settings, "send_target", fixture_target)
    with engine.begin() as connection:
        connection.execute(UserAccountRow.__table__.insert().values(
            id="owner", username="owner", email="owner@example.test", password_hash="unused", role="user", at=1,
        ))

    class Transport:
        """The send stands in for the provider; the host adds what it reports."""

        def __init__(self, options, **kwargs):
            self.usage = None

        def __call__(self, action):
            tag, response = ANSWERS[action["tag"]]
            self.usage = USAGE[action["tag"]]
            return {"tag": tag, "identity": action["identity"], "response": json.dumps(response, ensure_ascii=False),
                    "elapsed_ms": "1"}

    monkeypatch.setattr(pipeline_product, "SingleAttemptProvider", Transport)
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    service = PipelineService(
        binding, VariationAuthorityStore(engine), config_for=effects.settings.config_for,
        prepare_for=effects.prepare, provider_for=lambda _: pytest.fail("provider without context"),
        provider_with_context=effects.provider_for, image_provider_with_context=effects.provider_for,
        image_review_options=effects.image_review_options,
        render_for=None, render_with_context=effects.render_options, project_result=effects.save_result,
        max_workers=1, max_effect_steps=32, max_retained_runs=4,
    )
    app = FastAPI()

    def actor(x_owner: str = Header(...)):
        return {"id": x_owner}

    app.include_router(pipeline_router(service, actor))
    register_pipeline_errors(app)
    with TestClient(app) as client:
        yield client, service
    service.close()
    engine.dispose()


def _wait(service, execution_id):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        view = service.execution("owner", execution_id).view()
        if not view["busy"]:
            return view
        time.sleep(0.01)
    pytest.fail("the run did not finish")


def test_cut_answers_and_reduced_retries_are_counted_apart_only_where_they_happened():
    # 2026-11-27: the generation information names a stage whose answer was
    # cut and the retries the core sent with reduced thinking.
    from inku_server.api_core.models import ProviderStageUsage
    from inku_server.pipeline_product import _add_provider_usage

    context: dict = {}
    _add_provider_usage(context, "read_and_draw", {"input_tokens": 10, "output_tokens": 24576}, cut=True)
    _add_provider_usage(context, "read_and_draw", {"input_tokens": 10, "output_tokens": 900}, reduced=True)
    _add_provider_usage(context, "colors", {"input_tokens": 5, "output_tokens": 50})
    assert context["provider_usage"] == {
        "read_and_draw": {"sends": 2, "unreported_sends": 0, "input_tokens": 20, "output_tokens": 25476,
                          "cached_input_tokens": None, "output_limit_cuts": 1, "reduced_sends": 1},
        "colors": {"sends": 1, "unreported_sends": 0, "input_tokens": 5, "output_tokens": 50,
                   "cached_input_tokens": None},
    }
    assert usage_result(context["provider_usage"])["tokens_out"] == 25526
    # The API names the counts where they are and leaves them out elsewhere.
    shown = {name: ProviderStageUsage(**entry).model_dump(mode="json")
             for name, entry in context["provider_usage"].items()}
    assert shown == context["provider_usage"]


def test_thinking_settings_are_deduplicated_even_without_reported_usage():
    from inku_server.api_core.models import ProviderStageUsage
    from inku_server.pipeline_product import _add_provider_usage

    context = {}
    settings = {"fields": [{"param": "enable_thinking", "value": False},
                           {"param": "reasoning_effort", "value": "low"}], "default": "adaptive"}
    _add_provider_usage(context, "stage1", None, thinking_sent=settings)
    _add_provider_usage(context, "stage1", None, thinking_sent=settings)
    entry = context["provider_usage"]["stage1"]
    assert entry["thinking_sent"] == ["enable_thinking=false", "reasoning_effort=low", "default:adaptive"]
    assert ProviderStageUsage(**entry).model_dump(mode="json")["thinking_sent"] == entry["thinking_sent"]
    _add_provider_usage(context, "stage2", None, thinking_sent={"fields": [], "default": None})
    assert context["provider_usage"]["stage2"]["thinking_sent"] == []


def test_a_saved_work_keeps_its_total_and_its_stages(host):
    client, service = host
    started = client.post("/api/pipeline/variations", headers={"x-owner": "owner"}, json={
        "kind": "description", "text": POEM,
        "options": {"stage1_model": "openai:fixture-vision", "route": "read_and_draw", "save_artifacts": False}})
    assert started.status_code == 200, started.text
    view = _wait(service, started.json()["execution_id"])
    assert view["phase"]["tag"] == "score_ready", view
    done = service.command("owner", view["execution_id"], {"tag": "perform"})
    assert (done["result"]["tokens_in_stage1"], done["result"]["tokens_out_stage1"]) == (4000, 900)
    item = db.get_items("owner", [done["result"]["history_id"]])[0]
    assert (item["tokens_in"], item["tokens_out"]) == (4000, 900)
    # Each send also counts under its action within the stage (2026-12-10).
    assert item["provider_usage"] == {"read_and_draw": {
        "sends": 2, "unreported_sends": 1, "input_tokens": 4000, "output_tokens": 900, "cached_input_tokens": 3000,
        "actions": {
            "write_description_ddl": {"sends": 1, "unreported_sends": 0, "input_tokens": 4000,
                                      "output_tokens": 900, "cached_input_tokens": 3000},
            "review_description_ddl": {"sends": 1, "unreported_sends": 1, "input_tokens": None,
                                       "output_tokens": None, "cached_input_tokens": None}}}}


TOKEN_COLUMNS = ("tokens_in_stage1", "tokens_out_stage1", "tokens_in_stage2", "tokens_out_stage2")


def test_a_resent_paint_returns_the_same_tokens_by_stage(host, monkeypatch):
    # 2026-12-10: a paint sent again with its Idempotency-Key returns the saved
    # work with the same four token columns as the drawing that saved it.
    from inku_server import pipeline_compat

    _client, service = host
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    data = {"description": POEM, "stage1_model": "openai:fixture-vision", "route": "read_and_draw",
            "save_artifacts": False, "save_history": True}
    first = pipeline_compat.paint("owner", data, "resend-key")
    assert tuple(first[name] for name in TOKEN_COLUMNS) == (4000, 900, 0, 0)
    # The resend is the replay: it starts no run and sends nothing.
    monkeypatch.setattr(pipeline_compat, "_service", lambda: pytest.fail("a replay must not start a run"))
    again = pipeline_compat.paint("owner", data, "resend-key")
    assert again["history_id"] == first["history_id"]
    assert {name: again[name] for name in TOKEN_COLUMNS} == {name: first[name] for name in TOKEN_COLUMNS}
    events = list(pipeline_compat.paint_events("owner", data, "resend-key"))
    assert [event["event"] for event in events] == ["done"]
    assert events[0]["history_id"] == first["history_id"]
    assert {name: events[0][name] for name in TOKEN_COLUMNS} == {name: first[name] for name in TOKEN_COLUMNS}


def test_a_resent_paint_of_a_work_without_stage_usage_has_no_tokens_by_stage(host, monkeypatch):
    from inku_server import pipeline_compat
    from inku_server.persistence.schema import HistoryRow

    with db.engine.begin() as connection:
        connection.execute(HistoryRow.__table__.insert().values(
            id="legacy", user_id="owner", at=1, input=POEM, ddl=DDL, score="{}", svg="<svg/>", elapsed_ms=0,
            tokens_in=500, tokens_out=60, idempotency_key="legacy-key"))
    assert "provider_usage" not in db.get_items("owner", ["legacy"])[0]
    monkeypatch.setattr(pipeline_compat, "_service", lambda: pytest.fail("a replay must not start a run"))
    data = {"description": POEM, "save_history": True}
    for answer in (pipeline_compat.paint("owner", data, "legacy-key"),
                   next(pipeline_compat.paint_events("owner", data, "legacy-key"))):
        assert answer["history_id"] == "legacy"
        assert {name: answer[name] for name in TOKEN_COLUMNS} == dict.fromkeys(TOKEN_COLUMNS)


def test_a_new_works_history_item_has_the_tokens_by_stage(host, monkeypatch):
    # 2026-12-10: a work read from the history carries the four columns of the
    # drawing that saved it, read from its provider_usage as a resend reads them.
    from inku_server import pipeline_compat

    _client, service = host
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    data = {"description": POEM, "stage1_model": "openai:fixture-vision", "route": "read_and_draw",
            "save_artifacts": False, "save_history": True}
    first = pipeline_compat.paint("owner", data, "listed-key")
    item = db.get_items("owner", [first["history_id"]])[0]
    assert {name: item[name] for name in TOKEN_COLUMNS} == {name: first[name] for name in TOKEN_COLUMNS}
    assert tuple(item[name] for name in TOKEN_COLUMNS) == (4000, 900, 0, 0)
    from inku_server.api_core.models import HistoryItem
    shown = HistoryItem.model_validate(item).model_dump(exclude_none=True)
    assert {name: shown[name] for name in TOKEN_COLUMNS} == {name: first[name] for name in TOKEN_COLUMNS}


def test_a_history_item_without_stage_usage_has_no_tokens_by_stage(host):
    from inku_server.persistence.schema import HistoryRow

    with db.engine.begin() as connection:
        connection.execute(HistoryRow.__table__.insert().values(
            id="unstaged", user_id="owner", at=1, input=POEM, ddl=DDL, score="{}", svg="<svg/>", elapsed_ms=0,
            tokens_in=500, tokens_out=60))
    item = db.get_items("owner", ["unstaged"])[0]
    assert {name: item.get(name) for name in TOKEN_COLUMNS} == dict.fromkeys(TOKEN_COLUMNS)
