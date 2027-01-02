"""`/api/paint/stream` reports each layer as it settles (SPEC §12.10).

The shared pipeline is replaced by a service whose views advance the way a real
execution does; the router, the compatibility projection and the NDJSON framing
are the production code.
"""

from __future__ import annotations

from inku_server.error_detail import DESCRIPTION_ONLY_LABELS_DETAIL
import json
from types import SimpleNamespace

import pytest
from fastapi import FastAPI, HTTPException
from fastapi.testclient import TestClient

from inku_server import pipeline_compat
from inku_server.api_core.deps import _current_user
from inku_server.api_core.routers import render
from inku_server.pipeline_api import register_pipeline_errors
from inku_server.pipeline_candidate import CandidateHostError

DDL = "黒い円を中心に置く。"


def _view(*, busy: bool, sketch=None, document=None, score=None, phase="authoring_started", result=None) -> dict:
    return {
        "execution_id": "execution-1", "variation_id": "variation-1",
        "authority": {"revision": "1"}, "busy": busy, "sketch": sketch,
        "document": {"source": document} if document else None,
        "delivery": {"score": score} if score else None,
        "phase": {"tag": phase}, "result": result,
        "next": {"kind": "render" if score and not result else "finished"},
        "view": {"proposal": {} if phase == "awaiting_patch_approval" else None},
    }


def _running(attempt: int) -> dict:
    return {**_view(busy=True), "provider_attempt": {
        "action": "generate_normalized_ddl", "attempt": attempt, "max_attempts": 4,
        "delay_ms": "0", "timeout_ms": "300000", "deadline_at": 1,
    }}


class _Service:
    def __init__(self, views: list[dict], *, refuse: HTTPException | None = None) -> None:
        self.views = iter(views)
        self.refuse = refuse
        self.last: dict | None = None
        self.commands: list[dict] = []

    def start(self, owner, kind, text, **kwargs):
        if self.refuse is not None:
            raise self.refuse
        self.last = next(self.views)
        return self.last

    def get(self, owner, variation_id):
        self.last = next(self.views, self.last)
        return self.last

    def wait_for_change(self, owner, view, _timeout):
        return self.get(owner, view["variation_id"])

    def execution(self, owner, execution_id):
        return SimpleNamespace(context={"host_options": {"stage1_model": "model-1", "stage2_model": "model-2"}})

    def command(self, owner, execution_id, command, *, reader_left=None):
        self.commands.append(command)
        if command == {"tag": "cancel"}:
            self.last = {**self.last, "busy": False}
            return self.last
        assert command == {"tag": "perform"}
        self.last = {**self.last, "result": {"ddl": DDL, "svg": "<svg/>", "score": {"instructions": [{}]}}}
        return self.last


def _client(monkeypatch, service: _Service) -> TestClient:
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    app = FastAPI()
    app.include_router(render.router)
    app.dependency_overrides[_current_user] = lambda: {"id": "author-1"}
    return TestClient(app)


def _events(response) -> list[dict]:
    return [json.loads(line) for line in response.text.splitlines() if line]


def test_progress_reports_each_send_and_totals_without_changing_saved_usage(monkeypatch) -> None:
    from inku_server.pipeline_product import _add_provider_usage, usage_result

    class ProgressService(_Service):
        def __init__(self):
            super().__init__([_running(1), _view(busy=False, document=DDL, score={"instructions": [{}]})])
            self.context = {"host_options": {}}
            self.run = SimpleNamespace(context=self.context, snapshot=lambda: {}, binding=SimpleNamespace(
                run_progress=lambda _: json.dumps({"run_progress": {"current": {"kind": "provider", "action": "read_description"}, "finished": []}}).encode()))

        def execution(self, owner, execution_id):
            return self.run

        def with_progress(self, view):
            from inku_server.pipeline_candidate import progress_projection
            return {**view, "progress": progress_projection(self.run.binding, {}, self.context)}

        def start(self, owner, kind, text, **kwargs):
            return self.with_progress(super().start(owner, kind, text, **kwargs))

        def get(self, owner, variation_id):
            def fake_provider():
                return {"input_tokens": 7252, "output_tokens": 367}
            used = fake_provider()
            _add_provider_usage(self.context, "read_and_draw", used)
            self.context["provider_sends"] = [{"action": "read_description", "attempt": 1, **used}]
            return self.with_progress(super().get(owner, variation_id))

        def command(self, owner, execution_id, command, *, reader_left=None):
            return self.with_progress(super().command(owner, execution_id, command))

    service = ProgressService()
    events = _events(_client(monkeypatch, service).post('/api/paint/stream', json={"description": "円"}))
    progress = [event for event in events if event["event"] == "progress"]
    assert progress[-1]["run_progress"]["current"] == {"kind": "local", "action": "render"}
    assert progress[-1]["stage_tokens"] == {"read_description": {"input_tokens": 7252, "output_tokens": 367, "unreported_sends": 0}}
    saved = usage_result(service.context["provider_usage"])
    assert progress[-1]["total"]["input_tokens"] == saved["tokens_in"]
    assert progress[-1]["total"]["output_tokens"] == saved["tokens_out"]

    # Closing at the render event must not start a concurrent performance.
    service = ProgressService()
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    stream = pipeline_compat.paint_events("author-1", {"description": "円"}, None)
    for event in stream:
        if event.get("run_progress", {}).get("current") == {"kind": "local", "action": "render"}:
            break
    else:
        pytest.fail("render progress was not emitted")
    stream.close()
    assert {"tag": "perform"} not in service.commands


def test_the_stream_names_each_layer_in_order_before_the_drawing(monkeypatch) -> None:
    service = _Service([
        _view(busy=True, sketch={"state": "pending"}),
        _view(busy=True, sketch={"state": "supplemented", "text": "春の光"}),
        _view(busy=True, sketch={"state": "supplemented", "text": "春の光"}, document=DDL),
        _view(busy=False, sketch={"state": "supplemented", "text": "春の光"}, document=DDL,
              score={"instructions": [{}, {}]}, phase="score_ready"),
    ])
    response = _client(monkeypatch, service).post("/api/paint/stream", json={"description": "春の円"})
    assert response.status_code == 200
    events = _events(response)
    assert [event["event"] for event in events] == ["sketch", "stage1", "score", "done"]
    assert events[0]["sketch_state"] == "supplemented"
    assert events[1]["ddl"] == DDL
    assert events[1]["stage1_model"] == "model-1"
    assert events[2]["instruction_count"] == 2
    assert events[3]["svg"] == "<svg/>"
    assert events[3]["pipeline_variation_id"] == "variation-1"


def test_a_run_without_a_sketch_does_not_name_one(monkeypatch) -> None:
    service = _Service([
        _view(busy=True),
        _view(busy=False, document=DDL, score={"instructions": [{}]}, phase="score_ready"),
    ])
    response = _client(monkeypatch, service).post("/api/paint/stream", json={"description": "円"})
    assert [event["event"] for event in _events(response)] == ["stage1", "score", "done"]


def test_a_retry_is_reported_as_its_own_attempt(monkeypatch) -> None:
    # W4: a first attempt that timed out read as a slow answer.
    service = _Service([
        _running(1), _running(1), _running(2),
        _view(busy=False, document=DDL, score={"instructions": [{}]}, phase="score_ready"),
    ])
    events = _events(_client(monkeypatch, service).post("/api/paint/stream", json={"description": "円"}))
    assert [event["event"] for event in events] == ["attempt", "attempt", "stage1", "score", "attempt", "done"]
    assert [event["provider_attempt"] for event in events if event["event"] == "attempt"] == [
        {"action": "generate_normalized_ddl", "attempt": 1, "max_attempts": 4},
        {"action": "generate_normalized_ddl", "attempt": 2, "max_attempts": 4},
        None,
    ]


def test_a_completion_asked_again_is_kept_in_the_stream_attempt(monkeypatch) -> None:
    first = {**_running(1), "provider_attempt": {**_running(1)["provider_attempt"], "action": "complete_visible_ddl_holes", "asked_again": False}}
    second = {**_running(2), "provider_attempt": {**_running(2)["provider_attempt"], "action": "complete_visible_ddl_holes", "asked_again": True}}
    service = _Service([
        first, second,
        _view(busy=False, document=DDL, score={"instructions": [{}]}, phase="score_ready"),
    ])
    events = _events(_client(monkeypatch, service).post("/api/paint/stream", json={"description": "円"}))
    assert [event["provider_attempt"] for event in events if event["event"] == "attempt"] == [
        {"action": "complete_visible_ddl_holes", "attempt": 1, "max_attempts": 4},
        {"action": "complete_visible_ddl_holes", "attempt": 2, "max_attempts": 4, "asked_again": True},
        None,
    ]


def test_a_reader_that_leaves_cancels_the_run(monkeypatch) -> None:
    # A stopped batch or a closed page left the run holding a pipeline worker
    # and calling the model through every retry.
    service = _Service([_running(1), _running(1)])
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    events = pipeline_compat.paint_events("author-1", {"description": "円"}, None)
    assert next(events)["event"] == "attempt"
    events.close()
    assert service.commands == [{"tag": "cancel"}]


def test_a_long_wait_still_writes_lines(monkeypatch) -> None:
    # A proxy in front may drop a body that stays silent (one Stage 1 attempt
    # may take 300 s), and a reader that left went unnoticed until
    # the next line.
    monkeypatch.setattr(pipeline_compat, "_WAIT_EVENT_SECONDS", 0)
    service = _Service([
        _view(busy=True), _view(busy=True),
        _view(busy=False, document=DDL, score={"instructions": [{}]}, phase="score_ready"),
    ])
    response = _client(monkeypatch, service).post("/api/paint/stream", json={"description": "円"})
    assert [event["event"] for event in _events(response)] == ["wait", "wait", "stage1", "score", "done"]


def test_a_plain_request_whose_caller_left_cancels_its_run(monkeypatch) -> None:
    # The model comparison's stop, or an interrupted CLI, left the run going
    # through every retry.
    monkeypatch.setattr(pipeline_compat, "_READER_CHECK_SECONDS", 0)
    service = _Service([_running(1), _running(1)])
    monkeypatch.setattr(pipeline_compat, "_service", lambda: service)
    with pytest.raises(HTTPException) as refused:
        pipeline_compat.interpret("author-1", {"description": "円"}, reader_left=lambda: True)
    assert refused.value.status_code == 499
    assert service.commands == [{"tag": "cancel"}]


def test_a_plain_request_asks_after_its_caller_through_the_route(monkeypatch) -> None:
    monkeypatch.setattr(pipeline_compat, "_READER_CHECK_SECONDS", 0)
    service = _Service([_view(busy=True), _view(busy=False, document=DDL)])
    response = _client(monkeypatch, service).post("/api/interpret", json={"description": "円"})
    assert response.status_code == 200
    assert response.json()["ddl"] == DDL
    assert service.commands == []


def test_a_refusal_before_any_layer_keeps_its_http_status(monkeypatch) -> None:
    service = _Service([], refuse=HTTPException(400, DESCRIPTION_ONLY_LABELS_DETAIL))
    response = _client(monkeypatch, service).post("/api/paint/stream", json={"description": "01. [出典]"})
    assert response.status_code == 400


def test_a_patch_to_approve_after_the_first_layer_arrives_as_an_error_event(monkeypatch) -> None:
    service = _Service([
        _view(busy=True),
        _view(busy=False, document=DDL, phase="awaiting_patch_approval"),
    ])
    response = _client(monkeypatch, service).post("/api/paint/stream", json={"description": "円"})
    assert response.status_code == 200
    events = _events(response)
    assert [event["event"] for event in events] == ["stage1", "error"]
    assert events[1]["status"] == 409
    assert events[1]["detail"]["code"] == "pipeline_patch_approval_required"


@pytest.mark.parametrize("reason", ["mark_too_large", None])
def test_a_refused_final_render_answers_422_in_the_stream_and_over_http(monkeypatch, reason) -> None:
    class Refusing(_Service):
        def __init__(self):
            super().__init__([_view(busy=False, document=DDL, score={"instructions": [{}]}, phase="score_ready")])

        def command(self, owner, execution_id, command, *, reader_left=None):
            raise CandidateHostError("semantic_violation", reason)

    detail = {"code": "semantic_violation", "message": "semantic violation",
              **({"reason": reason} if reason else {})}
    events = _events(_client(monkeypatch, Refusing()).post("/api/paint/stream", json={"description": "円"}))
    assert events[-1] == {"event": "error", "status": 422, "detail": detail}

    client = _client(monkeypatch, Refusing())
    register_pipeline_errors(client.app)
    response = client.post("/api/paint", json={"description": "円"})
    assert (response.status_code, response.json()) == (422, {"detail": detail})
