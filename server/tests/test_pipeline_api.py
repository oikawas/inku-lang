"""One managed HTTP flow through the real binding and synthetic persistence."""

from __future__ import annotations

import json
import logging
import runpy
import threading
import time
from copy import deepcopy
from contextlib import asynccontextmanager
from pathlib import Path
from types import SimpleNamespace

from fastapi import FastAPI, Header
from fastapi.testclient import TestClient
from fastapi import HTTPException
import pytest
from sqlalchemy import create_engine, select

from inku_server.persistence.schema import Base, HistoryRow
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.pipeline_api import PipelineService, pipeline_router, register_pipeline_errors
from inku_server.pipeline_candidate import PipelineBinding
from inku_server.pipeline_product import RunOptions
from inku_server.pipeline_settings import select_canvas


_fixture_config = runpy.run_path(
    str(Path(__file__).with_name("test_pipeline_candidate.py"))
)["_fixture_config"]


def test_unsaved_edit_facts_keep_send_presence_without_copying_usage(monkeypatch):
    from inku_server.pipeline_api import _unsaved_source_facts
    from inku_server import pipeline_product

    def work(context, saved=False):
        return {"plugin_snapshot_bytes": json.dumps({"context": context}).encode(),
                "result": {"history_id": "saved"} if saved else None}

    assert _unsaved_source_facts("author", work({"provider_usage": {}})) == {
        "earlier_sends": False, "parent_models_unrecorded": True}
    assert _unsaved_source_facts("author", work({"provider_usage": {"placement": {"sends": 1}}})) == {
        "earlier_sends": True, "parent_models_unrecorded": False}
    assert _unsaved_source_facts("author", work({"provider_usage": {}, "earlier_sends": True})) == {
        "earlier_sends": True, "parent_models_unrecorded": False}
    assert _unsaved_source_facts("author", work({"provider_usage": None})) == {
        "earlier_sends": False, "parent_models_unrecorded": False, "provider_usage": None}
    assert _unsaved_source_facts("author", work({}))["provider_usage"] is None
    assert _unsaved_source_facts("author", work({"provider_usage": {}}, saved=True)) == {}
    monkeypatch.setattr(pipeline_product, "_parent_models_unrecorded", lambda owner, node: node == "unrecorded")
    for node, expected in (("unrecorded", True), ("recorded", False)):
        source = {"provider_usage": {}, "parent": {"kind": "variation", "id": "parent"},
                  "host_options": {"lineage_parent_node_id": node}}
        assert _unsaved_source_facts("author", work(source))["parent_models_unrecorded"] is expected
    chain = {"provider_usage": {}, "parent": {"kind": "variation", "id": "unsaved"},
             "parent_models_unrecorded": True}
    assert _unsaved_source_facts("author", work(chain))["parent_models_unrecorded"] is True


def test_description_fork_passes_the_unsaved_execution_as_its_source():
    from inku_server.pipeline_api import ForkDescriptionBody, _unsaved_source_facts

    previous = {"execution_id": "run", "variation_id": "variation", "description": "test data",
                "authority": {"revision": "1", "authority": "description_authoritative"}, "result": None}
    run = SimpleNamespace(config={}, context={"provider_usage": {"placement": {"sends": 1}}, "host_options": {}},
                          snapshot=lambda: {})
    captured = {}
    def start(*args, **kwargs):
        captured.update(kwargs)
        return {"started": True}
    service = SimpleNamespace(get=lambda *args: previous, execution=lambda *args: run,
                              _fork_parent=lambda *args: None, start=start)
    result = PipelineService.fork_description(service, "author", "variation",
        ForkDescriptionBody(expected_revision="1", description="test data", options={}))
    assert result == {"started": True}
    assert _unsaved_source_facts("author", captured["source_work"])["earlier_sends"] is True


@pytest.mark.parametrize(("kind", "expected"), [
    ("composition_form_change", True), ("model_comparison", True),
    ("description_edit", False), ("reinterpretation", False),
    ("layout_change", False), ("placement_change", False), ("ddl_edit", False), (None, False),
])
def test_unchanged_description_rereading_uses_core_kind_policy(kind, expected):
    from inku_server.pipeline_api import _rereads

    assert _rereads({"derivation_kind": kind}) is expected
    assert _rereads(None) is False


@pytest.mark.parametrize("route", ["interpret", "compose", "paint", "paint_stream", "plugin", "saved_paint"])
def test_finished_compatibility_routes_discard_only_unsaved(monkeypatch, tmp_path, route):
    import threading
    from types import SimpleNamespace
    from inku_server import pipeline_compat
    engine = create_engine(f"sqlite:///{tmp_path / 'finished.db'}")
    store = VariationAuthorityStore(engine)
    store.install_schema()
    make_action = runpy.run_path(str(Path(__file__).with_name("test_persistence_variation_authority.py")))["_action"]
    store.commit_effect("owner", make_action(action_digit="1", source="x", expected_revision="0", next_revision="1"), create_if_missing=True)
    view = {"execution_id": "execution", "variation_id": "variation", "authority": {"revision": "1"},
            "busy": False, "document": {"source": "circle"}, "phase": {"tag": "ready"},
            "delivery": {"outcome": "ok", "score": {"instructions": []}},
            "result": {"svg": "example", "score": {"instructions": []}}}
    class Service:
        _lock = threading.RLock()
        _jobs = {}
        def start(self, *_args, **_kwargs): return dict(view)
        def execution(self, *_args): return SimpleNamespace(context={})
        def discard_execution(self, owner, _execution): return store.discard_unlinked_draft(owner, "variation-1")
    service = Service()
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    if route == "interpret":
        result = pipeline_compat.interpret("owner", {"description": "hello"})
        assert result["ddl"] == "circle"
    elif route == "compose":
        result = pipeline_compat.compose("owner", {"ddl": "circle"})
        assert result["svg"] == "example"
    elif route in {"paint", "saved_paint"}:
        result = pipeline_compat.paint("owner", {"description": "hello", "save_history": route == "saved_paint"}, None)
        assert result["svg"] == "example"
    elif route == "paint_stream":
        result = list(pipeline_compat.paint_events("owner", {"description": "hello"}, None))[-1]
        assert result["event"] == "done"
    else:
        result = pipeline_compat.draw_plugin_example("owner", "circle", "ja", [])
        assert result.svg == "example"
    assert (store.read("owner", "variation-1") is not None) == (route == "saved_paint")


def test_save_that_read_execution_before_discard_rolls_back_and_returns_404(tmp_path, monkeypatch):
    import hashlib
    import threading
    from types import SimpleNamespace
    from sqlalchemy import func
    from sqlalchemy.orm import sessionmaker
    from inku_server import db
    from inku_server.persistence.schema import PipelineHistoryLinkRow
    from inku_server.pipeline_api import SaveCompositionFormBody
    import inku_render

    engine = create_engine(f"sqlite:///{tmp_path / 'race.db'}")
    Base.metadata.create_all(engine)
    sessions = sessionmaker(bind=engine)
    store = VariationAuthorityStore(engine)
    make_action = runpy.run_path(str(Path(__file__).with_name("test_persistence_variation_authority.py")))["_action"]
    store.commit_effect("owner", make_action(action_digit="1", source="x", expected_revision="0", next_revision="1"), create_if_missing=True)
    class LookupSession:
        def __enter__(self): return self
        def __exit__(self, *_args): return False
        def get(self, _model, _id): return SimpleNamespace(history_id="parent", user_id="owner")
    monkeypatch.setattr(db, "SessionLocal", LookupSession)
    monkeypatch.setattr(db, "get_items", lambda *_args: [{"description_ddl": {}}])
    monkeypatch.setattr(db, "history_description_locked", lambda _id: False)
    monkeypatch.setattr(inku_render, "pipeline_composition_rules", lambda _request: b'{"outcome":"ok","result":{"metadata":{}}}')
    config = json.loads(json.loads((Path(__file__).resolve().parents[2] /
        "persistence/fixtures/saved-context/derive-records.request.json").read_text())["parent"])["config"]
    digest = hashlib.sha256(b"x").hexdigest()
    snapshot = {"variation_id": "variation-1", "authority": {"protocol_version": "inku.variation-authority.v1",
                "revision": "1", "origin": "stage1_generated", "authority": "description_authoritative"},
                "document": {"source": "x", "language": "ja", "macro_locks": []}, "config": config,
                "delivery": {"source_digest": digest}, "phase": {"tag": "score_ready"}}
    built = store.build_history_context(snapshot=snapshot, context={"host_options": {}, "macro_catalog": {}},
        pipeline_diagnostics={"upstream_diagnostics": [], "downstream_diagnostics": [], "resource_omissions": [],
                              "relation_omissions": [], "render_diagnostics": None, "resource_execution": None})
    run = SimpleNamespace(_lock=threading.RLock(), context={"parent": {"kind": "variation", "id": "parent-variation"}, "host_options": {}},
                          _rendered={}, snapshot=lambda: {}, view=lambda: {"busy": False})
    service = PipelineService.__new__(PipelineService)
    service.store = SimpleNamespace(history_link=lambda *_args: {"variation_id": "parent-variation"})
    # Delete after the caller obtains the in-memory execution, before save.
    def read_then_discard(*_args):
        assert store.discard_unlinked_draft("owner", "variation-1")["outcome"] == "discarded"
        return run
    service.execution = read_then_discard
    def save(_owner, _snapshot, _context, _rendered):
        with sessions.begin() as session:
            session.add(HistoryRow(id="new", user_id="owner", at=1, input="x", ddl="x"))
            session.flush()
            store.link_history("owner", "new", "variation-1", "1", digest, snapshot={}, context={},
                               pipeline_diagnostics={}, built_context=built, connection=session.connection())
    service.project_result = save
    with pytest.raises(HTTPException) as error:
        service.save_composition_form("owner", "execution", SaveCompositionFormBody(lineage_parent_node_id="parent-node", derivation_kind="layout_change"))
    assert (error.value.status_code, error.value.detail) == (404, "variation_not_found")
    with engine.connect() as connection:
        assert connection.scalar(select(func.count()).select_from(HistoryRow)) == 0
        assert connection.scalar(select(func.count()).select_from(PipelineHistoryLinkRow)) == 0


def test_discard_then_save_is_404_without_partial_work(tmp_path):
    import threading
    from types import SimpleNamespace
    from sqlalchemy import func
    from inku_server.persistence.schema import PipelineCandidateExecutionRow, PipelineHistoryLinkRow, ProviderObservationRow, VariationAuthorityActionRow
    engine = create_engine(f"sqlite:///{tmp_path / 'discard-save.db'}")
    Base.metadata.create_all(engine)
    store = VariationAuthorityStore(engine)
    make_action = runpy.run_path(str(Path(__file__).with_name("test_persistence_variation_authority.py")))["_action"]
    store.commit_effect("owner", make_action(action_digit="1", source="x", expected_revision="0", next_revision="1"), create_if_missing=True)
    executions = PipelineCandidateExecutionRow.__table__
    with engine.begin() as connection:
        connection.execute(executions.insert().values(owner_id="owner", execution_id="execution", variation_id="variation-1", sequence="1", state_bytes=b"{}", state_digest="unused", created_at=1, updated_at=1))
        connection.execute(ProviderObservationRow.__table__.insert().values(owner_id="owner", execution_id="execution", action_id="attempt", request_digest="x", action_tag="x", stage="x", provider_id="x", model="x", attempt=1, timeout_ms=1, request_body="x", created_at=1, updated_at=1))
    class Store:
        def read_execution(self, owner, execution):
            with engine.connect() as connection:
                variation = connection.execute(select(executions.c.variation_id).where(executions.c.owner_id == owner, executions.c.execution_id == execution)).scalar_one_or_none()
            return SimpleNamespace(variation_id=variation) if variation else None
        def discard_unlinked_draft(self, *args, **kwargs): return store.discard_unlinked_draft(*args, **kwargs)
    service = PipelineService.__new__(PipelineService)
    service.store, service._lock, service._starting = Store(), threading.RLock(), 0
    service._runs, service._jobs = {}, {}
    app = FastAPI()
    app.include_router(pipeline_router(lambda: service, _actor))
    client = TestClient(app)
    headers = {"x-owner": "owner"}
    assert client.post("/api/pipeline/executions/execution/discard", json={}, headers=headers).json() == {"outcome": "discarded"}
    assert client.post("/api/pipeline/executions/execution/save", json={"lineage_parent_node_id": "parent", "derivation_kind": "layout_change"}, headers=headers).status_code == 404
    assert client.post("/api/pipeline/executions/execution/discard", json={}, headers=headers).json() == {"outcome": "absent"}
    with engine.connect() as connection:
        assert connection.scalar(select(func.count()).select_from(HistoryRow)) == 0
        assert connection.scalar(select(func.count()).select_from(PipelineHistoryLinkRow)) == 0
        assert connection.scalar(select(func.count()).select_from(ProviderObservationRow)) == 0
        assert connection.scalar(select(func.count()).select_from(VariationAuthorityActionRow)) == 0


def _actor(x_owner: str = Header(...)) -> dict[str, str]:
    return {"id": x_owner}


def _wait_for(
    client: TestClient,
    path: str,
    headers: dict[str, str],
    *,
    phase: str,
) -> dict:
    deadline = time.monotonic() + 5
    last: dict | None = None
    while time.monotonic() < deadline:
        response = client.get(path, headers=headers)
        assert response.status_code == 200, response.text
        last = response.json()
        if not last["busy"] and last["phase"]["tag"] == phase:
            return last
        time.sleep(0.01)
    raise AssertionError(f"pipeline did not reach {phase}: {last}")


def test_hole_provider_runs_after_current_safe_render_is_persisted(monkeypatch) -> None:
    from inku_server import db
    from inku_server.api_core import rendering

    monkeypatch.setattr(db, "require_background_write", lambda: None)
    monkeypatch.setattr(rendering, "_generated_svg_limit_bytes", lambda: 12 * 1024 * 1024)
    order: list[str] = []
    record = {"schema": "inku.completion-ranges.v1", "ranges": [{"opaque": "kept"}]}

    class Binding:
        canvas_registry = {"registry": {"formats": []}}

        @classmethod
        def saved_work(cls, request_bytes):
            request = json.loads(request_bytes)
            assert request["action"] == "step_svg_limited_v2"
            snapshot = request["snapshot"]
            snapshot_bytes = snapshot.encode() if isinstance(snapshot, str) else json.dumps(snapshot).encode()
            input_value = request["input"]
            input_bytes = input_value.encode() if isinstance(input_value, str) else json.dumps(input_value).encode()
            envelope = json.loads(cls.step(snapshot_bytes, input_bytes))
            rendered = envelope["payload"]["result"]["rendered"]
            svg = rendered["svg"] if rendered is not None else None
            if rendered is not None:
                rendered["svg"] = ""
            envelope["payload"]["svg_refusal"] = None
            return json.dumps({"outcome": "ok", "envelope": envelope, "svg": svg}).encode()

        @staticmethod
        def step(snapshot_bytes: bytes, input_bytes: bytes) -> bytes:
            request = json.loads(input_bytes)
            payload = request["payload"]
            rendered = None
            if not snapshot_bytes:
                snapshot = {
                    "execution_id": "execution-1",
                    "completion_ranges": record,
                    "variation_id": "variation-1",
                    "sequence": request["sequence"],
                    "authority": {"revision": "1"},
                    "document": {"source": "known hole"},
                    "phase": {
                        "tag": "awaiting_llm",
                        "stage": "complete_visible_ddl_holes",
                    },
                    "delivery": {
                        "score": {"instructions": [{"shape": "circle"}]}
                    },
                    "action": {
                        "tag": "complete_visible_ddl_holes",
                        "identity": {
                            "action_id": "action-1",
                            "attempt": 1,
                            "request_digest": "request-1",
                        },
                        "delay_ms": "0",
                    },
                }
            else:
                snapshot = json.loads(snapshot_bytes)
                snapshot["sequence"] = request["sequence"]
                if payload["tag"] == "render":
                    order.append("render")
                    rendered = {"svg": "<svg><circle/></svg>"}
                else:
                    assert payload["tag"] == "effect_result"
                    assert payload["result"]["tag"] == "provider_failed"
                    snapshot["action"] = None
                    snapshot["phase"] = {
                        "tag": "needs_user_edit",
                        "reason": "hole_completion_failed",
                    }
            return json.dumps(
                {
                    "kind": "output",
                    "payload": {
                        "render_invalidated": False,
                        "view": {"needs": [], "running": snapshot["phase"]["tag"] == "awaiting_llm"},
                        "next": {"needs": [], "required_image_sha256": [], "kind": (
                            "wait_for_author" if snapshot["phase"]["tag"] != "awaiting_llm"
                            else "send" if rendered is not None else "render"
                        )},
                        "result": {
                            "snapshot": snapshot,
                            "events": [],
                            "rendered": rendered,
                        }
                    },
                }
            ).encode()

    class Store:
        def __init__(self):
            self.saved: list[dict] = []

        def execution_sequence(self, _owner, _execution_id):
            return self.saved[-1]["snapshot"]["sequence"]

        def mark_provider_send(self, _owner, _execution_id, *, expected_sequence):
            assert self.saved[-1]["snapshot"]["sequence"] == expected_sequence

        def create_execution(
            self, _owner, _execution_id, _variation_id, _sequence, state_bytes
        ) -> None:
            self.saved.append(json.loads(state_bytes))

        def compare_and_set_execution(
            self,
            _owner,
            _execution_id,
            *,
            expected_sequence,
            next_sequence,
            state_bytes,
        ) -> None:
            assert int(next_sequence) == int(expected_sequence) + 1
            self.saved.append(json.loads(state_bytes))

    store = Store()

    def provider(action: dict) -> dict:
        saved = store.saved[-1]
        assert saved["rendered"]["svg"] == "<svg><circle/></svg>"
        # The drawing is saved once, in `rendered`; a restore puts it back
        # into the result (11-28 review D2).
        assert "svg" not in saved["context"]["result"]
        assert saved["snapshot"]["completion_ranges"] == record
        order.append("provider")
        return {
            "tag": "provider_failed",
            "identity": action["identity"],
            "failure": "provider_rejected",
            "elapsed_ms": "1",
        }

    def project(_owner, _snapshot, _context, rendered):
        assert _snapshot["completion_ranges"] == record
        order.append("project")
        return {"svg": rendered["svg"], "render_seed": 2**63 - 1}

    service = PipelineService(
        Binding(),
        store,
        config_for=lambda _owner, _source: _fixture_config(),
        provider_for=lambda _owner: provider,
        render_for=lambda _snapshot: {"options": {}, "clip": {}},
        project_result=project,
        max_workers=1,
        max_effect_steps=2,
        max_retained_runs=1,
    )
    try:
        run = service._host("author", _fixture_config(), {})
        run.start_new(
            {"tag": "direct_ddl", "source": "place one circle. many square."}
        )
        service._drain(run)
        view = run.view()
        assert order == ["render", "project", "provider"]
        assert view["phase"]["tag"] == "needs_user_edit"
        assert view["delivery"]["score"]["instructions"]
        assert view["rendered"]["svg"] == "<svg><circle/></svg>"
        assert view["result"]["svg"] == "<svg><circle/></svg>"
        # Past 2**53, so the view sends it as a string a JavaScript client keeps exact.
        assert view["result"]["render_seed"] == str(2**63 - 1)
    finally:
        service.close()


def _managed_pipeline(tmp_path) -> SimpleNamespace:
    """The real binding with a temporary SQLite store and a synthetic provider."""
    from inku_server import db
    from inku_server.pipeline_defaults import default_manifest
    from inku_server.pipeline_settings import PipelineSettings
    db.init_db()
    render_input = json.loads((Path(__file__).resolve().parents[2] /
        "core/crates/inku-pipeline/tests/fixtures/svg-refusal-cases.json").read_text())["cases"][0]["request"]["input"]["payload"]
    render_settings = {key: render_input[key] for key in ("options", "clip")}
    binding = PipelineBinding()
    render_policy = PipelineSettings(binding, default_manifest(binding), admin_limits_for=lambda _: {})
    def render_for(snapshot):
        result = render_policy.render_for(snapshot)
        result["options"]["resolved_color_map"] = render_settings["options"]["resolved_color_map"]
        result["options"]["resolved_color_map"]["black"] = "#000000"
        result["options"].update(render_seed="7", wild=False)
        return result
    engine = create_engine(f"sqlite:///{tmp_path / 'pipeline-api.db'}")
    Base.metadata.create_all(engine)
    store = VariationAuthorityStore(engine, now_ms=lambda: 1_777_777_777)
    provider_calls: list[dict] = []

    def provider(action: dict) -> dict:
        provider_calls.append(action)
        if action["tag"] == "generate_normalized_ddl":
            response = {"normalized_ddl": "place one black circle at horizontal 0.5, vertical 0.5."}
            return {
                "tag": "normalized_ddl_generated",
                "identity": action["identity"],
                "response": json.dumps(response, separators=(",", ":")),
                "elapsed_ms": "1",
            }
        assert action["tag"] == "complete_visible_ddl_holes"
        # Prompt v3 and later name each hole by a short ID and keep source ranges
        # and digests in the core; the provider answers only with replacement text.
        assert action["payload"]["prompt"]["prompt_id"] == (
            "inku.visible-ddl-hole-completion-prompt.v7"
        )
        answer = {"results": [{"id": "h1", "status": "proposed", "replacement": "8"}]}
        return {
            "tag": "visible_ddl_hole_patch_generated",
            "identity": action["identity"],
            "response": json.dumps(answer, separators=(",", ":")),
            "elapsed_ms": "1",
        }

    def service() -> PipelineService:
        def prepare(_owner, _kind, _text, options, source):
            selected = {
                "canvas_aspect": "square", "wild": False,
                **(source or {}).get("host_options", {}),
                **RunOptions.model_validate(options).model_dump(exclude_unset=True),
            }
            config = deepcopy((source or {}).get("saved_config") or _fixture_config())
            config = select_canvas(config, binding.canvas_registry, selected["canvas_aspect"])
            return config, {"host_options": selected}

        return PipelineService(
            binding,
            store,
            config_for=lambda _owner, source: (
                (source or {}).get("saved_config") or _fixture_config()
            ),
            provider_for=lambda _owner: provider,
            render_for=render_for,
            max_workers=1,
            max_effect_steps=16,
            max_retained_runs=4,
            prepare_for=prepare,
        )

    def app(pipeline_service: PipelineService):
        @asynccontextmanager
        async def lifespan(_app):
            try:
                yield
            finally:
                pipeline_service.close()

        application = FastAPI(lifespan=lifespan)
        register_pipeline_errors(application)
        application.include_router(pipeline_router(pipeline_service, _actor))
        return application

    return SimpleNamespace(engine=engine, store=store, provider_calls=provider_calls, service=service, app=app)


_DDL_EDIT = {
    "expected_revision": "1",
    "source": "place one red circle at horizontal 0.5, vertical 0.5. many square.",
    "options": {"derivation_kind": "ddl_edit"},
}


def test_a_refused_render_answers_its_reason_and_logs_only_identifiers(tmp_path, caplog) -> None:
    pipeline = _managed_pipeline(tmp_path)
    service = pipeline.service()
    render_for = service.render_for

    def unpaintable(snapshot):
        result = render_for(snapshot)
        # A canvas no host could produce, so the real core refuses the render.
        result["options"]["canvas"] = {"width": 1e7, "height": 1e7}
        return result

    service.render_for = unpaintable
    owner = {"X-Owner": "author-1"}
    with TestClient(pipeline.app(service)) as client:
        created = client.post("/api/pipeline/variations", headers=owner,
                              json={"kind": "description", "text": "One quiet black circle"}).json()
        _wait_for(client, f"/api/pipeline/variations/{created['variation_id']}", owner, phase="score_ready")
        with caplog.at_level(logging.WARNING, logger="inku_server.pipeline_candidate"):
            refused = client.post(f"/api/pipeline/executions/{created['execution_id']}/commands",
                                  headers=owner, json={"tag": "perform"})

    assert refused.status_code == 422, refused.text
    assert refused.json()["detail"] == {
        "code": "semantic_violation", "message": "semantic violation", "reason": "invalid_score"}
    (line,) = [record.getMessage() for record in caplog.records
               if record.getMessage().startswith("pipeline_step_refused ")]
    assert json.loads(line.removeprefix("pipeline_step_refused ")) == {
        "execution_id": created["execution_id"], "variation_id": created["variation_id"],
        "code": "semantic_violation", "reason": "invalid_score", "input": "render",
        "phase": "score_ready", "action": None, "attempt": None,
    }
    for text in ("One quiet black circle", "place one black circle", "author-1"):
        assert text not in line


def _pause_after_idle(monkeypatch, *, fail: bool = False) -> tuple[threading.Event, threading.Event]:
    """Hold the first job after its worker has read the run as idle, before the job is done.

    This is the window of the 12-11 review's item 1: an edit accepted here used
    to find the old job still registered and wait for nobody. With ``fail`` the
    held job then ends with an exception that escapes ``_drain``.
    """
    seen_idle, release = threading.Event(), threading.Event()
    drain = PipelineService._drain

    def drain_then_pause(self, run):
        drain(self, run)
        if not seen_idle.is_set():
            seen_idle.set()
            assert release.wait(10)
            if fail:
                raise RuntimeError("the job failed after reading idle")

    monkeypatch.setattr(PipelineService, "_drain", drain_then_pause)
    return seen_idle, release


@pytest.mark.parametrize("edit_meets_finishing_job", [False, True])
def test_managed_api_persists_approved_patch_reload_and_legacy_fork(
    tmp_path, monkeypatch, edit_meets_finishing_job,
) -> None:
    pipeline = _managed_pipeline(tmp_path)
    engine, store, provider_calls = pipeline.engine, pipeline.store, pipeline.provider_calls
    service, app = pipeline.service, pipeline.app
    legacy_values = {
        "id": "legacy-1",
        "user_id": "author-1",
        "at": 1,
        "input": "Old description",
        "ddl": "place one black circle at horizontal 0.5, vertical 0.5.",
        "ddl_source_origin": "legacy_expanded",
        "score": '{"instructions":[{"primitive":"circle"}]}',
        "svg": "<svg>old</svg>",
        "elapsed_ms": 0,
    }
    with engine.begin() as connection:
        connection.execute(HistoryRow.__table__.insert().values(**legacy_values))
    if edit_meets_finishing_job:
        seen_idle, release = _pause_after_idle(monkeypatch)

    owner = {"X-Owner": "author-1"}
    another_owner = {"X-Owner": "author-2"}
    first_service = service()
    with TestClient(app(first_service)) as client:
        created_response = client.post(
            "/api/pipeline/variations",
            headers=owner,
            json={"kind": "description", "text": "One quiet black circle"},
        )
        assert created_response.status_code == 200, created_response.text
        created = created_response.json()
        variation_id = created["variation_id"]
        execution_id = created["execution_id"]
        ready = _wait_for(
            client,
            f"/api/pipeline/variations/{variation_id}",
            owner,
            phase="score_ready",
        )
        assert ready["authority"]["revision"] == "1"
        if edit_meets_finishing_job:
            assert seen_idle.wait(10)
            finishing_job = first_service._jobs[("author-1", execution_id)]
            assert not finishing_job.done()

        edit_response = client.post(
            f"/api/pipeline/executions/{execution_id}/author-ddl",
            headers=owner,
            json=_DDL_EDIT,
        )
        assert edit_response.status_code == 200, edit_response.text
        if edit_meets_finishing_job:
            # The edit was accepted while the old job was still registered.
            assert not finishing_job.done()
            release.set()
        proposal = _wait_for(
            client,
            f"/api/pipeline/variations/{variation_id}",
            owner,
            phase="awaiting_patch_approval",
        )
        assert proposal["authority"]["revision"] == "2"
        assert proposal["variation_id"] == variation_id
        assert proposal["authority"]["origin"] == "stage1_generated"
        assert proposal["authority"]["authority"] == "ddl_authoritative"
        # The hole ("many square.") waits for the author, while the independent
        # red circle already has a safe Score (SPEC §12.7.1).
        assert proposal["delivery"]["outcome"] == "complete_with_omissions"
        assert [
            instruction["primitive"]
            for instruction in proposal["delivery"]["score"]["instructions"]
        ] == ["circle"]
        assert [call["tag"] for call in provider_calls] == [
            "generate_normalized_ddl",
            "complete_visible_ddl_holes",
        ]

        approval_response = client.post(
            f"/api/pipeline/executions/{execution_id}/commands",
            headers=owner,
            json={
                "tag": "approve_patch",
                "expected_revision": "2",
                "proposal_digest": proposal["phase"]["proposal_digest"],
            },
        )
        assert approval_response.status_code == 200, approval_response.text
        approved = _wait_for(
            client,
            f"/api/pipeline/variations/{variation_id}",
            owner,
            phase="score_ready",
        )
        assert approved["authority"]["revision"] == "3"
        assert approved["document"]["source"] == (
            "place one red circle at horizontal 0.5, vertical 0.5. 8 square."
        )

        stale_response = client.post(
            f"/api/pipeline/executions/{execution_id}/commands",
            headers=owner,
            json={
                "tag": "commit_user_ddl",
                "expected_revision": "2",
                "source": "place one blue circle at horizontal 0.5, vertical 0.5.",
            },
        )
        assert stale_response.status_code == 409
        assert stale_response.json()["detail"]["code"] == "authority_conflict"
        assert store.read("author-1", variation_id)["authority"]["revision"] == "3"
        assert (
            client.get(
                f"/api/pipeline/variations/{variation_id}",
                headers=another_owner,
            ).status_code
            == 404
        )

        before = store.read("author-1", variation_id)
        # This unsaved run has already called the placer. The next edition
        # keeps only the fact of the send, never its token totals.
        first_service.execution("author-1", execution_id).context["provider_usage"] = {
            "placement": {"sends": 1, "unreported_sends": 0, "input_tokens": 20, "output_tokens": 4,
                          "cached_input_tokens": None}}
        original_state = json.loads(store.read_execution("author-1", execution_id).state_bytes)
        new_edition_body = {
            "expected_revision": "3", "source": approved["document"]["source"],
            "options": {"canvas_aspect": "hd_monitor", "wild": True,
                        "lineage_parent_node_id": "parent-node", "derivation_kind": "canvas_aspect_change"},
        }
        edition_response = client.post(
            f"/api/pipeline/executions/{execution_id}/author-ddl",
            headers=owner, json=new_edition_body,
        )
        assert edition_response.status_code == 200, edition_response.text
        edition = _wait_for(client, f"/api/pipeline/variations/{edition_response.json()['variation_id']}", owner, phase="score_ready")
        assert edition["variation_id"] != variation_id
        assert edition["authority"]["authority"] == "ddl_authoritative"
        assert edition["authority"]["origin"] == "user_authored_ddl"
        assert edition["document"]["source"] == approved["document"]["source"]
        assert edition["parent"] == {"kind": "variation", "id": variation_id}
        assert edition["delivery"]["compiler_options"]["host"]["canvas_format_id"] == "hd_monitor"
        edition_state = json.loads(store.read_execution("author-1", edition["execution_id"]).state_bytes)
        assert edition_state["context"]["earlier_sends"] is True
        assert edition_state["context"]["provider_usage"] == {}
        assert edition_state["context"]["host_options"]["wild"] is True
        assert edition_state["context"]["host_options"]["lineage_parent_node_id"] == "parent-node"
        assert store.read("author-1", variation_id) == before
        assert json.loads(store.read_execution("author-1", execution_id).state_bytes) == original_state
        assert len(provider_calls) == 2
        restored_edition = service().execution("author-1", edition["execution_id"])
        assert restored_edition.context["earlier_sends"] is True
        assert restored_edition.context["provider_usage"] == {}
        second_response = client.post(
            f"/api/pipeline/executions/{edition['execution_id']}/author-ddl", headers=owner,
            json={"expected_revision": edition["authority"]["revision"], "source": edition["document"]["source"],
                  "options": {"canvas_aspect": "square", "wild": False}},
        )
        assert second_response.status_code == 200, second_response.text
        second = _wait_for(client, f"/api/pipeline/variations/{second_response.json()['variation_id']}", owner, phase="score_ready")
        second_state = json.loads(store.read_execution("author-1", second["execution_id"]).state_bytes)
        assert second_state["context"]["earlier_sends"] is True
        assert second_state["context"]["provider_usage"] == {}
        stale_fork = client.post(
            f"/api/pipeline/executions/{execution_id}/author-ddl", headers=owner,
            json={**new_edition_body, "expected_revision": "2"},
        )
        assert stale_fork.status_code == 409
        assert client.post(f"/api/pipeline/executions/{execution_id}/author-ddl", headers=another_owner, json=new_edition_body).status_code == 404
        # The edition is held by its DDL: a new variation from changed words is
        # refused; it starts from the description as it stands.
        reworded = client.post(
            f"/api/pipeline/variations/{edition['variation_id']}/fork-description", headers=owner,
            json={"expected_revision": edition["authority"]["revision"], "description": edition["description"] + " and a moon"},
        )
        assert reworded.status_code == 409, reworded.text
        assert reworded.json()["detail"]["code"] == "description_locked"

    with TestClient(app(service())) as reloaded_client:
        reloaded = reloaded_client.get(
            f"/api/pipeline/variations/{variation_id}", headers=owner
        )
        assert reloaded.status_code == 200, reloaded.text
        assert reloaded.json()["authority"]["revision"] == "3"
        assert reloaded.json()["document"]["source"] == approved["document"][
            "source"
        ]

        legacy = reloaded_client.get(
            "/api/pipeline/legacy/legacy-1", headers=owner
        )
        assert legacy.status_code == 200, legacy.text
        assert legacy.json() == {
            "history_id": "legacy-1",
            "description": "Old description",
            "source": "place one black circle at horizontal 0.5, vertical 0.5.",
            "svg": "<svg>old</svg>",
        }
        assert (
            reloaded_client.get(
                "/api/pipeline/legacy/legacy-1", headers=another_owner
            ).status_code
            == 404
        )

        fork_response = reloaded_client.post(
            "/api/pipeline/legacy/legacy-1/fork",
            headers=owner,
            json={
                "kind": "direct_ddl",
                "text": "place one red circle at horizontal 0.5, vertical 0.5.",
            },
        )
        assert fork_response.status_code == 200, fork_response.text
        fork = fork_response.json()
        forked = _wait_for(
            reloaded_client,
            f"/api/pipeline/variations/{fork['variation_id']}",
            owner,
            phase="score_ready",
        )
        assert forked["authority"] == {
            "protocol_version": "inku.variation-authority.v1",
            "revision": "1",
            "origin": "user_authored_ddl",
            "authority": "ddl_authoritative",
        }
        saved_fork = store.read("author-1", fork["variation_id"])
        assert saved_fork["context"] == {
            "description": "Old description",
            "derivation_kind": "legacy_ddl_fork",
            "parent_legacy_history_id": "legacy-1",
            "parent_variation_id": None,
        }

    with engine.connect() as connection:
        unchanged = connection.execute(
            select(
                HistoryRow.input,
                HistoryRow.ddl,
                HistoryRow.ddl_source_origin,
                HistoryRow.score,
                HistoryRow.svg,
            ).where(HistoryRow.id == "legacy-1")
        ).one()
    assert unchanged == (
        legacy_values["input"],
        legacy_values["ddl"],
        legacy_values["ddl_source_origin"],
        legacy_values["score"],
        legacy_values["svg"],
    )
    engine.dispose()


@pytest.mark.parametrize("stop", ["cancel", "failure", "close", "pool_shutdown"])
def test_an_edit_that_meets_a_finishing_job_is_not_resumed_after_a_stop(tmp_path, monkeypatch, caplog, stop) -> None:
    # The resume of the 12-11 review's item 1 never outlives a stop: a cancel,
    # a failed job, close() or a pool that has shut down starts no second job
    # and sends nothing more.
    pipeline = _managed_pipeline(tmp_path)
    seen_idle, release = _pause_after_idle(monkeypatch, fail=stop == "failure")
    service = pipeline.service()
    owner = {"X-Owner": "author-1"}
    with caplog.at_level(logging.WARNING), TestClient(pipeline.app(service)) as client:
        created = client.post(
            "/api/pipeline/variations", headers=owner,
            json={"kind": "description", "text": "One quiet black circle"},
        ).json()
        variation_id, execution_id = created["variation_id"], created["execution_id"]
        key = ("author-1", execution_id)
        assert seen_idle.wait(10)
        job = service._jobs[key]
        callbacks_ran = threading.Event()
        edit = client.post(f"/api/pipeline/executions/{execution_id}/author-ddl", headers=owner, json=_DDL_EDIT)
        assert edit.status_code == 200, edit.text
        assert edit.json()["busy"] and not job.done()
        if stop == "cancel":
            cancelled = client.post(f"/api/pipeline/executions/{execution_id}/commands", headers=owner, json={"tag": "cancel"})
            assert cancelled.status_code == 200, cancelled.text
        elif stop == "close":
            closer = threading.Thread(target=service.close)
            closer.start()
            deadline = time.monotonic() + 5
            while not service._closed and time.monotonic() < deadline:
                time.sleep(0.005)
            assert service._closed
        elif stop == "pool_shutdown":
            # As at interpreter exit: the pool refuses new work without close().
            service._pool.shutdown(wait=False)
        # Registered after the service's own callbacks, so it runs after them.
        job.add_done_callback(lambda _job: callbacks_ran.set())
        release.set()
        assert callbacks_ran.wait(10)
        if stop == "close":
            closer.join(10)
        assert service._jobs[key] is job
        assert key not in service._rerun
        assert [call["tag"] for call in pipeline.provider_calls] == ["generate_normalized_ddl"]
        if stop == "cancel":
            assert _wait_for(client, f"/api/pipeline/variations/{variation_id}", owner, phase="cancelled")["authority"]["revision"] == "1"
        elif stop == "failure":
            assert job.exception() is not None
            failed = client.get(f"/api/pipeline/variations/{variation_id}", headers=owner)
            assert failed.status_code == 503
            assert failed.json()["detail"]["code"] == "pipeline_effect_failed"
        elif stop == "pool_shutdown":
            assert "pipeline_resume_after_shutdown" in caplog.text
    assert "exception calling callback" not in caplog.text


def test_a_job_that_stops_on_an_exception_leaves_it_in_the_log(caplog):
    """The client is told only "could not finish" (503); the exception has to
    reach the log, or the cause of a failed drawing is lost (Opus 5, 2026-09-28)."""
    from concurrent.futures import Future

    job: Future = Future()
    job.set_exception(RuntimeError("the reason"))
    with caplog.at_level("ERROR", logger="inku_server.pipeline_api"):
        PipelineService._log_job_failure(("owner", "execution-1"), job)
    record = caplog.records[-1]
    assert "execution-1" in record.getMessage()
    assert record.exc_info[1].args == ("the reason",)

    finished: Future = Future()
    finished.set_result(None)
    caplog.clear()
    PipelineService._log_job_failure(("owner", "execution-2"), finished)
    assert caplog.records == []


@pytest.mark.parametrize("error, code", [
    (RuntimeError("unexpected"), "pipeline_effect_failed"),
    (HTTPException(503, {"code": "render_busy"}), "render_busy"),
])
def test_failed_drain_records_failure_and_releases_capacity(error, code):
    class Run:
        owner_id = "owner"
        image_data = {}
        context = {}
        busy = True

        def view(self):
            return {"execution_id": "run", "busy": self.busy}

        def command(self, payload, *, context_updates):
            assert payload == {"tag": "cancel"}
            self.context.update(context_updates)
            self.busy = False

    service = PipelineService(None, None, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=1)
    run = Run()
    service._runs[("owner", "run")] = run
    service._drain_steps = lambda _: (_ for _ in ()).throw(error)
    try:
        service._drain(run)
        assert run.context["host_failure"] == code
        assert not run.view()["busy"]
        service._reserve_run()
        assert not service._runs
    finally:
        service.close()


def test_read_only_get_does_not_reserve_a_busy_slot():
    from types import SimpleNamespace

    class Run:
        context = {}
        image_data = {}
        def view(self):
            return {"busy": False, "execution_id": "saved"}
        def restore(self, snapshot, *, rendered):
            assert snapshot == {"config": {}, "action": None}

    record = SimpleNamespace(execution_id="saved", state_bytes=json.dumps({"snapshot": {"config": {}, "action": None}, "context": {}, "rendered": None}))
    store = SimpleNamespace(read_latest_execution_id=lambda *_: record.execution_id, read_execution=lambda *_: record)
    service = PipelineService(None, store, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=8)
    service._host = lambda *_: Run()
    class BusyRun(Run):
        def view(self):
            return {"busy": True, "execution_id": "busy"}
    service._runs.update({("owner", str(i)): BusyRun() for i in range(8)})
    try:
        assert service.get("owner", "variation")["execution_id"] == "saved"
        assert len(service._runs) == 8
    finally:
        service._runs.clear()
        service.close()


def test_get_resumes_an_unresident_busy_execution():
    from types import SimpleNamespace

    class Run:
        context = {}
        image_data = {}
        def restore(self, snapshot, *, rendered):
            self.saved = snapshot
        def snapshot(self):
            return self.saved
        def view(self):
            return {"busy": True, "execution_id": "saved", "next": {"missing_image_sha256": []}}

    record = SimpleNamespace(execution_id="saved", state_bytes=json.dumps({"snapshot": {"config": {}, "action": {"tag": "generate_normalized_ddl"}}, "context": {}, "rendered": None}))
    store = SimpleNamespace(read_latest_execution_id=lambda *_: record.execution_id, read_execution=lambda *_: record)
    service = PipelineService(None, store, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=8)
    service._host = lambda *_: Run()
    scheduled = []
    service._schedule = lambda key, run: scheduled.append((key, run))
    try:
        assert service.get("owner", "variation")["busy"] is True
        assert scheduled == [(('owner', 'saved'), service._runs[('owner', 'saved')])]
    finally:
        service._runs.clear()
        service.close()


def test_compat_wait_uses_resident_run_without_snapshot_queries(monkeypatch):
    import threading
    from inku_server import pipeline_compat

    class Run:
        owner_id = "owner"
        context = {}
        image_data = {}
        _snapshot = {"execution_id": "run", "variation_id": "variation", "sequence": "1", "action": {"tag": "work"}}
        changed = threading.Event()
        def view(self):
            return {**self._snapshot, "busy": self._snapshot["action"] is not None}
        def wait_for_change(self, sequence, timeout):
            self.changed.wait(timeout)

    class Store:
        queries = 0
        def read_latest_execution_id(self, *_):
            self.queries += 1
            return "run"
        def read_execution(self, *_):
            pytest.fail("resident run loaded a snapshot")

    run = Run()
    store = Store()
    service = PipelineService(None, store, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=1)
    service._runs[("owner", "run")] = run
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    def finish():
        time.sleep(0.05)
        run._snapshot = {**run._snapshot, "sequence": "2", "action": None}
        run.changed.set()
    thread = threading.Thread(target=finish)
    thread.start()
    try:
        assert pipeline_compat._wait("owner", service.get("owner", "variation"))["busy"] is False
        assert 1 <= store.queries <= 3
    finally:
        thread.join()
        service._runs.clear()
        service.close()


def test_get_uses_latest_database_execution_when_older_one_is_resident(tmp_path):
    engine = create_engine(f"sqlite:///{tmp_path / 'latest.db'}")
    Base.metadata.create_all(engine)
    clock = [1]
    store = VariationAuthorityStore(engine, now_ms=lambda: clock[0])
    def saved(execution_id):
        return json.dumps({"snapshot": {"execution_id": execution_id, "variation_id": "variation",
                                         "config": {}, "action": None},
                           "context": {}, "rendered": None}).encode()
    store.create_execution("owner", "old", "variation", "0", saved("old"))
    clock[0] = 2
    store.create_execution("owner", "new", "variation", "0", saved("new"))

    class Run:
        context = {}
        image_data = {}
        def restore(self, snapshot, *, rendered):
            self.snapshot = snapshot
        def view(self):
            return {"execution_id": self.snapshot["execution_id"], "busy": False}

    service = PipelineService(None, store, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=2)
    old = Run()
    old.restore({"execution_id": "old", "variation_id": "variation"}, rendered=None)
    service._runs[("owner", "old")] = old
    service._host = lambda *_: Run()
    try:
        assert service.get("owner", "variation")["execution_id"] == "new"
    finally:
        service._runs.clear()
        service.close()
        engine.dispose()


def test_reserve_evicts_least_recently_used_idle_run():
    class Run:
        context = {}
        image_data = {}
        busy = False
        def view(self):
            return {"busy": False}

    service = PipelineService(None, None, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=2)
    service._runs.update({("owner", "first"): Run(), ("owner", "second"): Run()})
    try:
        service.execution("owner", "first")
        service._reserve_run()
        assert list(service._runs) == [("owner", "first")]
    finally:
        service.close()


def test_slow_prepare_does_not_block_another_resident_get():
    import threading

    entered, release = threading.Event(), threading.Event()
    class Run:
        context = {}
        image_data = {}
        busy = False
        _snapshot = {"execution_id": "old", "variation_id": "old-var", "action": None}
        def view(self):
            return {"execution_id": self._snapshot["execution_id"], "busy": False}
        def start_new(self, _authoring):
            self._snapshot = {"execution_id": "new", "variation_id": "new-var", "action": None}

    def prepare(*_):
        entered.set()
        assert release.wait(2)
        return {}, {}
    from types import SimpleNamespace
    store = SimpleNamespace(read_latest_execution_id=lambda *_: "old")
    service = PipelineService(None, store, config_for=None, provider_for=None, render_for=None,
                              prepare_for=prepare, max_workers=1, max_effect_steps=1, max_retained_runs=2)
    service._runs[("owner", "old")] = Run()
    service._host = lambda *_: Run()
    worker = threading.Thread(target=lambda: service.start("owner", "direct_ddl", "circle"))
    worker.start()
    try:
        assert entered.wait(1)
        start = time.monotonic()
        assert service.get("owner", "old-var")["execution_id"] == "old"
        assert time.monotonic() - start < 0.5
    finally:
        release.set()
        worker.join(2)
        service.close()


def test_drain_stops_after_an_effect_is_cancelled():
    from inku_server.chatgpt_runtime import begin_execution, cancel_execution, retire_execution

    class Run:
        owner_id = "cancel-owner"
        image_data = {}
        context = {}
        calls = 0
        busy = True
        def view(self):
            return {"busy": self.busy, "execution_id": "cancel-run", "rendered": None,
                    "next": {"kind": "send", "render_before_effect": False}}
        def snapshot(self):
            return {"action": {"tag": "generate_normalized_ddl"}}
        def run_effect(self):
            self.calls += 1
            cancel_execution(self.owner_id, "cancel-run")
        def cancel_if_busy(self):
            self.busy = False

    run = Run()
    service = PipelineService(None, None, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=2, max_retained_runs=1)
    begin_execution(run.owner_id, "cancel-run")
    try:
        service._drain_steps(run)
        assert run.calls == 1
        assert not run.view()["busy"]
    finally:
        retire_execution(run.owner_id, "cancel-run")
        service.close()


def test_cancelled_provider_finishes_the_real_execution_without_failure(monkeypatch, tmp_path):
    import asyncio
    import threading
    import httpx
    from inku_server import db
    from inku_server.chatgpt_runtime import begin_execution, cancel_execution, execution_cancel, retire_execution
    from inku_server.pipeline_candidate import CandidateExecution
    from inku_server.pipeline_provider import ProviderOptions, SingleAttemptProvider

    monkeypatch.setattr(db, "require_background_write", lambda: None)
    monkeypatch.setattr("inku_server.pipeline_provider.provider_for_model", lambda *args, **kwargs: ("fixture", "model"))
    monkeypatch.setattr("inku_server.pipeline_provider.connection_for", lambda *args: {
        "id": "fixture", "kind": "openai_compatible", "base_url": "https://provider.invalid/v1",
        "api_key": "test-only", "requires_api_key": True,
    })
    started = threading.Event()
    async def request(_request):
        started.set()
        await asyncio.sleep(10)
        return httpx.Response(200)

    engine = create_engine(f"sqlite:///{tmp_path / 'cancel.db'}")
    store = VariationAuthorityStore(engine)
    store.install_schema()
    run = CandidateExecution(PipelineBinding(), store, owner_id="cancel-owner", config=_fixture_config(), provider=lambda _: None)
    run.start_new({"tag": "description", "description": "a circle", "auto_catalog": False})
    execution_id = run.view()["execution_id"]
    begin_execution(run.owner_id, execution_id)
    run.provider = SingleAttemptProvider(ProviderOptions({}, "model", "model", 256, 8192,
        execution_cancel=execution_cancel(run.owner_id, execution_id)), transport=httpx.MockTransport(request))
    service = PipelineService(None, None, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=4, max_retained_runs=1)
    worker = threading.Thread(target=service._drain, args=(run,))
    worker.start()
    try:
        assert started.wait(2)
        cancel_execution(run.owner_id, execution_id)
        worker.join(2)
        assert not worker.is_alive()
        assert run.view()["busy"] is False
        assert run.view()["phase"]["tag"] == "cancelled"
        assert run.snapshot()["action"] is None
        assert "host_failure" not in run.context
        assert store.inventory().candidate_variations == 0
    finally:
        cancel_execution(run.owner_id, execution_id)
        worker.join(2)
        retire_execution(run.owner_id, execution_id)
        service.close()
        engine.dispose()


def test_cancel_owner_only_cancels_chatgpt_runs():
    from inku_server.chatgpt_runtime import begin_execution, cancel_owner, execution_cancel, retire_execution

    begin_execution("owner", "api", chatgpt=False)
    begin_execution("owner", "chatgpt", chatgpt=True)
    try:
        cancel_owner("owner")
        assert not execution_cancel("owner", "api").is_set()
        assert execution_cancel("owner", "chatgpt").is_set()
    finally:
        retire_execution("owner", "api")
        retire_execution("owner", "chatgpt")


def test_cancel_owner_does_not_stop_api_drain():
    from inku_server.chatgpt_runtime import begin_execution, cancel_owner, retire_execution

    class Run:
        owner_id = "logout-owner"
        context = {}
        image_data = {}
        busy = True
        calls = 0
        def view(self):
            return {"busy": self.busy, "execution_id": "api-run", "rendered": None,
                    "next": {"kind": "send", "render_before_effect": False}}
        def snapshot(self):
            return {"action": {"tag": "generate_normalized_ddl"}}
        def run_effect(self):
            cancel_owner(self.owner_id)
            self.calls += 1
            self.busy = False
        def cancel_if_busy(self):
            pytest.fail("cancel_owner cancelled a non-ChatGPT run")

    run = Run()
    service = PipelineService(None, None, config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=2, max_retained_runs=1)
    begin_execution(run.owner_id, "api-run", chatgpt=False)
    try:
        service._drain_steps(run)
        assert run.calls == 1 and not run.busy
    finally:
        retire_execution(run.owner_id, "api-run")
        service.close()


def test_snapshot_reuses_render_digest_until_render_or_ranges_change(monkeypatch):
    from inku_server import pipeline_api

    class Store:
        def create_execution(self, owner, execution_id, variation_id, sequence, state):
            self.sequence = sequence
        def execution_sequence(self, owner, execution_id):
            return self.sequence
        def compare_and_set_execution(self, *args, **kwargs):
            self.sequence = kwargs["next_sequence"]

    service = PipelineService(None, Store(), config_for=None, provider_for=None, render_for=None,
                              project_result=lambda *args: {}, max_workers=1,
                              max_effect_steps=1, max_retained_runs=1)
    calls = []
    original = pipeline_api.hashlib.sha256
    def digest(value):
        calls.append(1)
        return original(value)
    monkeypatch.setattr(pipeline_api.hashlib, "sha256", digest)
    try:
        run = service._host("owner", {}, {})
        rendered = {"svg": "<svg/>"}
        snapshot = {"execution_id": "e", "variation_id": "v", "sequence": "0"}
        context = {}
        run.save_snapshot(None, snapshot, context, rendered)
        previous = snapshot
        snapshot = {**snapshot, "sequence": "1"}
        run.save_snapshot(previous, snapshot, context, rendered)
        assert len(calls) == 1
        previous = snapshot
        snapshot = {**snapshot, "sequence": "2", "completion_ranges": {"ranges": []}}
        run.save_snapshot(previous, snapshot, context, rendered)
        assert len(calls) == 2
        run.save_snapshot(snapshot, {**snapshot, "sequence": "3"}, context, {"svg": "<svg/>"})
        assert len(calls) == 3
    finally:
        service.close()


@pytest.mark.parametrize("reason", ["database_restoring", "database_write_locked"])
def test_blocked_pipeline_snapshot_does_not_write(monkeypatch, reason):
    from inku_server import db
    from inku_server.pipeline_candidate import CandidateHostError

    monkeypatch.setattr(db, "database_write_block_reason", lambda: reason)
    class Store:
        def create_execution(self, *args):
            pytest.fail("blocked snapshot was written")
    service = PipelineService(None, Store(), config_for=None, provider_for=None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=1)
    try:
        run = service._host("owner", {}, {})
        with pytest.raises(CandidateHostError, match=reason):
            run.save_snapshot(None, {"execution_id": "e", "variation_id": "v", "sequence": "0"}, {}, None)
    finally:
        service.close()


def test_blocked_pipeline_failure_is_persisted_before_eviction(tmp_path, monkeypatch):
    from inku_server import db
    from inku_server.pipeline_defaults import default_manifest

    engine = create_engine(f"sqlite:///{tmp_path / 'blocked-execution.db'}")
    Base.metadata.create_all(engine)
    binding = PipelineBinding()
    config = default_manifest(binding)["pipeline"]
    store = VariationAuthorityStore(engine)
    blocked = [None]
    monkeypatch.setattr(db, "database_write_block_reason", lambda: blocked[0])
    service = PipelineService(binding, store, config_for=None, provider_for=lambda _: None, render_for=None,
                              max_workers=1, max_effect_steps=1, max_retained_runs=1)
    try:
        run = service._host("owner", config, {})
        run.start_new({"tag": "description", "description": "A line", "auto_catalog": False})
        view = run.view()
        key = ("owner", view["execution_id"])
        service._runs[key] = run
        blocked[0] = "database_write_locked"
        service._drain(run)
        assert run.view()["phase"] == {"tag": "failed", "reason": "database_write_locked"}
        assert json.loads(store.read_execution(*key).state_bytes)["snapshot"]["action"] is not None
        with pytest.raises(HTTPException) as full:
            service._reserve_run()
        assert full.value.status_code == 429
        blocked[0] = None
        assert service.get("owner", view["variation_id"])["busy"] is False
        saved = json.loads(store.read_execution(*key).state_bytes)
        assert saved["snapshot"]["action"] is None
        assert saved["context"]["host_failure"] == "database_write_locked"
        service._reserve_run()
        assert key not in service._runs
        assert service.get("owner", view["variation_id"])["busy"] is False
        assert not service._jobs
    finally:
        service.close()
        engine.dispose()


def _service_with_retained(max_runs: int):
    return PipelineService(
        PipelineBinding(), None,
        config_for=lambda _owner, _source: _fixture_config(),
        provider_for=lambda _owner: (lambda action: action),
        render_for=None, max_workers=1, max_effect_steps=1, max_retained_runs=max_runs,
    )


class _FakeRun:
    def __init__(self, *, busy=False, broken=False):
        self._busy, self._broken = busy, broken
        self.image_data = {"sha": "x"}

    @property
    def busy(self):
        if self._broken:
            from inku_server.pipeline_candidate import CandidateHostError
            raise CandidateHostError("pipeline_view_invalid")
        return self._busy


class _FakeJob:
    def __init__(self, done):
        self._done = done

    def done(self):
        return self._done


def test_a_run_with_an_unreadable_snapshot_gives_up_its_slot(caplog):
    service = _service_with_retained(8)
    try:
        broken = _FakeRun(broken=True)
        service._runs[("owner", "bad")] = broken
        for number in range(7):
            service._runs[("owner", f"busy-{number}")] = _FakeRun(busy=True)
        with caplog.at_level("WARNING"):
            service._reserve_run()
        assert ("owner", "bad") not in service._runs
        assert len(service._runs) == 7
        assert broken.image_data == {}
        assert any("execution_id=bad" in record.getMessage() for record in caplog.records)
    finally:
        service.close()


def test_an_unreadable_run_with_a_running_job_stays_and_a_full_pool_warns(caplog):
    service = _service_with_retained(2)
    try:
        service._runs[("owner", "bad")] = _FakeRun(broken=True)
        service._runs[("owner", "busy")] = _FakeRun(busy=True)
        service._jobs[("owner", "bad")] = _FakeJob(done=False)
        with caplog.at_level("WARNING"), pytest.raises(HTTPException) as refused:
            service._reserve_run()
        assert refused.value.status_code == 429
        assert ("owner", "bad") in service._runs
        assert any("pipeline_capacity_reached" in record.getMessage() for record in caplog.records)
        service._jobs[("owner", "bad")] = _FakeJob(done=True)
        service._reserve_run()
        assert ("owner", "bad") not in service._runs
    finally:
        service.close()

def test_placement_modes_and_reposition_are_distinct():
    from pydantic import ValidationError
    from inku_server.pipeline_api import RepositionBody

    assert RunOptions().placement is None
    assert RunOptions(placement="words", route="read_and_draw").placement == "words"
    assert RepositionBody().indices == []
    with pytest.raises(ValidationError):
        RepositionBody(placement="words")
    with pytest.raises(ValidationError):
        RunOptions(placement="reposition")
