"""Authoring API for the shared Rust pipeline and its durable host state."""

from __future__ import annotations

import hashlib
import importlib
import json
import logging
import threading
import time
from collections import Counter, OrderedDict
from contextlib import contextmanager
from concurrent.futures import Future, ThreadPoolExecutor, wait
from copy import deepcopy
from dataclasses import asdict
from typing import Callable, Literal

from fastapi import APIRouter, Depends, FastAPI, HTTPException, Path, Query, Request
from fastapi.responses import JSONResponse
from pydantic import BaseModel, ConfigDict, Field, model_validator

from . import request_login
from .api_core.state import RenderWaitStopped
from .error_detail import DESCRIPTION_ONLY_LABELS_DETAIL, detail_code
from .description_labels import pipeline_description, source_labels
from .description_whitespace import trim_description_whitespace
from .pipeline_candidate import CandidateExecution, CandidateHostError, PipelineBinding
from .pipeline_settings import select_canvas
from .persistence.composition_rules import kinds_with
from .persistence.variation_authority import (
    LAWS_RECORD_KEYS,
    _OwnedExecutionState,
    ExecutionSnapshotConflict,
    VariationAuthorityAdapterError,
)


_RECORD_OPTIONS = frozenset({
    "history_display_label", "batch_line_number", "batch_run_id",
    "lineage_parent_node_id", "derivation_kind", "derivation_metadata", "count_generation",
    "save_history", "save_artifacts", "history_input", "history_source_text", "history_at",
    "request_idempotency_key",
})


def _unsaved_source_facts(owner: str, work: dict | None) -> dict:
    """Carry send presence, not token usage, across forks of an unsaved run."""
    if not work or not work.get("plugin_snapshot_bytes") or (work.get("result") or {}).get("history_id"):
        return {}
    source = json.loads(work["plugin_snapshot_bytes"])["context"]
    usage = source.get("provider_usage")
    earlier_sends = source.get("earlier_sends") is True or (isinstance(usage, dict) and bool(usage))
    parent_unrecorded = False
    if isinstance(usage, dict) and not earlier_sends:
        options = source.get("host_options") or {}
        node_id = options.get("lineage_parent_node_id")
        if not node_id and source.get("parent_legacy_history_id"):
            from . import db
            items = db.get_items(owner, [source["parent_legacy_history_id"]])
            node_id = items[0].get("lineage_node_id") if items else None
        if node_id:
            from .pipeline_product import _parent_models_unrecorded
            parent_unrecorded = _parent_models_unrecorded(owner, node_id)
        elif source.get("parent_models_unrecorded") is True:
            parent_unrecorded = True
        elif not source.get("parent") and not source.get("parent_variation_id") and not source.get("parent_legacy_history_id"):
            parent_unrecorded = True
    facts = {"earlier_sends": earlier_sends, "parent_models_unrecorded": parent_unrecorded}
    if not isinstance(usage, dict):
        # An older execution may not know whether it sent anything. Preserve
        # that uncertainty without carrying its token usage into this run.
        facts["provider_usage"] = None
    return facts


def _edit_decision(old_config, new_config, old_options, new_options, old_source, new_source):
    from .saved_work import saved_work
    request = {"action": "edit_decision", "old_config": old_config, "new_config": new_config,
               "old_options": {"runtime": {}}, "new_options": {"runtime": {}},
               "old_source": old_source, "new_source": new_source}
    probe = saved_work(request)
    if probe.get("outcome") != "ok":
        raise CandidateHostError("edit_decision_refused")
    runtime_keys = set(probe["runtime_keys"])
    def split(options):
        return {"runtime": {key: value for key, value in options.items() if key in runtime_keys},
                "record": {key: value for key, value in options.items() if key in _RECORD_OPTIONS}}
    request.update(old_options=split(old_options), new_options=split(new_options))
    answer = saved_work(request)
    if answer.get("outcome") != "ok":
        raise CandidateHostError("edit_decision_refused")
    return answer["decision"]

# How far a description fork walks up past variations stopped before their
# first save to find the parent it names (2026-10-13).
_UNSAVED_PARENT_STEPS = 8


_logger = logging.getLogger(__name__)


def _wait_for_render_capacity(render: Callable[[], object]):
    """Retry a render the full server refused, waking when a slot frees up."""
    from .api_core import state

    deadline = time.monotonic() + state._RENDER_TURN_WAIT_SECONDS
    while True:
        try:
            return render()
        except HTTPException as error:
            if error.status_code != 503 or detail_code(error.detail) != "render_capacity_full":
                raise
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise
            # The wait ends as soon as a render releases its slot; the short
            # cap only covers a slot taken again before this one retries.
            state._render_slots.wait_for_free(min(1.0, remaining))


def _context_without_result_svg(context: dict, rendered: dict | None) -> dict:
    """The context as saved: the projected result without the SVG `rendered` holds.

    Every save wrote the drawing twice, once in `rendered` and once in the
    result projected from it (11-28 review D2). The result's SVG is always the
    rendered one (`save_result`), so only that copy is kept.
    """
    result = context.get("result")
    if not isinstance(result, dict) or not isinstance(rendered, dict) or "svg" not in result:
        return context
    svg = result["svg"]
    if svg is not rendered.get("svg") and svg != rendered.get("svg"):
        return context
    return {**context, "result": {key: value for key, value in result.items() if key != "svg"}}


def _context_with_result_svg(context: dict, rendered: dict | None) -> dict:
    """Put the result's SVG back from `rendered` when the save left it out."""
    result = context.get("result")
    if isinstance(result, dict) and "svg" not in result and isinstance(rendered, dict) and "svg" in rendered:
        return {**context, "result": {**result, "svg": rendered["svg"]}}
    return context


def _drawn_description(text: str) -> str:
    """The description every model stage reads: the author's labels cut away.

    The work keeps the text as written; only what reaches the shared core loses
    its leading numbers and bracketed comments. A description that was nothing
    but labels would hand the core an empty prompt, so it is refused here.
    """
    drawn = pipeline_description(text)
    if trim_description_whitespace(text) and not trim_description_whitespace(drawn):
        raise HTTPException(400, DESCRIPTION_ONLY_LABELS_DETAIL)
    return drawn


DESCRIPTION_LOCKED = {
    "code": "description_locked",
    "message": "This work is held by its edited DDL. Start a new variation from its description as it stands, then change the words there.",
}


# Description forks that keep the words but read them again: another
# composition form, or another model (step 1d, 2026-11-13). A work its DDL
# holds refuses them as it refuses changed words, since drawing from the
# description again would throw the edits away.
_REREADING_FORKS = kinds_with("rereads_unchanged")


def _rereads(options: dict | None) -> bool:
    return (options or {}).get("derivation_kind") in _REREADING_FORKS


def _rewords(text: str, description: str) -> bool:
    """Whether the words read differ, labels and spacing aside (the stored
    description may keep the labels the page strips before showing it)."""
    return importlib.import_module("inku_render").pipeline_description_rewords(str(text), str(description))


def _route_fields(context: dict, text: str) -> dict:
    """What a description run adds for read and draw (SPEC §12.6.7): the route
    and the labels' words, which only the reading reads, and the composition
    and laws when they are on. The stages add nothing, and read and draw
    without the composition adds no composition field, so each request is the
    one it always sent."""
    options = context.get("host_options", {})
    if options.get("route") != "read_and_draw":
        return {}
    fields = {"route": "read_and_draw", "source_labels": source_labels(text)}
    if options.get("composition") == "on":
        fields["composition"] = {"mode": "on"}
        if options.get("composition_form") is not None:
            fields["composition"]["form"] = options["composition_form"]
        if options.get("composition_main_law") is not None:
            fields["composition"]["main_law"] = options["composition_main_law"]
        if options.get("composition_thesis") is not None:
            fields["composition"]["thesis"] = options["composition_thesis"]
    return fields


def _refuse_if_locked(history_id: str) -> None:
    from . import db

    if db.history_description_locked(history_id):
        raise HTTPException(409, DESCRIPTION_LOCKED)


class SaveCompositionFormBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    lineage_parent_node_id: str = Field(description="ID of the lineage node of the parent work. The node must belong to the caller; returns 404 (history_not_found) when no such work is found.")
    # Another composition form, or the work drawn by another model
    # with the parent's route (step 1d, 2026-11-13), or one thing moved to a
    # place (step 3: a direct_ddl fork of the core's chunk place). The metadata
    # is the Server's, built from the execution; what a client sends here is
    # ignored.
    derivation_kind: Literal["composition_form_change", "model_comparison", "layout_change"] = Field(description="What the saved child is: composition_form_change (another composition form), model_comparison (the work drawn by another model) or layout_change (one thing moved to a place). Must be the kind the execution was started with.")
    derivation_metadata: dict = Field(default_factory=dict, description="Not used. The Server builds this metadata from the execution, so a value sent here is ignored.")


class DiscardBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    revision: str | None = Field(default=None, description="Last known revision. When given and the saved revision has changed since, the candidate is kept.")


class NewVariationBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    kind: Literal["description", "direct_ddl", "image"] = Field(
        description="What the work starts from: description (the author's description), direct_ddl (DDL source written by the author), or image (a prepared image, which needs image_id).",
    )
    text: str = Field(
        description="For description, the description text. For direct_ddl, the DDL source. For image, the source note kept with the work; it is not drawn.",
    )
    image_id: str | None = Field(
        default=None,
        description="ID returned by POST /api/pipeline/images. Required when kind is image and refused when kind is anything else.",
    )
    canvas_format_id: str | None = Field(
        default=None,
        description="ID of the canvas format to draw on, from GET /api/pipeline/canvas-formats. Give it or canvas_aspect, not both with different values (refused with 422).",
    )
    canvas_aspect: str | None = Field(
        default=None,
        description="Canvas format to draw on, as an alternative to canvas_format_id, by the same registered IDs. The value image, for an image variation only, picks the registered format nearest the prepared image's aspect ratio. A value that is neither is refused with 422.",
    )
    options: dict = Field(
        default={},
        description="Run options for the work (for example stage1_model, catalog_id, render_seed, wild and sketch). Keys left out take the account's settings. Unknown or invalid keys are refused with 422.",
    )

    @model_validator(mode="after")
    def image_only(self):
        if (self.kind == "image") != bool(self.image_id):
            raise ValueError("an image run requires its prepared image only")
        return self


class ForkDescriptionBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    expected_revision: str = Field(
        description="Authority revision of the variation the caller last read. A different saved revision is refused with 409 (authority_conflict).",
    )
    description: str = Field(
        description="The description the new work starts from. It may differ from the variation's description; words changed on a variation whose DDL holds the work are refused with 409 (description_locked).",
    )
    options: dict = Field(
        default={},
        description="Run options for the new work, with the same keys as the options of POST /api/pipeline/variations. Keys left out take the account's settings.",
    )


class LinkedHistoryForkBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    kind: Literal["description", "direct_ddl"] = Field(
        description="What the fork starts from: description (a new description) or direct_ddl (a new DDL source).",
    )
    text: str = Field(
        description="The new description when kind is description, or the new DDL source when kind is direct_ddl. Changed words of a description are refused with 409 (description_locked) when the saved work's DDL holds it.",
    )
    options: dict = Field(
        default={},
        description="Run options for the new work, with the same keys as the options of POST /api/pipeline/variations. Keys left out take the account's settings.",
    )


class RepositionBody(BaseModel):
    interactive: bool = Field(default=False, description="Return the execution for progress, perform and cancel commands.")
    source: str | None = Field(default=None, max_length=100_000, description="Edited instructions to place on the child. Omitted or null, the saved work's own instructions are used.")
    placement_draft: str | None = Field(default=None, max_length=4_000_000, description="The caller's temporary placement record.")
    model_config = ConfigDict(extra="forbid", strict=True)
    indices: list[int] = Field(default_factory=list, max_length=10000, description="Zero-based phrase indices, empty for all.")
    stage1_model: str | None = Field(default=None, description="Model to place the selected phrases.")
    wild: bool | None = Field(default=None, description="Unleash the stroke performance (removes the amplitude ceiling). Omitted or null means off, also when the saved work was drawn wild.")


class PlacementStatesBody(BaseModel):
    placement_draft: str | None = Field(default=None, max_length=4_000_000, description="Record returned by an earlier rewrite.")
    model_config = ConfigDict(extra="forbid")
    source: str = Field(max_length=100_000, description="The current instructions, before saving.")
    history_id: str | None = Field(default=None, description="A saved work owned by the caller.")
    execution_id: str | None = Field(default=None, description="An execution owned by the caller.")

    @model_validator(mode="after")
    def at_most_one_work(self):
        if self.history_id is not None and self.execution_id is not None:
            raise ValueError("choose at most one saved work or execution")
        return self


class PlacementRewriteBody(PlacementStatesBody):
    operation: Literal["move", "bind", "refit"] = Field(description="What to do with the phrase: move changes its numbers, bind records its current words and numbers as the author's own, and refit puts it back where the composition law places it. move and bind need index; refit without index covers every phrase.")
    opened_source: str | None = Field(default=None, max_length=100_000, description="Instructions when numeric range editing began.")
    drag: list[float] | None = Field(default=None, min_length=6, max_length=6, description="Pointer start x,y, end x,y and paper width,height in CSS pixels.")
    index: int | None = Field(default=None, ge=0, description="Zero-based phrase index in source order.")
    numbers: list[str] | None = Field(default=None, max_length=4, description="New coordinate strings for a move.")


class PluginCallsBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    source: str = Field(max_length=100_000, description="DDL source to inspect without drawing.")
    history_id: str | None = Field(default=None, description="ID of a saved work whose plugin definitions are used. Give at most one of history_id and execution_id; omit both to use the account's settings.")
    execution_id: str | None = Field(default=None, description="ID of an execution whose plugin definitions are used. Give at most one of history_id and execution_id; omit both to use the account's settings.")
    language: Literal["ja", "en"] | None = Field(default=None, description="Language of the result: ja or en. Omitted, it is chosen from the source text.")

    @model_validator(mode="after")
    def at_most_one_work(self):
        if self.history_id and self.execution_id:
            raise ValueError("choose at most one saved work or execution")
        return self


class AuthorDdlBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    expected_revision: str = Field(
        description="Authority revision of the execution the caller last read. A different saved revision is refused with 409 (authority_conflict).",
    )
    source: str = Field(description="The edited DDL source to commit.")
    options: dict = Field(
        default={},
        description="Run options for the edited DDL, with the same keys as the options of POST /api/pipeline/variations. When they leave the run's settings unchanged, the source is committed to the same variation; otherwise a new direct-DDL variation is started.",
    )


class PreparedImageView(BaseModel):
    image_id: str = Field(description="ID to pass as image_id when starting an image variation. It stays valid for 15 minutes.")
    thumbnail: str = Field(description="JPEG thumbnail as a data URL, fitting within 256 by 256 pixels.")
    original_width: int = Field(description="Width of the uploaded image in pixels, after its EXIF orientation is applied.")
    original_height: int = Field(description="Height of the uploaded image in pixels, after its EXIF orientation is applied.")
    width: int = Field(description="Width in pixels of the image as sent to the model, after the core's size limit for model input is applied.")
    height: int = Field(description="Height in pixels of the image as sent to the model, after the core's size limit for model input is applied.")
    nearest_format_id: str = Field(description="ID of the registered canvas format whose aspect ratio is nearest the image's.")


class PipelineService:
    """One server worker; persisted snapshots survive worker replacement.

    config_for supplies trusted resolved options, including explicit budgets.
    provider_for supplies credentials/transport outside the Rust snapshot.
    These callbacks never receive an untrusted client policy or snapshot.
    """

    def __init__(
        self, binding: PipelineBinding, store, *,
        config_for: Callable[[str, dict | None], dict],
        provider_for: Callable[[str], Callable[[dict], dict]],
        render_for: Callable[[dict], dict] | None,
        max_workers: int, max_effect_steps: int, max_retained_runs: int,
        auto_catalog: bool = False,
        prepare_for: Callable[[str, str, str, dict, dict | None], tuple[dict, dict]] | None = None,
        provider_with_context: Callable[[str, dict], Callable[[dict], dict]] | None = None,
        render_with_context: Callable[[dict, dict, dict], dict] | None = None,
        project_result: Callable[[str, dict, dict, dict], dict] | None = None,
        replay_for: Callable[..., dict] | None = None,
        onpu_for: Callable[[str, dict, Callable[[], bytes | None]], bytes] | None = None,
        saved_render_input_for: Callable | None = None,
        saved_layers_for: Callable[[str, dict, list[int]], dict[str, str | None]] | None = None,
        provider_observations: Callable[[str, str], list[dict]] | None = None,
        reading_config_for: Callable[[str, str, dict | None], dict] | None = None,
        image_provider_with_context: Callable[[str, dict, list[str]], Callable[[dict], dict]] | None = None,
        image_review_options: Callable[[dict, dict], dict] | None = None,
        manifest: dict | None = None,
    ):
        if max_workers <= 0 or max_effect_steps <= 0 or max_retained_runs < max_workers:
            raise ValueError("explicit positive pipeline host limits required")
        self.binding, self.store = binding, store
        self.config_for, self.provider_for, self.render_for = config_for, provider_for, render_for
        self.max_workers = max_workers
        self.max_effect_steps = max_effect_steps
        self.max_retained_runs = max_retained_runs
        self.auto_catalog = auto_catalog
        self.prepare_for, self.provider_with_context = prepare_for, provider_with_context
        self.render_with_context, self.project_result = render_with_context, project_result
        self.replay_for = replay_for
        # The Onpu (音譜) of a saved work (music-core S4); None without it.
        self.onpu_for = onpu_for
        # What a redraw of a saved work takes, and its picture in three parts (/grab).
        self.saved_render_input_for = saved_render_input_for
        self.saved_layers_for = saved_layers_for
        # The host manifest the effects were built from. Routes that render a
        # saved work read its render section here; they used to reach through
        # `config_for.__self__` (11-28 review F, S3-27).
        self.manifest = manifest
        self.provider_observations = provider_observations
        self.reading_config_for = reading_config_for
        self.image_provider_with_context = image_provider_with_context
        self.image_review_options = image_review_options
        from .pipeline_images import PendingImages
        self._images = PendingImages(max_retained_runs)
        self._runs: OrderedDict[tuple[str, str], CandidateExecution] = OrderedDict()
        # One entry per perform call. An idle run can leave _runs while it
        # waits, and a later command may then see another copy of that run.
        self._performing: dict[tuple[str, str], list[CandidateExecution]] = {}
        self._jobs: dict[tuple[str, str], Future] = {}
        # Runs asked to work while their job was still finishing; the job's
        # done callback schedules them again (see _schedule).
        self._rerun: set[tuple[str, str]] = set()
        self._closed = False
        self._starting = 0
        # Batch lines whose lease was checked and that are still preparing
        # outside the lock, keyed by (owner, batch_run_id).
        self._starting_batches: Counter[tuple[str, str]] = Counter()
        self._lock = threading.RLock()
        self._pool = ThreadPoolExecutor(max_workers=max_workers, thread_name_prefix="inku-pipeline")

    def close(self) -> None:
        from .chatgpt_runtime import stop
        with self._lock:
            # No finishing job schedules its run again after this.
            self._closed = True
            self._rerun.clear()
        stop()
        with self._lock:
            runs = list(self._runs.values())
            jobs = list(self._jobs.values())
        def cancel_run(run):
            try:
                if run.view()["busy"]:
                    run.command({"tag": "cancel"})
            except Exception:
                _logger.exception("pipeline_shutdown_cancel_failed")
        deadline = time.monotonic() + 5.0
        cancel_threads = [threading.Thread(target=cancel_run, args=(run,), daemon=True) for run in runs]
        for thread in cancel_threads:
            thread.start()
        self._pool.shutdown(wait=False, cancel_futures=True)
        wait(jobs, timeout=max(0, deadline - time.monotonic()))
        for thread in cancel_threads:
            thread.join(timeout=max(0, deadline - time.monotonic()))
        self._images.clear()
        for run in runs:
            run.image_data.clear()

    def activity(self, owner: str | None) -> list[dict]:
        """Observe this process's live work without acquiring a rendering run's lock."""
        with self._lock:
            entries = dict(self._runs)
            performing = set(self._performing)
            for key, calls in self._performing.items():
                entries[key] = next((call for call in calls if call._render_in_flight), calls[0])
            jobs = dict(self._jobs)
        active = []
        for (run_owner, execution_id), run in entries.items():
            if owner is not None and run_owner != owner:
                continue
            job = jobs.get((run_owner, execution_id))
            rendering = run._render_in_flight
            waiting = (run_owner, execution_id) in performing
            if not rendering and not waiting and (job is None or job.done()):
                continue
            state = run._snapshot or {}
            options = run.context.get("host_options") or {}
            action = state.get("action") or {}
            active.append({
                "execution_id": execution_id, "variation_id": state.get("variation_id"),
                "state": "rendering" if rendering else "waiting" if waiting else "running" if job.running() else "queued",
                "action": "render" if rendering or waiting else action.get("tag"),
                "batch_run_id": options.get("batch_run_id"),
                "batch_line_number": options.get("batch_line_number"),
            })
        return active

    def active_batch_ids(self, owner: str | None) -> set[str]:
        """Batch IDs with a line running in this process or still starting."""
        with self._lock:
            starting = {run_id for (run_owner, run_id) in self._starting_batches if owner is None or run_owner == owner}
        return starting | {item["batch_run_id"] for item in self.activity(owner) if item.get("batch_run_id")}

    @contextmanager
    def batch_line_start(self, owner: str, run_id: str, lease: str):
        """Check a batch line's lease and keep the line visible while it starts.

        The lease check and the mark are one step under the lock, so a resume
        (``POST /api/pipeline/batches``) either refuses this line's lease first
        or sees the line as active. The start itself, which can wait seconds for
        the provider's model check, runs outside the lock.
        """
        from .persistence.batch_runs import BatchRuns
        key = (owner, run_id)
        with self._lock:
            BatchRuns(self.store.engine).require(owner, run_id, lease)
            self._starting_batches[key] += 1
        try:
            yield
        finally:
            with self._lock:
                self._starting_batches[key] -= 1
                if self._starting_batches[key] <= 0:
                    del self._starting_batches[key]

    def _host(self, owner: str, config: dict, context: dict) -> CandidateExecution:
        def provider(action):
            next_step = run._projection()["next"]
            if next_step["kind"] == "draw_image_review":
                return self._image_review(run, action)
            if next_step["kind"] != "send":
                return None
            references = next_step["required_image_sha256"]
            if references:
                try:
                    images = [run.image_data[digest] for digest in references]
                except KeyError:
                    self._stop_missing_image(run)
                    return None
                if self.image_provider_with_context is not None:
                    return self.image_provider_with_context(owner, run.context, images)(action)
            transport = self.provider_with_context(owner, run.context) if self.provider_with_context else self.provider_for(owner)
            return transport(action)

        last_rendered = last_ranges = last_digest = None

        def save(previous, snapshot, host_context, rendered):
            nonlocal last_rendered, last_ranges, last_digest
            from . import db
            db.require_background_write()
            if rendered is None:
                host_context.pop("result", None)
                host_context.pop("render_digest", None)
            elif self.project_result is not None:
                ranges = {k: snapshot[k] for k in ("placement_record", "completion_ranges")
                          if snapshot.get(k) is not None}
                projection = {"rendered": rendered, **ranges} if ranges else rendered
                # A saved rendered object is reused unchanged; SVG replacement creates a new dict.
                if rendered is last_rendered and ranges == last_ranges and last_digest is not None:
                    digest = last_digest
                else:
                    digest = hashlib.sha256(json.dumps(projection, sort_keys=True).encode()).hexdigest()
                    last_rendered, last_ranges, last_digest = rendered, deepcopy(ranges), digest
                if digest != host_context.get("render_digest"):
                    if previous is not None:
                        # The work is saved before the snapshot: a run cancelled or
                        # drawn through another copy must not save one here.
                        saved = self.store.execution_sequence(owner, snapshot["execution_id"])
                        if saved != previous["sequence"]:
                            raise ExecutionSnapshotConflict(saved)
                    host_context["result"] = self.project_result(owner, snapshot, host_context, rendered)
                    host_context["render_digest"] = digest
            state_bytes = _OwnedExecutionState(snapshot, _context_without_result_svg(host_context, rendered), rendered)
            if previous is None:
                self.store.create_execution(owner, snapshot["execution_id"], snapshot["variation_id"], snapshot["sequence"], state_bytes)
            else:
                self.store.compare_and_set_execution(
                    owner, snapshot["execution_id"], expected_sequence=previous["sequence"],
                    next_sequence=snapshot["sequence"], state_bytes=state_bytes,
                )
        run = CandidateExecution(
            self.binding, self.store, owner_id=owner, config=config,
            provider=provider,
            allow_render=self.render_for is not None or self.render_with_context is not None,
            context=context, save_snapshot=save,
            on_render_refusal=lambda snapshot, detail: self.store.record_render_refusal(
                owner, snapshot["execution_id"], expected_sequence=snapshot["sequence"], detail=detail,
            ),
        )
        return run

    def prepare_image(self, owner: str, raw: bytes) -> dict:
        from .api_core.state import _render_capacity
        from .pipeline_images import prepare_image

        # Decoding a picture near Pillow's 89-megapixel ceiling took about 1 GB
        # (a 2 MB JPEG can be that large), and nothing counted the uploads
        # (11-28 review D7). They wait for one of the server's render slots, as
        # drawings do; the account's own turn is left out, so an upload does not
        # wait for that account's drawing.
        def prepare():
            with _render_capacity():
                return prepare_image(self.binding, raw)

        return self._images.add(owner, _wait_for_render_capacity(prepare))

    def discard_variation(self, owner: str, variation_id: str, revision: str | None = None,
                          *, before_ms: int | None = None, backup_path: str | None = None) -> dict:
        from .chatgpt_runtime import retire_execution
        with self._lock:
            # A child may be starting before it enters _runs.
            if self._starting:
                return {"outcome": "kept", "reason": "busy"}
            matching = []
            for key, run in self._runs.items():
                if key[0] != owner:
                    continue
                # Read the state without the run's lock, as activity() does: a
                # run that is drawing holds it until the drawing ends, and this
                # loop holds the service lock everyone needs.
                if (run._snapshot or {}).get("variation_id") == variation_id:
                    job = self._jobs.get(key)
                    if run.busy or (job is not None and not job.done()):
                        return {"outcome": "kept", "reason": "busy"}
                    matching.append((key, run))
                elif run.context.get("parent") == {"kind": "variation", "id": variation_id}:
                    return {"outcome": "kept", "reason": "parent_of_running"}
            result = self.store.discard_unlinked_draft(owner, variation_id, revision=revision, before_ms=before_ms, backup_path=backup_path)
            if result["outcome"] == "discarded":
                for key, run in matching:
                    retire_execution(*key)
                    run.image_data.clear()
                    self._runs.pop(key, None)
                    self._jobs.pop(key, None)
                    self._rerun.discard(key)
            return result

    def variation_in_use(self, owner: str, variation_id: str, *, forks: bool = True) -> bool:
        """Whether a run that is going on needs the variation: its own, or a
        fork's that has not made its first commit, which names its parent.
        A fork needs the row only, not what is written in it: without `forks`
        this answers for the variation's own runs.

        Takes no lock: the caller holds the database's write lock, which a
        thread that holds the service lock may be waiting for.
        """
        # A run that is starting has a variation of its own, new, and may name any parent.
        if forks and self._starting:
            return True
        for key, run in list(self._runs.items()):
            if key[0] != owner:
                continue
            snapshot = run._snapshot or {}
            if snapshot.get("variation_id") == variation_id:
                job = self._jobs.get(key)
                try:
                    if (job is not None and not job.done()) or run.busy:
                        return True
                except CandidateHostError:
                    # A snapshot the core cannot read back never runs again.
                    continue
            elif (forks and run.context.get("parent") == {"kind": "variation", "id": variation_id}
                  and (snapshot.get("authority") or {}).get("revision", "0") == "0"):
                return True
        return False

    def discard_execution(self, owner: str, execution_id: str, revision: str | None = None) -> dict:
        record = self.store.read_execution(owner, execution_id)
        if record is None:
            return {"outcome": "absent"}
        return self.discard_variation(owner, record.variation_id, revision)

    @staticmethod
    def _stop_missing_image(run: CandidateExecution) -> None:
        run.command({"tag": "cancel"}, context_updates={"image_failure": {
            "code": "image_missing", "message": "The worker no longer has the image. Select it again.",
        }})
        run.image_data.clear()

    def _image_review(self, run: CandidateExecution, action: dict) -> dict:
        from .pipeline_images import review_drawing
        result = {"tag": "image_review_undrawn", "identity": action["identity"]}
        run.context.pop("image_review_skipped", None)
        if self.image_review_options is None:
            return result
        try:
            snapshot = run.snapshot()
            drawing = review_drawing(self.binding, snapshot, self.image_review_options(snapshot, run.context),
                                     owner=run.owner_id, capacity=self._job_capacity(run))
            if drawing is not None:
                reference, data_url = drawing
                run.image_data[reference["sha256"]] = data_url
                return {"tag": "image_review_drawn", "identity": action["identity"], "drawing": reference}
        except RenderWaitStopped:
            return result
        except HTTPException as error:
            if error.status_code == 503 and detail_code(error.detail) == "render_capacity_full":
                run.context["image_review_skipped"] = "render_capacity"
            _logger.warning("pipeline_image_review_undrawn execution_id=%s", run.view()["execution_id"])
        except Exception:
            # Neither an SVG nor an input image can enter this diagnostic.
            _logger.warning("pipeline_image_review_undrawn execution_id=%s", run.view()["execution_id"])
        return result

    @staticmethod
    def _job_capacity(run: CandidateExecution):
        from .api_core.state import _finished_run_capacity
        from .chatgpt_runtime import execution_cancel
        return _finished_run_capacity(run.owner_id, execution_cancel(run.owner_id, run.view()["execution_id"]).is_set)

    def start(self, owner: str, kind: str, text: str, *, parent: dict | None = None, source_work: dict | None = None,
              canvas_format_id: str | None = None, canvas_aspect: str | None = None,
              options: dict | None = None, prepared: tuple[dict, dict] | None = None,
              allow_placement: bool = True, reposition: list[int] | None = None,
              recomposed_record: dict | None = None,
              image_id: str | None = None, batch_lease: str | None = None) -> dict:
        """Start from a description, direct DDL or transient image."""
        draft = None
        if kind == "direct_ddl" and options and "placement_draft" in options:
            options = dict(options)
            draft = self._draft(owner, options.pop("placement_draft"))
        if source_work and source_work.get("plugin_context_bytes"):
            from .saved_work import saved_work
            derivation = (options or {}).get("derivation_kind") or ("description_edit" if kind == "description" else "ddl_edit")
            inherited = saved_work({"action": "read", "bytes": source_work["plugin_context_bytes"].decode("utf-8"),
                                    "derivation_kind": derivation, "history": source_work.get("metadata") or {}})
            if inherited.get("outcome") != "ok":
                raise CandidateHostError("linked_history_context_unavailable")
            facts = inherited["inherit"]
            source_work = dict(source_work)
            source_work["core_inherit"] = facts
            metadata = dict(source_work.get("metadata") or {})
            for key in facts:
                if key not in {"config", "render", "render_options", "draw_options", "placement_record", "completion_ranges", "laws_layers", "laws_basis"}:
                    metadata[key] = facts[key]
            source_work["metadata"] = metadata
            for key in ("placement_record", "completion_ranges", "laws_layers", "laws_basis", "description_ddl", "image_ddl", "image_provenance"):
                source_work.pop(key, None)
                if facts.get(key) is not None:
                    source_work[key] = facts[key]
            source_work["saved_config"] = facts["config"]
        if recomposed_record is not None:
            source_work = {**(source_work or {}), "placement_record": recomposed_record}
        description = text if kind == "description" else (source_work or {}).get("description", "")
        drawn = "" if kind == "image" else (_drawn_description(text) if kind == "description" else text)
        context = {"description": description, "committed_description": description, "parent": parent, "derivation_kind": "new"}
        if source_work and source_work.get("core_inherit") is not None:
            context["core_inherit"] = {"title": source_work["core_inherit"].get("title")}
        if batch_lease is not None:
            context["batch_lease"] = batch_lease
        if kind == "image":
            if parent is not None or source_work is not None or not image_id:
                raise CandidateHostError("invalid_image_start")
            context["image_provenance"] = text
        elif source_work and kind != "description":
            metadata = source_work.get("metadata", {})
            for name in ("image_provenance", "image_ddl", "description_ddl"):
                value = source_work.get(name, metadata.get(name))
                if value is not None:
                    context[name] = deepcopy(value)
        if parent:
            if parent["kind"] == "legacy_history":
                context.update(parent_legacy_history_id=parent["id"], derivation_kind="legacy_description_fork" if kind == "description" else "legacy_ddl_fork")
            else:
                context.update(
                    parent_variation_id=parent["id"],
                    derivation_kind=(
                        "description_fork"
                        if kind == "description"
                        else "variation_ddl_fork"
                    ),
                )
        with self._lock:
            self._reserve_run()
            self._starting += 1
        reserved = True
        try:
            image = self._images.get(owner, image_id) if kind == "image" else None
            if prepared is not None:
                config, resolved_context = prepared
                context.update(resolved_context)
            elif self.prepare_for:
                config, resolved_context = self.prepare_for(owner, kind, drawn, options or {}, source_work)
                context.update(resolved_context)
            else:
                config = self.config_for(owner, source_work)
            context.update(_unsaved_source_facts(owner, source_work))
            # New executions know they have not sent yet. Restored executions
            # do not pass through start, so an old missing record stays unknown.
            context.setdefault("provider_usage", {})
            if canvas_format_id is not None and canvas_aspect is not None and canvas_format_id != canvas_aspect:
                raise CandidateHostError("canvas_alias_conflict")
            selected = canvas_format_id if canvas_format_id is not None else canvas_aspect
            if selected == "image" and image is not None:
                selected = image.nearest_format_id
            if selected is not None:
                config = select_canvas(config, self.binding.canvas_registry, selected)
            if reposition is not None:
                config = {**config, "reposition": reposition}
                settings = context["host_options"]
                settings["derivation_metadata"]["model_after"] = settings.get("stage1_model")
            run = self._host(owner, config, context)
            if image is not None:
                from .pipeline_images import image_data_url
                run.image_data[image.reference["sha256"]] = image_data_url(image.jpeg, "image/jpeg")
                authoring = {"tag": "image", "image": image.authoring_input(),
                             "auto_catalog": context.get("auto_catalog", False)}
            elif kind == "description":
                authoring = {"tag": "description", "description": drawn, "auto_catalog": context.get("auto_catalog", self.auto_catalog),
                             **_route_fields(context, text)}
            else:
                authoring = {
                    "tag": "direct_ddl", "source": text,
                    "allow_placement": allow_placement and (options or {}).get(
                        "derivation_kind", "ddl_edit"
                    ) in {"new", "ddl_edit", "placement_change"},
                }
                if source_work and source_work.get("history_id") and hasattr(self.store, "migration_placement"):
                    history_id = source_work["history_id"]
                    migration = self.store.migration_placement(owner, history_id)
                    if migration:
                        run.context["migration_parent"] = history_id
                        authoring["migration_placement"] = migration
                if parent is None and source_work is None:
                    # A new work's DDL declares the paper it is drawn on; a
                    # DDL from a saved work is drawn as written (DDL 26).
                    authoring["declare_canvas"] = True
            for record in ("placement_record", "completion_ranges", "laws_layers", "laws_basis"):
                if kind != "description" and source_work and source_work.get(record) is not None:
                    authoring[record] = deepcopy(source_work[record])
            if draft is not None:
                authoring["placement_record"] = draft
            placement = authoring.get("placement_record")
            if (isinstance(placement, dict) and placement.get("schema") == "inku.placement-record.v1"
                    and isinstance(placement.get("placements"), list)):
                authoring.pop("completion_ranges", None)
            sketch = context.get("sketch_request") or {"mode": "off"}
            if kind == "description" and sketch["mode"] != "off":
                authoring["sketch"] = sketch
            # Only a new work from a description is named; a child takes its
            # parent's title when it is saved (2026-11-28).
            if (kind == "description" and parent is None and source_work is None
                    and not (options or {}).get("lineage_parent_node_id") and (options or {}).get("auto_title") is True):
                authoring["auto_title"] = True
            run.start_new(authoring)
            if image is not None:
                self._images.consume(owner, image_id)
            run.context["execution_id"] = run.view()["execution_id"]
            key = (owner, run.view()["execution_id"])
            with self._lock:
                self._starting -= 1
                reserved = False
                self._runs[key] = run
                wanted = self._put_to_work(key, run)
            if not wanted:
                self._cancel_signed_out(key, run)
        finally:
            if reserved:
                with self._lock:
                    self._starting -= 1
        return run.view()

    def author_ddl(self, owner: str, execution_id: str, body: AuthorDdlBody) -> dict:
        run = self.execution(owner, execution_id)
        previous = run.view()
        persisted = self.store.read(owner, previous["variation_id"])
        if (
            previous["authority"]["revision"] != body.expected_revision
            or persisted is None
            or persisted["authority"]["revision"] != body.expected_revision
        ):
            raise CandidateHostError("authority_conflict")
        if previous["busy"]:
            raise CandidateHostError("stale_result")
        context = deepcopy(run.context)
        source_work = {
            **previous,
            "saved_config": deepcopy(run.config),
            "plugin_snapshot_bytes": json.dumps({"snapshot": run.snapshot(), "context": context}, ensure_ascii=False).encode(),
            "host_options": context.get("host_options", {}),
            "macro_catalog": context.get("macro_catalog", {}),
        }
        edit_options = dict(body.options)
        draft = edit_options.pop("placement_draft", None)
        if self.prepare_for is None:
            if edit_options:
                raise CandidateHostError("unsupported_authoring_options")
            prepared = (run.config, {"host_options": source_work["host_options"]})
        else:
            prepared = self.prepare_for(owner, "direct_ddl", body.source, edit_options, source_work)
        config, resolved = prepared
        selected_options = resolved.get("host_options", {})
        old_options = source_work["host_options"]
        old_source = previous["document"]["source"] if previous["document"] is not None else None
        if draft is None and _edit_decision(run.config, config, old_options, selected_options, old_source, body.source) == "commit":
            self._command_for_request((owner, execution_id), run, {
                "tag": "commit_user_ddl", "expected_revision": body.expected_revision,
                "source": body.source,
            }, {"host_options": selected_options})
            return run.view()
        # A changed performance configuration is a new edition, just like a
        # DDL fork from saved history. The original source and authority stay
        # intact; the new direct-DDL variation starts with DDL authority.
        if run.snapshot().get("placement_record") is not None:
            source_work["placement_record"] = run.snapshot()["placement_record"]
        if run.snapshot().get("completion_ranges") is not None:
            source_work["completion_ranges"] = run.snapshot()["completion_ranges"]
        if run.snapshot().get("laws_layers") is not None:
            source_work["laws_layers"] = run.snapshot()["laws_layers"]
        if run.snapshot().get("laws_basis") is not None:
            source_work["laws_basis"] = run.snapshot()["laws_basis"]
        return self.start(
            owner, "direct_ddl", body.source,
            parent={"kind": "variation", "id": previous["variation_id"]},
            source_work=source_work, prepared=prepared, options={"placement_draft": draft} if draft else None,
        )

    def _reserve_run(self) -> None:
        if len(self._runs) + self._starting < self.max_retained_runs:
            return
        for key, run in list(self._runs.items()):
            job = self._jobs.get(key)
            finished = job is None or job.done()
            broken = False
            try:
                idle = not run.busy and not getattr(run, "pending_host_failure", False)
            except CandidateHostError:
                # A snapshot the core cannot read back never becomes idle by itself, so
                # it would hold its slot until the process restarts. Its job, if one is
                # still running, ends at its next read of the same snapshot; only a
                # finished job is retired, so a thread never loses a run it is using.
                idle = broken = True
            if idle and finished:
                if broken:
                    _logger.warning("pipeline_run_retired_unreadable execution_id=%s", key[1])
                from .chatgpt_runtime import retire_execution
                retire_execution(*key)
                run.image_data.clear()
                del self._runs[key]
                self._jobs.pop(key, None)
                self._rerun.discard(key)
                return
        from .api_core.state import _increment_stage_stat

        _increment_stage_stat("rejected")
        _logger.warning("pipeline_capacity_reached retained=%d starting=%d max=%d",
                        len(self._runs), self._starting, self.max_retained_runs)
        raise HTTPException(429, {"code": "pipeline_capacity_reached", "message": "All authoring workers are busy."})

    def _put_to_work(self, key: tuple[str, str], run: CandidateExecution) -> bool:
        """Schedule the run for the login that asked, with the lock held.

        False when that login has signed out since its request came in: nothing
        is scheduled, and the caller cancels the run once it lets the lock go.
        """
        run.login = request_login.current()
        if request_login.signed_out(run.login):
            return False
        # A sign-out from here on finds the run: stop_login needs the lock.
        self._schedule(key, run)
        return True

    def _command_for_request(self, key: tuple[str, str], run: CandidateExecution, payload: dict,
                             context_updates: dict | None) -> None:
        """Give the run an author action and put it to work for the login that asked."""
        login = request_login.current()
        if run.command(payload, context_updates=context_updates,
                       unwanted=lambda: request_login.signed_out(login)) is None:
            # Refused before it changed anything, as any request of that login is now.
            raise HTTPException(401, "invalid session")
        with self._lock:
            wanted = self._put_to_work(key, run)
        # A run the action left waiting for its author has nothing to stop.
        if not wanted and run.busy:
            self._cancel_signed_out(key, run)

    def stop_login(self, login: str) -> None:
        """Cancel the runs still working for a login that has signed out, without waiting for them.

        Call it after `request_login.sign_out`: a run is then either here to be
        found, or sees the sign-out when it is put to work. A run waiting for
        its author does nothing by itself and is left as it is.
        """
        stopping = []
        with self._lock:
            for key, run in self._runs.items():
                if run.login != login:
                    continue
                try:
                    if not run.busy:
                        continue
                except Exception:
                    # A run that cannot be read back is stopped all the same,
                    # and must not keep the others from being stopped.
                    _logger.exception("pipeline_sign_out_unreadable execution_id=%s", key[1])
                self._forget_work(key)
                stopping.append((key, run))
        # A drawing holds its run's lock until it ends, so each run is
        # cancelled on a thread of its own and no one waits here.
        for key, run in stopping:
            try:
                threading.Thread(target=self._cancel_signed_out, args=(key, run),
                                 name="inku-sign-out", daemon=True).start()
            except RuntimeError:
                # No thread to be had: the run's own job reads the cancel event.
                _logger.exception("pipeline_sign_out_cancel_failed execution_id=%s", key[1])

    def _forget_work(self, key: tuple[str, str]) -> None:
        """Set the run's cancel event, which ends its send and lets no other begin."""
        from .chatgpt_runtime import cancel_execution
        # Forget a pending resume before the cancel event is set, so a
        # resumed job cannot replace the event this cancel sets.
        with self._lock:
            self._rerun.discard(key)
        cancel_execution(*key)

    def _cancel_signed_out(self, key: tuple[str, str], run: CandidateExecution) -> None:
        if not request_login.signed_out(run.login):
            # Another login has put the run to work since; it is theirs now.
            return
        self._forget_work(key)
        try:
            run.cancel_if_busy()
            # A run stopped before its job began has no job to let go of the picture.
            if not run.busy:
                run.image_data.clear()
        except Exception:
            _logger.exception("pipeline_sign_out_cancel_failed execution_id=%s", key[1])

    def _schedule(self, key, run) -> None:
        if request_login.signed_out(run.login):
            # Its login has signed out: the run is being cancelled, and a new
            # job would begin with a cancel event nobody has set.
            self._rerun.discard(key)
            return
        current = self._jobs.get(key)
        if current is not None and not current.done():
            # The job may already have read the run as idle and be returning,
            # so work asked for now would wait for nobody (12-11 review 1).
            # Remember it; _resume schedules again once the job is done. A run
            # that is not busy (cancelled, failed, or stopped after a send was
            # interrupted) forgets the request, so a stop always wins.
            if run.busy:
                self._rerun.add(key)
            else:
                self._rerun.discard(key)
            return
        self._rerun.discard(key)
        if run.busy:
            from .chatgpt_runtime import begin_execution
            begin_execution(*key, chatgpt=bool(run.context.get("host_options", {}).get("chatgpt_profile")))
            job = self._pool.submit(self._drain, run)
            job.add_done_callback(lambda done, key=key: self._log_job_failure(key, done))
            self._jobs[key] = job
            job.add_done_callback(lambda done, key=key: self._resume(key, done))

    def _resume(self, key: tuple[str, str], job: Future) -> None:
        """Run a job's done callback: start the work asked for while it finished."""
        with self._lock:
            if self._jobs.get(key) is not job or key not in self._rerun:
                return
            self._rerun.discard(key)
            run = self._runs.get(key)
            # A failed job is reported to the client as it was before; after
            # close() nothing starts. _schedule reads run.busy, never
            # run.view(): a drawing holds the run's lock.
            if self._closed or run is None or job.cancelled() or job.exception() is not None:
                return
            try:
                self._schedule(key, run)
            except RuntimeError:
                # The pool shut down (interpreter exit) after the check above.
                _logger.warning("pipeline_resume_after_shutdown execution_id=%s", key[1])
            except CandidateHostError:
                # run.busy cannot read the snapshot back; _reserve_run retires
                # such a run, and a callback has no client to answer.
                _logger.warning("pipeline_resume_unreadable execution_id=%s", key[1])

    @staticmethod
    def _log_job_failure(key: tuple[str, str], job: Future) -> None:
        # A failed job answers the client 503 "could not finish" and nothing
        # else; without this line the exception that stopped it was lost.
        error = None if job.cancelled() else job.exception()
        if error is not None:
            _logger.error("pipeline_job_failed execution_id=%s", key[1], exc_info=error)

    def _render_payload(
        self, run: CandidateExecution, command: dict
    ) -> dict | None:
        if self.render_with_context is not None:
            return {
                "tag": "render",
                **self.render_with_context(
                    run.snapshot(), run.context, command
                ),
            }
        if self.render_for is not None and set(command) == {"tag"}:
            return {"tag": "render", **self.render_for(run.snapshot())}
        return None

    def _drain(self, run: CandidateExecution) -> None:
        try:
            self._drain_steps(run)
        except Exception as error:
            _logger.exception("pipeline_job_failed execution_id=%s", run.view()["execution_id"])
            detail = error.detail if isinstance(error, HTTPException) else None
            if isinstance(detail, dict) and detail.get("reason") == "svg_output_too_large":
                return
            code = detail.get("code") if isinstance(detail, dict) else getattr(error, "code", None)
            if not isinstance(code, str) or not code:
                code = str(error) if isinstance(error, CandidateHostError) else "pipeline_effect_failed"
            if code in {"database_restoring", "database_write_locked"}:
                run.fail_without_persist(code)
            else:
                run.command({"tag": "cancel"}, context_updates={"host_failure": code})
        finally:
            # An unsuccessful host job is not allowed to retain source pixels.
            if not run.view()["busy"] or run.context.get("image_provenance") is not None:
                run.image_data.clear()

    def _drain_steps(self, run: CandidateExecution) -> None:
        # This is a host work cap, never a replacement retry policy.
        for _ in range(self.max_effect_steps):
            from . import db
            db.require_background_write()
            view = run.view()
            next_step = view["next"]
            if next_step["kind"] == "cancel_interrupted_send":
                return
            if not view["busy"]:
                run.image_data.clear()
                return
            if next_step.get("missing_image_sha256"):
                self._stop_missing_image(run)
                return
            if next_step["kind"] == "host_facts_required":
                raise CandidateHostError("pipeline_host_facts_required")
            if next_step["kind"] not in {"send", "draw_image_review", "commit", "render"}:
                run.image_data.clear()
                return
            if next_step["kind"] == "render":
                payload = self._render_payload(run, {"tag": "perform"})
                if payload is not None:
                    # Persist the acknowledged source's safe performance before
                    # bounded provider I/O can fail or produce a declined patch.
                    try:
                        run.command(payload, capacity=self._job_capacity(run))
                    except RenderWaitStopped:
                        run.cancel_if_busy()
                        return
                else:
                    raise CandidateHostError("pipeline_render_unavailable")
                continue
            run.run_effect()
            from .chatgpt_runtime import execution_cancel
            if execution_cancel(run.owner_id, view["execution_id"]).is_set():
                run.cancel_if_busy()
                return
        if run.view()["busy"]:
            raise CandidateHostError("pipeline_effect_limit")
        run.image_data.clear()

    def execution(self, owner: str, execution_id: str) -> CandidateExecution:
        key = (owner, execution_id)
        with self._lock:
            run = self._runs.get(key)
            if run is not None:
                self._runs.move_to_end(key)
        if run is not None:
            reconcile = getattr(run, "reconcile_host_failure", None)
            if reconcile is not None:
                reconcile()
            return run
        record = self.store.read_execution(owner, execution_id)
        if record is None:
            raise HTTPException(404, "variation_not_found")
        saved = json.loads(record.state_bytes)
        candidate = self._host(owner, saved["snapshot"]["config"], _context_with_result_svg(saved["context"], saved["rendered"]))
        candidate.restore(saved["snapshot"], rendered=saved["rendered"])
        candidate.context["execution_id"] = execution_id
        image_missing = bool(candidate.view()["next"].get("missing_image_sha256"))
        with self._lock:
            run = self._runs.get(key)
            if run is not None:
                self._runs.move_to_end(key)
                return run
            # A discard can commit while the saved snapshot is being
            # restored outside the lock. Do not put it back into memory.
            if self.store.read_execution(owner, execution_id) is None:
                raise HTTPException(404, "variation_not_found")
            self._reserve_run()
            self._runs[key] = candidate
            if image_missing:
                wanted = not request_login.signed_out(request_login.current())
            else:
                wanted = self._put_to_work(key, candidate)
            if not wanted:
                # The login signed out while it read the run, which it did not
                # start: leave the run as it was saved, for its next reader.
                del self._runs[key]
                raise HTTPException(401, "invalid session")
        if image_missing:
            self._stop_missing_image(candidate)
        return candidate

    @staticmethod
    def _draft(owner: str, token: str) -> dict:
        import hmac
        from .secrets import sign_placement

        if isinstance(token, str) and len(token) <= 4_000_000:
            signature, _, body = token.partition(".")
            if hmac.compare_digest(signature.encode(), sign_placement(owner, body).encode()):
                return json.loads(body)
        raise HTTPException(409, "invalid_placement_draft")

    def placement(self, owner: str, body: PlacementStatesBody) -> dict:
        """Use the caller's saved inputs without starting, resuming or saving a run."""
        request = {"source": body.source}
        keys = ("placement_record", "completion_ranges", "description_ddl", "laws_basis")
        migration_parent = body.history_id
        if body.history_id is not None:
            linked = self.store.read_linked_history(owner, body.history_id)
            if linked is not None:
                request["config"] = linked.saved_config
                request.update({key: getattr(linked, key) for key in keys})
            elif self.store.read_legacy_history(owner, body.history_id) is None:
                raise HTTPException(404, "history_not_found")
        elif body.execution_id is not None:
            with self._lock:
                run = self._runs.get((owner, body.execution_id))
            if run is None:
                saved = self.store.read_execution(owner, body.execution_id)
                if saved is None:
                    raise HTTPException(404, "variation_not_found")
                wrapper = json.loads(saved.state_bytes)
                snapshot = wrapper["snapshot"]
                migration_parent = wrapper.get("context", {}).get("migration_parent")
            else:
                snapshot = run.snapshot()
                migration_parent = run.context.get("migration_parent")
            request.update({key: snapshot.get(key) for key in ("config", "migration_placement", *keys)})
        if migration_parent and hasattr(self.store, "migration_placement"):
            marker = self.store.migration_placement(owner, migration_parent)
            if marker is not None:
                request["migration_placement"] = marker
        if not request.get("config") and not isinstance(body, PlacementRewriteBody):
            # New instructions have no saved config. Probe allowed shapes with
            # the same language and plugin catalog as a new direct DDL run.
            from .api_core.common import _resolve_instruction_lang
            from .macro_catalog import work_plugin_context

            language = _resolve_instruction_lang(body.source, "auto")
            config = self.config_for(owner, None)
            if config:
                config = {**config, "language": language}
                catalog = work_plugin_context(work_kind="new", language=language, config=config)
                config.update(definitions=catalog["definitions"], macro_summaries=catalog["summaries"],
                              compiler=catalog["compiler"])
                request["config"] = config
        if body.placement_draft is not None:
            request["placement_record"] = self._draft(owner, body.placement_draft)
        rewrite = isinstance(body, PlacementRewriteBody)
        if rewrite:
            if body.operation != "refit" and body.index is None:
                raise HTTPException(422, "invalid_placement_index")
            request.update(operation=body.operation, index=body.index, numbers=body.numbers, drag=body.drag)
            if body.opened_source is not None:
                if body.operation != "move":
                    raise HTTPException(422, "invalid_request")
                request["opened_source"] = body.opened_source
        call = getattr(self.binding, "placement_rewrite" if rewrite else "placement_states", None)
        if call is None:
            raise HTTPException(503, "binding_placement_unavailable")
        result = json.loads(call(json.dumps(request, ensure_ascii=False, allow_nan=False).encode()))
        if rewrite and result.get("placement_record") is not None:
            from .secrets import sign_placement
            record = json.dumps(result["placement_record"], ensure_ascii=False, separators=(",", ":"))
            result["placement_draft"] = sign_placement(owner, record) + "." + record
        return result

    def plugin_calls(self, owner: str, body: PluginCallsBody) -> dict:
        """Inspect a buffer with its work's catalog, without starting an execution."""
        from .api_core.common import _resolve_instruction_lang
        from .macro_catalog import work_plugin_context

        native = getattr(self.binding, "plugin_calls", None)
        if native is None:
            raise HTTPException(503, "binding_plugin_calls_unavailable")
        kind, stored = "new", None
        if body.history_id:
            linked = self.store.read_linked_history(owner, body.history_id)
            if linked is None:
                legacy = self.store.read_legacy_history(owner, body.history_id)
                if legacy is None:
                    raise HTTPException(404, "history_not_found")
                kind, stored = "legacy", json.dumps(asdict(legacy), ensure_ascii=False).encode()
            else:
                kind, stored = "saved", linked.usable_context_bytes
        elif body.execution_id:
            with self._lock:
                run = self._runs.get((owner, body.execution_id))
            if run is not None:
                stored = json.dumps({"snapshot": run.snapshot(), "context": run.context}, ensure_ascii=False, allow_nan=False).encode()
            else:
                saved = self.store.read_execution(owner, body.execution_id)
                if saved is None:
                    raise HTTPException(404, "variation_not_found")
                stored = saved.state_bytes
            kind = "execution"
        language = body.language or _resolve_instruction_lang(body.source, "auto")
        current = self.config_for(owner, None)
        context = work_plugin_context(work_kind=kind, language=language, config=current, stored_bytes=stored)
        from urllib.parse import urlencode
        pictures = {name: "/api/saijiki/plugin-preview?" + urlencode({"name": name, "scale": "1"})
                    for name, allowed in context["pictures_allowed"].items() if allowed}
        request = {"source": body.source, "language": language, "definitions": context["definitions"],
                   "summaries": context["summaries"], "pictures": pictures, "locks": context["locks"],
                   "compiler": context["compiler"], "enabled": context["enabled"],
                   "disabled": context["disabled"], "plugin_names": context["plugin_names"]}
        result = json.loads(native(json.dumps(request, ensure_ascii=False, allow_nan=False).encode()))
        if result.get("error"):
            raise HTTPException(422, result["error"])
        return result

    def retouch_config(self, owner: str, history_id: str, source: str) -> dict | None:
        """The config a saved work's instructions are read with for a touch change.

        A work the shared pipeline drew reads with its saved config; an older work
        with the config a drawing of it would take. ``None`` when no config can be made.
        """
        linked = self.store.read_linked_history(owner, history_id, include_svg=False)
        if linked is not None:
            return linked.saved_config
        work = self.store.read_legacy_history(owner, history_id, include_svg=False)
        if work is None:
            raise HTTPException(404, "history_not_found")
        if self.reading_config_for is None:
            return None
        return self.reading_config_for(owner, source, asdict(work))

    def provider_capture_status(self, owner: str, execution_id: str) -> dict:
        """Read saved state only; transcript inspection must not resume work."""
        record = self.store.read_execution(owner, execution_id)
        if record is None:
            raise HTTPException(404, "variation_not_found")
        saved = json.loads(record.state_bytes)
        context = saved.get("context", {})
        requested = bool(context.get("host_options", {}).get("developer_capture_provider_io"))
        observations = self.provider_observations(owner, execution_id) if requested and self.provider_observations else []
        by_action = {row["action_id"]: row for row in observations}
        for send in context.get("provider_sends", []):
            if "diagnostic" not in send:
                continue
            action_id = send["action_id"]
            row = by_action.get(action_id)
            if row is None:
                row = {"execution_id": execution_id, "action_id": action_id, "action_tag": send["action"],
                       "provider_id": "chatgpt", "stage": send["stage"], "attempt": send["attempt"],
                       "outcome": "completed", "failure": send["failure"], "elapsed_ms": send["elapsed_ms"],
                       "http_status": send["diagnostic"].get("status"), "capture_complete": False}
                observations.append(row)
            row["diagnostic"] = send["diagnostic"]
        return {"capture_enabled": requested, "observations": observations}

    def system_prompts(self, owner: str, variation_id: str) -> dict:
        """The system prompts this variation actually sent: the sketch, Stage 1,
        the composition reading, the laws stage, the color stage and Stage 2,
        with what the sketch, the reading, the laws stage and the color stage
        were given.

        Read from saved state only. `recorded` is false for an execution saved
        before the record existed, `stages` names the stages it kept, and a kept
        stage that never called a model is null.
        """
        from .pipeline_product import system_prompts_view

        record = self.store.read_latest_execution_for_variation(owner, variation_id)
        if record is None:
            raise HTTPException(404, "variation_not_found")
        return system_prompts_view(json.loads(record.state_bytes).get("context", {}))

    def get(self, owner: str, variation_id: str) -> dict:
        execution_id = self.store.read_latest_execution_id(owner, variation_id)
        if execution_id is None:
            raise HTTPException(404, "variation_not_found")
        key = (owner, execution_id)
        with self._lock:
            run = self._runs.get(key)
            if run is not None:
                self._runs.move_to_end(key)
        if run is None:
            record = self.store.read_execution(owner, execution_id)
            if record is None:
                raise HTTPException(404, "variation_not_found")
            with self._lock:
                run = self._runs.get((owner, execution_id))
            if run is None:
                saved = json.loads(record.state_bytes)
                if saved["snapshot"].get("action") is not None:
                    run = self.execution(owner, execution_id)
                else:
                    run = self._host(owner, saved["snapshot"]["config"], _context_with_result_svg(saved["context"], saved["rendered"]))
                    run.restore(saved["snapshot"], rendered=saved["rendered"])
        reconcile = getattr(run, "reconcile_host_failure", None)
        if reconcile is not None:
            reconcile()
        if run.context.get("svg_refusal") is not None:
            raise HTTPException(422, run.context["svg_refusal"])
        job = self._jobs.get((owner, execution_id))
        if job is not None and job.done() and job.exception() is not None:
            error = job.exception()
            if isinstance(error, HTTPException) and isinstance(error.detail, dict) and error.detail.get("code") == "svg_limit_binding_unavailable":
                raise error
            raise HTTPException(503, {"code": "pipeline_effect_failed", "message": "The authoring operation could not finish."})
        return run.view()

    def wait_for_change(self, owner: str, view: dict, timeout: float = 0.25) -> dict:
        with self._lock:
            run = self._runs.get((owner, view["execution_id"]))
        if run is None:
            return self.get(owner, view["variation_id"])
        run.wait_for_change(view.get("sequence"), timeout)
        return self.get(owner, view["variation_id"])

    def command(self, owner: str, execution_id: str, payload: dict, *,
                reader_left: Callable[[], bool] | None = None) -> dict:
        key = (owner, execution_id)
        if payload.get("tag") == "cancel":
            self._forget_work(key)
        run = self.execution(owner, execution_id)
        if payload.get("tag") != "perform":
            return self._command(key, run, payload)

        # A batch resume must see this line as active as soon as its lease
        # is accepted, even while the line waits for its turn.
        with self._lock:
            if lease := run.context.get("batch_lease"):
                from .persistence.batch_runs import BatchRuns
                BatchRuns(self.store.engine).require(owner, run.context["host_options"]["batch_run_id"], lease)
            self._performing.setdefault(key, []).append(run)
        try:
            return self._command(key, run, payload, reader_left)
        finally:
            with self._lock:
                calls = self._performing[key]
                calls.remove(run)
                if not calls:
                    del self._performing[key]

    def _command(self, key: tuple[str, str], run: CandidateExecution, payload: dict,
                 reader_left: Callable[[], bool] | None = None) -> dict:
        owner, execution_id = key
        if payload.get("tag") == "perform":
            sequence = run.snapshot()["sequence"]
            payload = self._render_payload(run, payload)
            if payload is None:
                raise HTTPException(422, "performance_unavailable")
        elif payload.get("tag") == "render":
            # A client cannot choose policy, canvas, catalog or palette through
            # the render command. The trusted host resolves these consistently.
            raise HTTPException(422, "unsupported_author_action")
        context_updates = None
        if payload.get("tag") == "generate_from_description":
            payload = {**payload, "auto_catalog": run.context.get("auto_catalog", self.auto_catalog)}
            written = payload["description"] if isinstance(payload.get("description"), str) else run.context.get("description", "")
            payload.update(_route_fields(run.context, written))
            if isinstance(payload.get("description"), str):
                context_updates = {"description": payload["description"]}
                payload["description"] = _drawn_description(payload["description"])
            sketch = run.context.get("sketch_request") or {"mode": "off"}
            if sketch["mode"] != "off":
                payload["sketch"] = sketch
        if payload.get("tag") == "cancel":
            run.command(payload)
        elif payload.get("tag") == "render":
            # The render is done, and saved, when the command returns. A login
            # that signs out while it waits for a render slot draws nothing.
            login = request_login.current()

            def unwanted() -> bool:
                # Signed out, or cancelled, edited or drawn by another request meanwhile.
                return request_login.signed_out(login) or run._snapshot["sequence"] != sequence

            from .api_core.state import _finished_run_capacity
            try:
                run.command(payload, unwanted=unwanted, capacity=_finished_run_capacity(
                    owner, lambda: unwanted() or (reader_left is not None and reader_left())))
            except RenderWaitStopped:
                pass
            except HTTPException as error:
                if error.status_code != 503 or detail_code(error.detail) != "render_capacity_full" or run.context.get("batch_lease"):
                    raise
                raise HTTPException(error.status_code, {
                    **error.detail, "pipeline_variation_id": run.snapshot()["variation_id"],
                    "pipeline_execution_id": execution_id}, headers=error.headers) from None
            if login == run.login and request_login.signed_out(login):
                self._cancel_signed_out(key, run)
        else:
            self._command_for_request(key, run, payload, context_updates)
            return run.view()
        with self._lock:
            self._schedule(key, run)
        return run.view()

    def legacy(self, owner: str, history_id: str) -> dict:
        link = self.store.history_link(owner, history_id)
        if link is not None:
            raise HTTPException(409, {"code": "managed_history", "message": "Open this work through its saved variation.", **link})
        work = self.store.read_legacy_history(owner, history_id)
        if work is None:
            raise HTTPException(404, "history_not_found")
        return legacy_source_work(self.store, owner, work)

    def fork_legacy(self, owner: str, history_id: str, kind: str, text: str, **choices) -> dict:
        work = self.legacy(owner, history_id)
        if kind == "description" and (_rewords(text, work["description"]) or _rereads(choices.get("options"))):
            _refuse_if_locked(history_id)
        return self.start(owner, kind, text, parent={"kind": "legacy_history", "id": history_id}, source_work=work, **choices)

    def ddl_export(self, owner: str, history_id: str) -> dict:
        """The work's visible DDL with the definitions in its saved locks."""
        from .api_core.common import _build_number
        from .ddl_export import build_ddl_export

        try:
            linked = self.store.read_linked_history(owner, history_id)
        except VariationAuthorityAdapterError:
            linked = None
        history = linked.history if linked is not None else self.store.read_legacy_history(owner, history_id)
        if history is None:
            raise HTTPException(404, "history_not_found")
        language = history.metadata.get("instruction_lang_resolved") or "ja"
        from .macro_catalog import work_plugin_context
        kind = "saved" if linked is not None else "legacy"
        stored = linked.usable_context_bytes if linked is not None else json.dumps(asdict(history), ensure_ascii=False).encode()
        context = work_plugin_context(work_kind=kind, language=str(language), config=self.config_for(owner, None),
                                      stored_bytes=stored)
        return build_ddl_export(
            history.source,
            context["language"],
            context["definitions"],
            context["summaries"],
            {"build_number": _build_number(), "render_engine_version": history.metadata.get("render_engine_version")},
            locks=context["locks"],
            ddl_source_origin=history.metadata.get("ddl_source_origin"),
        )

    def fork_description(self, owner: str, variation_id: str, body: ForkDescriptionBody) -> dict:
        previous = self.get(owner, variation_id)
        if previous["authority"]["revision"] != body.expected_revision:
            raise HTTPException(409, "authority_conflict")
        # A variation its DDL holds starts a new one from its description as it
        # stands; the words are changed afterwards, in the variation that follows them.
        # Once drawn, the saved work decides: a DDL drawn again unedited is held
        # only if its parent was (persistence/description_lock.py).
        if previous["authority"]["authority"] == "ddl_authoritative" and (
            _rewords(body.description, previous.get("description", "")) or _rereads(body.options)
        ):
            drawn = (previous.get("result") or {}).get("history_id")
            if drawn:
                _refuse_if_locked(drawn)
            else:
                raise HTTPException(409, DESCRIPTION_LOCKED)
        source_run = self.execution(owner, previous["execution_id"])
        source_work = {**previous, "saved_config": source_run.config,
                       "plugin_snapshot_bytes": json.dumps({"snapshot": source_run.snapshot(), "context": source_run.context}, ensure_ascii=False).encode(),
                       "host_options": source_run.context.get("host_options", {}),
                       "macro_catalog": source_run.context.get("macro_catalog", {})}
        saved_id = (previous.get("result") or {}).get("history_id")
        if saved_id:
            saved_history = self.store.read_legacy_history(owner, saved_id)
            if saved_history is not None:
                source_work["metadata"] = saved_history.metadata
        return self.start(owner, "description", body.description,
                          parent=self._fork_parent(owner, variation_id), source_work=source_work, options=body.options)

    def _fork_parent(self, owner: str, variation_id: str) -> dict | None:
        """The parent a description fork from `variation_id` names (2026-10-13).

        A variation stopped before its first save has no saved authority, so
        naming it failed the fork's own first save after its Stage 1 call. Its
        own parent stands in, and that one's, until a saved variation, a legacy
        history, or none."""
        parent: dict | None = {"kind": "variation", "id": variation_id}
        for _ in range(_UNSAVED_PARENT_STEPS):
            if parent is None or parent.get("kind") != "variation" or self.store.read(owner, parent["id"]) is not None:
                return parent
            record = self.store.read_latest_execution_for_variation(owner, parent["id"])
            if record is None:
                return None
            parent = json.loads(record.state_bytes).get("context", {}).get("parent")
        return None

    def fork_linked_history(
        self, owner: str, history_id: str, body: LinkedHistoryForkBody
    ) -> dict:
        try:
            linked = self.store.read_linked_history(owner, history_id)
        except VariationAuthorityAdapterError as error:
            raise CandidateHostError("linked_history_context_unavailable") from error
        if linked is None:
            raise HTTPException(404, "pipeline_history_not_found")
        source_work = linked_source_work(linked, "description_edit" if body.kind == "description" else "ddl_edit")
        if body.kind == "description" and (_rewords(body.text, source_work["description"]) or _rereads(body.options)):
            _refuse_if_locked(history_id)
        return self.start(
            owner,
            body.kind,
            body.text,
            parent={"kind": "variation", "id": linked.variation_id},
            source_work=source_work,
            options=body.options,
        )

    def save_composition_form(self, owner: str, execution_id: str, body: SaveCompositionFormBody) -> dict:
        """Save the already-rendered, owner-bound candidate, without rendering again."""
        from . import db
        from .persistence.schema import LineageNodeRow

        run = self.execution(owner, execution_id)
        with run._lock:
            snapshot = run.snapshot()
            settings = run.context.get("host_options") or {}
            with db.SessionLocal() as session:
                node = session.get(LineageNodeRow, body.lineage_parent_node_id)
                history_id = node.history_id if node is not None and node.user_id == owner else None
            parents = db.get_items(owner, [history_id]) if history_id else []
            link = self.store.history_link(owner, history_id) if history_id else None
            parent = run.context.get("parent") or {}
            parent_matches = bool(history_id and ((link and parent == {"kind": "variation", "id": link["variation_id"]})
                                  or (not link and parent == {"kind": "legacy_history", "id": history_id})))
            description = (parents[0].get("description_ddl") or {}) if parents else {}
            answer = (description.get("composition") or {}).get("answer") or {}
            request = {"action": "metadata", "derivation_kind": body.derivation_kind, "settings": settings,
                       "parent_answer": answer, "fork_kind": run.context.get("derivation_kind"),
                       "candidate": {"ready": not run.view()["busy"] and run._rendered is not None
                                      and self.project_result is not None,
                                      "history_found": bool(parents), "parent_matches": parent_matches,
                                      "description_locked": db.history_description_locked(history_id)
                                      if history_id else False,
                                      "requested_parent_node_id": body.lineage_parent_node_id}}
            native = importlib.import_module("inku_render")
            decision = json.loads(native.pipeline_composition_rules(json.dumps(request, ensure_ascii=False).encode("utf-8")))
            if decision.get("outcome") != "ok":
                reason = decision.get("reason")
                statuses = {"execution_already_saved": 409, "candidate_not_ready": 409, "invalid_candidate": 422,
                            "candidate_parent_mismatch": 422, "history_not_found": 404, "description_locked": 409}
                if reason not in statuses:
                    raise RuntimeError(f"composition rules core (metadata): {decision!r}")
                raise HTTPException(statuses[reason], DESCRIPTION_LOCKED if reason == "description_locked" else reason)
            metadata = decision["result"]["metadata"]
            context = deepcopy(run.context)
            context["host_options"] = {**settings, "save_history": True, "save_artifacts": True, "count_generation": False,
                                       "derivation_kind": body.derivation_kind, "derivation_metadata": metadata}
            try:
                result = self.project_result(owner, snapshot, context, run._rendered)
            except VariationAuthorityAdapterError as error:
                raise HTTPException(404, "variation_not_found") from error
        # The saved child as listings read it: one that keeps its parent's
        # composition shows it at once, as after a reload (step 3, 2026-11-13).
        saved_id = result.get("history_id") if isinstance(result, dict) else None
        saved = db.get_items(owner, [saved_id]) if saved_id else []
        if saved and saved[0].get("composition_inherited") is not None:
            result = {**result, "composition_inherited": saved[0]["composition_inherited"]}
        return result


def linked_source_work(linked, derivation_kind="ddl_edit") -> dict:
    """Ask core which records a child inherits from this saved work."""
    from .saved_work import saved_work
    history = asdict(linked.history)
    metadata = history.get("metadata") or {}
    answer = saved_work({"action": "read", "bytes": linked.usable_context_bytes.decode("utf-8"),
                         "derivation_kind": derivation_kind, "history": metadata})
    if answer.get("outcome") != "ok":
        raise CandidateHostError("linked_history_context_unavailable")
    inherit = answer["inherit"]
    return {
        **history, "saved_config": inherit["config"],
        "plugin_context_bytes": linked.usable_context_bytes,
        "host_options": linked.host_options, "macro_catalog": linked.macro_catalog,
        **{key: inherit[key] for key in ("placement_record", "completion_ranges", "laws_layers", "laws_basis", "description_ddl", "image_ddl", "image_provenance")
           if inherit.get(key) is not None},
        "result": {"lineage_node_id": metadata.get("lineage_node_id")},
    }


def saved_work_parent(store, owner: str, history_id: str) -> tuple[dict, dict]:
    """The parent relation and saved work a direct-DDL fork of one history takes.

    A work the shared pipeline drew forks from its variation with the saved
    config; an older work forks from its history row, whose metadata carries
    its seeds and limits. Another owner's work reads as no work at all.
    """
    try:
        linked = store.read_linked_history(owner, history_id)
    except VariationAuthorityAdapterError as error:
        raise CandidateHostError("linked_history_context_unavailable") from error
    if linked is not None:
        return {"kind": "variation", "id": linked.variation_id}, linked_source_work(linked)
    work = store.read_legacy_history(owner, history_id)
    if work is None:
        raise HTTPException(404, "history_not_found")
    return {"kind": "legacy_history", "id": history_id}, legacy_source_work(store, owner, work)


def legacy_source_work(store, owner: str, work) -> dict:
    """An older work as a fork reads it: its history row, and the laws records a
    work drawn from its parent without a run keeps on its lineage edge, which
    "change the layout" and a direct-DDL fork take as a linked work's (2026-10-20)."""
    return {**asdict(work), **store.read_derived_laws_records(owner, work.history_id)}


def laws_records_of(store, owner: str, history_id: str) -> dict[str, object]:
    """The laws records of one saved work, linked or drawn from its parent without
    a run, by key. A context that cannot be read gives none: the child is then
    saved as before, without them."""
    try:
        linked = store.read_linked_history(owner, history_id)
    except VariationAuthorityAdapterError:
        return {}
    if linked is not None:
        return {key: getattr(linked, key) for key in LAWS_RECORD_KEYS if getattr(linked, key) is not None}
    return store.read_derived_laws_records(owner, history_id)


class BatchStartBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    run_id: str = Field(min_length=1, max_length=200, description="Client-chosen ID of the batch, unique for the caller, 1 to 200 characters. Sending the ID of a batch that is not running again resumes it.")
    kind: Literal["web", "cli", "image"] = Field(description="Kind of the batch: web, cli or image.")
    total: int = Field(ge=1, le=100000, description="Number of lines in the batch, from 1 to 100000. Must stay the same when the batch is resumed.")
    prompt: str = Field(default="", description="The batch prompt. Default is an empty string. Must stay the same when the batch is resumed.")
    conditions: dict = Field(default_factory=dict, description="The batch's saved settings as an object. Default is an empty object. Must stay the same when the batch is resumed.")
    source: Literal["box", "file"] = Field(default="box", description="Whether the description came from the box or a text file.")
    filename: str | None = Field(default=None, description="Original text filename, if supplied.")


class BatchUpdateBody(BaseModel):
    model_config = ConfigDict(extra="forbid")
    lease: str = Field(min_length=1, max_length=200, description="Lease returned by POST /api/pipeline/batches. Must be the batch's current lease; otherwise 409 (batch_lease_lost) is returned.")
    completed: int = Field(ge=0, le=100000, description="Number of lines completed so far, from 0 to 100000. The stored count never goes down and must not exceed the batch total.")
    state: Literal["running", "completed", "stopped", "interrupted", "finished_with_failures"] = Field(default="running", description="New state of the batch: running (default), completed (every line is done), stopped, interrupted or finished_with_failures (at least one line is not done). completed and finished_with_failures are refused with 422 when the count does not match.")


def pipeline_router(service: PipelineService | Callable[[], PipelineService], actor_dependency: Callable,
                    *, binding_for: Callable[[], PipelineBinding] | None = None) -> APIRouter:
    router = APIRouter(prefix="/api/pipeline")

    def current_service() -> PipelineService:
        return service if isinstance(service, PipelineService) else service()

    def active_batch_ids(owner: str | None) -> set[str]:
        return current_service().active_batch_ids(owner)

    @router.post("/batches", summary="Start or resume a client batch lease")
    def start_batch(body: BatchStartBody, actor: dict = Depends(actor_dependency)):
        """Start a batch, or resume it with a new lease, and return the lease and its length in milliseconds. A batch is kept per run_id. Requires a signed-in user; returns 409 with batch_already_completed when the batch is completed, batch_still_active when it is running or has executions in progress, and batch_plan_changed when total, kind, prompt or conditions differ from the saved batch. Starting a new batch also returns 422 when its text is over a limit: batch_text_too_long for a box prompt over 20,000 characters or a file over 2,000,000, batch_line_too_long for a file line over 20,000, and batch_too_many_works for a file of more than 10,000 works, each with the limit and the actual count (batch_line_too_long with the line too); batch_work_count_mismatch when total differs from the number of works in the file."""
        from .persistence.batch_runs import BatchRuns
        service = current_service()
        with service._lock:
            return BatchRuns(service.store.engine).start(actor["id"], body.model_dump(), active_batch_ids(actor["id"]))

    @router.post("/batches/{run_id}/heartbeat", summary="Update a client batch lease")
    def update_batch(body: BatchUpdateBody, run_id: str = Path(max_length=200, description="ID of the batch, as sent to POST /api/pipeline/batches."), actor: dict = Depends(actor_dependency)):
        """Renew a batch's lease and record how many lines are complete. Requires a signed-in user; returns 409 (batch_lease_lost) when the lease is not the batch's current lease or the batch is not running, and 422 (batch_completed_exceeds_total, batch_not_complete or batch_has_no_failures) when the count or state does not fit. A batch whose lease is not renewed for 90 seconds is listed as lease_expired."""
        from .persistence.batch_runs import BatchRuns
        BatchRuns(current_service().store.engine).update(actor["id"], run_id, body.lease, body.completed, body.state)
        return {"ok": True}

    @router.get("/batches", summary="Read the caller's client batches")
    def batches(actor: dict = Depends(actor_dependency)):
        """List up to 100 of the caller's batches, most recently updated first, without the lease or prompt. Includes source, filename and character count. State is lease_expired when renewal has lapsed and no execution is running in this process, and uncertain when a non-completed batch still has an execution here but is not running or its lease has lapsed."""
        from .persistence.batch_runs import BatchRuns
        return {"batches": BatchRuns(current_service().store.engine).list(actor["id"], active_batch_ids(actor["id"]))}

    @router.get("/batches/{run_id}", summary="Read one of the caller's client batch plans", responses={
        404: {"description": "The caller has no such batch."},
        410: {"description": "The original prompt was removed."},
    })
    def batch_detail(run_id: str = Path(max_length=200, description="ID of the batch, as sent to POST /api/pipeline/batches."), actor: dict = Depends(actor_dependency)):
        """Read the recorded prompt and conditions. Returns 404 for a missing or other user's run and 410 if its prompt was removed."""
        from .persistence.batch_runs import BatchRuns
        return BatchRuns(current_service().store.engine).detail(actor["id"], run_id)

    @router.get("/activity", summary="Observe currently active pipeline work")
    def activity(all_users: bool = Query(default=False, description="true lists the work of all users and needs the admins permission group (403 otherwise). false, the default, lists only the caller's work."), actor: dict = Depends(actor_dependency)):
        """Runs are DB-wide; execution and child observations are process-local. All users requires admin."""
        if all_users:
            from . import db
            if not db.has_permission_group(actor, "admins"):
                raise HTTPException(403, "administrator permission is required")
        from .api_core.state import _render_slots
        from .persistence.batch_runs import BatchRuns
        owner = None if all_users else actor["id"]
        batches = BatchRuns(current_service().store.engine).list(owner, active_batch_ids(owner))
        # The activity overview only needs progress, including in the admin view.
        batches = [{key: value for key, value in batch.items() if key not in {"filename", "conditions"}} for batch in batches]
        return {"scope": "all_users" if all_users else "current_user", "process_scope": "current_process",
                "executions": current_service().activity(owner), "batches": batches,
                "render_slots_active": _render_slots.active if all_users else None,
                "batch_waiting_known": False}

    @router.get("/canvas-formats", summary="List canvas formats")
    def canvas_formats(actor: dict = Depends(actor_dependency)):
        """List the canvas formats (paper sizes and aspect ratios) the pipeline offers, as the registry of the shared pipeline binding reports them. Requires a signed-in user."""
        return (binding_for() if binding_for else current_service().binding).canvas_registry

    @router.post("/history/{history_id}/reposition", summary="Place selected phrases again")
    def reposition(history_id: str = Path(description="ID of the saved work."), body: RepositionBody = ..., actor: dict = Depends(actor_dependency)):
        """Save a child of the signed-in user's work with selected positions read again. Requires a signed-in user; returns 404 for an unknown work, 409 (pipeline_author_action_required or pipeline_patch_approval_required) when the run stops for the author's decision or a model call failed, 503 with the failure's code when the server could not finish the run, and 422 (invalid_placement_index) for an out-of-range index. With interactive true, the running execution is returned at once instead."""
        from .pipeline_compat import _discard, _identity, _settled

        if any(not 0 <= i <= 100_000 for i in body.indices):
            raise HTTPException(422, "invalid_placement_index")
        owner = actor["id"]
        service = current_service()
        parent, work = saved_work_parent(service.store, owner, history_id)
        options = {
            "save_history": True, "save_artifacts": True, "count_generation": False,
            "derivation_kind": "placement_change",
            "derivation_metadata": {"indices": body.indices, "model_before": work["metadata"].get("stage1_model")},
        }
        if body.placement_draft:
            options["placement_draft"] = body.placement_draft
        if body.stage1_model:
            options["stage1_model"] = body.stage1_model
        if body.wild is not None:
            options["wild"] = body.wild
        view = service.start(
            owner, "direct_ddl", body.source if body.source is not None else work["source"], parent=parent, source_work=work,
            options=options, reposition=body.indices,
        )
        if body.interactive:
            return view
        view = _settled(owner, view, perform=True)
        result = {**view["result"], **_identity(view)}
        _discard(owner, view)
        return result

    @router.post("/placement-states", summary="Read placement states")
    def placement_states(body: PlacementStatesBody, actor: dict = Depends(actor_dependency)):
        """Match placement phrases against the signed-in user's record without starting a run. Returns 404 (history_not_found or variation_not_found) when the given work or execution is not found, 409 (invalid_placement_draft) when placement_draft was not returned by this server for the caller, and 503 (binding_placement_unavailable) when the reader is not available."""
        return current_service().placement(actor["id"], body)

    @router.post("/placement-rewrite", summary="Move or bind a placement phrase")
    def placement_rewrite(body: PlacementRewriteBody, actor: dict = Depends(actor_dependency)):
        """Return edited instructions or a new record for the signed-in user without saving. Returns 404 (history_not_found or variation_not_found) when the given work or execution is not found, 409 (invalid_placement_draft) when placement_draft was not returned by this server for the caller, and 503 (binding_placement_unavailable) when the reader is not available. Returns 422 (invalid_placement_index) when index is missing for move or bind, and 422 (invalid_request) when opened_source is sent with another operation than move."""
        return current_service().placement(actor["id"], body)

    @router.post("/plugin-calls", summary="Read plugin calls in DDL")
    def plugin_calls(body: PluginCallsBody, actor: dict = Depends(actor_dependency)):
        """Resolve editor references against the selected work without starting or saving a run. Requires a signed-in user; returns 404 (history_not_found or variation_not_found) when the given work or execution is not found, 422 when the reading reports an error, and 503 (binding_plugin_calls_unavailable) when the reader is not available."""
        return current_service().plugin_calls(actor["id"], body)

    @router.get("/history/{history_id}", summary="Read a work's variation link")
    def history_link(history_id: str = Path(description="ID of the saved work."), actor: dict = Depends(actor_dependency)):
        """Return the variation link of a saved work: its owner, history ID, variation ID, revision and DDL digest. Requires a signed-in user; returns 404 (pipeline_history_not_found) when the work is not linked to a variation."""
        link = current_service().store.history_link(actor["id"], history_id)
        if link is None:
            raise HTTPException(404, "pipeline_history_not_found")
        return link

    @router.get("/history/{history_id}/ddl-export", summary="Export a work's DDL")
    def ddl_export(history_id: str = Path(description="ID of the saved work to export."), actor: dict = Depends(actor_dependency)):
        """Return the work's visible DDL together with the plugin definitions saved with the work and those in its saved locks, for export. Requires a signed-in user; returns 404 (history_not_found) when the caller has no such work."""
        return current_service().ddl_export(actor["id"], history_id)

    @router.post("/history/{history_id}/fork", summary="Fork a linked work")
    def fork_linked_history(
        body: LinkedHistoryForkBody,
        history_id: str = Path(description="ID of the saved work to fork from."),
        actor: dict = Depends(actor_dependency),
    ):
        """Start a new variation from a saved work that is linked to a variation, as a description fork or a direct-DDL fork, and return its state. Requires a signed-in user; returns 404 (pipeline_history_not_found) when the work is not linked, and 409 (description_locked) when a description fork changes the words, or draws them again as a composition form or model comparison (options.derivation_kind), of a work whose DDL holds it."""
        return current_service().fork_linked_history(actor["id"], history_id, body)

    @router.post("/variations", summary="Start a variation")
    def start(body: NewVariationBody, actor: dict = Depends(actor_dependency)):
        """Start a new variation from a description, DDL source or prepared image and return its state. The run continues in the background; read its progress with GET /api/pipeline/variations/{variation_id}. To start a batch line, give options.batch_lease and options.batch_run_id: a lease that is not the batch's current one returns 409 (batch_lease_lost), and a missing batch_run_id returns 422 (batch_id_required). Requires a signed-in user; returns 400 for a description made only of labels, 422 for invalid options, canvas or image choices, 403 when a model is not offered (model_not_offered) or cannot read images (image_model_not_vision), 403 or 503 when Sign in with ChatGPT refuses or cannot be reached, and 429 when all authoring workers are busy."""
        service = current_service()
        options = dict(body.options)
        lease = options.pop("batch_lease", None)
        if lease is None:
            return service.start(actor["id"], body.kind, body.text, image_id=body.image_id, canvas_format_id=body.canvas_format_id, canvas_aspect=body.canvas_aspect, options=options)
        run_id = options.get("batch_run_id")
        if not isinstance(run_id, str) or not isinstance(lease, str):
            raise HTTPException(422, "batch_id_required")
        with service.batch_line_start(actor["id"], run_id, lease):
            return service.start(actor["id"], body.kind, body.text, image_id=body.image_id, canvas_format_id=body.canvas_format_id, canvas_aspect=body.canvas_aspect, options=options, batch_lease=lease)

    @router.post("/images", response_model=PreparedImageView, summary="Upload an image for an image variation", openapi_extra={
        "requestBody": {"required": True, "content": {
            "application/octet-stream": {"schema": {"type": "string", "format": "binary"}},
        }},
    })
    async def prepare_image(request: Request, actor: dict = Depends(actor_dependency)):
        """Prepare an image file sent as the raw request body (application/octet-stream), for use as image_id when starting an image variation. Requires a signed-in user. The accepted formats are JPEG, PNG, GIF and TIFF, up to 32 MiB; the result gives the image ID, which stays valid for 15 minutes. Returns 413 (image_too_large) for an upload that is too large and 422 (image_invalid) for a file that is not an accepted image. Reading the image takes one of the server's render slots; returns 503 (render capacity is full) when none frees within 30 seconds."""
        binding = binding_for() if binding_for else current_service().binding
        max_bytes = json.loads(binding.image_input_policy())["upload_max_bytes"]
        raw = bytearray()
        async for chunk in request.stream():
            if len(raw) + len(chunk) > max_bytes:
                raise HTTPException(413, {"code": "image_too_large", "message": "The image file is too large."})
            raw.extend(chunk)
        from starlette.concurrency import run_in_threadpool
        return await run_in_threadpool(current_service().prepare_image, actor["id"], bytes(raw))

    @router.get("/variations/{variation_id}", summary="Read a variation")
    def get(variation_id: str = Path(description="ID of the variation."), actor: dict = Depends(actor_dependency)):
        """Return the state of a variation's latest execution: its phase, authority revision, document, the next step it waits for, whether it is busy, and its result. Requires a signed-in user; returns 404 (variation_not_found) when no execution exists, 422 when the drawing was refused, and 503 (pipeline_effect_failed) when the last operation could not finish."""
        return current_service().get(actor["id"], variation_id)

    @router.get("/variations/{variation_id}/system-prompts", summary="Read a variation's system prompts")
    def system_prompts(variation_id: str = Path(description="ID of the variation."), actor: dict = Depends(actor_dependency)):
        """Return the system prompts that the variation's latest saved execution sent to its models, read from saved state only, with the stages it kept. Requires a signed-in user; returns 404 (variation_not_found) when no execution exists."""
        return current_service().system_prompts(actor["id"], variation_id)

    @router.post("/variations/{variation_id}/fork-description", summary="Fork a variation's description")
    def fork(body: ForkDescriptionBody, variation_id: str = Path(description="ID of the variation to fork from."), actor: dict = Depends(actor_dependency)):
        """Start a new description variation from a variation, with the description given in the body, and return its state. Requires a signed-in user; returns 404 (variation_not_found) when the variation is not found, 409 (authority_conflict) when expected_revision is stale and 409 (description_locked) when the words change, or options.derivation_kind is composition_form_change or model_comparison, on a variation whose DDL holds the work."""
        return current_service().fork_description(actor["id"], variation_id, body)

    @router.post("/executions/{execution_id}/save", summary="Save a rendered candidate")
    def save_composition_form(body: SaveCompositionFormBody, execution_id: str = Path(description="ID of the rendered execution."), actor: dict = Depends(actor_dependency)):
        """Save an owned, completed candidate (another composition form, another model, or one thing moved to a place) as a child without rendering it again. The kind must be the one the execution was started with and the parent its parent; returns 409 when it was saved already, is not ready, or (for another composition form or another model) its parent is held by its DDL, 422 for another kind or parent, or for a candidate that lacks what its kind needs (the composition settings of composition_form_change, the place of layout_change), and 404 (variation_not_found or history_not_found) when the execution or the parent work is not found."""
        return current_service().save_composition_form(actor["id"], execution_id, body)

    @router.post("/executions/{execution_id}/discard", summary="Discard an unlinked candidate")
    def discard_execution(execution_id: str = Path(description="ID of the candidate execution to discard."), body: DiscardBody = DiscardBody(), actor: dict = Depends(actor_dependency)):
        """Discard an owned unlinked candidate if no work, child, or running execution needs it.

        Requires a signed-in user. Returns discarded, absent, or kept with reason
        linked, has_child, busy, parent_of_running, or revision_moved. Repeating
        the request is safe.
        """
        return current_service().discard_execution(actor["id"], execution_id, body.revision)

    @router.post("/executions/{execution_id}/commands", summary="Send a command to an execution")
    def command(body: dict, execution_id: str = Path(description="ID of the execution."), actor: dict = Depends(actor_dependency)):
        """Send an author action to an execution and return its state. The body is an object whose tag names the action, such as {"tag": "perform"}. The accepted tags are perform (draw the saved score), commit_user_ddl, generate_from_description, complete_holes, approve_patch, decline_patch and cancel. Requires a signed-in user; returns 409 (authority_conflict, description_locked or stale_result) when the execution changed, 422 (unsupported_author_action or performance_unavailable) for an action it cannot take, and 403 or 503 for provider refusals. A perform of a batch line returns 409 (batch_lease_lost) when the batch's lease is no longer current."""
        try:
            return current_service().command(actor["id"], execution_id, body)
        except CandidateHostError as error:
            code = str(error)
            detail = error.detail()
            if code in {"authority_conflict", "description_locked", "stale_result"}:
                detail["current_view"] = current_service().execution(actor["id"], execution_id).view()
                detail["current_revision"] = detail["current_view"]["authority"]["revision"]
            raise HTTPException(_host_error_status(code), detail) from None

    @router.post("/executions/{execution_id}/author-ddl", summary="Commit an edited DDL")
    def author_ddl(body: AuthorDdlBody, execution_id: str = Path(description="ID of the execution being edited."), actor: dict = Depends(actor_dependency)):
        """Save an edited DDL source for an execution and return its state. When the run's settings are unchanged, the source is committed to the same variation; otherwise a new direct-DDL variation is started and returned. Requires a signed-in user; returns 409 (authority_conflict) when the revision is stale and 409 (stale_result) while the execution is still busy. Returns 422 when options has an unknown or invalid key, and 403 or 503 for the same model refusals as starting a variation."""
        try:
            return current_service().author_ddl(actor["id"], execution_id, body)
        except CandidateHostError as error:
            code = str(error)
            detail = error.detail()
            if code in {"authority_conflict", "description_locked", "stale_result"}:
                detail["current_view"] = current_service().execution(actor["id"], execution_id).view()
                detail["current_revision"] = detail["current_view"]["authority"]["revision"]
            raise HTTPException(_host_error_status(code), detail) from None

    @router.get("/executions/{execution_id}/provider-observations", summary="Read an execution's provider observations")
    def provider_observations(execution_id: str = Path(description="ID of the execution."), actor: dict = Depends(actor_dependency)):
        """Return captured exchanges and ChatGPT failure diagnostics for the signed-in owner.

        Requires a signed-in user and developer mode (`INKU_DEVELOPER_MODE`).
        Returns 404 when developer mode is off or the execution is not found.
        Failure diagnostics are available without I/O capture; request and
        response bodies require I/O capture.
        """
        from .api_core.common import _env_flag
        if not _env_flag("INKU_DEVELOPER_MODE") or current_service().provider_observations is None:
            raise HTTPException(404, "developer_provider_observations_not_available")
        # Read through the service so the owner is always the authenticated
        # actor; the client never supplies a filesystem or artifact path.
        return current_service().provider_capture_status(actor["id"], execution_id)

    @router.get("/legacy/{history_id}", summary="Read an older work")
    def legacy(history_id: str = Path(description="ID of the older work, one that is not linked to a variation."), actor: dict = Depends(actor_dependency)):
        """Return the description, source and SVG of an older work that is not linked to a variation. Requires a signed-in user; returns 409 (managed_history) for a work that opens through its variation instead, and 404 (history_not_found) when the caller has no such work."""
        work = current_service().legacy(actor["id"], history_id)
        return {key: work[key] for key in ("history_id", "description", "source", "svg")}

    @router.post("/legacy/{history_id}/fork", summary="Fork an older work")
    def fork_legacy(body: NewVariationBody, history_id: str = Path(description="ID of the older work to fork from, one that is not linked to a variation."), actor: dict = Depends(actor_dependency)):
        """Start a new variation from an older work that is not linked to a variation, as a description or DDL fork, and return its state. Requires a signed-in user; returns 404 (history_not_found) when the work does not exist, 409 (managed_history) for a work that opens through its variation instead, 422 when kind is image, and 409 (description_locked) when a description fork changes the words, or draws them again as a composition form or model comparison (options.derivation_kind), of a work whose DDL holds it."""
        return current_service().fork_legacy(actor["id"], history_id, body.kind, body.text, canvas_format_id=body.canvas_format_id, canvas_aspect=body.canvas_aspect, options=body.options)

    return router


def _host_error_status(code: str) -> int:
    if code == "image_too_large":
        return 413
    if code == "image_model_not_vision":
        return 403
    if code.startswith("chatgpt_"):
        # A failure the shared core holds temporary is 503; any other is 403.
        from .provider_wire import chatgpt_failure
        return 503 if chatgpt_failure(code, False)["failure"] == "transport_unavailable" else 403
    if code == "model_not_offered":
        return 403
    # A saved record the retired Saijiki (v1) wrote is refused until the one-time
    # migration moves it: a state of the record, like a lock, not a bad request.
    return 409 if code in {"authority_conflict", "description_locked", "stale_result", "saijiki_migration_required"} else 422


def register_pipeline_errors(app: FastAPI) -> None:
    @app.exception_handler(CandidateHostError)
    async def candidate_error(request, error):
        return JSONResponse(status_code=_host_error_status(str(error)), content={"detail": error.detail()})

    @app.exception_handler(ExecutionSnapshotConflict)
    async def snapshot_conflict(request, error):
        return JSONResponse(status_code=409, content={"detail": {"code": "execution_conflict", "message": "The saved authoring state has changed."}})
