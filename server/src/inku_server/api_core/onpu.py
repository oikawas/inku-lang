"""The Onpu (音譜) of a saved work for `GET /api/history/{item_id}/onpu` (music-core S4).

The Server makes the Onpu with the shared core and makes no sound. What is
guarded here, and why:

- Only the columns the Onpu is made of are read: the DDL, the Score and the
  values a redraw of the work takes (seeds, colors, canvas, limits). Never the
  SVG.
- A work is refused before anything is parsed when its DDL is longer than the
  longest DDL a work is drawn from (100,000 characters, the shared
  `input.max_characters`) or its Score is larger than a saved performance's
  input may be (16 MiB, the core's `render_saved` input). The core then bounds
  the nesting and the tokens of the whole input (`input_budget_exceeded`).
- One Onpu at a time for each account and four for the whole process; one more
  is answered 429 at once rather than queued. A slot is held until the core
  has finished, whether or not the client is still connected: the route is a
  plain function on a worker thread, which a closed connection does not stop.
"""

from __future__ import annotations

import json
import logging
import threading

from fastapi import HTTPException

from .. import db as _db
from ..plugins import normalize_canvas_aspect_id

_logger = logging.getLogger(__name__)

#: The longest DDL, in characters (shipping defaults `input.max_characters`).
ONPU_MAX_DDL_CHARACTERS = 100_000
#: The largest Score, in UTF-8 bytes (the core's saved-performance input).
ONPU_MAX_SCORE_BYTES = 16 * 1024 * 1024
#: Onpu made at once by one account, and by the whole process.
ONPU_PER_ACCOUNT = 1
ONPU_TOTAL = 4

#: The columns an Onpu is made of; the SVG is not one of them.
ONPU_COLUMNS = (
    "id", "user_id", "ddl", "score", "catalog_id", "render_color_catalog_id", "render_color_map",
    "render_canvas_aspect_id", "render_canvas_aspect", "render_seed", "composition_seed", "render_wild",
    "render_limits", "instruction_lang_resolved",
)

ONPU_BUSY_DETAIL = {"code": "onpu_busy", "message": "An Onpu is being made; try again when it is done."}


class OnpuAdmission:
    """At most `per_account` Onpu for one account and `total` for the process."""

    def __init__(self, per_account: int, total: int) -> None:
        self._lock = threading.Lock()
        self._per_account = per_account
        self._total = total
        self._by_account: dict[str, int] = {}
        self._active = 0

    def try_enter(self, account: str) -> bool:
        with self._lock:
            if self._active >= self._total or self._by_account.get(account, 0) >= self._per_account:
                return False
            self._active += 1
            self._by_account[account] = self._by_account.get(account, 0) + 1
            return True

    def leave(self, account: str) -> None:
        with self._lock:
            self._active = max(0, self._active - 1)
            left = self._by_account.get(account, 0) - 1
            if left > 0:
                self._by_account[account] = left
            else:
                self._by_account.pop(account, None)

    @property
    def active(self) -> int:
        with self._lock:
            return self._active


onpu_admission = OnpuAdmission(ONPU_PER_ACCOUNT, ONPU_TOTAL)


def _unavailable(reason: str) -> HTTPException:
    return HTTPException(status_code=422, detail={"code": "onpu_unavailable", "reason": reason})


def _seed(value: str | None):
    # As the history listing reads it: the decimal as a number, else as stored.
    if value is None:
        return None
    try:
        return int(value)
    except ValueError:
        return value


def _json_column(value: str | None):
    if value is None:
        return None
    try:
        return json.loads(value)
    except (json.JSONDecodeError, TypeError):
        return None


def onpu_work(fields: dict) -> dict:
    """The work a redraw reads, from the Onpu's columns; 422 past the size bounds."""
    ddl = fields.get("ddl")
    if ddl is not None and len(ddl) > ONPU_MAX_DDL_CHARACTERS:
        raise _unavailable("input_budget_exceeded")
    text = fields.get("score") or ""
    if len(text) > ONPU_MAX_SCORE_BYTES or len(text.encode("utf-8")) > ONPU_MAX_SCORE_BYTES:
        raise _unavailable("input_budget_exceeded")
    try:
        score = json.loads(text) if text else {}
    except (json.JSONDecodeError, RecursionError):
        raise _unavailable("score_unreadable") from None
    if not isinstance(score, dict):
        raise _unavailable("score_unreadable")
    work = {"id": fields["id"], "user_id": fields.get("user_id"), "ddl": ddl, "score": score,
            "catalog_id": fields.get("catalog_id"), "render_color_catalog_id": fields.get("render_color_catalog_id"),
            "render_seed": _seed(fields.get("render_seed")), "composition_seed": _seed(fields.get("composition_seed")),
            "render_wild": fields.get("render_wild") == "1",
            "instruction_lang_resolved": fields.get("instruction_lang_resolved")}
    colors = _json_column(fields.get("render_color_map"))
    if colors is not None:
        work["render_color_map"] = colors
    canvas = fields.get("render_canvas_aspect_id") or fields.get("render_canvas_aspect")
    if canvas is not None:
        work["render_canvas_aspect_id"] = normalize_canvas_aspect_id(canvas)
    limits = _json_column(fields.get("render_limits"))
    if isinstance(limits, dict):
        work["render_limits"] = limits
    return work


def make_onpu(actor_id: str, item_id: str) -> bytes:
    """The Onpu JSON of one work the actor can read, under the admission.

    404 for a work the actor cannot read (the rule of the work's SVG), 422
    `onpu_unavailable` with the reason when no Onpu can be made of it, 429
    `onpu_busy` past the admission.
    """
    from ..persistence.variation_authority import VariationAuthorityAdapterError, VariationAuthorityStore
    from ..pipeline_candidate import CandidateHostError
    from ..pipeline_runtime import get_service

    fields = _db.readable_history_fields(actor_id, item_id, ONPU_COLUMNS)
    if not fields:
        raise HTTPException(status_code=404, detail="history item not found")
    work = onpu_work(fields)
    try:
        service = get_service()
    except CandidateHostError:
        raise HTTPException(status_code=503, detail={"code": "binding_onpu_unavailable"}) from None
    if service.onpu_for is None:
        raise HTTPException(status_code=503, detail={"code": "binding_onpu_unavailable"})
    if not onpu_admission.try_enter(actor_id):
        raise HTTPException(status_code=429, detail=ONPU_BUSY_DETAIL, headers={"Retry-After": "1"})
    try:
        try:
            link = VariationAuthorityStore(_db.engine).read_history_link_context(
                work["user_id"] or actor_id, work["id"], work["ddl"])
        except VariationAuthorityAdapterError:
            raise _unavailable("linked_history_context_unavailable") from None
        if link is not None:
            work["pipeline_variation_id"] = link[0]
        try:
            answer = service.onpu_for(actor_id, work, lambda: None if link is None else link[1])
        except CandidateHostError as error:
            raise _unavailable(str(error)) from None
    finally:
        onpu_admission.leave(actor_id)
    if answer.startswith(b'{"error":'):
        refused = json.loads(answer)
        code = refused.get("error")
        if code == "internal_invariant":
            _logger.error("onpu internal invariant: history_id=%s: %s", item_id, refused.get("message"))
            raise HTTPException(status_code=500, detail={"code": "onpu_internal"})
        _logger.info("onpu refused: history_id=%s: %s: %s", item_id, code, refused.get("message"))
        raise _unavailable(code if isinstance(code, str) else "onpu_refused")
    return answer
