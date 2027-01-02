import io
import json
import urllib.error
from types import SimpleNamespace

import pytest

from inku_cli import cli
from test_history_by_work_id import FakeServer, WORK_A, WORK_C


@pytest.fixture
def exports(monkeypatch):
    sent = []

    def export(self, method, path, *, data, headers):
        assert (method, path) == ("POST", "/api/history/export-animation")
        sent.append(data)
        return b"frames", SimpleNamespace(headers={
            "X-Inku-Matches-Saved-Svg": "false", "X-Inku-Compile-Outcome": "ok",
        })

    monkeypatch.setattr(FakeServer, "request_raw", export, raising=False)
    monkeypatch.setattr(cli, "ApiClient", FakeServer)
    return sent


def test_sequence_expands_prefixes_in_playback_order(exports, tmp_path, capsys):
    out = tmp_path / "sequence.gif"
    assert cli.main(["export-animation", WORK_A[:12], WORK_C[:8], "-o", str(out),
                     "--pattern", "slide", "--height", "480", "--hold", "0.5"]) == 0
    assert exports == [{"ids": [WORK_A, WORK_C], "format": "gif", "pattern": "slide",
                        "height_px": 480, "hold_seconds": 0.5}]
    assert out.read_bytes() == b"frames"
    assert json.loads(capsys.readouterr().out) == {
        "ids": [WORK_A, WORK_C], "format": "gif", "bytes": 6, "path": str(out),
    }


@pytest.mark.parametrize("suffix", ["png", "apng"])
def test_single_work_keeps_server_defaults_and_reports_headers(exports, tmp_path, capsys, suffix):
    out = tmp_path / f"lines.{suffix}"
    assert cli.main(["export-animation", WORK_A, "-o", str(out)]) == 0
    assert exports == [{"ids": [WORK_A], "format": "apng"}]
    result = json.loads(capsys.readouterr().out)
    assert (result["matches_saved_svg"], result["compile_outcome"]) == ("false", "ok")


def test_format_overrides_suffix(exports, tmp_path):
    assert cli.main(["export-animation", WORK_A, "-o", str(tmp_path / "lines.png"),
                     "--format", "gif", "--no-ddl", "--replay", "reverse"]) == 0
    assert exports == [{"ids": [WORK_A], "format": "gif", "show_ddl": False, "replay": "reverse"}]


@pytest.mark.parametrize("args", [
    [WORK_A, "-o", "unknown"],
    [WORK_A, "--pattern", "cut", "-o", "a.gif"],
    [WORK_A, WORK_C, "--no-ddl", "-o", "a.gif"],
    [WORK_A, WORK_C, "--replay", "once", "-o", "a.gif"],
])
def test_invalid_options_fail_before_lookup(monkeypatch, args):
    monkeypatch.setattr(cli, "ApiClient", lambda *a, **kw: pytest.fail("unexpected lookup"))
    assert cli.main(["export-animation", *args]) == 2


def test_duplicate_after_expansion_is_not_exported(exports, tmp_path, capsys):
    assert cli.main(["export-animation", WORK_A, WORK_A[:12], "-o", str(tmp_path / "a.gif")]) == 2
    assert "duplicate" in capsys.readouterr().err
    assert not exports


class _Answer:
    headers: dict = {}

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False

    def read(self):
        return b"frames"


def _full_server(monkeypatch, refusals):
    """urlopen that refuses `refusals` times as a full server does, on a clock that only sleeping moves."""
    seen = SimpleNamespace(sent=0, slept=[])

    def urlopen(request, **kwargs):
        seen.sent += 1
        if seen.sent <= refusals:
            body = {"detail": {"code": "render_capacity_full", "message": "render capacity is full"}}
            raise urllib.error.HTTPError(request.full_url, 503, "Service Unavailable", {"Retry-After": "20"},
                                         io.BytesIO(json.dumps(body).encode()))
        return _Answer()

    monkeypatch.setattr(cli.urllib.request, "urlopen", urlopen)
    monkeypatch.setattr(cli.time, "monotonic", lambda: float(sum(seen.slept)))
    monkeypatch.setattr(cli.time, "sleep", seen.slept.append)
    return seen


def _send(client):
    return cli._send_when_render_free(lambda: client.request_raw("POST", "/api/history/export-animation", data={}))


def test_full_render_capacity_is_waited_out(monkeypatch, capsys):
    seen = _full_server(monkeypatch, 2)
    raw, _ = _send(cli.ApiClient("http://server"))
    assert (raw, seen.sent, seen.slept) == (b"frames", 3, [20.0, 20.0])
    assert len(capsys.readouterr().err.splitlines()) == 1


def test_full_render_capacity_is_given_up_after_a_minute(monkeypatch):
    seen = _full_server(monkeypatch, 99)
    with pytest.raises(cli.CliError, match="HTTP 503: render capacity is full"):
        _send(cli.ApiClient("http://server"))
    assert (seen.sent, sum(seen.slept)) == (4, 60.0)


def test_saving_a_refinement_is_not_sent_again(monkeypatch, capsys):
    saves = []

    def request(self, method, path, **kwargs):
        if path == "/api/history":
            saves.append(path)
            raise cli.RenderCapacityFull("HTTP 503: render capacity is full", 1)
        return {"svg": "<svg/>"}, None

    monkeypatch.setattr(cli.ApiClient, "request", request)
    monkeypatch.setattr(cli, "_fetch_history_item_by_id", lambda *a, **kw: {"id": WORK_A, "lineage_node_id": "node"})
    monkeypatch.setattr(cli.time, "sleep", lambda seconds: pytest.fail("a save was waited for"))
    assert cli.main(["refine", "perform", WORK_A, "--kind", "ground", "--material", "paper", "--save-history"]) == 2
    assert len(saves) == 1
