"""The prompt tab shows the system prompts a work actually sent (2026-09-25).

The tab once showed a prompt rebuilt from the Python layers, presented as the
one sent; it left with those layers. The shared pipeline builds each system
prompt per work -- installed plugins, the sketch note and compiler feedback
join Stage 1, and relation grammar joins Stage 2 only when the DDL needs it --
so the host keeps the one it sent, on the execution, for its owner to read.
The sketch and the composition reading joined the tab on 2026-10-13, with what
they were given; `stages` tells a stage that called no model from one drawn
before its record began. The laws stage and the color stage joined it the same
way on 2026-10-20.
"""

from __future__ import annotations

import json
import uuid

import pytest
from fastapi.testclient import TestClient

from inku_server import db, pipeline_product
from inku_server.api import app
from inku_server.pipeline_product import record_system_prompt, system_prompts_view

client = TestClient(app)

DDL = "画面の横0.5、縦0.5の位置に、黒い円を置く。"


@pytest.fixture
def author():
    suffix = uuid.uuid4().hex[:8]
    group = db.add_user_group(f"prompt-tab-{suffix}")
    user = db.add_user(
        username=f"prompt-tab-{suffix}",
        email=f"prompt-tab-{suffix}@example.test",
        password="password-123",
        permission_groups=["users"],
        group_id=group["id"],
    )
    token = db.create_session(user["id"])
    yield {"Authorization": f"Bearer {token}"}
    db.delete_user(user["id"], cascade=True)
    db.delete_user_group(group["id"])


@pytest.fixture
def sent(monkeypatch):
    """Stage 1 answering one fixed drawing, keeping each action it was sent."""
    actions: list[dict] = []

    class Stage1:
        def __init__(self, _options, **_kwargs):
            pass

        def __call__(self, action):
            actions.append(action)
            return {
                "tag": "normalized_ddl_generated",
                "identity": action["identity"],
                "response": json.dumps({"normalized_ddl": DDL}),
                "elapsed_ms": "3",
            }

    monkeypatch.setattr(pipeline_product, "SingleAttemptProvider", Stage1)
    return actions


def _system_prompts(headers: dict[str, str], variation_id: str):
    return client.get(f"/api/pipeline/variations/{variation_id}/system-prompts", headers=headers)


def test_a_drawing_shows_the_stage_1_system_prompt_it_sent(author, sent):
    painted = client.post("/api/paint", json={
        "description": "一滴の墨", "stage1_model": "nvidia:poolside/laguna-xs-2.1",
        "save_history": True,
    }, headers=author)
    assert painted.status_code == 200, painted.text

    response = _system_prompts(author, painted.json()["pipeline_variation_id"])
    assert response.status_code == 200, response.text
    body = response.json()
    prompt = sent[-1]["payload"]["prompt"]
    assert body["recorded"] is True
    assert body["stage1"] == {
        "system": prompt["system"],
        "prompt_id": prompt["prompt_id"],
        "prompt_digest": prompt["prompt_digest"],
        "instruction_language": prompt["instruction_language"],
        "attempt": 1,
    }
    # No hole was left, so Stage 2 never called a model; nor did a sketch, a
    # reading, the laws stage or the color stage. The execution kept every
    # stage, so each reads as not sent.
    assert body["stage2"] is None
    assert body["sketch"] is None and body["composition"] is None and body["laws"] is None
    assert body["colors"] is None
    assert body["stages"] == ["catalog_reading", "catalog", "image_catalog", "image_ddl", "image_review",
                              "sketch", "stage1", "composition", "laws", "colors", "stage2",
                              "reading", "description_composition", "description_ddl", "description_review", "title", "placement"]


def _action(tag: str, attempt: int, system: str) -> dict:
    return {
        "tag": tag,
        "identity": {"action_id": "a", "attempt": str(attempt), "request_digest": "d"},
        "payload": {
            "prompt": {
                "system": system,
                "prompt_id": f"{tag}-prompt",
                "prompt_digest": f"digest-{attempt}",
                "instruction_language": "ja",
                "message": f"{tag} message",
            }
        },
    }


def test_the_last_attempt_of_each_stage_is_kept_and_other_actions_are_not():
    context: dict = {"system_prompts": {}}
    record_system_prompt(context, _action("generate_sketch", 1, "sketch"))
    record_system_prompt(context, _action("select_description_catalog", 1, "catalog"))
    record_system_prompt(context, _action("generate_normalized_ddl", 1, "first"))
    record_system_prompt(context, _action("generate_normalized_ddl", 2, "with feedback"))
    record_system_prompt(context, _action("read_composition", 1, "reading"))
    record_system_prompt(context, _action("choose_laws", 1, "laws"))
    record_system_prompt(context, _action("choose_colors", 1, "colors"))
    record_system_prompt(context, _action("complete_visible_ddl_holes", 1, "holes"))

    prompts = context["system_prompts"]
    assert prompts["stage1"]["system"] == "with feedback"
    assert prompts["stage1"]["attempt"] == 2
    record_system_prompt(context, _action("place_words", 1, "placer"))
    assert prompts["placement"]["system"] == "placer"
    assert prompts["stage2"]["system"] == "holes"
    assert prompts["sketch"]["system"] == "sketch"
    assert prompts["composition"]["system"] == "reading"
    assert prompts["laws"]["system"] == "laws"
    assert prompts["colors"]["system"] == "colors"
    # The catalog choice is shown with what it was given (2026-10-26; it sent
    # unrecorded before), and so are the image tab's three.
    assert prompts["catalog"]["system"] == "catalog"
    assert prompts["catalog"]["message"] == "select_description_catalog message"
    for tag, stage in (("select_image_catalog", "image_catalog"), ("write_image_ddl", "image_ddl"),
                       ("review_image_ddl", "image_review")):
        record_system_prompt(context, _action(tag, 1, stage))
        assert prompts[stage]["system"] == stage and prompts[stage]["message"] == f"{tag} message"
    assert set(prompts) == {"placement", "catalog", "sketch", "stage1", "composition", "laws", "colors", "stage2",
                            "image_catalog", "image_ddl", "image_review"}
    # The sketch, the reading, the laws stage and the color stage keep what
    # they were given; Stage 1 and Stage 2 as before.
    assert prompts["sketch"]["message"] == "generate_sketch message"
    assert prompts["composition"]["message"] == "read_composition message"
    assert prompts["laws"]["message"] == "choose_laws message"
    assert prompts["colors"]["message"] == "choose_colors message"
    assert set(prompts["stage1"]) == set(prompts["stage2"]) == {
        "system", "prompt_id", "prompt_digest", "instruction_language", "attempt"
    }


def test_a_prompt_without_a_message_is_kept_without_one():
    action = _action("read_composition", 1, "reading")
    del action["payload"]["prompt"]["message"]
    context: dict = {"system_prompts": {}}
    record_system_prompt(context, action)
    assert context["system_prompts"]["composition"]["system"] == "reading"
    assert "message" not in context["system_prompts"]["composition"]


def test_color_reading_and_choice_keep_separate_latest_attempts_and_legacy_choice():
    context = {"system_prompts": {}}
    reading = _action("select_description_catalog", 1, "reading")
    reading["payload"]["prompt"]["prompt_id"] = "inku.description-color-reading-prompt.v1"
    choice = _action("select_description_catalog", 1, "choice")
    choice["payload"]["prompt"]["prompt_id"] = "inku.description-catalog-choice-prompt.v1"
    record_system_prompt(context, reading)
    record_system_prompt(context, choice)
    assert context["system_prompts"]["catalog_reading"]["message"] == "select_description_catalog message"
    assert context["system_prompts"]["catalog"]["system"] == "choice"
    legacy = _action("select_description_catalog", 2, "legacy")
    record_system_prompt(context, legacy)
    assert context["system_prompts"]["catalog"]["system"] == "legacy"
    assert context["system_prompts"]["catalog_reading"]["system"] == "reading"


def test_an_execution_from_before_the_sketch_and_the_reading_kept_stage_1_and_stage_2():
    kept = {"stage1": {"system": "planner"}, "stage2": None}
    # Saved before 2026-10-13: no list of stages.
    assert system_prompts_view({"system_prompts": kept}) == {
        "recorded": True,
        "stages": ["stage1", "stage2"],
        "catalog_reading": None,
        "catalog": None,
        "image_catalog": None,
        "image_ddl": None,
        "image_review": None,
        "sketch": None,
        "stage1": {"system": "planner"},
        "composition": None,
        "laws": None,
        "colors": None,
        "stage2": None,
        "reading": None,
        "description_composition": None,
        "description_ddl": None,
        "description_review": None,
        "placement": None,
        "title": None,
    }
    # Saved before the record began at all.
    assert system_prompts_view({})["recorded"] is False
    assert system_prompts_view({})["stages"] == []
