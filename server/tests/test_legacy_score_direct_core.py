"""Old Scores are sent to core unchanged; normalization happens only in the backfill."""
import uuid

import pytest
from fastapi.testclient import TestClient

from inku_server import db
from inku_server.api import app

client = TestClient(app)


@pytest.fixture
def author():
    suffix = uuid.uuid4().hex[:10]
    group = db.add_user_group(f"k10-{suffix}")
    user = db.add_user(username=f"k10-{suffix}", email=f"k10-{suffix}@example.test",
                       password="password-123", permission_groups=["users"], group_id=group["id"])
    token = db.create_session(user["id"])
    yield {"Authorization": f"Bearer {token}"}, user
    db.delete_session(token)
    db.delete_user(user["id"])
    db.delete_user_group(group["id"])


@pytest.mark.parametrize("weight", ["hair", "rope"])
@pytest.mark.parametrize("path", ["/api/render-svg", "/api/render-score", "/api/history"])
def test_core_refuses_unmigrated_old_weights_with_422(author, path, weight):
    headers, _ = author
    score = {"version": "0.1.0", "instructions": [
        {"primitive": "circle", "center": [0.5, 0.5], "radius": 0.15, "weight": weight}
    ]}
    body = {"score": score, "input": "test", "at": 1, "save_artifacts": False}
    response = client.post(path, headers=headers, json=body)
    assert response.status_code == 422, response.text
    assert response.json()["detail"]["code"] == "score_invalid"


def test_migrated_old_score_passes_unchanged_and_can_be_saved(author):
    headers, user = author
    score = {"version": "0.1.0", "instructions": [
        {"primitive": "circle", "center": [0.5, 0.5], "radius": 0.15, "weight": "silverpoint"}
    ]}
    render = client.post("/api/render-score", headers=headers, json={"score": score, "input": "test"})
    assert render.status_code == 200, render.text
    assert render.json()["score"] == score
    saved = client.post("/api/history", headers=headers,
                        json={"score": score, "input": "test", "at": 1, "save_artifacts": False})
    assert saved.status_code == 200, saved.text
    ident = saved.json()["id"]
    try:
        assert saved.json()["score"] == score
        redraw = client.get(f"/api/history/{ident}/svg?profile=editable", headers=headers)
        assert redraw.status_code == 200, redraw.text
    finally:
        db.delete_items(user["id"], [ident])


@pytest.mark.parametrize("source,requested,resolved,expected", [
    ("静かな湖", None, None, "ja"),
    ("quiet lake", "auto", "", "en"),
    ("quiet lake", "ja", None, "ja"),
    ("静かな湖", "en", None, "en"),
    ("", None, None, "ja"),
    ("静かな湖", "ja", "en", "en"),
])
def test_history_post_fills_only_missing_instruction_language(author, source, requested, resolved, expected):
    headers, user = author
    score = {"version": "0.1.0", "instructions": [
        {"primitive": "circle", "center": [0.5, 0.5], "radius": 0.15, "weight": "silverpoint"}
    ]}
    response = client.post("/api/history", headers=headers, json={
        "score": score, "input": source, "source_text": source, "at": 1, "save_artifacts": False,
        "instruction_lang_requested": requested, "instruction_lang_resolved": resolved,
    })
    assert response.status_code == 200, response.text
    ident = response.json()["id"]
    try:
        assert response.json()["instruction_lang_resolved"] == expected
        assert db.get_items(user["id"], [ident])[0]["instruction_lang_resolved"] == expected
    finally:
        db.delete_items(user["id"], [ident])


def test_technical_pen_score_renders_saves_and_replays(author):
    headers, user = author
    score = {"version": "0.27.0", "instructions": [
        {"primitive": "line", "from": [0.2, 0.5], "to": [0.8, 0.5], "weight": "technical_pen"}
    ]}
    drawn = client.post("/api/render-score", headers=headers, json={"score": score, "input": "technical pen"})
    assert drawn.status_code == 200, drawn.text
    assert drawn.json()["score"] == score
    assert "<line " in drawn.json()["svg"]
    saved = client.post("/api/history", headers=headers,
                        json={"score": score, "input": "technical pen", "at": 1, "save_artifacts": False})
    assert saved.status_code == 200, saved.text
    ident = saved.json()["id"]
    try:
        replay = client.post("/api/render-score", headers=headers,
                             json={"work_id": ident, "score": score, "replay_saved_work": True})
        assert replay.status_code == 200, replay.text
        assert replay.json()["score"] == score
        assert "<line " in replay.json()["svg"]
    finally:
        db.delete_items(user["id"], [ident])


def test_technical_pen_score_with_old_version_warns_about_the_mismatch(author):
    headers, _ = author
    score = {"version": "0.26.0", "instructions": [
        {"primitive": "line", "from": [0.2, 0.5], "to": [0.8, 0.5], "weight": "technical_pen"}
    ]}
    old = client.post("/api/render-score", headers=headers, json={"score": score, "input": "technical pen"})
    # SPEC §2.1: a known old edition with a newer field is drawn with a warning.
    assert old.status_code == 200, old.text
    warnings = old.json()["render_warnings"]
    assert any(w["kind"] == "score_version_mismatch" and w["name"] == "0.26.0" for w in warnings)


def test_new_old_score_is_not_clamped_by_python_limits(author):
    headers, _ = author
    score = {"version": "0.1.0", "instructions": [
        {"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.01, 0.01],
         "arrangement": {"count": 600, "layout": "scatter"}}
    ]}
    response = client.post("/api/render-score", headers=headers,
                           json={"score": score, "limits": {"represented_count_max": 60}})
    assert response.status_code == 200, response.text
    assert response.json()["score"] == score
    assert response.json()["render_limits"]["represented_count_max"] == 60


def test_legacy_endpoints_and_history_export_enforce_svg_byte_limit(author, monkeypatch):
    from inku_server.api_core import rendering

    headers, user = author
    score = {"version": "0.1.0", "instructions": [
        {"primitive": "circle", "center": [0.5, 0.5], "radius": 0.15, "weight": "silverpoint"}
    ]}
    saved = client.post("/api/history", headers=headers,
                        json={"score": score, "input": "test", "at": 2, "save_artifacts": False})
    assert saved.status_code == 200, saved.text
    ident = saved.json()["id"]
    try:
        monkeypatch.setattr(rendering, "_generated_svg_limit_bytes", lambda: 64)
        requests = [
            ("post", "/api/render-svg", {"score": score}),
            ("post", "/api/render-score", {"score": score, "input": "test"}),
            ("post", "/api/history", {"score": score, "input": "test", "at": 3, "save_artifacts": False}),
            ("get", f"/api/history/{ident}/svg?profile=editable", None),
        ]
        for method, path, body in requests:
            response = client.request(method, path, headers=headers, json=body)
            assert response.status_code == 422, (path, response.text)
            assert response.json()["detail"]["code"] == "generated_svg_too_large"
            assert response.json()["detail"]["limit_bytes"] == 64
    finally:
        db.delete_items(user["id"], [ident])
