"""Shared composition decisions supplied by the native core."""

import json
from functools import lru_cache


def ask(request: dict) -> dict:
    from inku_render import pipeline_composition_rules

    answer = json.loads(pipeline_composition_rules(json.dumps(request, ensure_ascii=False).encode("utf-8")))
    if answer.get("outcome") != "ok":
        raise RuntimeError(f"composition rules core: {answer!r}")
    return answer["result"]


@lru_cache(maxsize=1)
def derivation_kinds() -> tuple[dict, ...]:
    return tuple(ask({"action": "derivation_kinds"})["kinds"])


def kinds_with(attribute: str) -> frozenset[str]:
    return frozenset(row["kind"] for row in derivation_kinds() if row[attribute] is True)
