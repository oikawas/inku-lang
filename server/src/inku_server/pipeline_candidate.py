"""Serialized host execution for the shared Rust authoring pipeline.

Configuration, native binding and owner identity come from the trusted server.
Clients cannot submit snapshots,
authority sidecars, effect results or resource policies through this module.
"""

from __future__ import annotations

import importlib
import json
import logging
import threading
import time
import uuid
from contextlib import contextmanager, nullcontext
from typing import Callable

from .api_core.models import json_seeds
from .provider_wire import provider_effect
from .persistence.variation_authority import VariationAuthoringContext, VariationAuthorityStore


_logger = logging.getLogger(__name__)
_PIPELINE_FAILURES = {
    "transport_unavailable",
    "transport_timeout",
    "rate_limited",
    "input_over_budget",
    "provider_rejected",
    "malformed_payload",
    "schema_violation",
    "semantic_violation",
}
# The details a host's provider failure carries onto the pipeline's own, and
# the failures each belongs to.
_PIPELINE_FAILURE_DETAILS = {
    "credentials_unavailable": {"provider_rejected"},
}
_FALLBACK_STAGES = {
    "description_reading_fallback": "read_and_draw",
    "description_composition_fallback": "read_and_draw",
    "composition_fallback": "composition",
    "laws_fallback": "laws",
    "colors_fallback": "colors",
    "catalog_fallback": "catalog",
    "description_review_fallback": "read_and_draw",
    "image_review_fallback": "image",
}
# 2026-12-07: `nothing_to_choose` is the colors' reason when the description
# states every layer's color, apart from a request that could not be made.
_FALLBACK_FAILURES = _PIPELINE_FAILURES | {
    "prompt", "context", "compile", "refused", "failed", "undrawable", "nothing_to_choose",
}
_HOLE_COMPLETION_STATUSES = {"validated", "rejected", "unresolved"}


class CandidateHostError(ValueError):
    """A stable host error; provider exception text is not part of the protocol."""

    def __init__(self, code: str, reason: str | None = None) -> None:
        super().__init__(code)
        self.reason = reason

    def detail(self) -> dict:
        """The public answer: `reason` is present only when the core named one."""
        code = str(self)
        detail = {"code": code, "message": code.replace("_", " ")}
        if self.reason:
            detail["reason"] = self.reason
        return detail


def _bytes(value: dict) -> bytes:
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode()


_UNREAD = object()


def progress_projection(binding, state: dict, context: dict, *, run_progress=_UNREAD) -> dict | None:
    """The same progress payload for a pipeline view and a paint stream."""
    if run_progress is _UNREAD:
        report = getattr(binding, "run_progress", None)
        run_progress = json.loads(report(_bytes(state))).get("run_progress") if report is not None else None
    progress = run_progress
    if progress is None:
        return None
    from .pipeline_product import usage_result

    sends = list(context.get("provider_sends", []))
    usage = context.get("provider_usage") or {}
    totals = usage_result(usage)
    stages = {}
    for send in sends:
        row = stages.setdefault(send["action"], {"input_tokens": None, "output_tokens": None, "unreported_sends": 0})
        reported = send.get("usage_reported", any(send.get(key) is not None for key in ("input_tokens", "output_tokens")))
        if not reported:
            row["unreported_sends"] += 1
        for key in ("input_tokens", "output_tokens"):
            value = send.get(key)
            if value is not None:
                row[key] = (row[key] or 0) + int(value)
    receiving = context.get("provider_receiving")
    return {"run_progress": progress, "stage_tokens": stages,
            "total": {"input_tokens": totals["tokens_in"], "output_tokens": totals["tokens_out"],
                      "unreported_sends": sum(entry["unreported_sends"] for entry in usage.values())},
            "received_bytes": receiving.get("bytes") if receiving else None}


def _nonnegative_int(value: object) -> int | None:
    try:
        parsed = int(value)  # type: ignore[arg-type]
    except (TypeError, ValueError):
        return None
    return parsed if parsed >= 0 else None


def _safe_compiler_failure_detail(value: object) -> str | None:
    if not isinstance(value, str) or not 1 <= len(value) <= 64:
        return None
    return value if all(character.isascii() and (character.islower() or character.isdigit() or character == "_") for character in value) else None


def _safe_hole_id(value: object) -> str | None:
    if (
        not isinstance(value, str)
        or len(value) != 69
        or not value.startswith("hole:")
    ):
        return None
    suffix = value.removeprefix("hole:")
    return value if all(character in "0123456789abcdef" for character in suffix) else None


_HOLE_TEXT_LIMIT = 8192


def _safe_hole_completion_check(value: object) -> dict | None:
    """Keep each hole's safe reason codes, the author's source and the model's
    proposals (bounded text, kept as data for the work's owner and never sent
    again). Every other field, such as a raw provider response, is dropped; the
    whole exchange stays only in developer-mode provider observations."""
    if not isinstance(value, dict) or not isinstance(value.get("results"), list):
        return None
    results = []
    for row in value["results"]:
        if not isinstance(row, dict):
            continue
        hole_id = _safe_hole_id(row.get("hole_id"))
        status = row.get("status")
        reason = _safe_compiler_failure_detail(row.get("reason"))
        if hole_id is None or status not in _HOLE_COMPLETION_STATUSES:
            continue
        shown = {"hole_id": hole_id, "status": status, "reason": reason}
        for field in ("source", "replacement", "earlier_replacement"):
            text = row.get(field)
            if isinstance(text, str):
                shown[field] = text[:_HOLE_TEXT_LIMIT]
        earlier_reason = _safe_compiler_failure_detail(row.get("earlier_reason"))
        if earlier_reason is not None:
            shown["earlier_reason"] = earlier_reason
        results.append(shown)
    return {"results": results} if results else None


def _hole_completion_checks(result: dict) -> list[dict]:
    """Project the core's per-hole event: reason codes, source and proposals."""
    projected = []
    for event in result.get("events") or []:
        if not isinstance(event, dict) or event.get("tag") != "hole_completion_checked":
            continue
        check = _safe_hole_completion_check(event.get("payload"))
        if check is not None:
            projected.append(check)
    return projected


def _sync_hole_completion_check(context: dict, snapshot: dict) -> dict | None:
    check = _safe_hole_completion_check(snapshot.get("hole_completion_check"))
    if check is None:
        context.pop("hole_completion_check", None)
        return None
    context["hole_completion_check"] = check
    return check


def _pipeline_failures(state: dict | None, envelope: dict, result: dict) -> list[tuple[str, dict]]:
    """Project only stable failure values from a fresh core transition."""
    if state is None or envelope["payload"].get("tag") != "effect_result":
        return []
    action = state.get("action") or {}
    action_identity = action.get("identity") or {}
    effect_result = envelope["payload"].get("result") or {}
    elapsed_ms = _nonnegative_int(effect_result.get("elapsed_ms"))
    attempt = _nonnegative_int(action_identity.get("attempt"))
    effect = provider_effect(str(action.get("tag") or ""))
    stage = effect["stage"] if effect else None
    projected: list[tuple[str, dict]] = []
    for event in result.get("events") or []:
        transition = event.get("tag")
        if transition not in {"retry_scheduled", "failed"}:
            continue
        payload = event.get("payload") or {}
        failure = payload.get("failure") if transition == "retry_scheduled" else payload.get("reason")
        if failure not in _PIPELINE_FAILURES or stage is None:
            continue
        diagnostic: dict[str, object] = {"failure": failure, "stage": stage}
        if action_identity.get("action_id"):
            diagnostic["action_id"] = str(action_identity["action_id"])
        detail = _safe_compiler_failure_detail(payload.get("detail"))
        if failure == "semantic_violation" and detail is not None:
            diagnostic["detail"] = detail
        # The core names an answer cut at the output limit, and the stage's last
        # timeout after one (2026-11-27).
        if detail == "output_limit_reached" and failure in {"malformed_payload", "transport_timeout"}:
            diagnostic["detail"] = detail
        if attempt is not None:
            diagnostic["attempt"] = attempt
        if elapsed_ms is not None:
            diagnostic["elapsed_ms"] = elapsed_ms
        projected.append((transition, diagnostic))
    return projected


def _pipeline_fallbacks(state: dict | None, envelope: dict, result: dict) -> list[dict]:
    """Log only the core's fixed fallback events and safe diagnostic fields."""
    action = (state or {}).get("action") or {}
    identity = action.get("identity") or {}
    effect = envelope.get("payload") or {}
    effect_result = effect.get("result") or {} if effect.get("tag") == "effect_result" else {}
    from .chatgpt_provider import safe_identifier

    projected = []
    for event in result.get("events") or []:
        if not isinstance(event, dict) or event.get("tag") not in _FALLBACK_STAGES:
            continue
        name = event["tag"]
        payload = event.get("payload") if isinstance(event.get("payload"), dict) else {}
        failure = payload.get("failure", payload.get("reason"))
        diagnostic = {"event": name, "stage": _FALLBACK_STAGES[name]}
        if isinstance(failure, str) and failure in _FALLBACK_FAILURES:
            diagnostic["failure"] = failure
        detail = _safe_compiler_failure_detail(payload.get("detail"))
        if detail is not None:
            diagnostic["detail"] = detail
        action_id = safe_identifier(identity.get("action_id"))
        if action_id is not None:
            diagnostic["action_id"] = action_id
        for key, value in (("attempt", identity.get("attempt")), ("elapsed_ms", effect_result.get("elapsed_ms"))):
            parsed = _nonnegative_int(value)
            if parsed is not None:
                diagnostic[key] = parsed
        projected.append(diagnostic)
    return projected


def _placement_refusals(state: dict | None, result: dict) -> list[dict]:
    """Which placement targets were refused and why, without any text."""
    targets = len(((state or {}).get("placing") or {}).get("indices") or [])
    projected = []
    for event in result.get("events") or []:
        if not isinstance(event, dict) or event.get("tag") != "placement_fallback":
            continue
        payload = event.get("payload") if isinstance(event.get("payload"), dict) else {}
        refused = []
        for row in payload.get("feedback") or []:
            if not isinstance(row, dict):
                continue
            target, code = _nonnegative_int(row.get("id")), _safe_compiler_failure_detail(row.get("code"))
            if target is not None and code is not None:
                refused.append({"id": target, "code": code})
        projected.append({"refused": refused, "targets": targets})
    return projected


class PipelineBinding:
    """Use the shared authoring boundary packaged in the shipped native wheel."""

    def __init__(self):
        try:
            module = importlib.import_module("inku_render")
            version_report = module.pipeline_version_report
            self.step = module.pipeline_step
            self.saved_work = module.pipeline_saved_work
            self.canvas_registry = json.loads(module.pipeline_canvas_registry())
            self.resolve_palette = module.pipeline_resolve_palette
            self.render_saved_with_svg_limit = module.pipeline_render_saved_with_svg_limit
            self.resolve_macro_catalog = module.pipeline_resolve_macro_catalog
            # Optional so an older native wheel keeps working without the explanations.
            self.explain_plugin_diagnostics = getattr(module, "pipeline_explain_plugin_diagnostics", None)
            self.plugin_calls = getattr(module, "pipeline_plugin_calls", None)
            # Optional for the same reason; views then carry no attempt.
            self.provider_attempt = getattr(module, "pipeline_provider_attempt", None)
            # The Python package's public re-exports predate this core entry;
            # the rebuilt native module already exposes it directly.
            self.run_progress = getattr(importlib.import_module("inku_render._native"), "pipeline_run_progress", None)
            # Older compatible wheels rebuild the saved DDL without choosing its ranges again.
            self.recompose = getattr(module, "pipeline_recompose", None)
            # The display keeps the complete DDL when this table is unavailable.
            self.composition_ranges = getattr(module, "pipeline_composition_ranges", None)
            self.placement_states = getattr(module, "pipeline_placement_states", None)
            self.placement_rewrite = getattr(module, "pipeline_placement_rewrite", None)
            self.image_input_policy = getattr(module, "pipeline_image_input_policy", None)
            self.image_canvas = getattr(module, "pipeline_image_canvas", None)
            self.image_review_svg = getattr(module, "pipeline_image_review_svg", None)
            # The Onpu (音譜) of a saved work; older wheels have none.
            self.onpu_from_work = getattr(module, "onpu_from_work", None)
            # A saved work's picture in three parts; older wheels have none.
            self.render_saved_layers = getattr(module, "pipeline_render_saved_layers", None)
        except (AttributeError, ImportError) as error:
            raise CandidateHostError("binding_unavailable") from error
        self.versions = json.loads(version_report())
        if self.versions != {"binding_version": "1.1.0", "protocol_version": "1.0.0"}:
            raise CandidateHostError("binding_protocol_mismatch")


class CandidateExecution:
    """One serialized, host-owned execution, isolated from legacy history.

    The provider callback performs exactly one transport attempt and returns an
    EffectResult. Only Rust selects retries, completion and fallback. The caller
    owns saving the returned bytes through save_snapshot.
    """

    def __init__(
        self, binding: PipelineBinding, store: VariationAuthorityStore, *,
        owner_id: str, config: dict, provider: Callable[[dict], dict],
        allow_render: bool = False,
        context: dict | None = None,
        save_snapshot: Callable[[dict | None, dict, dict, dict | None], None] | None = None,
        on_render_refusal: Callable[[dict, dict], None] | None = None,
        transcript: list[dict] | None = None,
    ):
        self.binding, self.store, self.owner_id = binding, store, owner_id
        self.config = json.loads(_bytes(config))
        self.provider = provider
        self.allow_render = allow_render
        self.context = json.loads(_bytes(context or {}))
        self.save_snapshot = save_snapshot
        self.on_render_refusal = on_render_refusal
        self._rendered: dict | None = None
        self._snapshot: dict | None = None
        self._snapshot_reports: dict = {}
        self._pending_host_failure: str | None = None
        self._lock = threading.RLock()
        self._changed = threading.Condition(self._lock)
        self._fresh = False
        self._provider_in_flight = False
        self._render_in_flight = False
        # The provider action this host is running and when it began, in epoch ms.
        self._attempt_began: tuple[dict, int] | None = None
        # Pixel bytes never enter context, snapshots, transcripts or history.
        self.image_data: dict[str, str] = {}
        # The login whose request last put this run to work (request_login.py).
        # Beside the context, not in it: the context is saved.
        self.login: str | None = None
        self.transcript = transcript
        self.last_output: dict | None = None

    def start_new(self, authoring: dict) -> dict:
        """A fresh host-minted identity; absence in history never implies newness."""
        with self._lock:
            if self._snapshot is not None or authoring.get("tag") not in {"direct_ddl", "description", "image"}:
                raise CandidateHostError("invalid_start")
            direct = authoring["tag"] in {"direct_ddl", "image"}
            self._fresh = True
            return self._advance({
                "tag": "start", "variation_id": uuid.uuid4().hex,
                "authoring_nonce": uuid.uuid4().hex, "config": self.config,
                "authority": {
                    "protocol_version": "inku.variation-authority.v1", "revision": "0",
                    "origin": "user_authored_ddl" if direct else "stage1_generated",
                    "authority": "ddl_authoritative" if direct else "description_authoritative",
                },
                "authoring": authoring,
            })

    def command(self, payload: dict, *, context_updates: dict | None = None,
                unwanted: Callable[[], bool] | None = None, capacity=None) -> dict | None:
        """Forward only author actions; expected revisions remain Rust inputs.

        `unwanted` is asked once the run is held, after any wait for a render
        slot: when it answers true nothing is done, and None is returned.
        """
        allowed = {"commit_user_ddl", "generate_from_description", "complete_holes",
                   "approve_patch", "decline_patch", "cancel"}
        if self.allow_render:
            allowed.add("render")
        if payload.get("tag") not in allowed:
            raise CandidateHostError("unsupported_author_action")
        if payload["tag"] == "render":
            # Wait for the account's turn and a render slot before taking this
            # run's lock: readers (view, wait_for_change, discard) need it too.
            if capacity is None:
                from .api_core.rendering import _render_capacity
                capacity = _render_capacity(self.owner_id)
        else:
            capacity = nullcontext()
        with capacity, self._lock:
            if self._snapshot is None:
                raise CandidateHostError("execution_not_started")
            if self._pending_host_failure is not None:
                raise CandidateHostError(self._pending_host_failure)
            if unwanted is not None and unwanted():
                return None
            previous_context = dict(self.context)
            if payload["tag"] == "cancel" and self.context.get("send_mark"):
                self.context = {**self.context}
                self.context.pop("send_mark", None)
            if context_updates:
                self.context = {**self.context, **json.loads(_bytes(context_updates))}
            if payload["tag"] == "generate_from_description":
                # The core reads the drawn text; the work keeps what the author
                # wrote, which the host may pass alongside as the context value.
                written = (context_updates or {}).get("description", payload.get("description", ""))
                self.context = {**self.context, "description": written}
            try:
                with self._track_render() if payload["tag"] == "render" else nullcontext():
                    return self._advance(payload)
            except Exception as error:
                self.context = previous_context
                refusal = getattr(error, "detail", None)
                if isinstance(refusal, dict) and refusal.get("reason") == "svg_output_too_large":
                    self.context["svg_refusal"] = refusal
                raise

    def restore(self, snapshot: dict, *, rendered: dict | None = None) -> None:
        """Restore only trusted host persistence; never accept client snapshots."""
        with self._lock:
            if self._snapshot is not None:
                raise CandidateHostError("execution_already_started")
            self._snapshot = json.loads(_bytes(snapshot))
            self._snapshot_reports = {}
            self._rendered = rendered
            self._fresh = snapshot["authority"]["revision"] == "0"

    def cancel_if_busy(self) -> None:
        with self._lock:
            if self._snapshot is not None and self._projection()["view"]["can_cancel"]:
                self.command({"tag": "cancel"})

    def _projection(self) -> dict:
        from .saved_work import saved_work
        step_view = self._snapshot_reports.get("view")
        step_next = self._snapshot_reports.get("next")
        if step_view is not None and step_next is not None and not step_view["needs"] and not step_next["needs"]:
            return {"view": step_view, "next": step_next}
        facts = {"svg_refusal": self.context.get("svg_refusal") or False,
                 "send_mark": bool(self.context.get("send_mark")) and not self._provider_in_flight,
                 "has_rendered": self._rendered is not None,
                 "image_sha256_present": list(self.image_data),
                 "provider_failure": self.context.get("provider_failure") or False,
                 "saved_revision": bool((self.context.get("result") or {}).get("history_id"))}
        answer = saved_work({"action": "pipeline_view", "snapshot": self._snapshot, "host_facts": facts})
        if answer.get("outcome") != "ok":
            raise CandidateHostError("pipeline_view_invalid")
        return answer

    def fail_without_persist(self, reason: str) -> None:
        """Stop a resident run without writing while database writes are blocked."""
        with self._changed:
            if self._snapshot is not None:
                self._pending_host_failure = reason
                self.context["host_failure"] = reason
                self._changed.notify_all()

    @property
    def pending_host_failure(self) -> bool:
        return self._pending_host_failure is not None

    def reconcile_host_failure(self) -> None:
        """Persist the cancelled state once writes are allowed again."""
        with self._lock:
            if self._pending_host_failure is None:
                return
            from . import db
            if db.database_write_block_reason() is not None:
                return
            self._advance({"tag": "cancel"})
            self._pending_host_failure = None

    @property
    def busy(self) -> bool:
        snapshot = self._snapshot
        if snapshot is None or self._pending_host_failure is not None:
            return False
        projected = self._projection()
        return bool(projected["view"]["running"]) and projected["next"]["kind"] != "cancel_interrupted_send"

    def wait_for_change(self, sequence: str, timeout: float) -> None:
        with self._changed:
            self._changed.wait_for(
                lambda: self._snapshot is None or self._snapshot.get("sequence") != sequence,
                timeout=timeout,
            )

    def run_effect(self) -> dict | None:
        """Execute the current effect once. No effect means author input is next."""
        with self._lock:
            if self._snapshot is None:
                return None
            next_step = self._projection()["next"]
            if next_step["kind"] not in {"send", "draw_image_review", "commit"}:
                return None
            if self._provider_in_flight:
                raise CandidateHostError("provider_effect_in_flight")
            action = json.loads(_bytes(self._snapshot["action"]))
            if next_step["kind"] == "commit":
                context = None
                if self.context:
                    if action["payload"]["reason"] == "words_placed" and self.config.get("reposition") is not None:
                        settings = self.context["host_options"]
                        settings["derivation_metadata"]["indices"] = self._snapshot["placing"]["indices"]
                    generated = action["payload"]["reason"] in {
                        "stage1_generated", "stage1_residual_execution",
                    }
                    description = self.context.get("description", "") if generated else self.context.get("committed_description", self.context.get("description", ""))
                    context = VariationAuthoringContext(
                        description=description,
                        derivation_kind=self.context.get("derivation_kind", "new"),
                        parent_legacy_history_id=self.context.get("parent_legacy_history_id"),
                        parent_variation_id=self.context.get("parent_variation_id"),
                    )
                result = self.store.commit_effect(
                    self.owner_id, action, create_if_missing=self._fresh,
                    authoring_context=context,
                )
                if result["tag"] == "visible_normalized_ddl_committed":
                    # Advertise the running host, independently of the saved work or its parent.
                    result = {**result, "supports_place_words": True}
                    self._fresh = False
                    if context is not None:
                        self.context["committed_description"] = context.description
                        if action["payload"]["authority"]["next_state"]["authority"] == "ddl_authoritative":
                            self.context["description"] = context.description
                return self._advance({"tag": "effect_result", "result": result})
            self._provider_in_flight = True
            self._attempt_began = (action, int(time.time() * 1000))
        try:
            # Cancellation can invalidate the action during bounded provider I/O.
            from .chatgpt_runtime import execution_cancel
            cancel = execution_cancel(self.owner_id, self._snapshot["execution_id"])
            if cancel.wait(int(action["delay_ms"]) / 1000):
                return None
            with self._lock:
                if self._snapshot["action"] != action:
                    return None
                if next_step["kind"] == "send":
                    if self.save_snapshot is not None:
                        from . import db
                        db.require_background_write()
                        self.store.mark_provider_send(self.owner_id, self._snapshot["execution_id"],
                                                      expected_sequence=self._snapshot["sequence"])
                    self.context["send_mark"] = True
            result = self.provider(action)
            if result is None:
                return None
            with self._lock:
                if self._snapshot["action"] != action:
                    return None
                marked = self.context.pop("send_mark", None)
                try:
                    return self._advance({"tag": "effect_result", "result": result})
                except Exception:
                    if marked:
                        self.context["send_mark"] = marked
                    raise
        finally:
            with self._lock:
                self._provider_in_flight = False
                self._attempt_began = None

    def view(self) -> dict:
        """Visible source/diagnostics and exact authority; not a resumable token."""
        from .macro_catalog import plugin_offer_records
        with self._lock:
            if self._snapshot is None:
                raise CandidateHostError("execution_not_started")
            state = self._snapshot
            projection = self._projection()
            result = {key: state[key] for key in (
                "execution_id", "variation_id", "sequence", "authority", "document", "phase", "delivery"
            )}
            result.update({"description": self.context.get("description", ""),
                           "parent": self.context.get("parent"),
                           "busy": self.busy,
                           "view": projection["view"], "next": projection["next"],
                           "sketch": projection["view"].get("sketch"),
                           "image_ddl": state.get("image_ddl") or self.context.get("image_ddl"),
                           "image_provenance": self.context.get("image_provenance"),
                           "route": self.context.get("host_options", {}).get("route") or "stages",
                           "description_ddl": state.get("description_ddl"),
                           "catalog_diagnostics": self.context.get("macro_catalog", {}).get("diagnostics", []),
                           "rendered": self._rendered,
                           "result": json_seeds(self.context.get("result"))})
            offers = plugin_offer_records(state.get("config", self.config), self.context.get("chunk_plugin_offers", []))
            if offers:
                result["plugin_offers"] = offers
                if isinstance(result.get("result"), dict):
                    result["result"]["plugin_offers"] = offers
            if self.context.get("svg_refusal") is not None:
                # Keep the earlier legal performance internally, but never
                # present it as the refused attempt's successful result.
                result.update(current_render_refusal=self.context["svg_refusal"],
                              busy=False, rendered=None, result=None)
            if self.context.get("provider_failure") is not None:
                result["provider_failure"] = self.context["provider_failure"]
            if self.context.get("host_failure") is not None:
                code = self.context["host_failure"]
                result["phase"] = {"tag": "failed", "reason": code}
                result["provider_failure"] = {"failure": code, "stage": "host", "attempt": 0}
                # Database/host failures are outside the core state machine.
                result["view"] = {**result["view"], "phase": "failed", "reason": code,
                                  "message_key": code, "display_provider_failure": None}
                if self._pending_host_failure is not None:
                    result["busy"] = False
            if self.context.get("image_failure") is not None:
                result["image_failure"] = self.context["image_failure"]
            attempt = self._provider_attempt(state)
            if attempt is not None:
                result["provider_attempt"] = attempt
            progress = progress_projection(
                self.binding, state, self.context,
                run_progress=self._snapshot_report("run_progress", state),
            )
            if progress is not None:
                result["progress"] = progress
            if self.context.get("hole_completion_check") is not None:
                result["hole_completion_check"] = self.context["hole_completion_check"]
            if self.context.get("host_options", {}).get("developer_capture_provider_io") is True:
                result["provider_capture_requested"] = True
            return json.loads(_bytes(result))

    def _snapshot_report(self, name: str, state: dict):
        """Keep core-derived values paired with the resident snapshot, including null."""
        if name not in self._snapshot_reports:
            report = getattr(self.binding, name, None)
            self._snapshot_reports[name] = json.loads(report(_bytes(state))).get(name) if report is not None else None
        return self._snapshot_reports[name]

    def _provider_attempt(self, state: dict) -> dict | None:
        """The provider attempt in flight, numbered and budgeted by the core.

        The core keeps no clock, so the deadline counts from when this host
        began the attempt; an attempt it has not begun has none.
        """
        action = state["action"]
        if action is None or self._projection()["next"]["kind"] not in {"send", "cancel_interrupted_send", "render"}:
            return None
        attempt = self._snapshot_report("provider_attempt", state)
        if attempt is None:
            return None
        attempt = dict(attempt)
        began = self._attempt_began
        if began is not None and began[0] == action:
            attempt["deadline_at"] = began[1] + int(attempt["delay_ms"]) + int(attempt["timeout_ms"])
        return attempt

    def snapshot(self) -> dict:
        """Internal harness/export API, not exposed on the HTTP author surface."""
        with self._lock:
            if self._snapshot is None:
                raise CandidateHostError("execution_not_started")
            return json.loads(_bytes(self._snapshot))

    @contextmanager
    def _track_render(self):
        self._render_in_flight = True
        try:
            yield
        finally:
            self._render_in_flight = False

    def _advance(self, payload: dict) -> dict:
        state = self._snapshot
        try:
            return self._advance_step(payload)
        except CandidateHostError as error:
            self._log_refused_step(state, payload, str(error), error.reason)
            raise
        except Exception as error:
            # The SVG allowance refusal leaves as its own 422.
            detail = getattr(error, "detail", None)
            if isinstance(detail, dict) and detail.get("reason") == "svg_output_too_large":
                self._log_refused_step(state, payload, None, detail["reason"])
            raise

    def _log_refused_step(self, state: dict | None, payload: dict,
                          code: str | None, reason: str | None) -> None:
        """Identifiers and codes only: never a description, source or model answer."""
        state = state or {}
        action = state.get("action") or {}
        _logger.warning("pipeline_step_refused %s", json.dumps({
            "execution_id": state.get("execution_id"),
            "variation_id": state.get("variation_id", payload.get("variation_id")),
            "code": code,
            "reason": reason,
            "input": payload.get("tag"),
            "phase": (state.get("phase") or {}).get("tag"),
            "action": action.get("tag"),
            "attempt": (action.get("identity") or {}).get("attempt"),
        }, sort_keys=True, separators=(",", ":")))

    def _advance_step(self, payload: dict) -> dict:
        limits = self.config["envelope_limits"]
        state = self._snapshot
        envelope = {
            "protocol": "inku.pipeline", "version": "1.0.0", "kind": "input",
            "execution_id": state["execution_id"] if state else "new",
            "sequence": str(int(state["sequence"]) + 1) if state else "0",
            "message_id": uuid.uuid4().hex, "payload": {**payload, "version": 1},
        }
        snapshot_bytes, input_bytes = (_bytes(state) if state else b""), _bytes(envelope)
        if len(snapshot_bytes) > limits["max_snapshot_bytes"] or len(input_bytes) > limits["max_input_bytes"]:
            raise CandidateHostError("transport_size_limit")
        svg = None
        svg_limit = None
        if payload.get("tag") == "render":
            from .api_core.rendering import (
                _generated_svg_limit_bytes,
                _svg_limit_binding_unavailable,
            )
            render_step = getattr(self.binding, "saved_work", None)
            if not callable(render_step):
                raise _svg_limit_binding_unavailable()
            # command() holds the render capacity around the run's lock.
            svg_limit = _generated_svg_limit_bytes()
            answer = json.loads(render_step(_bytes({"action": "step_svg_limited_v2",
                "snapshot": snapshot_bytes.decode(), "input": input_bytes.decode(), "max_svg_bytes": svg_limit})))
            if answer.get("outcome") != "ok":
                raise CandidateHostError(answer.get("reason") or "invalid_render_boundary")
            output = answer["envelope"]
            svg = answer["svg"]
            refusal = output.get("payload", {}).get("svg_refusal")
            if refusal is not None:
                from fastapi import HTTPException
                if self.on_render_refusal is not None:
                    self.on_render_refusal(state, refusal)
                self.context["svg_refusal"] = refusal
                raise HTTPException(status_code=422, detail=refusal)
            output_bytes = _bytes(output)
        else:
            output_bytes = self.binding.step(snapshot_bytes, input_bytes)
            if len(output_bytes) > limits["max_output_bytes"]:
                raise CandidateHostError("transport_size_limit")
            output = json.loads(output_bytes)
        if len(output_bytes) > limits["max_output_bytes"]:
            raise CandidateHostError("transport_size_limit")
        if output["kind"] == "error":
            raise CandidateHostError(output["payload"]["code"], output["payload"].get("reason"))
        result = output["payload"]["result"]
        next_snapshot = result["snapshot"]
        rendered = result["rendered"]
        if svg is not None:
            if not isinstance(rendered, dict) or rendered.get("svg") != "":
                raise CandidateHostError("invalid_render_boundary")
            rendered = {**rendered, "svg": svg}
            result["rendered"] = rendered
            self.context.pop("svg_refusal", None)
        elif svg_limit is not None and rendered is not None:
            raise CandidateHostError("invalid_render_boundary")
        if output["payload"]["render_invalidated"]:
            self.context.pop("svg_refusal", None)
        if self.transcript is not None:
            self.transcript.append({"input": envelope, "output": output})
        # A committed edit invalidates the previous performance. Keep it only
        # when the same acknowledged source and Score remain active.
        if rendered is None and not output["payload"]["render_invalidated"]:
            rendered = self._rendered
        for diagnostic in _pipeline_fallbacks(state, envelope, result):
            _logger.warning("pipeline_fallback %s", json.dumps({
                "execution_id": next_snapshot["execution_id"],
                "variation_id": next_snapshot["variation_id"],
                **diagnostic,
            }, sort_keys=True, separators=(",", ":")))
        for refusal in _placement_refusals(state, result):
            _logger.warning("placement_refused %s", json.dumps({
                "execution_id": next_snapshot["execution_id"], **refusal,
            }, sort_keys=True, separators=(",", ":")))
        for transition, diagnostic in _pipeline_failures(state, envelope, result):
            existing = self.context.get("provider_failure")
            if (
                isinstance(existing, dict)
                and all(existing.get(key) == diagnostic.get(key) for key in ("failure", "stage", "attempt"))
                and diagnostic.get("failure") in _PIPELINE_FAILURE_DETAILS.get(existing.get("detail"), ())
            ):
                diagnostic["detail"] = existing["detail"]
            self.context["provider_failure"] = diagnostic
            if (isinstance(existing, dict) and isinstance(existing.get("chatgpt"), dict)
                    and all(existing.get(key) == diagnostic.get(key) for key in ("failure", "stage", "attempt", "action_id"))):
                from .chatgpt_provider import FAILURE_ACTIONS, PUBLIC_CODES, safe_identifier
                detail = existing["chatgpt"]
                code = detail.get("code")
                if isinstance(code, str) and (code in PUBLIC_CODES or (code.startswith("chatgpt_") and _safe_compiler_failure_detail(code))):
                    diagnostic["chatgpt"] = {**{key: detail[key] for key in ("event_count", "tool_shapes", "streamed_calls", "finalized_calls") if key in detail},
                                            "code": code, "action": detail.get("action") if detail.get("action") in FAILURE_ACTIONS else "diagnose",
                                            "reported": safe_identifier(detail.get("reported")), "last_event": safe_identifier(detail.get("last_event")),
                                            "request_id": safe_identifier(detail.get("request_id")), "param": safe_identifier(detail.get("param")),
                                            "status": detail.get("status") if isinstance(detail.get("status"), int) and 100 <= detail["status"] <= 599 else None}
            _logger.warning(
                "pipeline_failure %s",
                json.dumps(
                    {
                        "execution_id": next_snapshot["execution_id"],
                        "variation_id": next_snapshot["variation_id"],
                        "transition": transition,
                        **diagnostic,
                    },
                    sort_keys=True,
                    separators=(",", ":"),
                ),
            )
        check = _sync_hole_completion_check(self.context, next_snapshot)
        if _hole_completion_checks(result):
            if check is None:
                raise CandidateHostError("pipeline_schema_violation")
            _logger.info(
                "hole_completion_checked %s",
                json.dumps(
                    {
                        "execution_id": next_snapshot["execution_id"],
                        "variation_id": next_snapshot["variation_id"],
                        # The model's proposals are for the owner's API, not the server log.
                        "results": [
                            {key: value for key, value in row.items() if key not in {"replacement", "earlier_replacement"}}
                            for row in check["results"]
                        ],
                    },
                    sort_keys=True,
                    separators=(",", ":"),
                ),
            )
        # The host may need this server-generated identity before its first
        # provider effect. Put it into the same context snapshot that is about
        # to be durably saved, rather than only the caller's pre-copy dict.
        self.context["execution_id"] = next_snapshot["execution_id"]
        if self.save_snapshot is not None:
            self.save_snapshot(state, next_snapshot, self.context, rendered)
        self._snapshot = next_snapshot
        self._snapshot_reports = {
            key: output["payload"][key] for key in ("run_progress", "provider_attempt", "view", "next")
            if key in output["payload"]
        }
        self._rendered = rendered
        with self._changed:
            self._changed.notify_all()
        if self.transcript is not None:
            self.last_output = output
        return output
