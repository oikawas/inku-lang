"""FastAPI dependencies every router group is gated on."""

from __future__ import annotations

import logging
import secrets
from fastapi import Cookie, Depends, Header, HTTPException, Query
from .. import db as _db
from ..persistence.model_filter import ModelFilter


# Pinned to the pre-split module name on purpose: every router group and api.py
# itself logs through this one logger, so __name__ here would rename the channel
# operators (and caplog) already select on.
_logger = logging.getLogger("inku_server.api")


_SESSION_COOKIE_NAME = "inku_session"


# Stands in for a session token when single-user mode answers for a request
# without an explicit Bearer session.  Minted per process and never stored, so a
# client cannot present it: only _session_token can put it into circulation.
_SINGLE_USER_TOKEN = "single-user:" + secrets.token_urlsafe(32)


def _session_token(
    authorization: str | None = Header(
        default=None,
        description="`Bearer <token>`, where the token is the session that POST /api/auth/login sets as its cookie. Takes precedence over the cookie.",
    ),
    session_cookie: str | None = Cookie(
        default=None,
        alias=_SESSION_COOKIE_NAME,
        description="The session cookie set by POST /api/auth/login, read when no Bearer token is sent. A server in single-user mode ignores it.",
    ),
) -> str:
    if authorization and authorization.startswith("Bearer "):
        return authorization.removeprefix("Bearer ").strip()
    if _db.single_user_mode_enabled():
        # Cookies are shared across ports and may belong to another server on
        # this host. This installation uses its pinned owner; an explicit
        # Bearer above still has to authenticate. Resolution can still fail:
        # a database with no administrator has nobody to hand it to, and
        # _current_user turns that back into the 401 this line used to raise.
        return _SINGLE_USER_TOKEN
    if session_cookie:
        return session_cookie
    raise HTTPException(status_code=401, detail="authentication required")


def _current_user(token: str = Depends(_session_token)) -> dict:
    user = _db.get_session_user(token)
    if not user and token == _SINGLE_USER_TOKEN:
        user = _db.single_user_account()
    if not user:
        raise HTTPException(status_code=401, detail="invalid session")
    return user


def _user_manager(actor: dict = Depends(_current_user)) -> dict:
    if not (
        _db.has_permission_group(actor, "admins")
        or _db.has_permission_group(actor, "leaders")
    ):
        raise HTTPException(status_code=403, detail="user management is not permitted")
    return actor


def _admin_user(actor: dict = Depends(_current_user)) -> dict:
    if not _db.has_permission_group(actor, "admins"):
        raise HTTPException(status_code=403, detail="administrator permission is required")
    return actor


# The library's model filter. Up to this many values: the Web sends the values
# that share one display name, which are a handful at most.
_MODEL_FILTER_MAX_VALUES = 50
_MODEL_FILTER_MAX_LENGTH = 200


def _model_filter(
    model: list[str] | None = Query(
        default=None,
        description=(
            "A model to list the works of; repeat the parameter for several. A work is listed when the model "
            "of its instruction step or of its drawing step, without surrounding spaces, is one of them. "
            "At most 50 values of up to 200 characters each."
        ),
    ),
    model_unrecorded: bool = Query(
        default=False,
        description=(
            "When true, list the works that recorded no model for either step. Sent with model, a work that "
            "meets either is listed."
        ),
    ),
) -> ModelFilter | None:
    values = model or []
    if len(values) > _MODEL_FILTER_MAX_VALUES or any(len(value) > _MODEL_FILTER_MAX_LENGTH for value in values):
        raise HTTPException(status_code=422, detail="model filter too long")
    return ModelFilter.of(values, model_unrecorded)
