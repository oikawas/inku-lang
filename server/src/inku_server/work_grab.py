"""Move the things of one saved work's picture by hand, and save the picture as a child.

The Server keeps no draft. The caller holds the list of moves and sends it each
time; the moves are made again from the saved work, so nothing it draws (a
Score, an SVG) is taken from the caller. What a move does to the instructions
and to the Score is the shared core's (``chunk_moves.rs``, actions ``grab_map``
and ``shift``), as on iPhone and Android. No model is asked.
"""

from __future__ import annotations

import importlib
import json
import uuid
from dataclasses import dataclass, field
from typing import Any

from .error_detail import coded_detail


class GrabRefused(ValueError):
    """Why a move is not made: the core's reason or the Server's, and which move it was."""

    def __init__(self, reason: str, message: str = "", *, move: int | None = None):
        super().__init__(message or reason.replace("_", " "))
        self.reason = reason
        self.move = move

    @property
    def detail(self) -> dict:
        return coded_detail("grab_refused", str(self), reason=self.reason, move=self.move)


@dataclass(frozen=True)
class GrabFacts:
    """What the core reads beside the instructions and the Score."""

    config: dict[str, Any]
    own_record: dict[str, Any] | None
    inherited_record: dict[str, Any] | None
    derivation_kind: str | None


@dataclass(frozen=True)
class GrabScene:
    """The instructions and the Score after ``moves``.

    ``moves`` can be sent again as they are: each names the lines and the amount
    the thing really went. ``records`` are the core's own records of them, which
    the lineage edge keeps.
    """

    facts: GrabFacts
    ddl: str
    score: dict[str, Any]
    moves: list[dict[str, Any]] = field(default_factory=list)
    records: list[dict[str, Any]] = field(default_factory=list)


def _ask(action: str, facts: GrabFacts, ddl: str, *, move: int | None = None, **fields: Any) -> dict[str, Any]:
    native = importlib.import_module("inku_render")
    request = {"action": action, "config": facts.config, "ddl": ddl, "own_record": facts.own_record,
               "inherited_record": facts.inherited_record, "derivation_kind": facts.derivation_kind, **fields}
    answer = json.loads(native.pipeline_chunk_moves(
        json.dumps(request, ensure_ascii=False, allow_nan=False).encode("utf-8")))
    if answer.get("outcome") == "ok":
        return answer
    if answer.get("outcome") == "refused":
        raise GrabRefused(str(answer.get("reason")), str(answer.get("detail") or ""), move=move)
    # A request the core cannot read -- lines the instructions do not have --
    # answers `error` alone.
    if answer.get("error") == "invalid_request":
        raise GrabRefused("invalid_request", move=move)
    raise RuntimeError(f"chunk moves core ({action}): {answer.get('error')}")


def moved_scene(facts: GrabFacts, ddl: str, score: dict[str, Any], moves: list[dict[str, Any]]) -> GrabScene:
    """Make the moves in order. Each names its lines, and ``dx``/``dy`` or ``at``/``about``."""
    made, records = [], []
    for index, move in enumerate(moves):
        to = {key: value for key, value in move.items() if key != "lines"}
        answer = _ask("shift", facts, ddl, move=index, score=score, lines=move["lines"], to=to)
        ddl, score, record = answer["ddl"], answer["score"], answer["move"]
        made.append({"lines": move["lines"], "dx": record["dx"], "dy": record["dy"]})
        records.append(record)
    return GrabScene(facts, ddl, score, made, records)


def grab_map(scene: GrabScene, render: dict[str, Any], point: list[float] | None, reach: float | None) -> dict[str, Any]:
    """The things of the moved picture, and the one under ``point``."""
    fields: dict[str, Any] = {"render": render}
    if point is not None:
        fields["point"] = point
    if reach is not None:
        fields["reach"] = reach
    return _ask("grab_map", scene.facts, scene.ddl, **fields)


def render_request(work: dict[str, Any], score: dict[str, Any]) -> dict[str, Any]:
    """A redraw of the work with its own seeds, colors, paper and limits, and the moved Score."""
    return {"score": score, "svg_profile": "display",
            "catalog_id": work.get("render_color_catalog_id") or work.get("catalog_id"),
            "render_seed": work.get("render_seed"), "composition_seed": work.get("composition_seed"),
            "wild": bool(work.get("render_wild"))}


def authority_of_child(context: dict[str, Any]) -> dict[str, str]:
    """The authority of the child: its instructions hold it, not the description.

    A work written from an image, and one its instructions already hold, keep
    the parent's origin and authority (as iPhone and Android do).
    """
    from .persistence.variation_authority import AUTHORITY_PROTOCOL

    parent = context["authority"]
    kept = context.get("image_ddl") is not None or parent["authority"] == "ddl_authoritative"
    return {"protocol_version": AUTHORITY_PROTOCOL, "revision": "1",
            "origin": parent["origin"] if kept else "user_authored_ddl",
            "authority": "ddl_authoritative"}


@dataclass(frozen=True)
class ChildAuthoring:
    """The child's saved context and its authority row, both answered by the core."""

    built: dict[str, Any]
    variation: dict[str, Any]


def child_authoring(store, linked, ddl: str, *, canvas_ratio: float, render: dict[str, Any],
                    diagnostics: dict[str, Any]) -> ChildAuthoring:
    """Derive the child's saved context from its parent's, and read its authority row from it.

    The parent's composition record is not the child's. The row's document and
    digests are the ones a work pack's import makes of the same context.
    """
    from .persistence.variation_authority import VariationAuthorityAdapterError
    from .saved_work import saved_work

    variation_id = str(uuid.uuid4())
    built = store.build_history_context(
        snapshot={}, context={}, pipeline_diagnostics=diagnostics, render=render,
        parent_context=linked.usable_context_bytes,
        changes={"variation_id": variation_id, "source": ddl,
                 "authority": authority_of_child(json.loads(linked.usable_context_bytes)),
                 "records": {"description_ddl": None}},
    )
    exported = saved_work({"action": "export_refinement", "bytes": built["bytes"], "history": {"id": variation_id}})
    read = {} if exported.get("outcome") != "ok" else saved_work({
        "action": "import_work", "refinement": exported["record"], "variation_id": variation_id,
        "history": {"ddl": ddl, "instruction_lang_resolved": json.loads(built["bytes"])["document"]["language"],
                    "render_canvas_aspect_ratio": canvas_ratio},
        "render_defaults": {"canvas_height": render["canvas"]["height"], "clip": render["clip"]},
    })
    variation = read.get("variation")
    if (not isinstance(variation, dict)
            or (variation["revision"], variation["ddl_digest"]) != (built["revision"], built["ddl_digest"])):
        answer = read or exported
        raise VariationAuthorityAdapterError(
            f"saved work authority refused: {answer.get('code') or answer.get('context_skipped')}: "
            f"{answer.get('reason') or answer.get('context_skipped_reason')}")
    return ChildAuthoring(built, variation)


def write_child_authoring(session, store, owner: str, history_id: str, parent_variation_id: str,
                          description: str, authoring: ChildAuthoring, at: int) -> None:
    """Write the child's authority, its acknowledgment and its link inside the save's transaction."""
    from .persistence.schema import VariationAuthorityActionRow, VariationAuthorityRow
    from .workpack_saved_work import import_ack_values

    variation, built = authoring.variation, authoring.built
    session.add(VariationAuthorityRow(
        owner_id=owner, **{**variation, "derivation_kind": "variation_ddl_fork",
                           "parent_variation_id": parent_variation_id},
        description=description, updated_at=at))
    session.add(VariationAuthorityActionRow(**import_ack_values(
        owner, history_id, variation["variation_id"], variation["revision"], variation["ddl_digest"],
        variation["authority_digest"], at, kind="work_grab")))
    session.flush()
    store.link_history(owner, history_id, built["variation_id"], built["revision"], built["ddl_digest"],
                       snapshot={}, context={}, pipeline_diagnostics={}, built_context=built,
                       connection=session.connection())
