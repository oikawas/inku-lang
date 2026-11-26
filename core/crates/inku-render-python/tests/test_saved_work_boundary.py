from pathlib import Path

from inku_render import pipeline_saved_work

FIXTURES = Path(__file__).resolve().parents[4] / "persistence" / "fixtures" / "saved-context"


def test_saved_work_fixture_answers_byte_for_byte():
    names = sorted(path.name.removesuffix(".request.json") for path in FIXTURES.glob("*.request.json"))
    assert len(names) >= 20
    for name in names:
        request = (FIXTURES / f"{name}.request.json").read_bytes()
        answer = (FIXTURES / f"{name}.answer.json").read_bytes()
        assert pipeline_saved_work(request) == answer, name
