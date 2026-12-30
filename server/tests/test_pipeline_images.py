"""Image input stays transient while the real core authors and saves its DDL."""

from __future__ import annotations

import base64
import hashlib
import json
import time
from io import BytesIO

import pytest
from fastapi import FastAPI, Header
from fastapi.testclient import TestClient
from PIL import Image
from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker

from inku_server import db
from inku_server.persistence.schema import Base, UserAccountRow
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.pipeline_api import PipelineService, pipeline_router, register_pipeline_errors
from inku_server.pipeline_candidate import CandidateExecution, CandidateHostError, PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_images import PendingImages, prepare_image
from inku_server.pipeline_product import ProductPipelineEffects, record_system_prompt


def test_image_review_waits_for_capacity_and_records_timeout(monkeypatch):
    from types import SimpleNamespace
    from concurrent.futures import ThreadPoolExecutor
    from threading import Event
    from inku_server import pipeline_images
    from inku_server.api_core import state

    run = SimpleNamespace(owner_id="owner", context={}, image_data={}, snapshot=lambda: {}, view=lambda: {"execution_id": "run"})
    service = PipelineService(None, None, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=1,
                              image_review_options=lambda *_: {})
    calls, started = [], Event()
    slots = state._RenderCapacity(1)
    monkeypatch.setattr(state, "_render_slots", slots)
    monkeypatch.setattr(state, "_RENDER_TURN_WAIT_SECONDS", 0.01)
    monkeypatch.setattr(state, "_FINISHED_RUN_RENDER_WAIT_SECONDS", 2)

    def review(*args, capacity, **kwargs):
        calls.append(1)
        started.set()
        with capacity:
            return ({"sha256": "image"}, "data")

    monkeypatch.setattr(pipeline_images, "review_drawing", review)
    action = {"identity": {"action_id": "a"}}
    try:
        with ThreadPoolExecutor(1) as pool:
            assert slots.acquire()
            drawing = pool.submit(service._image_review, run, action)
            assert started.wait(1)
            time.sleep(0.04)
            assert not drawing.done()
            slots.release()
            assert drawing.result(1)["tag"] == "image_review_drawn"
        assert len(calls) == 1
        monkeypatch.setattr(state, "_FINISHED_RUN_RENDER_WAIT_SECONDS", 0.02)
        assert slots.acquire()
        try:
            assert service._image_review(run, action)["tag"] == "image_review_undrawn"
            assert run.context["image_review_skipped"] == "render_capacity"
            assert len(calls) == 2
        finally:
            slots.release()
    finally:
        service.close()


@pytest.mark.parametrize("measured", ["final", "intermediate"])
def test_image_review_core_svg_refusal_stays_undrawn(monkeypatch, measured):
    from contextlib import nullcontext
    from types import SimpleNamespace
    from inku_server.api_core import rendering, state

    answers = []
    def image_review_svg(_snapshot, request):
        answers.append(json.loads(request))
        return json.dumps({"error": "svg_output_too_large", "limit_bytes": 5,
                           "measured": measured, "message": "too large"}).encode()
    binding = SimpleNamespace(image_review_svg=image_review_svg)
    snapshot = {"action": {"payload": {"width": 2, "height": 2}}}
    run = SimpleNamespace(owner_id="owner", context={}, image_data={}, snapshot=lambda: snapshot,
                          view=lambda: {"execution_id": "run"})
    monkeypatch.setattr(rendering, "_generated_svg_limit_bytes", lambda: 5)
    monkeypatch.setattr(state, "_finished_run_capacity", lambda owner, stop: nullcontext())
    service = PipelineService(binding, None, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=1,
                              image_review_options=lambda *_: {})
    try:
        assert service._image_review(run, {"identity": "a"}) == {"tag": "image_review_undrawn", "identity": "a"}
        assert answers == [{"max_svg_bytes": 5}]
        assert run.image_data == {}
    finally:
        service.close()


def _file(format="PNG", size=(80, 40), *, exif=None):
    data = BytesIO()
    Image.new("RGB", size, (210, 30, 40)).save(data, format=format, **({"exif": exif} if exif else {}))
    return data.getvalue()


@pytest.mark.parametrize("format", ["JPEG", "PNG", "GIF", "TIFF"])
def test_inputs_become_small_metadata_free_jpegs(format):
    binding = PipelineBinding()
    prepared = prepare_image(binding, _file(format, (1600, 800)))
    assert (prepared.original_width, prepared.original_height) == (1600, 800)
    canvas = json.loads(binding.image_canvas(b'{"original":[1600,800]}'))
    assert (prepared.reference["width"], prepared.reference["height"]) == tuple(canvas["sent"])
    assert prepared.nearest_format_id == canvas["nearest_format_id"]
    assert prepared.reference["sha256"] == hashlib.sha256(prepared.jpeg).hexdigest()
    with Image.open(BytesIO(prepared.jpeg)) as image:
        assert image.format == "JPEG" and image.mode == "RGB"
        assert not image.getexif()
    assert prepared.thumbnail.startswith("data:image/jpeg;base64,")


def test_orientation_and_first_gif_frame_are_the_input_seen():
    binding = PipelineBinding()
    exif = Image.Exif()
    exif[274] = 6
    oriented = prepare_image(binding, _file("JPEG", (80, 40), exif=exif))
    assert (oriented.original_width, oriented.original_height) == (40, 80)
    data = BytesIO()
    Image.new("RGB", (20, 10), "red").save(
        data, format="GIF", save_all=True, append_images=[Image.new("RGB", (20, 10), "blue")],
    )
    first = prepare_image(binding, data.getvalue())
    with Image.open(BytesIO(first.jpeg)) as image:
        red, _, blue = image.getpixel((0, 0))
        assert red > 200 and blue < 20
    with pytest.raises(CandidateHostError, match="image_invalid"):
        prepare_image(binding, b"not an image")
    policy = json.loads(binding.image_input_policy())
    policy["policy"]["max_bytes"] = 1
    binding.image_input_policy = lambda: json.dumps(policy)
    with pytest.raises(CandidateHostError, match="image_too_large"):
        prepare_image(binding, _file())


def test_waiting_uploads_are_owner_scoped_bounded_and_expire():
    clock = [0]
    pending = PendingImages(1, clock=lambda: clock[0])
    image = prepare_image(PipelineBinding(), _file())
    try:
        first = pending.add("owner", image)
        with pytest.raises(CandidateHostError, match="image_missing"):
            pending.get("other", first["image_id"])
        second = pending.add("owner", image)
        with pytest.raises(CandidateHostError, match="image_missing"):
            pending.get("owner", first["image_id"])
        clock[0] = 901
        with pytest.raises(CandidateHostError, match="image_missing"):
            pending.get("owner", second["image_id"])
    finally:
        pending.clear()


@pytest.fixture
def image_host(tmp_path, monkeypatch):
    from inku_server import model_settings
    from inku_server import pipeline_api
    from inku_server.api_core import rendering, thumbnails
    class CapturedExecution(CandidateExecution):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, **kwargs, transcript=[])
    monkeypatch.setattr(pipeline_api, "CandidateExecution", CapturedExecution)
    binding = PipelineBinding()
    engine = create_engine(f"sqlite:///{tmp_path / 'image.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(rendering, "_submit_history_artifact_save", lambda _: None)
    monkeypatch.setattr(thumbnails, "submit_thumbnail_build", lambda _: None)
    admission = []

    real_target = model_settings.send_target
    def target(ref, **kwargs):
        answer = real_target(ref, **kwargs)
        if kwargs.get("operation") == "vision_advice":
            admission.append((answer["provider"], answer["model"], "vision"))
            if answer["model"] == "fixture-vision":
                answer["offered"] = answer["provider"] == "openai"
        return answer
    monkeypatch.setattr(model_settings, "send_target", target)
    with engine.begin() as connection:
        connection.execute(UserAccountRow.__table__.insert().values(
            id="owner", username="owner", email="owner@example.test", password_hash="unused", role="user", at=1,
        ))
    manifest = default_manifest(binding)
    effects = ProductPipelineEffects(binding, manifest)
    store = VariationAuthorityStore(engine)
    sent = []

    def provider(owner, context, images):
        def perform(action):
            assert owner == "owner"
            record_system_prompt(context, action)
            refs = action["payload"]["prompt"]["images"]
            assert len(images) == len(refs)
            for data_url, ref in zip(images, refs, strict=True):
                assert hashlib.sha256(base64.b64decode(data_url.split(",", 1)[1])).hexdigest() == ref["sha256"]
            sent.append((action["tag"], list(refs)))
            if action["tag"] == "select_image_catalog":
                response = {"catalog_id": "default"}
                tag = "image_catalog_selected"
            else:
                response = {"ddl": "画面比2:1。\n背景を黄で埋める。\n画面の横0.3、縦0.7の位置に、直径0.1の赤の塗りの円を1個置く。"}
                tag = {"write_image_ddl": "image_ddl_written", "review_image_ddl": "image_ddl_reviewed"}[action["tag"]]
            return {"tag": tag, "identity": action["identity"], "response": json.dumps(response, ensure_ascii=False),
                    "elapsed_ms": "1"}
        return perform

    service = PipelineService(
        binding, store, config_for=effects.settings.config_for,
        prepare_for=effects.prepare, provider_for=lambda _: pytest.fail("non-image provider"),
        image_provider_with_context=provider, image_review_options=effects.image_review_options,
        render_for=None, render_with_context=effects.render_options, project_result=effects.save_result,
        max_workers=1, max_effect_steps=32, max_retained_runs=2,
    )
    app = FastAPI()

    def actor(x_owner: str = Header(...)):
        return {"id": x_owner}

    app.include_router(pipeline_router(service, actor))
    register_pipeline_errors(app)
    with TestClient(app) as client:
        yield client, service, effects, sent, admission
    service.close()
    engine.dispose()


def _wait(service, execution_id):
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        run = service.execution("owner", execution_id)
        view = run.view()
        if not view["busy"]:
            # The worker clears transient images after the core's final state.
            service._jobs[("owner", execution_id)].result(timeout=max(0.001, deadline - time.monotonic()))
            return run, view
        time.sleep(0.01)
    pytest.fail("image run did not finish")


@pytest.mark.parametrize("flags", [["llm"], ["vision"], [], ["unknown"], None])
def test_image_admission_uses_publication_and_admin_rights(image_host, monkeypatch, flags):
    from inku_server.model_settings import normalize_model_settings
    client, _, effects, _, _ = image_host
    model = {"id": "old-model"}
    if flags is not None:
        model["purposes"] = flags
    settings = normalize_model_settings({"providers": {"openai": {
        "models": [model], "enabled_models": {"old-model": False},
    }}})
    monkeypatch.setattr(db, "get_model_settings", lambda: settings)
    headers = {"x-owner": "owner", "content-type": "application/octet-stream"}
    uploaded = client.post("/api/pipeline/images", content=_file(), headers=headers)
    options = {"stage1_model": "openai:old-model"}
    refused = client.post("/api/pipeline/variations", headers={"x-owner": "owner"}, json={
        "kind": "image", "text": "", "image_id": uploaded.json()["image_id"], "options": options,
    })
    assert refused.status_code == 403 and refused.json()["detail"]["code"] == "model_not_offered", refused.text
    with monkeypatch.context() as admin:
        admin.setattr(db, "has_permission_group", lambda actor, name: name == "admins")
        effects.prepare("owner", "image", "", options, None)
    settings["providers"]["openai"]["enabled_models"]["old-model"] = True
    effects.prepare("owner", "image", "", options, None)
    monkeypatch.setattr(db, "get_user", lambda *args, **kwargs: {"model_settings": {}})
    with pytest.raises(CandidateHostError, match="image_model_not_vision"):
        effects.prepare("owner", "image", "", {}, None)


def test_image_uses_english_ui_not_japanese_provenance(image_host):
    client, service, _effects, _sent, _admission = image_host
    uploaded = client.post("/api/pipeline/images", content=_file(),
                           headers={"x-owner": "owner", "content-type": "application/octet-stream"})
    assert uploaded.status_code == 200
    started = client.post("/api/pipeline/variations", headers={"x-owner": "owner"}, json={
        "kind": "image", "text": "test data: 海辺で撮った写真。", "image_id": uploaded.json()["image_id"],
        "options": {"stage1_model": "openai:fixture-vision", "ui_lang": "en"},
    })
    assert started.status_code == 200, started.text
    run, _view = _wait(service, started.json()["execution_id"])
    assert run.config["language"] == "en"
    assert run.context["system_prompts"]["image_ddl"]["instruction_language"] == "en"


def test_image_http_to_review_commit_and_saved_history_keeps_no_input_bytes(image_host):
    client, service, effects, sent, admission = image_host
    headers = {"x-owner": "owner", "content-type": "application/octet-stream"}
    uploaded = client.post("/api/pipeline/images", content=_file("TIFF"), headers=headers)
    assert uploaded.status_code == 200, uploaded.text
    image = uploaded.json()
    assert image["thumbnail"].startswith("data:image/jpeg;base64,")
    options = {"stage1_model": "openai:fixture-vision", "catalog_mode": "auto", "wild": True,
               "sketch": "on", "save_artifacts": False}
    body = {"kind": "image", "text": "test data: 海辺で撮った写真。", "image_id": image["image_id"],
            "canvas_format_id": "image", "options": options}
    refused = client.post("/api/pipeline/variations", json=body, headers={"x-owner": "other"})
    assert refused.status_code == 422 and refused.json()["detail"]["code"] == "image_missing"
    started = client.post("/api/pipeline/variations", json=body, headers={"x-owner": "owner"})
    assert started.status_code == 200, started.text
    run, view = _wait(service, started.json()["execution_id"])
    assert view["phase"]["tag"] == "score_ready", view
    assert [tag for tag, _ in sent] == ["select_image_catalog", "write_image_ddl", "review_image_ddl"]
    assert [len(refs) for _, refs in sent] == [1, 1, 2]
    assert admission == [("openai", "fixture-vision", "vision")]
    assert view["authority"]["authority"] == "ddl_authoritative"
    assert view["description"] == ""
    assert run.config["compiler"]["host"]["canvas_format_id"] == image["nearest_format_id"]
    assert run.config["compiler"]["host"]["canvas_fit"] == "contain"
    assert run.context["host_options"]["wild"] is False
    assert run.context["sketch_request"] == {"mode": "off"}
    assert run.image_data == {}
    assert view["image_ddl"]["drawing"]["media_type"] == "image/png"
    assert view["image_provenance"] == body["text"]
    done = service.command("owner", view["execution_id"], {"tag": "perform"})
    item = db.get_items("owner", [done["result"]["history_id"]])[0]
    assert item["input"] == item["source_text"] == ""
    assert item["image_provenance"] == body["text"]
    assert item["image_ddl"] == view["image_ddl"]
    assert item["description_locked"] is True
    persisted = service.store.read_execution("owner", view["execution_id"]).state_bytes.decode()
    assert "data:image/" not in persisted
    assert "base64" not in persisted
    assert "data:image/" not in json.dumps(run.transcript)
    assert effects.image_review_options(run.snapshot(), run.context)["options"]["render_seed"] == run.context["host_options"]["render_seed"]
    with pytest.raises(CandidateHostError, match="image_missing"):
        service.start("owner", "image", "", image_id=image["image_id"], options=options)


def test_an_upload_waits_for_a_render_slot(image_host, monkeypatch):
    """Decoding an upload takes a server render slot (11-28 review D7)."""
    import threading

    from inku_server.api_core import state

    _, service, _, _, _ = image_host
    slots = state._RenderCapacity(1)
    monkeypatch.setattr(state, "_render_slots", slots)
    assert slots.acquire()
    prepared: list[dict] = []
    upload = threading.Thread(target=lambda: prepared.append(service.prepare_image("owner", _file())))
    upload.start()
    try:
        upload.join(0.3)
        assert upload.is_alive() and prepared == []
    finally:
        slots.release()
    upload.join(5)
    assert not upload.is_alive()
    assert prepared and prepared[0]["image_id"]
    assert slots.active == 0


def test_worker_replacement_stops_before_sending_lost_image(image_host, monkeypatch):
    _, service, _, sent, _ = image_host
    monkeypatch.setattr(service, "_schedule", lambda *args: None)
    image = service.prepare_image("owner", _file())
    view = service.start("owner", "image", "private provenance", image_id=image["image_id"],
                         options={"stage1_model": "openai:fixture-vision"})
    run = service._runs.pop(("owner", view["execution_id"]))
    run.image_data.clear()
    restored = service.execution("owner", view["execution_id"])
    assert restored.view()["busy"] is False
    assert restored.view()["image_failure"]["code"] == "image_missing"
    assert sent == []


def test_review_render_failure_commits_written_ddl_without_logging_pixels(image_host, monkeypatch, caplog):
    _, service, _, sent, _ = image_host
    image = service.prepare_image("owner", _file())

    def unavailable(*args):
        raise RuntimeError("data:image/png;base64,private-bytes <svg>private</svg>")

    monkeypatch.setattr(service, "image_review_options", unavailable)
    view = service.start("owner", "image", "", image_id=image["image_id"],
                         options={"stage1_model": "openai:fixture-vision"})
    run, finished = _wait(service, view["execution_id"])
    assert finished["phase"]["tag"] == "score_ready"
    assert [tag for tag, _ in sent] == ["write_image_ddl"]
    assert "赤の塗りの円" in finished["document"]["source"]
    assert finished["image_ddl"].get("drawing") is None
    assert run.image_data == {}
    assert "private-bytes" not in caplog.text and "<svg>" not in caplog.text


def test_image_requires_publication_and_16384_tokens_for_write_review(image_host, monkeypatch):
    _, _, effects, _, _ = image_host
    with pytest.raises(CandidateHostError, match="model_not_offered"):
        effects.prepare("owner", "image", "", {"stage1_model": "openai:text-only"}, None)
    from inku_server import pipeline_product
    limits = []

    class Transport:
        def __init__(self, options, **kwargs):
            limits.append(options.max_tokens)
        def __call__(self, action):
            return {"tag": "provider_failed", "failure": "transport_unavailable", "elapsed_ms": "0"}

    monkeypatch.setattr(pipeline_product, "SingleAttemptProvider", Transport)
    context = {"host_options": {"stage1_model": "openai:fixture-vision"}}
    for tag in ("select_image_catalog", "write_image_ddl", "review_image_ddl"):
        effects.provider_for("owner", context, [])({"tag": tag, "identity": {"attempt": 1}})
    assert limits == [2048, 16384, 16384]


def test_upload_limits_and_formats_follow_core_policy():
    binding = PipelineBinding()
    policy = json.loads(binding.image_input_policy())
    assert policy["upload_max_bytes"] == 32 * 1024 * 1024
    assert policy["upload_formats"] == ["JPEG", "PNG", "GIF", "TIFF"]
    policy["upload_max_bytes"] = 1
    binding.image_input_policy = lambda: json.dumps(policy)
    with pytest.raises(CandidateHostError, match="image_too_large"):
        prepare_image(binding, _file())
    policy["upload_max_bytes"] = 32 * 1024 * 1024
    policy["upload_formats"] = ["PNG"]
    with pytest.raises(CandidateHostError, match="image_invalid"):
        prepare_image(binding, _file("JPEG"))
