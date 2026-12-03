"""The refusals the Web classifies answer a machine code beside the old sentence."""

from __future__ import annotations

import pytest

from inku_server import error_detail as codes
from inku_server.persistence.accounts import LastAdministratorError


def test_every_coded_refusal_keeps_its_english_sentence_under_message() -> None:
    expected = [
        (codes.RENDER_CAPACITY_FULL_DETAIL, "render_capacity_full", "render capacity is full"),
        (codes.DESCRIPTION_ONLY_LABELS_DETAIL, "description_only_labels", "description is only labels"),
        (codes.USER_HAS_HISTORY_DETAIL, "user_has_history", "user has history"),
        (codes.USER_IS_LINEAGE_ORIGIN_DETAIL, "user_is_lineage_origin", "other accounts' works derive from this user's works"),
        (codes.LAST_ADMINISTRATOR_DETAIL, "last_administrator", "the last administrator cannot be removed"),
        (codes.CURRENT_PASSWORD_INVALID_DETAIL, "current_password_invalid", "current password is invalid"),
        (codes.MODEL_NOT_OFFERED_DETAIL, "model_not_offered", "model is not offered on this server"),
        (codes.DB_WRITE_LOCKED_DETAIL, "db_writes_locked", "db writes are locked"),
    ]
    for detail, code, message in expected:
        assert detail == {"code": code, "message": message}
        assert codes.detail_code(detail) == code


def test_score_refusals_carry_the_reason_apart_from_the_headline() -> None:
    assert codes.score_invalid_detail("a: b") == {"code": "score_invalid", "message": "score is invalid: a: b", "reason": "a: b"}
    assert codes.score_not_renderable_detail("x")["code"] == "score_not_renderable"


def test_a_plain_sentence_has_no_code() -> None:
    assert codes.detail_code("group not found") is None


def test_error_detail_answers_the_coded_form_only_for_a_coded_error() -> None:
    assert codes.error_detail(LastAdministratorError()) == codes.LAST_ADMINISTRATOR_DETAIL
    assert codes.error_detail(ValueError("email is required")) == "email is required"
    with pytest.raises(ValueError, match="user has history"):
        raise codes.CodedValueError(codes.USER_HAS_HISTORY_DETAIL)
