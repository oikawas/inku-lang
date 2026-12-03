"""The refusals the Server answers with a stable machine code.

An answer such as 503 "render capacity is full" used to carry only an English
sentence, which every reader had to compare as text. The answer is now
`{"code": ..., "message": <the same sentence>}`, the shape `description_locked`
already used, so a reader that shows `message` still reads the old sentence
and one that classifies reads `code`.
"""

from __future__ import annotations


def coded_detail(code: str, message: str, **extra: object) -> dict:
    return {"code": code, "message": message, **extra}


RENDER_CAPACITY_FULL_DETAIL = coded_detail("render_capacity_full", "render capacity is full")
DESCRIPTION_ONLY_LABELS_DETAIL = coded_detail("description_only_labels", "description is only labels")
USER_HAS_HISTORY_DETAIL = coded_detail("user_has_history", "user has history")
USER_IS_LINEAGE_ORIGIN_DETAIL = coded_detail(
    "user_is_lineage_origin", "other accounts' works derive from this user's works"
)
LAST_ADMINISTRATOR_DETAIL = coded_detail("last_administrator", "the last administrator cannot be removed")
CURRENT_PASSWORD_INVALID_DETAIL = coded_detail("current_password_invalid", "current password is invalid")
MODEL_NOT_OFFERED_DETAIL = coded_detail("model_not_offered", "model is not offered on this server")
DB_WRITE_LOCKED_DETAIL = coded_detail("db_writes_locked", "db writes are locked")

SCORE_INVALID_PREFIX = "score is invalid: "
SCORE_NOT_RENDERABLE_PREFIX = "score cannot be rendered: "


def score_invalid_detail(reason: str) -> dict:
    return coded_detail("score_invalid", SCORE_INVALID_PREFIX + reason, reason=reason)


def score_not_renderable_detail(reason: str) -> dict:
    return coded_detail("score_not_renderable", SCORE_NOT_RENDERABLE_PREFIX + reason, reason=reason)


def detail_code(detail: object) -> str | None:
    """The machine code of an answer's detail, or none for a plain sentence."""
    if isinstance(detail, dict) and isinstance(detail.get("code"), str):
        return detail["code"]
    return None


class CodedValueError(ValueError):
    """A ValueError whose refusal has a machine code (see `error_detail`)."""

    def __init__(self, detail: dict) -> None:
        super().__init__(detail["message"])
        self.detail = detail


def error_detail(error: BaseException) -> object:
    """The detail to answer for a ValueError: its coded form, or its sentence."""
    return error.detail if isinstance(error, CodedValueError) else str(error)
