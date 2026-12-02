"""A work's title (2026-11-28): optional; written by the author on the work, or
from the description before a new work is drawn when automatic titles are on.
A child takes its parent's title when it is saved."""

from __future__ import annotations

import json
import time
import uuid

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
from inku_server.pipeline_product import ProductPipelineEffects, record_system_prompt
from inku_server.persistence.work_title import WorkTitleError, normalize_title


POEM = "紫のにほへる妹を憎くあらば人妻ゆゑに我恋ひめやも [大海人皇子 万葉集]"
DDL = "背景を黄で埋める。\n画面の横0.3、縦0.7の位置に、直径0.1の赤の塗りの円を1個置く。"
READING = {
    "viewpoint": {"speaker": "我（語り手）", "speaker_quote": "我", "eye": "目の高さで、隔たった先の女の姿を見ている。",
                  "addressee_quote": "妹", "speaker_seen_quote": ""},
    "core": ["目の先にひとりの女の姿があり、輪郭に紫がにじむ。"],
    "items": [{"kind": "scene", "quote": "紫のにほへる妹", "image": "女の輪郭に紫が重なる。"}],
    "reading": "紫の色が照り映える姿として読んだ。",
}
WRITTEN = {"ddl": DDL, "figures": [{"who": "addressee", "what": "妹"}]}


@pytest.fixture
def host(tmp_path, monkeypatch):
    from inku_server import model_settings
    from inku_server.api_core import common, rendering, thumbnails
    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'title.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(rendering, "_submit_history_artifact_save", lambda _: None)
    monkeypatch.setattr(thumbnails, "submit_thumbnail_build", lambda _: None)

    def offered(provider, model, settings, *, purpose, normalized_settings=None):
        return provider == "openai" and model == "fixture-text" and purpose == "llm"

    monkeypatch.setattr(model_settings, "model_is_offered", offered)
    monkeypatch.setattr(common, "_model_offered_to", lambda actor, model, *, purpose, **kwargs: (
        model == "openai:fixture-text" and purpose == "llm"
    ))
    with engine.begin() as connection:
        connection.execute(UserAccountRow.__table__.insert().values(
            id="owner", username="owner", email="owner@example.test", password_hash="unused", role="user", at=1,
        ))
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    sent: list[dict] = []
    answers = {
        "generate_title": ("title_generated", {"title": "「紫の妹」"}),
        "read_description": ("description_read", READING),
        "write_description_ddl": ("description_ddl_written", WRITTEN),
        "review_description_ddl": ("description_ddl_reviewed", WRITTEN),
    }

    def provider(owner, context, images=()):
        def perform(action):
            sent.append({"tag": action["tag"], "message": action["payload"]["prompt"].get("message")})
            record_system_prompt(context, action)
            tag, response = answers[action["tag"]]
            return {"tag": tag, "identity": action["identity"], "response": json.dumps(response, ensure_ascii=False),
                    "elapsed_ms": "1"}
        return perform

    service = PipelineService(
        binding, VariationAuthorityStore(engine), config_for=effects.settings.config_for,
        prepare_for=effects.prepare, provider_for=lambda _: pytest.fail("provider without context"),
        provider_with_context=provider, image_provider_with_context=provider,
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
        yield client, service, sent, answers
    service.close()
    engine.dispose()


def _draw(client, service, **options):
    body = {"kind": "description", "text": POEM,
            "options": {"stage1_model": "openai:fixture-text", "route": "read_and_draw", "save_artifacts": False, **options}}
    started = client.post("/api/pipeline/variations", json=body, headers={"x-owner": "owner"})
    assert started.status_code == 200, started.text
    deadline = time.monotonic() + 10
    while service.execution("owner", started.json()["execution_id"]).view()["busy"]:
        assert time.monotonic() < deadline, "the run did not finish"
        time.sleep(0.01)
    view = service.execution("owner", started.json()["execution_id"]).view()
    assert view["phase"]["tag"] == "score_ready", view
    return view, service.command("owner", view["execution_id"], {"tag": "perform"})


def _saved_title(history_id: str) -> str | None:
    return db.get_items("owner", [history_id])[0].get("title")


def test_a_new_work_is_named_from_its_description_first_when_asked(host):
    client, service, sent, _ = host
    _, done = _draw(client, service, auto_title=True)
    tags = [entry["tag"] for entry in sent]
    assert tags[0] == "generate_title" and tags.count("generate_title") == 1
    # The title is asked from the description the drawing reads: its labels cut.
    assert json.loads(sent[0]["message"]) == {"description": "紫のにほへる妹を憎くあらば人妻ゆゑに我恋ひめやも"}
    assert done["result"]["title"] == "紫の妹"
    assert _saved_title(done["result"]["history_id"]) == "紫の妹"
    assert "title" in service.system_prompts("owner", done["variation_id"])


def test_no_title_is_asked_for_unless_the_author_turned_it_on(host):
    client, service, sent, _ = host
    _, done = _draw(client, service)
    assert "generate_title" not in [entry["tag"] for entry in sent]
    assert _saved_title(done["result"]["history_id"]) is None


def test_an_unusable_title_leaves_the_work_untitled_and_drawn(host):
    client, service, sent, answers = host
    answers["generate_title"] = ("title_generated", {"title": "紫の\n妹"})
    _, done = _draw(client, service, auto_title=True)
    assert sent[0]["tag"] == "generate_title"
    assert "title" not in done["result"]
    assert _saved_title(done["result"]["history_id"]) is None


def test_a_child_takes_its_parents_title_and_is_not_named_again(host):
    client, service, sent, _ = host
    view, done = _draw(client, service, auto_title=True)
    sent.clear()
    child = client.post(f"/api/pipeline/variations/{view['variation_id']}/fork-description", headers={"x-owner": "owner"},
                        json={"expected_revision": done["authority"]["revision"], "description": POEM,
                              "options": {"auto_title": True, "save_artifacts": False}})
    assert child.status_code == 200, child.text
    deadline = time.monotonic() + 10
    while service.execution("owner", child.json()["execution_id"]).view()["busy"]:
        assert time.monotonic() < deadline
        time.sleep(0.01)
    child_done = service.command("owner", child.json()["execution_id"], {"tag": "perform"})
    assert "generate_title" not in [entry["tag"] for entry in sent]
    assert _saved_title(child_done["result"]["history_id"]) == "紫の妹"


def test_a_drawing_that_names_a_lineage_parent_is_not_named(host):
    client, service, sent, _ = host
    body = {"kind": "description", "text": POEM,
            "options": {"stage1_model": "openai:fixture-text", "route": "read_and_draw", "save_artifacts": False,
                        "auto_title": True, "lineage_parent_node_id": "a-parent-node"}}
    started = client.post("/api/pipeline/variations", json=body, headers={"x-owner": "owner"})
    assert started.status_code == 200, started.text
    deadline = time.monotonic() + 10
    while service.execution("owner", started.json()["execution_id"]).view()["busy"]:
        assert time.monotonic() < deadline
        time.sleep(0.01)
    assert sent and "generate_title" not in [entry["tag"] for entry in sent]


def test_the_paint_route_passes_the_setting_on():
    from inku_server.pipeline_compat import _options

    assert _options({"description": POEM, "auto_title": True}, save_history=True)["auto_title"] is True
    assert "auto_title" not in _options({"description": POEM, "auto_title": False}, save_history=True)


def test_the_title_rule_is_the_cores():
    assert normalize_title("  灯台の夜　") == "灯台の夜"
    assert normalize_title("   ") is None
    assert normalize_title(None) is None
    for refused, code in (("灯台\n夜", "control_character"), ("字" * 101, "too_long")):
        with pytest.raises(WorkTitleError) as caught:
            normalize_title(refused)
        assert caught.value.code == code


def test_the_owner_sets_and_removes_a_title_through_the_api():
    from inku_server.api import app

    client = TestClient(app)
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"title-group-{suffix}")
    owner = db.add_user(username=f"title-{suffix}", email=f"title-{suffix}@example.test", password="password-123",
                        permission_groups=["users"], group_id=group["id"])
    other = db.add_user(username=f"title-other-{suffix}", email=f"title-other-{suffix}@example.test",
                        password="password-123", permission_groups=["users"], group_id=group["id"])
    tokens = [db.create_session(owner["id"]), db.create_session(other["id"])]
    headers, other_headers = ({"Authorization": f"Bearer {token}"} for token in tokens)
    try:
        item = db.add_item({"id": str(uuid.uuid4()), "user_id": owner["id"], "at": 1, "input": "灯台", "source_text": "灯台",
                            "ddl": "背景を白で塗る。", "score": {"canvas": "square", "instructions": []},
                            "svg": "<svg xmlns='http://www.w3.org/2000/svg'/>", "history_visibility": "normal"})
        assert item["title"] is None
        path = f"/api/history/{item['id']}/title"
        named = client.patch(path, json={"title": " 灯台の夜 "}, headers=headers)
        assert named.status_code == 200, named.text
        assert named.json() == {"id": item["id"], "title": "灯台の夜"}
        assert client.patch(path, json={"title": "灯台\n夜"}, headers=headers).json()["detail"] == "title_control_character"
        assert client.patch(path, json={"title": "字" * 101}, headers=headers).status_code == 422
        assert client.patch(path, json={"title": "他人の名"}, headers=other_headers).status_code == 404
        assert db.get_items(owner["id"], [item["id"]])[0]["title"] == "灯台の夜"
        removed = client.patch(path, json={"title": ""}, headers=headers)
        assert removed.json() == {"id": item["id"]}
        assert db.get_items(owner["id"], [item["id"]])[0]["title"] is None
    finally:
        for user, token in zip((owner, other), tokens, strict=True):
            db._history.HistoryOwnedDataPurgeWriter(db.SessionLocal, db._owner_actor, db._delete_acl_for_histories).delete_all(user["id"])
            db.delete_session(token)
            db.delete_user(user["id"])
        db.delete_user_group(group["id"])
