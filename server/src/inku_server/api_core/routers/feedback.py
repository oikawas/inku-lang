"""Endpoints for the feedback group, moved out of api.py unchanged."""

from __future__ import annotations

import time
from fastapi import APIRouter, Depends, HTTPException, Query
from pydantic import BaseModel, Field
from ... import db as _db
from ..deps import _current_user


router = APIRouter(dependencies=[Depends(_current_user)])


class UnreadWordsBody(BaseModel):
    words: list[str] = Field(
        default_factory=list,
        max_length=100,
        description="Words in a description that the drawing did not read, up to 100. Each is trimmed, cut to 120 characters and de-duplicated; blank entries are dropped.",
    )
    context: str = Field(
        default="",
        max_length=1000,
        description="Description or excerpt showing where the unread words appeared, up to 1000 characters. Trimmed before it is stored; empty when omitted.",
    )


@router.post("/api/feedback/unread-words", summary="Record unread words")
def api_record_unread_words(body: UnreadWordsBody, actor: dict = Depends(_current_user)) -> dict:
    """Record words in a description that the drawing did not read, with their context.

    Requires a signed-in user. Nothing is stored when no word is left after trimming. Returns {"ok": true}.
    """
    _db.record_unread_words(actor["id"], body.words, body.context, at=int(time.time() * 1000))
    return {"ok": True}


@router.get("/api/feedback/unread-words", summary="List my unread words")
def api_my_unread_words(
    limit: int = Query(default=100, ge=1, le=500, description="Maximum number of entries to return, from 1 to 500."),
    offset: int = Query(default=0, ge=0, description="Number of entries to skip from the start of the list, which is sorted by frequency with the most frequent word first. Defaults to 0."),
    actor: dict = Depends(_current_user),
) -> list[dict]:
    """List the unread words recorded for the signed-in user.

    Each entry has word, frequency, first_at and last_at (milliseconds since the Unix epoch), context,
    and contexts with up to three of them.
    """
    return _db.list_unread_words(actor["id"], limit=limit, offset=offset)


@router.get("/api/admin/unread-words", summary="List unread words of all users")
def api_admin_unread_words(
    limit: int = Query(default=500, ge=1, le=2000, description="Maximum number of entries to return, from 1 to 2000."),
    actor: dict = Depends(_current_user),
) -> list[dict]:
    """List the unread words recorded across all users. Only administrators may call it.

    Each entry has word, frequency, first_at and last_at (milliseconds since the Unix epoch), context,
    and contexts with up to three of them, and user_count, the number of users it was recorded for.

    Returns 403 when the caller is not in the admins permission group.
    """
    if not _db.has_permission_group(actor, "admins"):
        raise HTTPException(status_code=403, detail="admins permission group required")
    return _db.list_unread_words(None, limit=limit)
