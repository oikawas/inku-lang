"""Keep the Server adapter aligned with every shared saved-work fixture."""

from pathlib import Path

from inku_server.saved_work import saved_work_bytes


def test_shared_saved_work_fixtures():
    fixtures = Path(__file__).resolve().parents[2] / "persistence" / "fixtures" / "saved-context"
    requests = sorted(fixtures.glob("*.request.json"))
    assert len(requests) == 28
    for request in requests:
        answer = request.with_name(request.name.replace(".request.json", ".answer.json"))
        assert saved_work_bytes(request.read_bytes().strip()) == answer.read_bytes().strip(), request.name
