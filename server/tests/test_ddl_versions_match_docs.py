"""The DDL and DDL engine versions in `layer_versions.py` are the ones the docs name.

The versions are kept in Python (`layer_versions.py`) while the changes that
move them are made in the core, so a bump that is forgotten, or made without
being written down, would pass every core test. The changelog records each
bump and the specification names the current pair; the newest version either
names must be the one the constants hold (S7, 01:D-5, decision 7 of the
2026-12-19 core review).
"""

from __future__ import annotations

import re
from pathlib import Path

import pytest

from inku_server.layer_versions import DDL_ENGINE_VERSION, DDL_VERSION

ROOT = Path(__file__).resolve().parents[2]
DOCS = ["CHANGELOG.md", "CHANGELOG.ja.md", "SPEC.md", "SPEC.ja.md"]

# "DDL engine 87", "DDL engine 86 to 87", "DDL engine は 86 から 87".
ENGINE = re.compile(r"DDL engine (?:は )?(\d+)(?:(?: to |から| から |→| → )(\d+))?")
# "DDL 40, DDL engine 87", "DDL 40・DDL engine 87", "DDL 40 / DDL engine 87".
DDL = re.compile(r"DDL (\d+)(?=\s*(?:[,、・/]|and)?\s*DDL engine)")


def newest(pattern: re.Pattern[str], text: str) -> int:
    return max(int(number) for match in pattern.finditer(text) for number in match.groups() if number)


@pytest.mark.parametrize("name", DOCS)
def test_the_newest_ddl_engine_the_docs_name_is_the_current_one(name):
    assert newest(ENGINE, (ROOT / name).read_text(encoding="utf-8")) == int(DDL_ENGINE_VERSION), name


@pytest.mark.parametrize("name", DOCS)
def test_the_newest_ddl_the_docs_name_is_the_current_one(name):
    assert newest(DDL, (ROOT / name).read_text(encoding="utf-8")) == int(DDL_VERSION), name
