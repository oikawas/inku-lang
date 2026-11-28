"""A work's title (2026-11-28): optional, one line, 1 to 100 characters.

The rule is the shared core's ``work_title``; Server only asks it. An empty
title is no title (``None``).
"""

from __future__ import annotations

import importlib
import json


class WorkTitleError(ValueError):
    """A title the rule refuses: ``too_long`` or ``control_character``."""

    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


def normalize_title(text: str | None) -> str | None:
    """The title kept for ``text``, or ``None`` for no title; raises on a refused one."""
    if text is None:
        return None
    if not isinstance(text, str):
        raise WorkTitleError("not_text")
    answer = json.loads(importlib.import_module("inku_render").pipeline_work_title(text))
    if "error" in answer:
        raise WorkTitleError(answer["error"])
    return answer["title"]


def stored_title(text: object) -> str | None:
    """The title to store from a writer that is not the author (a pipeline or
    an import): a refused title is dropped rather than failing the save."""
    try:
        return normalize_title(text)  # type: ignore[arg-type]
    except WorkTitleError:
        return None
