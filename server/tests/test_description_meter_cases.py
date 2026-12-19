"""The Server's meter answers the cases it shares with the core's Rust meter.

`tests/data/description-meter-cases.json` is read by this test and by
`description_meter::counts_match_the_shared_cases` in `inku-app-logic`, so a
change to either reading shows in the other (S7, 04:S-10).
"""

import json
from pathlib import Path

import pytest

from inku_server.mora import count_mora
from inku_server.syllables import count_syllables

CASES = json.loads((Path(__file__).parent / "data" / "description-meter-cases.json").read_text())["cases"]


@pytest.mark.parametrize("case", CASES, ids=lambda case: f"{case['language']}-{case['name']}")
def test_the_server_meter_matches_the_shared_case(case):
    if case["language"] == "ja":
        count = count_mora(case["text"])
        answer = {"mora": count.total, "phrases": count.phrases, "unread": count.unread}
    else:
        count = count_syllables(case["text"])
        answer = {"syllables": count.total, "lines": count.lines, "unknown": count.unknown}
    assert answer == case["expected"]
