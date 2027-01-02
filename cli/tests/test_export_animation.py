import json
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
