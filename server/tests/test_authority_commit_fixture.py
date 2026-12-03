import json
from pathlib import Path

from inku_server.persistence.variation_authority import _COMMIT_REFUSALS
from inku_server.saved_work import saved_work

_FIXTURE = json.loads(
    (Path(__file__).resolve().parents[2] / "fixtures" / "authority-commit-check.json").read_text()
)


def test_core_answers_every_fixture_case():
    for case in _FIXTURE["cases"]:
        assert saved_work(case["request"]) == case["result"], case["name"]


def test_every_refusal_code_has_a_server_message():
    codes = {c["result"]["code"] for c in _FIXTURE["cases"] if c["result"]["outcome"] == "refused"}
    assert codes == set(_COMMIT_REFUSALS)
