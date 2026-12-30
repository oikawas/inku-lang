"""Compatibility projections from the normal HTTP routes to PipelineService."""

from __future__ import annotations

import contextvars
import hashlib
import json
import logging
import threading
import time
from collections.abc import Callable, Iterator
from concurrent.futures import ThreadPoolExecutor, wait
from functools import partial
from typing import Any

from fastapi import HTTPException
from sqlalchemy import select
from sqlalchemy.orm import Session

from .api_core.models import CompositionRanges, RecompositionResult
from .persistence.schema import HistoryRow


_logger = logging.getLogger(__name__)
_POLL_SECONDS = 0.25
# While nothing settles, the stream still writes a line this often. A
# proxy in front may drop a body that stays silent, and one Stage 1 attempt may
# take 300 s; and a reader that has left is noticed only when a line is
# written, so this also bounds how long its run goes on.
_WAIT_EVENT_SECONDS = 10.0
# How often a plain request's wait asks whether its caller is still there.
_READER_CHECK_SECONDS = 1.0


def _service():
    # Keep application startup lazy: importing the normal router must not load
    # the native bundle or require deployment policy before the first request.
    from .pipeline_runtime import get_service

    return get_service()


def _discard(owner: str, view: dict) -> None:
    try:
        service = _service()
        with service._lock:
            job = service._jobs.get((owner, view["execution_id"]))
        if job is not None and not view.get("busy"):
            job.result()
        service.discard_execution(owner, view["execution_id"])
    except Exception:
        _logger.exception("could not discard finished candidate")


def composition_ranges() -> CompositionRanges:
    """Read the core's display table without creating a run or drawing."""
    from .pipeline_runtime import get_binding

    empty = CompositionRanges.model_validate({
        "schema": "inku.composition-ranges.v1", "ranges": [],
    })
    native = getattr(get_binding(), "composition_ranges", None)
    if not callable(native):
        return empty
    try:
        return CompositionRanges.model_validate_json(native())
    except Exception:
        # The display is optional; no native exception text belongs in its API.
        _logger.warning("composition range table unavailable")
        return empty


def _wait(owner: str, view: dict, reader_left: Callable[[], bool] | None = None) -> dict:
    """Wait until the run needs no host work; `reader_left` says whether the caller has gone.

    A caller that stopped (the model comparison's stop, a CLI interrupted) used
    to leave the run going through every model retry.
    """
    service = _service()
    checked = time.monotonic()
    while view.get("busy"):
        view = service.wait_for_change(owner, view, _POLL_SECONDS)
        if reader_left is not None and time.monotonic() - checked >= _READER_CHECK_SECONDS:
            checked = time.monotonic()
            if reader_left():
                _end_abandoned_run(owner, view)
                raise HTTPException(499, "client closed request")
    return view


def _interaction(view: dict) -> HTTPException:
    code = (
        "pipeline_patch_approval_required"
        if (view.get("view") or {}).get("proposal") is not None
        else "pipeline_author_action_required"
    )
    return HTTPException(
        409,
        {
            "code": code,
            "message": code.replace("_", " "),
            "current_view": view,
            "current_revision": (view.get("authority") or {}).get("revision"),
            "pipeline_variation_id": view.get("variation_id"),
            "pipeline_execution_id": view.get("execution_id"),
        },
    )


def _settled(owner: str, view: dict, *, perform: bool, reader_left: Callable[[], bool] | None = None) -> dict:
    view = _wait(owner, view, reader_left)
    failure = view.get("provider_failure") or {}
    if failure.get("stage") == "host" and failure.get("failure"):
        raise HTTPException(503, {"code": failure["failure"], "message": "The authoring operation could not finish."})
    if (view.get("view") or {}).get("proposal") is not None:
        raise _interaction(view)
    if not perform:
        if view.get("document") is None:
            raise _interaction(view)
        return view
    if view.get("result") is None and (view.get("next") or {}).get("kind") == "render":
        view = _wait(owner, _service().command(
            owner, view["execution_id"], {"tag": "perform"}, reader_left=reader_left), reader_left)
    if view.get("result") is None:
        raise _interaction(view)
    return view


def _identity(view: dict) -> dict:
    return {
        "pipeline_variation_id": view["variation_id"],
        "pipeline_execution_id": view["execution_id"],
        "pipeline_revision": view["authority"]["revision"],
    }


def _options(data: dict[str, Any], *, save_history: bool) -> dict:
    aliases = {
        "model": "stage2_model",
        "stage1_model": "stage1_model",
        "stage2_model": "stage2_model",
        "instruction_lang": "instruction_lang",
        "ui_lang": "ui_lang",
        "catalog_id": "catalog_id",
        "catalog_mode": "catalog_mode",
        "canvas_aspect": "canvas_aspect",
        "render_seed": "render_seed",
        "composition_seed": "composition_seed",
        "wild": "wild",
        "route": "route",
        "composition": "composition",
        "placement": "placement",
        "kotei": "kotei",
        "history_input": "history_input",
        "history_at": "history_at",
        "history_source_text": "history_source_text",
        "history_display_label": "history_display_label",
        "batch_line_number": "batch_line_number",
        "batch_run_id": "batch_run_id",
        "lineage_parent_node_id": "lineage_parent_node_id",
        "derivation_kind": "derivation_kind",
        "derivation_metadata": "derivation_metadata",
        "save_artifacts": "save_artifacts",
        "count_generation": "count_generation",
    }
    options = {
        target: data[source]
        for source, target in aliases.items()
        if data.get(source) is not None
    }
    if data.get("sketch_text"):
        options["sketch_text"] = data["sketch_text"]
    elif data.get("sketch") is True:
        options["sketch"] = "on"
    if data.get("auto_title") is True:
        options["auto_title"] = True
    # Limits the caller lowers for this drawing (ledger I-154); the host bounds
    # them by today's settings.
    if data.get("limits") is not None:
        options["limits"] = data["limits"]
    options["save_history"] = save_history
    return options


def _history_replay(owner: str, key: str, data: dict[str, Any]) -> dict | None:
    """Return an exact previous paint without minting an orphan variation."""
    from . import db

    with Session(db.engine) as session:
        history_id = session.execute(
            select(HistoryRow.id).where(
                HistoryRow.user_id == owner,
                HistoryRow.idempotency_key == key,
            )
        ).scalar_one_or_none()
    if history_id is None:
        return None
    items = db.get_items(owner, [history_id])
    if not items:
        return None
    item = items[0]
    expected_input = data.get("history_input") or data["description"]
    expected_source = data.get("history_source_text") or data["description"]
    if item.get("input") != expected_input or item.get("source_text") != expected_source:
        raise HTTPException(
            409,
            {
                "code": "idempotency_conflict",
                "message": "The idempotency key belongs to a different drawing.",
            },
        )
    # The same four token columns as the drawing that saved the work (SPEC
    # §12.5), as the work's reading gives them from its provider_usage; a work
    # saved without its sends by stage has none of them.
    from .persistence.variation_authority import TOKEN_COLUMNS_BY_STAGE

    tokens = {name: item.get(name) for name in TOKEN_COLUMNS_BY_STAGE}
    return {
        **item,
        "description": item.get("input", ""),
        "ddl": item.get("ddl") or "",
        "score": item.get("score") or {},
        "svg": item.get("svg") or "",
        "history_id": item["id"],
        "history_at": item.get("at"),
        # The time of each stage the work kept when it was drawn; a work saved
        # without it has none (2026-12-10).
        "elapsed_stage1_ms": item.get("elapsed_stage1_ms"),
        "elapsed_stage2_ms": item.get("elapsed_stage2_ms"),
        "elapsed_total_ms": item.get("elapsed_ms") or 0,
        **tokens,
    }


def interpret(owner: str, data: dict[str, Any], reader_left: Callable[[], bool] | None = None) -> dict:
    from .pipeline_product import _stage1_elapsed_ms

    options = _options(data, save_history=False)
    if data.get("model") is not None:
        options["stage1_model"] = data["model"]
        options.pop("stage2_model", None)
    view = _settled(
        owner,
        _service().start(owner, "description", data["description"], options=options),
        perform=False,
        reader_left=reader_left,
    )
    context = _service().execution(owner, view["execution_id"]).context
    host_options = context.get("host_options", {})
    metrics = context.get("metrics", {})
    result = {
        "ddl": view["document"]["source"],
        "thinking": None,
        "stage1_model": host_options.get("stage1_model"),
        "instruction_lang_requested": host_options.get("instruction_lang"),
        "instruction_lang_resolved": host_options.get("instruction_lang_resolved"),
        "ui_lang": host_options.get("ui_lang"),
        "tokens_in": None,
        "tokens_out": None,
        "elapsed_ms": _stage1_elapsed_ms(metrics),
        **_identity(view),
    }
    _discard(owner, view)
    return result


def _has_composition_record(work: dict) -> bool:
    record = work.get("placement_record")
    if not isinstance(record, dict) or record.get("schema") != "inku.placement-record.v1":
        return False
    rows = record.get("placements")
    return isinstance(rows, list) and any(
        isinstance(row, dict) and row.get("by") == "composition" for row in rows
    )


def _recompose(
    service, owner: str, data: dict[str, Any], options: dict, source_work: dict,
) -> tuple[str, dict, tuple[dict, dict] | None]:
    """Choose ranges before the existing direct-DDL run, with its exact settings."""
    source, mode = data["ddl"], data["recompose_mode"]

    def unchanged(reason: str) -> dict:
        return {"mode": mode, "outcome": "unchanged", "reason": reason, "moves": []}

    native = getattr(service.binding, "recompose", None)
    if not callable(native):
        return source, unchanged("binding_unavailable"), None
    prepared = service.prepare_for(owner, "direct_ddl", source, options, source_work)
    config, context = prepared
    seed = config["compiler"].get("composition_seed")
    if seed is None:
        seed = context["host_options"]["render_seed"]
    request = {
        "config": config, "source": source, "mode": mode, "seed": str(seed),
        "work_id": "sha256:" + hashlib.sha256(source.encode("utf-8")).hexdigest(),
    }
    if source_work.get("migration_placement"):
        request["migration_placement"] = source_work["migration_placement"]
    if source_work.get("placement_record") is not None:
        request["placement_record"] = source_work["placement_record"]
    if source_work.get("laws_layers") is not None:
        # The layers the work's laws stage placed stay; the others move (2026-10-20).
        request["laws_layers"] = source_work["laws_layers"]
    try:
        output = native(json.dumps(request, ensure_ascii=False, separators=(",", ":")).encode("utf-8"))
    except Exception:
        _logger.warning("Composition recompose fell back: recompose_failed")
        return source, unchanged("recompose_failed"), prepared
    try:
        value = json.loads(output)
        if not isinstance(value, dict):
            raise ValueError("invalid recompose response")
        if "error" in value:
            reason = value["error"]
            if reason not in {"invalid_request", "internal_invariant", "internal"}:
                raise ValueError("unknown recompose error")
            return source, unchanged(reason), prepared
        if value.get("schema") != "inku.composition-recompose.v1":
            raise ValueError("invalid recompose schema")
        result = RecompositionResult.model_validate({**value, "mode": mode})
        if result.outcome == "recomposed":
            chosen = value.get("source")
            if not isinstance(chosen, str) or not chosen.strip():
                raise ValueError("missing recomposed source")
            record = value.get("placement_record")
            if record is None and _has_composition_record(source_work):
                raise ValueError("missing updated placement record")
            if record is not None:
                if not isinstance(record, dict) or record.get("schema") != "inku.placement-record.v1" or not isinstance(record.get("placements"), list):
                    raise ValueError("invalid updated placement record")
                options["recomposed_record"] = record
        else:
            chosen = source
        return chosen, result.model_dump(mode="json", by_alias=True, exclude_none=True), prepared
    except (TypeError, ValueError):
        _logger.warning("Composition recompose fell back: invalid_response")
        return source, unchanged("invalid_response"), prepared


def draw_plugin_example(owner: str, ddl: str, language: str, imported: list[dict[str, Any]]):
    """Draw one plugin word's example the way /api/compose draws DDL, and say why when it does not.

    The plugin package check reads the stopped run itself: /api/compose answers
    a stopped run with "score not ready", which does not say which rule the
    example broke. Fixed seeds, so the same package always draws the same picture.
    """
    from .pipeline_candidate import CandidateHostError
    from .plugins.packages import PREVIEW_SEED, ExampleDrawing

    options = _options(
        {"instruction_lang": language, "render_seed": PREVIEW_SEED, "composition_seed": PREVIEW_SEED},
        save_history=False,
    )
    options["count_generation"] = False
    options["imported_plugins"] = imported
    service = _service()
    view = None
    try:
        view = service.start(owner, "direct_ddl", ddl, parent=None, source_work={"description": ""},
                             canvas_aspect=None, options=options, prepared=None, allow_placement=False)
        view = _wait(owner, view, None)
        delivery = view.get("delivery") or {}
        reasons = tuple(
            item["reason"]
            for key in ("upstream_diagnostics", "downstream_diagnostics")
            for item in delivery.get(key) or ()
            if item.get("reason") is not None
        ) + tuple(
            item["cause"]["reason"]
            for item in delivery.get("resource_omissions") or ()
            if isinstance(item.get("cause"), dict) and item["cause"].get("reason") is not None
        )
        if view.get("result") is None and (view.get("next") or {}).get("kind") == "render" and not reasons:
            view = _wait(owner, service.command(owner, view["execution_id"], {"tag": "perform"}), None)
    except CandidateHostError as error:
        return ExampleDrawing(reasons=(str(error) or "example_not_drawn",))
    finally:
        if view is not None:
            _discard(owner, view)
    result = view.get("result") or {}
    if not reasons and not result:
        reasons = (str((view.get("view") or {}).get("reason") or "example_not_drawn"),)
    marks = len((result.get("score") or {}).get("instructions") or ())
    return ExampleDrawing(svg=str(result.get("svg") or ""), marks=marks, reasons=reasons)


def _start_batch_guarded(service, owner: str, data: dict, start: Callable[[], dict]) -> dict:
    lease = data.get("batch_lease")
    if lease is None:
        return start()
    run_id = data.get("batch_run_id")
    if not run_id:
        raise HTTPException(422, "batch_id_required")
    with service.batch_line_start(owner, run_id, lease):
        return start()


def compose(owner: str, data: dict[str, Any], reader_left: Callable[[], bool] | None = None) -> dict:
    options = _options(data, save_history=False)
    # The old compose endpoint produced a candidate and never counted it as a
    # completed author drawing. Performance is needed for its SVG projection,
    # but it must keep that accounting contract.
    options["count_generation"] = False
    if data.get("imported_plugins"):
        options["imported_plugins"] = data["imported_plugins"]
    service = _service()
    source_work, parent = {"description": data.get("description") or ""}, None
    if data.get("work_id"):
        # A drawing of a saved work forks from it (SPEC §12.7.1): its saved
        # config, seeds, catalog and limits decide this run, and the new
        # direct-DDL variation keeps the saved one as its parent. Without one
        # (a CLI, an unsaved result) the run starts from today's settings.
        from .pipeline_api import saved_work_parent

        parent, source_work = saved_work_parent(service.store, owner, data["work_id"])
        if data.get("description"):
            source_work["description"] = data["description"]
    source, recomposition, prepared = data["ddl"], None, None
    if data.get("recompose_mode") is not None:
        options["derivation_kind"] = "layout_change"
        migration = None
        if data.get("work_id") and hasattr(service.store, "migration_placement"):
            migration = service.store.migration_placement(owner, data["work_id"])
            if migration:
                source_work["migration_placement"] = migration
        source, recomposition, prepared = _recompose(service, owner, data, options, source_work)
        if recomposition.get("reason") in {
            "binding_unavailable", "invalid_request", "internal_invariant", "internal",
            "invalid_response", "recompose_failed",
        } and _has_composition_record(source_work):
            raise HTTPException(422, "recompose_failed")
        if recomposition.get("reason") in {"missing_placement_record", "no_eligible_placement"}:
            return {"recomposition": recomposition}
    view = _settled(
        owner,
        _start_batch_guarded(service, owner, data, lambda: service.start(
            owner,
            "direct_ddl",
            source,
            allow_placement=False,
            recomposed_record=options.pop("recomposed_record", None),
            parent=parent,
            source_work=source_work,
            canvas_aspect=data.get("canvas_aspect"),
            options=options,
            prepared=prepared,
            **({"batch_lease": data["batch_lease"]} if data.get("batch_lease") else {}),
        )),
        perform=True,
        reader_left=reader_left,
    )
    result = {**view["result"], **_identity(view), **({"recomposition": recomposition} if recomposition is not None else {})}
    _discard(owner, view)
    return result


def _start_paint(owner: str, data: dict[str, Any], idempotency_key: str | None) -> dict:
    options = _options(data, save_history=bool(data.get("save_history", False)))
    if idempotency_key:
        options["request_idempotency_key"] = idempotency_key
    service = _service()
    return _start_batch_guarded(service, owner, data, lambda: service.start(
        owner,
        "description",
        data["description"],
        canvas_aspect=data.get("canvas_aspect"),
        options=options,
        **({"batch_lease": data["batch_lease"]} if data.get("batch_lease") else {}),
    ))


def paint(
    owner: str, data: dict[str, Any], idempotency_key: str | None,
    reader_left: Callable[[], bool] | None = None,
) -> dict:
    if idempotency_key:
        replay = _history_replay(owner, idempotency_key, data)
        if replay is not None:
            return replay
    view = _settled(owner, _start_paint(owner, data, idempotency_key), perform=True, reader_left=reader_left)
    result = {**view["result"], **_identity(view)}
    if not data.get("save_history", False):
        _discard(owner, view)
    return result


_SKETCH_SETTLED = {"supplemented": "supplemented", "supplied": "supplemented",
                   "not_needed": "not_needed", "fallback": "fallback"}


def _progress(owner: str, view: dict, started: float, sent: set[str]) -> Iterator[dict]:
    """Each layer that has settled in this view and has not been reported yet,
    then the provider attempt when it has changed."""
    elapsed = int((time.monotonic() - started) * 1000)
    progress = view.get("progress")
    if progress is not None:
        event = {"event": "progress", **progress}
        key = "progress:" + json.dumps(event, sort_keys=True, ensure_ascii=False)
        old = next((item for item in sent if item.startswith("progress:")), None)
        if key != old:
            if old is not None:
                sent.remove(old)
            sent.add(key)
            yield event
    sketch = view.get("sketch") or {}
    if "sketch" not in sent and sketch.get("state") in _SKETCH_SETTLED:
        sent.add("sketch")
        yield {"event": "sketch", "sketch_state": _SKETCH_SETTLED[sketch["state"]],
               "grain": None, "fallback_used": sketch["state"] == "fallback",
               "tokens_in": None, "tokens_out": None, "elapsed_ms": elapsed}
    if "stage1" not in sent and view.get("document") is not None:
        sent.add("stage1")
        options = _service().execution(owner, view["execution_id"]).context.get("host_options", {})
        yield {"event": "stage1", "ddl": view["document"]["source"], "thinking": None,
               "stage1_model": options.get("stage1_model"), "stage2_model": options.get("stage2_model"),
               "tokens_in": None, "tokens_out": None, "elapsed_ms": elapsed}
    score = (view.get("delivery") or {}).get("score")
    if "score" not in sent and score is not None:
        sent.add("score")
        options = _service().execution(owner, view["execution_id"]).context.get("host_options", {})
        yield {"event": "score", "instruction_count": len(score.get("instructions") or []),
               "stage2_model": options.get("stage2_model"),
               "tokens_in": None, "tokens_out": None, "elapsed_ms": elapsed}
    # Each provider attempt as it begins, and its end once no other follows,
    # so a timed-out attempt reads as a retry rather than a slow answer.
    attempt = view.get("provider_attempt")
    running = f"attempt:{attempt['action']}:{attempt['attempt']}" if attempt else None
    reported = next((key for key in sent if key.startswith("attempt:")), None)
    if running != reported:
        sent.discard(reported)
        if running is not None:
            sent.add(running)
        shown = None if attempt is None else {key: attempt[key] for key in ("action", "attempt", "max_attempts")}
        if shown is not None and attempt.get("asked_again") is True:
            shown["asked_again"] = True
        yield {"event": "attempt", "provider_attempt": shown, "elapsed_ms": elapsed}


def paint_events(owner: str, data: dict[str, Any], idempotency_key: str | None) -> Iterator[dict]:
    """The same drawing as `paint`, reporting each layer as it settles (SPEC §12.10).

    Nothing runs until the first event is pulled, so a refusal before the
    execution starts (a label-only description, a full pool) is raised to the
    caller, which can still answer with that HTTP status.
    """
    if idempotency_key:
        replay = _history_replay(owner, idempotency_key, data)
        if replay is not None:
            yield {"event": "done", **replay}
            return
    started = time.monotonic()
    view = _start_paint(owner, data, idempotency_key)
    service = _service()
    sent: set[str] = set()
    last_line = time.monotonic()
    try:
        while True:
            for event in _progress(owner, view, started, sent):
                last_line = time.monotonic()
                yield event
            if not view.get("busy"):
                break
            if time.monotonic() - last_line >= _WAIT_EVENT_SECONDS:
                last_line = time.monotonic()
                yield {"event": "wait", "elapsed_ms": int((last_line - started) * 1000)}
            view = service.wait_for_change(owner, view, _POLL_SECONDS)
        if (view.get("next") or {}).get("kind") == "render" and view.get("result") is None:
            latest = next((item for item in sent if item.startswith("progress:")), None)
            base = json.loads(latest.removeprefix("progress:")) if latest else None
            if base is not None:
                yield {**base, "run_progress": {**base["run_progress"], "current": {"kind": "local", "action": "render"}}}
        # Drawn on a thread of its own, so that the lines go on while it waits.
        left = threading.Event()
        with ThreadPoolExecutor(1, thread_name_prefix="inku-stream") as pool:
            drawn = pool.submit(contextvars.copy_context().run, partial(
                _settled, owner, view, perform=True, reader_left=left.is_set))
            try:
                while not drawn.done():
                    wait([drawn], timeout=_WAIT_EVENT_SECONDS)
                    if not drawn.done():
                        yield {"event": "wait", "elapsed_ms": int((time.monotonic() - started) * 1000)}
            finally:
                left.set()
        view = drawn.result()
        yield from _progress(owner, view, started, sent)
    except GeneratorExit:
        _end_abandoned_run(owner, view)
        raise
    result = {"event": "done", **view["result"], **_identity(view)}
    if not data.get("save_history", False):
        _discard(owner, view)
    yield result


def _end_abandoned_run(owner: str, view: dict) -> None:
    """Cancel the run of a stream whose reader has gone (a stop, a closed page).

    Otherwise the run kept a pipeline worker and went on calling the model
    through every retry, and a retry of the same request started a second run.
    Closing the stream must not raise, so a failure here is only logged.
    """
    try:
        service = _service()
        current = service.get(owner, view["variation_id"])
        if current.get("busy"):
            service.command(owner, current["execution_id"], {"tag": "cancel"})
    except Exception:  # noqa: BLE001
        _logger.warning("paint stream: could not cancel the abandoned run", exc_info=True)
