"""The Onpu (音譜) of a saved work through the Python binding (music-core S4)."""

import hashlib
import json
from pathlib import Path

import inku_render as native

WORKS = Path(__file__).resolve().parents[2] / "inku-onpu-compose" / "tests" / "fixtures" / "works"


def _answer(input_bytes: bytes) -> dict:
    return json.loads(native.onpu_from_work(input_bytes))


def test_a_saved_work_answers_its_onpu_the_same_every_time():
    for path in sorted(WORKS.glob("*.json")):
        work = path.read_bytes()
        first = native.onpu_from_work(work)
        answer = json.loads(first)
        assert answer["schema"] == "inku.onpu.v1", path.name
        assert answer["provenance"]["score_digest"], path.name
        assert native.onpu_from_work(work) == first, path.name


def test_a_broken_input_answers_its_code():
    assert _answer(b"not json")["error"] == "invalid_onpu_input"
    assert _answer(b'{"request":{}}')["error"] == "invalid_onpu_input"
    work = json.loads((WORKS / "w01_black_pen_circles.json").read_bytes())
    work["request"]["score"]["instructions"] = "three circles"
    assert _answer(json.dumps(work).encode())["error"] == "score_unreadable"


def test_a_deep_input_is_refused_before_it_is_read():
    work = json.loads((WORKS / "w01_black_pen_circles.json").read_bytes())
    deep = 0
    for _ in range(65):
        deep = [deep]
    work["surplus"] = deep
    assert _answer(json.dumps(work).encode())["error"] == "input_budget_exceeded"


def test_vertical_saved_work_uses_even_rounding():
    fixture = json.loads((WORKS / "w12_english_arcs.json").read_bytes())
    fixture["request"]["options"]["canvas"]["width"] = 562
    answer = _answer(json.dumps(fixture).encode())
    assert answer["engine_version"] == 12
    assert answer["seed"] == "14315741823210067899"
    data = json.dumps(answer, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    digest = hashlib.sha256(b"inku.onpu.v1\0" + len(data).to_bytes(8, "big") + data).hexdigest()
    assert digest == "cbc3776af36a8f1b088ab800465681f696990a921d7e8fc1d25be7f08e9788cc"
