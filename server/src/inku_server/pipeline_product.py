"""Server settings, provider and history effects for the shared pipeline."""

from __future__ import annotations

import hashlib
import json
import logging
import secrets
import time
import uuid
from copy import deepcopy
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, StrictBool, StringConstraints, ValidationError

from .color_catalogs import color_catalogs, get_color_catalog, render_color_map_for_catalog
from .macro_catalog import explain_plugin_diagnostics, resolve_new_work_macro_catalog
from .pipeline_candidate import CandidateHostError, PipelineBinding, _bytes
from .pipeline_provider import ProviderOptions, SingleAttemptProvider, provider_stage_record, resolved_drawing_model
from .pipeline_settings import PipelineSettings, select_canvas
from .persistence.variation_authority import VariationAuthorityStore
from .provider_observation import ProviderObservationStore
from .provider_wire import answer_budget, provider_effect, provider_effect_tags
from .saved_work import saved_work, shipping_defaults


_logger = logging.getLogger(__name__)


def _performance_idempotency(settings: dict, snapshot: dict, render_hash: str) -> str:
    """Two performances with different completion records are distinct works."""
    requested = settings.get("request_idempotency_key")
    record = snapshot.get("completion_ranges")
    if requested and record is None:
        return requested
    identity = {"variation": snapshot["variation_id"], "revision": snapshot["authority"]["revision"], "render": render_hash}
    if requested:
        identity = {"request": requested}
    if record is not None:
        identity["completion_ranges"] = record
    return "pipeline:" + hashlib.sha256(_bytes(identity)).hexdigest()


def _apply_developer_options(config: dict, options: dict, *, developer_mode: bool) -> None:
    requested = any(options.get(name) is True for name in (
        "developer_disable_llm_retries", "developer_capture_provider_io", "developer_colors_stage",
    ))
    if requested and not developer_mode:
        raise CandidateHostError("developer_mode_required")
    if options.get("developer_disable_llm_retries") is True:
        for name in ("catalog_retry", "stage1_retry", "hole_retry", "sketch_retry",
                     "composition_retry", "laws_retry", "colors_retry"):
            if name in config:
                config[name]["max_attempts"] = 1
    # The color stage is a default (2026-10-20), and a saved work's run keeps
    # the configuration it was saved with: the option adds the stage to a run
    # whose configuration has none, such as a child of a work saved before.
    if options.get("developer_colors_stage") is True:
        config["colors"] = {}


def _safe_compiler_log_atom(value: object) -> str | None:
    if not isinstance(value, str) or not 1 <= len(value) <= 128:
        return None
    allowed = "_-:."
    return value if all(character.isascii() and (character.isalnum() or character in allowed) for character in value) else None


def _compiler_diagnostic_log_projection(channel: str, diagnostic: object) -> dict:
    if not isinstance(diagnostic, dict):
        return {"channel": channel, "kind": None, "issue_id": None, "actual_action": None}
    reason = diagnostic.get("reason")
    disposition = diagnostic.get("disposition")
    kind = diagnostic.get("issue_kind")
    if kind is None and isinstance(reason, dict):
        kind = reason.get("type", reason.get("kind"))
    return {
        "channel": channel,
        "kind": _safe_compiler_log_atom(kind),
        "issue_id": _safe_compiler_log_atom(diagnostic.get("issue_id")),
        "actual_action": _safe_compiler_log_atom(
            disposition.get("kind") if isinstance(disposition, dict) else None
        ),
    }


def _resource_omission_log_projection(diagnostic: object) -> dict:
    if not isinstance(diagnostic, dict):
        return {"channel": "resource_omissions", "kind": None, "issue_id": None, "actual_action": None}
    cause = diagnostic.get("cause")
    reason = cause.get("reason") if isinstance(cause, dict) else None
    kind = reason.get("kind") if isinstance(reason, dict) else None
    return {
        "channel": "resource_omissions",
        "kind": _safe_compiler_log_atom(kind),
        "issue_id": None,
        "actual_action": (
            "partially_executed"
            if isinstance(diagnostic.get("partial_execution"), dict)
            else "omitted"
        ),
    }


class ImportedPlugin(BaseModel):
    model_config = ConfigDict(extra="forbid")
    definition: dict
    note: str = Field(default="", max_length=100)


#: The composition choices of one execution: never inherited by a child.
COMPOSITION_CHOICES = ("composition_form", "composition_main_law", "composition_thesis", "composition_thesis_source",
                       "composition_thesis_prompt_digest")


class RunOptions(BaseModel):
    model_config = ConfigDict(extra="forbid")
    stage1_model: str | None = None
    stage2_model: str | None = None
    instruction_lang: Literal["auto", "ja", "en"] | None = None
    ui_lang: str | None = None
    catalog_id: str | None = None
    catalog_mode: Literal["fixed", "auto", "random"] | None = None
    canvas_aspect: str | None = None
    # A child inherits a fitted parent's setting when omitted; "none" clears it.
    canvas_fit: Literal["contain", "none"] | None = None
    render_seed: int | str | None = None
    composition_seed: int | str | None = None
    wild: bool | None = None
    # The sketch before Stage 1: off (the default) or on, when the author asks
    # to draw with a sketch. A sketch text the author edited is used as it
    # stands, without a request.
    sketch: Literal["off", "on"] | None = None
    sketch_text: str | None = Field(default=None, max_length=shipping_defaults()["input"]["max_characters"])
    # Name a new work from its description before drawing it (2026-11-28):
    # the author's setting `auto_title`, which the client sends. A child is
    # never named; it takes its parent's title.
    auto_title: StrictBool | None = None
    # How a description is drawn (SPEC §12.6.7): the stages (the default) or
    # read and draw. Left out, a child takes its parent's.
    route: Literal["stages", "read_and_draw"] | None = None
    # Whether read and draw first decides a composition and laws (SPEC
    # §12.6.7): off (the default) or on. Only read and draw sends it; left
    # out, a child takes its parent's, like the route.
    composition: Literal["off", "on"] | None = None
    composition_form: Literal["one_corner", "all_over", "bands", "dividing_line", "grid", "flock_and_stray", "unequal_triangle"] | None = None
    # The main law the author names (step 2, 2026-11-13): any law but B21.
    composition_main_law: Literal["B1", "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B9", "B10", "B12", "B15",
                                  "C1", "C2", "C3", "C4", "C5", "C6"] | None = None
    # The thesis the author fixes (step 4, 2026-11-14): one sentence of 1 to
    # 400 characters, with no form or main law. Where it came from: written by
    # the author, or one of the theses the composer proposed (with the digest
    # of the request that proposed it).
    composition_thesis: Annotated[str, StringConstraints(strip_whitespace=True, min_length=1, max_length=400)] | None = None
    composition_thesis_source: Literal["author", "proposed"] | None = None
    composition_thesis_prompt_digest: str | None = Field(default=None, max_length=100)
    history_display_label: str | None = None
    batch_line_number: int | None = None
    batch_run_id: str | None = None
    lineage_parent_node_id: str | None = None
    derivation_kind: str | None = None
    derivation_metadata: dict = Field(default_factory=dict)
    count_generation: bool | None = None
    save_history: bool = True
    save_artifacts: bool | None = None
    history_input: str | None = None
    history_source_text: str | None = None
    history_at: int | None = None
    request_idempotency_key: str | None = Field(default=None, max_length=200)
    developer_disable_llm_retries: StrictBool | None = None
    developer_capture_provider_io: StrictBool | None = None
    developer_colors_stage: StrictBool | None = None
    # Plugin definitions carried by an imported DDL export. They are used for
    # this new work only and are never installed.
    imported_plugins: list[ImportedPlugin] | None = Field(default=None, max_length=64)
    # Render limits the caller asks this drawing to run under (ledger I-154).
    # They are bounded by today's settings and never kept as a host option.
    limits: dict[str, int] | None = None


def sketch_request_for(kind: str, options: dict) -> dict:
    """The sketch request of one operation. It is never inherited from a parent."""
    if kind != "description":
        return {"mode": "off"}
    text = (options.get("sketch_text") or "").strip()
    if text:
        return {"mode": "supplied", "text": text}
    return {"mode": options.get("sketch") or "off"}


def sketch_result(record: dict | None) -> dict:
    """Saved sketch columns from what the sketch did in this run."""
    if record is None:
        return {"sketch_text": None, "sketch_grain": None, "sketch_state": "off"}
    state = record.get("state")
    if state in {"supplemented", "supplied"} and record.get("text"):
        return {"sketch_text": record["text"], "sketch_grain": None, "sketch_state": "supplemented"}
    if state == "not_needed":
        return {"sketch_text": None, "sketch_grain": None, "sketch_state": "not_needed"}
    return {"sketch_text": None, "sketch_grain": None, "sketch_state": "fallback"}


def title_result(record: dict | None) -> dict:
    """The automatic title, when this run wrote one. Without the key, a child
    takes its parent's title when it is saved."""
    if record and record.get("state") == "generated" and record.get("text"):
        return {"title": record["text"]}
    return {}


def reading_result(record: dict) -> dict:
    """Saved sketch columns from read and draw's reading (SPEC §12.6.7).

    A reading read or supplied is the work's sketch text, which the author edits
    and draws again from; a run without one saves none.
    """
    state = record.get("reading_state")
    if state in {"read", "supplied"} and record.get("reading_text"):
        return {"sketch_text": record["reading_text"], "sketch_grain": None, "sketch_state": "supplemented"}
    return {"sketch_text": None, "sketch_grain": None, "sketch_state": "fallback" if state == "fallback" else "off"}


_USAGE_COUNTS = ("input_tokens", "output_tokens", "cached_input_tokens")


def _add_provider_usage(context: dict, stage: str, used: dict | None, *, cut: bool = False,
                        reduced: bool = False) -> None:
    """Add one send to its stage's tokens, under the stage it is timed under.

    Every send counts, retries and cut answers included; one whose response
    reported no usage is counted apart, so a total is known to be partial.
    A send whose answer was cut at the output limit, and one the core sent
    with reduced thinking, are counted apart too, under keys a stage without
    one does not carry (2026-11-27, for the generation information).
    """
    entry = context.setdefault("provider_usage", {}).setdefault(
        stage, {"sends": 0, "unreported_sends": 0, **dict.fromkeys(_USAGE_COUNTS)})
    entry["sends"] += 1
    if cut:
        entry["output_limit_cuts"] = entry.get("output_limit_cuts", 0) + 1
    if reduced:
        entry["reduced_sends"] = entry.get("reduced_sends", 0) + 1
    if used is None:
        entry["unreported_sends"] += 1
        return
    for key in _USAGE_COUNTS:
        if used.get(key) is not None:
            entry[key] = (entry[key] or 0) + int(used[key])


def usage_result(record: dict) -> dict:
    """The token columns of a performance from its sends by stage (SPEC §12.5).

    Stage 2 is hole completion and Stage 1 every other send, so the two add up to
    the work's total. A work that sent nothing used 0; a count no send reported
    is None.
    """
    def total(key: str, stages: list[dict]) -> int | None:
        known = [entry[key] for entry in stages if entry[key] is not None]
        if known:
            return sum(known)
        return None if any(entry["sends"] for entry in stages) else 0
    everything = list(record.values())
    stage2 = [entry for name, entry in record.items() if name == "stage2"]
    stage1 = [entry for name, entry in record.items() if name != "stage2"]
    return {"tokens_in": total("input_tokens", everything), "tokens_out": total("output_tokens", everything),
            "tokens_in_stage1": total("input_tokens", stage1), "tokens_out_stage1": total("output_tokens", stage1),
            "tokens_in_stage2": total("input_tokens", stage2), "tokens_out_stage2": total("output_tokens", stage2),
            "provider_usage": deepcopy(record) if record else None}


def _stage1_elapsed_ms(metrics: dict) -> int:
    """Keep the historical display aggregate when the core names stages separately."""
    return sum(metrics.get(stage, 0) for stage in ("stage1", "sketch", "catalog"))


# The provider actions whose system prompt the prompt tab shows, by the name
# the tab gives each stage, in the order a work calls them.
_PROMPT_ORDER = (
    "select_description_catalog", "select_image_catalog", "write_image_ddl", "review_image_ddl",
    "generate_sketch", "generate_normalized_ddl", "read_composition", "choose_laws", "choose_colors",
    "complete_visible_ddl_holes", "read_description", "compose_description", "write_description_ddl",
    "review_description_ddl", "generate_title",
)
_PROMPT_TAGS = (*_PROMPT_ORDER, *(tag for tag in provider_effect_tags() if tag not in _PROMPT_ORDER))
_SYSTEM_PROMPT_STAGE_NAMES = [
    provider_effect("select_description_catalog", "inku.description-color-reading-prompt.v1")["prompt_stage"],
    *(provider_effect(tag)["prompt_stage"] for tag in _PROMPT_TAGS),
]
# The stages whose message the tab shows as sent too (2026-10-13): no other
# view shows what the sketch, the composition reading, the laws stage, the
# color stage and read and draw's reading were given.
_MESSAGE_STAGES = {"sketch", "composition", "laws", "colors", "reading", "description_composition",
                   "catalog", "catalog_reading", "image_catalog", "image_ddl", "image_review", "title"}
# The stages an execution saved before 2026-10-13 kept.
_EARLIER_STAGES = ["stage1", "stage2"]


def record_system_prompt(context: dict, action: dict) -> None:
    """Keep the system prompt this action sends, as it is sent.

    The last attempt of a stage replaces an earlier one, so a retry that
    carried compiler feedback is what the work shows. The sketch, the
    composition reading, the laws stage and the color stage keep the message
    they sent as well. The record lives
    in the execution's saved context and is read only by its owner.
    """
    prompt = (action.get("payload") or {}).get("prompt")
    prompt_id = prompt.get("prompt_id") if isinstance(prompt, dict) else None
    effect = provider_effect(action["tag"], prompt_id if isinstance(prompt_id, str) else None)
    stage = effect["prompt_stage"] if effect else None
    # A record for the reader: an action without a prompt draws as before.
    if stage is None or not isinstance(prompt, dict):
        return
    record = {
        "system": prompt["system"],
        "prompt_id": prompt["prompt_id"],
        "prompt_digest": prompt["prompt_digest"],
        "instruction_language": prompt["instruction_language"],
        "attempt": int(action["identity"]["attempt"]),
    }
    # The record never stops a send: a prompt without a message keeps none.
    message = prompt.get("message")
    if stage in _MESSAGE_STAGES and isinstance(message, str):
        record["message"] = message
    context.setdefault("system_prompts", {})[stage] = record


def system_prompts_view(context: dict) -> dict:
    """What the prompt tab reads from an execution's saved context.

    `stages` names the stages the execution kept, so the tab tells a stage
    that called no model (null) from one drawn before its record began.
    """
    prompts = context.get("system_prompts")
    if not isinstance(prompts, dict):
        return {"recorded": False, "stages": [], **{stage: None for stage in _SYSTEM_PROMPT_STAGE_NAMES}}
    return {
        "recorded": True,
        "stages": list(context.get("system_prompt_stages", _EARLIER_STAGES)),
        **{stage: prompts.get(stage) for stage in _SYSTEM_PROMPT_STAGE_NAMES},
    }


class ProductPipelineEffects:
    def __init__(self, binding: PipelineBinding, manifest: dict):
        from . import db
        self.binding, self.manifest = binding, deepcopy(manifest)
        self.settings = PipelineSettings(binding, manifest,
                                         admin_limits_for=lambda owner: db.get_render_limit_settings())

    def reading_config(self, owner: str, text: str, work: dict | None) -> dict:
        """The config that reads a work's instructions back, as `prepare` builds it.

        Reading draws nothing, so the checks a drawing needs (an offered model,
        a catalog, seeds) are not made: a work whose model is no longer offered
        still reads.
        """
        from .api_core.common import _resolve_instruction_lang

        metadata = (work or {}).get("metadata", {})
        config = self.settings.config_for(owner, work, None)
        requested = metadata.get("instruction_lang_resolved") or metadata.get("instruction_lang_requested") or "auto"
        config["language"] = _resolve_instruction_lang(text, requested, ui_lang=metadata.get("ui_lang"))
        if not (work and "saved_config" in work):
            catalog = resolve_new_work_macro_catalog(self.binding, config, ())
            config["definitions"] = catalog["definitions"]
            config["macro_summaries"] = catalog["macro_summaries"]
        return config

    def prepare(self, owner: str, kind: str, text: str, options: dict, work: dict | None) -> tuple[dict, dict]:
        from . import db
        from .api_core.common import _env_flag, _model_offered_to, _resolve_instruction_lang
        from .render_engines import new_render_seed

        try:
            options = RunOptions.model_validate(options).model_dump(exclude_unset=True)
        except ValidationError as error:
            raise CandidateHostError("invalid_authoring_options") from error
        if kind == "image":
            # Provenance is not drawable text and does not choose the language.
            options.update(wild=False, sketch="off", canvas_fit="contain")
            options.pop("sketch_text", None)
            for key in ("history_input", "history_source_text"):
                options[key] = ""
        requested_limits = options.pop("limits", None)
        metadata = (work or {}).get("metadata", {})
        previous = {}
        for name in ("stage1_model", "stage2_model", "catalog_id", "catalog_mode", "composition_seed", "render_seed",
                     "instruction_lang_requested", "ui_lang", "draw_route", "render_canvas_aspect_id"):
            if metadata.get(name) is not None:
                key = {"instruction_lang_requested": "instruction_lang", "draw_route": "route",
                       "render_canvas_aspect_id": "canvas_aspect"}.get(name, name)
                previous[key] = metadata[name]
        for column, option in (("sketch_requested", "sketch"), ("composition_requested", "composition")):
            if metadata.get(column) is not None:
                previous[option] = "on" if metadata[column] in (1, True, "1") else "off"
        saved_host = ((work or {}).get("saved_config") or {}).get("compiler", {}).get("host", {})
        if saved_host.get("canvas_fit") is not None:
            previous["canvas_fit"] = saved_host["canvas_fit"]
        # Each new run starts with the requested switch, not the parent's.
        # None and omission both mean OFF; saved-score replay has its own path.
        options["wild"] = options.get("wild") is True
        imported_plugins = options.pop("imported_plugins", None)
        if imported_plugins and work and "saved_config" in work:
            raise CandidateHostError("imported_plugins_require_new_work")
        selected = {**previous, **options}
        if any(selected.get(chosen) is not None for chosen in COMPOSITION_CHOICES) and (
            kind != "description" or selected.get("route") != "read_and_draw" or selected.get("composition") != "on"
        ):
            raise CandidateHostError("invalid_authoring_options")
        if selected.get("composition_thesis") is None:
            if selected.get("composition_thesis_source") is not None or \
                    selected.get("composition_thesis_prompt_digest") is not None:
                raise CandidateHostError("invalid_authoring_options")
        elif selected.get("composition_form") is not None or selected.get("composition_main_law") is not None or (
                (selected.get("composition_thesis_source") == "proposed")
                != (selected.get("composition_thesis_prompt_digest") is not None)):
            # A refinement changes one thing; a proposed thesis names its request.
            raise CandidateHostError("invalid_authoring_options")
        # Request save metadata belongs to this operation, not to its parent.
        for key in ("request_idempotency_key", "history_at", "history_input", "history_source_text"):
            if key not in options:
                selected.pop(key, None)
        if "lineage_parent_node_id" not in options and ((work or {}).get("result") or {}).get("lineage_node_id"):
            selected["lineage_parent_node_id"] = work["result"]["lineage_node_id"]
        config = self.settings.config_for(owner, work, requested_limits)
        # Images use the requested or UI language; their source note is not a language hint.
        language = _resolve_instruction_lang("" if kind == "image" else text, selected.get("instruction_lang") or "auto", ui_lang=selected.get("ui_lang"))
        # Plugin summaries are selected in the work's instruction language.
        config["language"] = language
        # A run that keeps the work's DDL keeps the definitions it was drawn
        # with. A run that writes new DDL from the description offers the
        # plugins enabled now, as a new work does: a plugin switched off is not
        # written again into a work drawn from a selected one (2026-11-05).
        from .macro_catalog import work_plugin_context
        if work and "saved_config" in work:
            if work.get("plugin_context_bytes"):
                work_kind, stored = "saved", work["plugin_context_bytes"]
            elif work.get("plugin_snapshot_bytes"):
                work_kind, stored = "execution", work["plugin_snapshot_bytes"]
            else:
                work_kind = "saved"
                stored = json.dumps({"config": work["saved_config"], "macro_catalog": work.get("macro_catalog", {})},
                                    ensure_ascii=False).encode()
            current = self.settings.config_for(owner, None, requested_limits)
            catalog = work_plugin_context(work_kind=work_kind, language=language, config=config, stored_bytes=stored,
                                          draw_kind="description" if kind == "description" else None,
                                          manifest_config=current)
        else:
            catalog = work_plugin_context(work_kind="new", language=language, config=config,
                                          imported=imported_plugins or ())
        config["definitions"] = catalog["definitions"]
        config["macro_summaries"] = catalog["summaries"]
        config["compiler"] = catalog["compiler"]
        # Server history records catalog digests without the algorithm prefix;
        # the value and all decisions come from core.
        stored_locks = [{**lock, "digest": lock["digest"].removeprefix("sha256:")} for lock in catalog["locks"]]
        catalog_context = {"definition_locks": stored_locks, "diagnostics": catalog["diagnostics"]}
        if selected.get("canvas_aspect") is not None and not (kind == "image" and selected["canvas_aspect"] == "image"):
            config = select_canvas(config, self.binding.canvas_registry, selected["canvas_aspect"])
        seed = selected.get("render_seed")
        seed = new_render_seed() if seed is None else int(seed)
        composition_seed = selected.get("composition_seed")
        catalogs = color_catalogs()
        parent_catalog_id = metadata.get("render_color_catalog_id") or metadata.get("catalog_id")
        parent_color_map = metadata.get("render_color_map")
        if not isinstance(parent_color_map, dict) or not parent_color_map:
            parent_color_map = None
        catalog_id = selected.get("catalog_id") or config["compiler"]["host"]["resolved_catalog_id"]
        mode = selected.get("catalog_mode") or "fixed"
        if mode == "random":
            catalog_id = secrets.choice([entry["id"] for entry in catalogs if entry["id"] != catalog_id])
        if get_color_catalog(catalog_id) is None and not (mode == "fixed" and catalog_id == parent_catalog_id):
            raise CandidateHostError("unknown_color_catalog")
        model_settings = db.get_model_settings()
        actor = db.get_user(owner, model_settings=model_settings)
        # One model draws both stages (2026-09-30, the author). A request that
        # still names two keeps the Stage 1 one; one that names only Stage 2
        # (hand-written DDL, the old compose URL) is the one model; none takes
        # the account's model. The work still records both keys, now equal.
        # The request's model comes before a saved work's record: a fork that
        # names only Stage 2 (the layout options) was otherwise drawn with the
        # parent's Stage 1 (2026-11-06, the author: those draw with the input
        # panel's conditions). A fork that names none keeps the parent's.
        model_ref = (options.get("stage1_model") or options.get("stage2_model")
                     or selected.get("stage1_model") or selected.get("stage2_model"))
        if kind == "image" and not model_ref:
            actor_models = (actor or {}).get("model_settings") or {}
            vision_model = actor_models.get("vision_model")
            vision_provider = actor_models.get("vision_provider")
            model_ref = f"{vision_provider}:{vision_model}" if vision_provider and vision_model else vision_model
            if not model_ref:
                raise CandidateHostError("image_model_not_vision")
        model = resolved_drawing_model(model_ref, actor, model_settings=model_settings)
        from .model_settings import normalize_user_model_settings, provider_for_model, qualify_model_ref
        user_models = ((actor or {}).get("model_settings") or
                       normalize_user_model_settings({}, providers=model_settings.get("providers", {})))
        resolution_settings = {
            **model_settings,
            "stage1_provider": user_models["stage1_provider"],
            "stage1_model": user_models["stage1_model"],
            "stage2_provider": user_models["stage1_provider"],
            "stage2_model": user_models["stage1_model"],
        }
        provider, model_id = provider_for_model(model, stage="stage1", settings=resolution_settings,
                                                normalized_user=user_models, normalized_settings=model_settings)
        model = qualify_model_ref(provider, model_id, resolution_settings)
        selected.update(
            stage1_model=model,
            stage2_model=model,
            render_seed=str(seed), catalog_mode=mode,
            instruction_lang=selected.get("instruction_lang") or "auto",
            instruction_lang_resolved=language, catalog_id=catalog_id,
        )
        # Refused before anything runs rather than when the stage calls out. A
        # description is read by Stage 1; hand-written DDL reaches only Stage 2,
        # which completes its holes. The laws stage from a saved work is sent
        # with Stage 1's model, as a description run's is.
        from .chatgpt_store import ChatGPTError
        selected.pop("chatgpt_profile", None)
        selected.pop("chatgpt_generation", None)
        reads_images_for_config = False
        try:
            if provider == "chatgpt":
                from .chatgpt_provider import pin
                selected["chatgpt_profile"], selected["chatgpt_generation"] = pin(owner)
                model_settings = {**model_settings, "chatgpt_profile_id": selected["chatgpt_profile"],
                                  "chatgpt_generation": selected["chatgpt_generation"]}
            def reads_images() -> bool:
                from .model_settings import send_target
                return (_model_offered_to(actor, model, stage="stage1", purpose="vision", settings=model_settings,
                                          operation="vision", resolved=(provider, model_id), normalized_settings=model_settings) if provider == "chatgpt"
                        else send_target(model, stage="stage1", settings=model_settings, operation="vision_advice",
                                         normalized_settings=model_settings, user_settings=user_models)["offered"])
            if kind == "image" and not reads_images():
                raise CandidateHostError("image_model_not_vision")
            if kind == "description" and selected.get("route") == "read_and_draw":
                reads_images_for_config = reads_images()
            # Both stages draw with the one resolved model, and the check is
            # given that resolution, so the stage does not change its answer:
            # asking once spares a second ChatGPT check (11-28 review D4).
            if kind != "image" and not _model_offered_to(
                actor, model, stage="stage1" if kind == "description" else "stage2", purpose="llm",
                settings=model_settings, operation="pipeline",
                resolved=(provider, model_id), normalized_settings=model_settings
            ):
                raise CandidateHostError("model_not_offered")
        except ChatGPTError as error:
            code = "chatgpt_transport_unavailable" if error.failure in {"transport_unavailable", "transport_timeout"} else error.code
            raise CandidateHostError(code) from None
        # The core receives the already selected host values and the complete
        # inherited policy. Server retains model, plugin and random selection.
        core_parent = deepcopy(config)
        if options.get("developer_colors_stage") is True:
            core_parent["colors"] = {}
        composition = core_parent.get("composition")
        composition_read = composition.get("read", True) if isinstance(composition, dict) else True
        answer = saved_work({
            "action": "pipeline_manifest",
            "kind": "ddl" if kind == "direct_ddl" else kind,
            "language": language,
            "canvas_format_id": core_parent["compiler"]["host"]["canvas_format_id"],
            "catalog": {"id": catalog_id, "mode": "auto" if mode == "auto" else "fixed"},
            "render_seed": str(seed),
            "composition_seed": None if composition_seed is None else str(int(composition_seed)),
            "canvas_fit": selected.get("canvas_fit"),
            "composition_read": composition_read,
            "definitions": core_parent.get("definitions", []),
            "macro_summaries": core_parent.get("macro_summaries", []),
            "route": selected.get("route") or "stages",
            "reads_images": reads_images_for_config,
            "parent": {"config": core_parent, "catalog_id": parent_catalog_id, "color_map": parent_color_map},
        })
        if answer.get("outcome") != "ok":
            raise CandidateHostError(answer.get("code", "invalid"))
        config = answer["config"]
        color_maps = answer["color_maps"]
        selected["catalog_id"] = answer["catalog_id"]
        _apply_developer_options(config, options, developer_mode=_env_flag("INKU_DEVELOPER_MODE"))
        if options.get("developer_colors_stage") is True:
            config["colors"]["render_seed"] = str(seed)
        selected["developer_disable_llm_retries"] = options.get("developer_disable_llm_retries") is True
        selected["developer_capture_provider_io"] = options.get("developer_capture_provider_io") is True
        selected["developer_colors_stage"] = options.get("developer_colors_stage") is True
        # Present from the start, so a work whose stage never called a model
        # reads as "not sent" and one drawn before the record as "not recorded".
        return config, {"host_options": selected, "color_maps": color_maps, "macro_catalog": catalog_context,
                        "parent_catalog_name": metadata.get("render_color_catalog_name"),
                        "parent_catalog_sub": metadata.get("render_color_catalog_sub"),
                        "system_prompts": {}, "system_prompt_stages": list(_SYSTEM_PROMPT_STAGE_NAMES),
                        "render_limits_source": self.settings.limits_source(work, requested_limits),
                        "auto_catalog": kind in {"description", "image"} and mode == "auto",
                        "sketch_request": sketch_request_for(kind, options), "input_kind": kind, "metrics": {}}

    def provider_for(self, owner: str, context: dict, images: list[str] | None = None):
        from . import db
        from .api_core.state import _increment_stage_stat
        options = context.get("host_options", {})
        configured = self.manifest["provider"]
        def perform(action):
            from .chatgpt_runtime import execution_cancel
            # The reading, the laws stage and the color stage use Stage 1's limits and are timed apart from it.
            recorded = provider_stage_record(action["tag"])
            def received_bytes(count):
                context["provider_receiving"] = {"action": action["tag"],
                    "attempt": int(action["identity"]["attempt"]), "bytes": count}

            # The core names each effect's answer class and budget; the manifest
            # may replace the budget of its class (2026-11-27).
            budget_class, budget = answer_budget(action["tag"])
            max_tokens = {"written_ddl": configured.get("image_max_tokens", budget),
                          "stage1": configured.get("stage1_max_tokens", configured.get("max_tokens", budget)),
                          "stage2": configured.get("max_tokens", budget)}[budget_class]
            transport = SingleAttemptProvider(ProviderOptions(
                settings=db.get_model_settings(), settings_normalized=True, stage1_model=options.get("stage1_model", configured["stage1_model"]),
                stage2_model=options.get("stage2_model", configured["stage2_model"]),
                max_tokens=max_tokens,
                max_response_bytes=self.manifest["pipeline"]["prompt_limits"]["max_response_bytes"],
                chatgpt_owner=owner, chatgpt_profile=options.get("chatgpt_profile"),
                chatgpt_generation=options.get("chatgpt_generation"),
                chatgpt_cancel=execution_cancel(owner, context["execution_id"], chatgpt=True) if options.get("chatgpt_profile") and context.get("execution_id") else None,
                execution_cancel=execution_cancel(owner, context["execution_id"]) if context.get("execution_id") else None,
            ), images=images, on_bytes=received_bytes, observation=(
                ProviderObservationStore(
                    db.engine,
                    limit=max(16 * 1024 * 1024, self.manifest["pipeline"]["prompt_limits"]["max_response_bytes"]),
                ),
                owner,
                context["execution_id"],
            ) if options.get("developer_capture_provider_io") is True else None)
            record_system_prompt(context, action)
            _increment_stage_stat("submitted")
            try:
                result = transport(action)
            finally:
                context.pop("provider_receiving", None)
            if result["tag"] != "provider_failed":
                _increment_stage_stat("completed")
            elif result["failure"] == "transport_timeout":
                _increment_stage_stat("timed_out")
            else:
                _increment_stage_stat("failed")
            metrics = context.setdefault("metrics", {})
            metrics[recorded] = metrics.get(recorded, 0) + int(result["elapsed_ms"])
            _add_provider_usage(context, recorded, getattr(transport, "usage", None),
                                cut=result.get("read") is not None, reduced=action.get("thinking") == "reduced")
            used = getattr(transport, "usage", None) or {}
            send = {
                "action": action["tag"], "attempt": int(action["identity"]["attempt"]),
                "input_tokens": used.get("input_tokens"), "output_tokens": used.get("output_tokens"),
                "usage_reported": getattr(transport, "usage", None) is not None,
            }
            # A retry the core sent with reduced thinking after a cut answer.
            if action.get("thinking") is not None:
                send["thinking"] = action["thinking"]
            safe_detail = getattr(transport, "chatgpt_failure_detail", None)
            if result["tag"] == "provider_failed" and safe_detail:
                send.update(action_id=str(action["identity"]["action_id"]), stage=recorded,
                            elapsed_ms=int(result["elapsed_ms"]), failure=result["failure"], diagnostic=safe_detail)
            context.setdefault("provider_sends", []).append(send)
            if result["tag"] == "provider_failed":
                context["provider_failure"] = {
                    "failure": result["failure"],
                    "stage": recorded,
                    "attempt": int(action["identity"]["attempt"]),
                    "elapsed_ms": int(result["elapsed_ms"]),
                }
                detail = getattr(transport, "failure_detail", None)
                if result["failure"] == "provider_rejected" and detail in {"credentials_unavailable", "observation_incomplete"}:
                    context["provider_failure"]["detail"] = detail
                # An answer cut at the output limit is named by the core, from
                # the reading this send relays (`read`), in its failure events.
                if safe_detail:
                    context["provider_failure"].update(chatgpt=safe_detail, action_id=str(action["identity"]["action_id"]))
            else:
                context.pop("provider_failure", None)
            return result
        return perform

    def provider_observations(self, owner: str, execution_id: str) -> list[dict]:
        from . import db
        return ProviderObservationStore(db.engine, limit=16 * 1024 * 1024).read_execution(owner, execution_id)

    def render_options(self, snapshot: dict, context: dict, command: dict) -> dict:
        if set(command) != {"tag"}:
            raise CandidateHostError("unsupported_performance_option")
        if snapshot.get("delivery") is None or snapshot["delivery"].get("score") is None:
            raise CandidateHostError("score_not_ready")
        render = self.settings.render_for(snapshot)
        host = snapshot["delivery"]["compiler_options"]["host"]
        options = context["host_options"]
        render["options"]["resolved_color_map"] = context["color_maps"][host["resolved_catalog_id"]]
        render["options"]["render_seed"] = options["render_seed"]
        render["options"]["wild"] = options.get("wild") is True
        context["performance_options"] = deepcopy(render["options"])
        return render

    def image_review_options(self, snapshot: dict, context: dict) -> dict:
        render = self.settings.render_for({"delivery": {"compiler_options": snapshot["config"]["compiler"]}})
        host = snapshot["config"]["compiler"]["host"]
        render["options"].update(
            resolved_color_map=context["color_maps"][host["resolved_catalog_id"]],
            render_seed=context["host_options"]["render_seed"], wild=False,
        )
        return render

    def save_result(self, owner: str, snapshot: dict, context: dict, rendered: dict) -> dict:
        from . import db
        db.require_background_write()
        from .api_core.common import _build_number
        from .api_core.rendering import _output_prefix, _render_warnings, _submit_history_artifact_save, _SRGB_COLOR_PROFILE
        from .api_core.thumbnails import submit_thumbnail_build
        from .layer_versions import DDL_ENGINE_VERSION, DDL_VERSION

        score = snapshot["delivery"]["score"]
        document = snapshot["document"]
        settings = context["host_options"]
        performance = context["performance_options"]
        compiler = snapshot["delivery"]["compiler_options"]
        catalog_id = compiler["host"]["resolved_catalog_id"]
        catalog = get_color_catalog(catalog_id)
        catalog_name = catalog["name"] if catalog is not None else context.get("parent_catalog_name") or catalog_id
        catalog_sub = catalog["sub"] if catalog is not None else context.get("parent_catalog_sub") or ""
        metrics = context.get("metrics", {})
        render_metadata = rendered["metadata"]
        registry = self.binding.canvas_registry
        canvas = next(entry for entry in registry["registry"]["formats"] if entry["id"] == performance["canvas_aspect_id"])
        maxima = compiler["operational_resource_budget"]["maximum"]
        limits = {"max_expanded_primitives": maxima["primitive_marks"],
                  "max_expanded_per_instruction": maxima["maximum_per_template_primitive_marks"],
                  "schema_count_max": maxima["maximum_resolved_count"], "max_instructions": maxima["object_templates"]}
        result = {
            "description": context["committed_description"], "ddl": document["source"],
            "score": score, "svg": rendered["svg"], "stage1_model": settings["stage1_model"], "stage2_model": settings["stage2_model"],
            "elapsed_stage1_ms": _stage1_elapsed_ms(metrics), "elapsed_stage2_ms": metrics.get("stage2", 0),
            "elapsed_total_ms": sum(metrics.values()), **usage_result(context.get("provider_usage") or {}), "thinking": None,
            **sketch_result(snapshot.get("sketch")),
            **title_result(snapshot.get("title")),
            "ddl_version": DDL_VERSION, "ddl_engine_version": DDL_ENGINE_VERSION,
            "render_build_number": _build_number(), "render_engine_id": render_metadata["render_engine_id"],
            "render_engine_version": render_metadata["render_engine_version"], "catalog_id": catalog_id,
            "render_color_catalog_id": catalog_id, "render_color_catalog_name": catalog_name,
            "render_color_catalog_sub": catalog_sub, "render_color_map": performance["resolved_color_map"],
            "render_color_profile": dict(_SRGB_COLOR_PROFILE),
            "render_canvas_aspect": canvas["id"], "render_canvas_aspect_id": canvas["id"],
            "render_canvas_aspect_ratio": canvas["width_units"] / canvas["height_units"],
            "render_seed": int(settings["render_seed"]), "render_wild": performance["wild"],
            "composition_seed": None if compiler["composition_seed"] is None else int(compiler["composition_seed"]),
            "instruction_lang_requested": settings["instruction_lang"], "instruction_lang_resolved": settings["instruction_lang_resolved"],
            "ui_lang": settings.get("ui_lang"), "render_limits": limits,
            "render_limits_source": context.get("render_limits_source"),
            "pipeline_variation_id": snapshot["variation_id"], "pipeline_revision": snapshot["authority"]["revision"],
        }
        description_ddl = snapshot.get("description_ddl")
        if snapshot.get("catalog_reading") is not None:
            result["catalog_reading"] = deepcopy(snapshot["catalog_reading"])
        if description_ddl is not None:
            # The work keeps its record with its config (the history link); the
            # reading stands where a sketch does, so the author reads and edits it there.
            result.update(description_ddl=deepcopy(description_ddl), **reading_result(description_ddl),
                          elapsed_read_and_draw_ms=metrics.get("read_and_draw", 0))
        image_ddl = snapshot.get("image_ddl") or context.get("image_ddl")
        if image_ddl is not None:
            result.update(image_ddl=deepcopy(image_ddl), image_provenance=context.get("image_provenance", ""),
                          elapsed_image_ms=metrics.get("image", 0))
        if context.get("input_kind") == "description":
            route = settings.get("route") or "stages"
            result.update(
                draw_route=route,
                sketch_requested="0" if context["sketch_request"].get("mode") == "off" else "1",
                # With a plan always passes the composition, laws and colors.
                composition_requested="1" if route == "stages" or settings.get("composition") == "on" else "0",
            )
        from .verified_model_catalog import core_catalog
        options_record = {**result, "catalog_mode": settings.get("catalog_mode"),
                          "render_wild": "1" if result["render_wild"] else "0"}
        result["draw_options"] = core_catalog("options_of_work", record=options_record)["options"]
        result["render_hash"] = db.render_hash_for_item({**result, "input": result["description"]})
        result["render_hash_short"] = db.render_hash_short(result["render_hash"])
        result["render_diagnostics"] = render_metadata.get("execution")
        result["resource_execution"] = render_metadata.get("resource_execution")
        pipeline_diagnostics = {
            "upstream_diagnostics": snapshot["delivery"]["upstream_diagnostics"],
            "downstream_diagnostics": snapshot["delivery"]["downstream_diagnostics"],
            "resource_omissions": snapshot["delivery"]["resource_omissions"],
            "relation_omissions": snapshot["delivery"]["relation_omissions"],
            "render_diagnostics": result["render_diagnostics"],
            "resource_execution": result["resource_execution"],
        }
        # Kept with the work only when the core raised any, so a work without
        # warnings saves the diagnostics it always did.
        warnings = _render_warnings(render_metadata, "pipeline performance")
        if warnings:
            result["render_warnings"] = pipeline_diagnostics["render_warnings"] = warnings
        work_plugins: list[str | dict[str, str]] = []
        for item in (snapshot.get("config") or {}).get("definitions") or []:
            if not isinstance(item, dict) or not isinstance(item.get("namespace"), str):
                continue
            identifier = item.get("id") or item.get("heading")
            if not isinstance(identifier, str):
                continue
            qualified = f"{item['namespace']}.{identifier}"
            if item.get("schema") == "inku.macro-definition.v2":
                import unicodedata
                names = item.get("names") or {}
                for language in ("ja", "en"):
                    for name in names.get(language) or []:
                        if isinstance(name, str):
                            visible = " ".join(unicodedata.normalize("NFKC", name).lower().split())
                            work_plugins.append({"name": visible, "qualified_name": qualified})
            else:
                work_plugins.extend([qualified, *[f"{item['namespace']}.{alias}" for alias in item.get("aliases") or []
                                                  if isinstance(alias, str)]])
        pipeline_diagnostics["plugin_diagnostics"] = explain_plugin_diagnostics(
            self.binding, document["source"], pipeline_diagnostics["upstream_diagnostics"], work_plugins
        )
        result["compiler_outcome"] = snapshot["delivery"]["outcome"]
        result["pipeline_diagnostics"] = pipeline_diagnostics
        compiler_channels = ("upstream_diagnostics", "downstream_diagnostics")
        _logger.info(
            "pipeline_compiler_outcome %s",
            json.dumps(
                {
                    "execution_id": snapshot["execution_id"],
                    "variation_id": snapshot["variation_id"],
                    "revision": snapshot["authority"]["revision"],
                    "source_digest": snapshot["delivery"]["source_digest"],
                    "compiler_outcome": result["compiler_outcome"],
                    "diagnostic_counts": {
                        key: len(pipeline_diagnostics[key])
                        for key in (
                            "upstream_diagnostics",
                            "downstream_diagnostics",
                            "resource_omissions",
                            "relation_omissions",
                        )
                    },
                    "diagnostics": [
                        _compiler_diagnostic_log_projection(channel, diagnostic)
                        for channel in compiler_channels
                        for diagnostic in pipeline_diagnostics[channel]
                    ] + [
                        _resource_omission_log_projection(diagnostic)
                        for diagnostic in pipeline_diagnostics["resource_omissions"]
                    ],
                },
                sort_keys=True,
                separators=(",", ":"),
            ),
        )
        if settings.get("save_history") is False:
            if settings.get("count_generation") is not False:
                result["user_generation_count"] = db.increment_user_generation_count(owner)
            return result
        idempotency = _performance_idempotency(settings, snapshot, result["render_hash"])
        at = settings.get("history_at")
        if at is None:
            at = int(time.time() * 1000)
        item_id = str(uuid.uuid4())
        parent = settings.get("lineage_parent_node_id")
        if parent is None and context.get("parent_legacy_history_id"):
            items = db.get_items(owner, [context["parent_legacy_history_id"]])
            parent = items[0].get("lineage_node_id") if items else None
        item_values = {
            **result, "id": item_id, "user_id": owner, "at": at,
            "input": settings.get("history_input") if settings.get("history_input") is not None else result["description"],
            "output_path": str(_output_prefix(owner, item_id, at)),
            "source_text": settings.get("history_source_text") if settings.get("history_source_text") is not None else result["description"],
            "elapsed_ms": result["elapsed_total_ms"], "idempotency_key": idempotency,
            "catalog_mode": settings["catalog_mode"], "display_label": settings.get("history_display_label"),
            "batch_line_number": settings.get("batch_line_number"), "batch_run_id": settings.get("batch_run_id"),
            "lineage_parent_node_id": parent,
            "derivation_kind": (settings.get("derivation_kind") or ("ddl_edit" if context.get("derivation_kind") in {"legacy_ddl_fork", "variation_ddl_fork"} else "description_edit")) if parent else None,
            "derivation_metadata": settings.get("derivation_metadata", {}),
        }
        store = VariationAuthorityStore(db.engine)
        actor = db._actor_of(owner)
        with db.SessionLocal.begin() as session:
            item = db.add_item(item_values, session=session, actor=actor)
            if item.get("_idempotent_replay"):
                link = store.history_link(owner, item["id"], connection=session.connection())
                if link is None or link["variation_id"] != snapshot["variation_id"] or link["revision"] != snapshot["authority"]["revision"]:
                    raise CandidateHostError("idempotency_conflict")
            store.link_history(owner, item["id"], snapshot["variation_id"],
                               snapshot["authority"]["revision"], snapshot["delivery"]["source_digest"],
                               snapshot=snapshot, context=context,
                               pipeline_diagnostics=pipeline_diagnostics,
                               render={"canvas": performance["canvas"], "clip": self.manifest["render"]["clip"]},
                               connection=session.connection())
            if not item.get("_idempotent_replay") and settings.get("count_generation") is not False:
                result["user_generation_count"] = db.increment_user_generation_count(owner, session=session)
        result.update({"history_id": item["id"], "history_at": item["at"], "draw_options": item["draw_options"],
                       **{key: item.get(key) for key in ("lineage_node_id", "lineage_parent_node_id", "derivation_kind", "description_hash")}})
        if not item.get("_idempotent_replay"):
            if settings.get("save_artifacts") is not False:
                _submit_history_artifact_save(item)
                submit_thumbnail_build(item)
        return result

    def replay(self, owner: str, request: dict, work: dict | None) -> dict:
        """Perform raw compact Score; the route has already authorized work access."""
        from . import db
        from .api_core.common import _build_number
        from .api_core.rendering import (
            _limits_for_render, _render_warnings, _SRGB_COLOR_PROFILE,
            _generated_svg_limit_bytes, _validate_generated_svg, _svg_limit_binding_unavailable,
        )
        from .render_engines import new_render_seed
        from .api_core.state import _render_capacity
        from .layer_versions import DDL_ENGINE_VERSION, DDL_VERSION
        from .limits import LIMIT_FIELD_NAMES

        if self.binding.render_saved is None:
            raise CandidateHostError("binding_saved_performance_unavailable")
        # Only a server-owned history link attests a stored policy. Arbitrary
        # request Score and manually imported history cannot grant themselves
        # a larger resource budget.
        if work and work.get("pipeline_variation_id"):
            policy = deepcopy(work["score"]["resource_policy"])
        else:
            compiler = self.settings.config_for(owner, None)["compiler"]
            policy = {"hard_policy": compiler["hard_resource_policy"],
                      "operational_budget": compiler["operational_resource_budget"]}
        limits, limits_source = _limits_for_render(work, request.get("limits"))
        four_limits = {name: getattr(limits, name) for name in LIMIT_FIELD_NAMES}
        mapping = {"primitive_marks": "max_expanded_primitives",
                   "maximum_per_template_primitive_marks": "max_expanded_per_instruction",
                   "maximum_resolved_count": "schema_count_max", "object_templates": "max_instructions"}
        maximum = policy["operational_budget"]["maximum"]
        maximum.update({field: four_limits[name] for field, name in mapping.items()})
        score = request["score"]
        canvas = score.get("canvas", "square")
        canvas = canvas.get("aspect", "square") if isinstance(canvas, dict) else canvas
        canvas = request.get("canvas_aspect") or (work or {}).get("render_canvas_aspect_id") or canvas
        registry = self.binding.canvas_registry
        entry = next((entry for entry in registry["registry"]["formats"] if entry["id"] == canvas), None)
        if entry is None:
            raise CandidateHostError("unknown_canvas_format")
        snapshot_colors = (work or {}).get("render_color_map")
        catalog_id = ((work or {}).get("render_color_catalog_id") or (work or {}).get("catalog_id")) if snapshot_colors else request.get("catalog_id")
        catalog_id = catalog_id or "default"
        catalog = get_color_catalog(catalog_id)
        if not snapshot_colors and catalog is None:
            raise CandidateHostError("unknown_color_catalog")
        colors = deepcopy(snapshot_colors) if snapshot_colors else render_color_map_for_catalog(catalog_id)
        seed = request.get("render_seed")
        seed = new_render_seed() if seed is None else seed
        composition_seed = request.get("composition_seed")
        options = deepcopy(self.manifest["render"]["options"])
        height = options["canvas"]["height"]
        options.update(resolved_color_map=colors, catalog_id=catalog_id,
                       canvas={"width": round(height * entry["width_units"] / entry["height_units"]), "height": height},
                       canvas_aspect_id=canvas, render_seed=seed, composition_seed=composition_seed,
                       wild=request.get("wild", False), svg_profile=request.get("svg_profile", "display"),
                       error_policy="omit_and_continue")
        payload = {"request": {"score": score, "options": options}, "hard_policy": policy["hard_policy"],
                   "operational_budget": policy["operational_budget"], "clip": self.manifest["render"]["clip"]}
        if work and work.get("pipeline_variation_id"):
            from .saved_work import saved_work
            linked = VariationAuthorityStore(db.engine).read_linked_history(work.get("user_id") or owner, work["id"])
            if linked is None:
                raise CandidateHostError("linked_history_context_unavailable")
            history = {**work, "score": score}
            overrides = {"render_seed": seed, "composition_seed": composition_seed,
                         "wild": request.get("wild", False), "svg_profile": request.get("svg_profile", "display"),
                         "catalog_id": catalog_id, "color_map": colors,
                         "canvas_aspect_id": canvas, "canvas_height": height}
            answer = saved_work({"action": "render_request", "bytes": linked.fork_context_bytes.decode("utf-8"),
                                 "history": history, "overrides": overrides})
            if answer.get("outcome") != "ok":
                raise CandidateHostError("linked_history_context_unavailable")
            payload = answer["request"]
            # Server still owns policy and request-limit overrides.
            payload["hard_policy"] = policy["hard_policy"]
            payload["operational_budget"] = policy["operational_budget"]
            options = payload["request"]["options"]
        with _render_capacity(owner):
            render_saved = getattr(self.binding, "render_saved_with_svg_limit", None)
            if not callable(render_saved):
                raise _svg_limit_binding_unavailable()
            svg_limit = _generated_svg_limit_bytes()
            output_bytes, svg = render_saved(_bytes(payload), svg_limit)
            rendered = json.loads(output_bytes)
            if "error" not in rendered:
                if not isinstance(svg, str) or rendered.get("svg") != "":
                    raise CandidateHostError("invalid_render_boundary")
                _validate_generated_svg(svg, svg_limit)
                rendered = {**rendered, "svg": svg}
        if "error" in rendered:
            # The code is the answer; the core's reason is for the log only.
            _logger.warning("saved replay refused: %s: %s", rendered["error"], rendered.get("message"))
            raise CandidateHostError(rendered["error"])
        metadata = rendered["metadata"]
        result = {"score": score, "svg": rendered["svg"], "catalog_id": catalog_id,
                  "ddl_version": DDL_VERSION, "ddl_engine_version": DDL_ENGINE_VERSION,
                  "render_build_number": _build_number(), "render_color_profile": dict(_SRGB_COLOR_PROFILE),
                  "render_engine_id": metadata["render_engine_id"], "render_engine_version": metadata["render_engine_version"],
                  "render_color_catalog_id": catalog_id,
                  "render_color_catalog_name": (work or {}).get("render_color_catalog_name") or (catalog or {}).get("name", catalog_id),
                  "render_color_catalog_sub": (work or {}).get("render_color_catalog_sub") or (catalog or {}).get("sub", ""),
                  "render_color_map": colors, "render_color_source": "snapshot" if snapshot_colors else "catalog",
                  "render_canvas_aspect": canvas, "render_canvas_aspect_id": canvas,
                  "render_canvas_aspect_ratio": entry["width_units"] / entry["height_units"],
                  "render_seed": seed, "composition_seed": composition_seed, "render_wild": options["wild"],
                  "render_limits": four_limits, "render_limits_source": limits_source,
                  "render_diagnostics": metadata.get("execution"), "resource_execution": metadata.get("resource_execution")}
        warnings = _render_warnings(metadata, "saved replay")
        if warnings:
            result["render_warnings"] = warnings
        result["render_hash"] = db.render_hash_for_item(result)
        result["render_hash_short"] = db.render_hash_short(result["render_hash"])
        return result
