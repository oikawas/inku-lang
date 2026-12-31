"""A PNG failure must never prompt a retry of an already saved work."""
from unittest.mock import Mock

import pytest

from inku_cli import cli


@pytest.mark.parametrize("command", [
    "paint circle", "paint --image sample.png", "paint --input-mode ddl circle",
    "batch --file lines.txt", "render-score {}", "replay work",
    "refine perform work --kind layout", "inspect circle --models test -o output",
    "plugin preview package.json", "render-local --file score.json -o out.svg",
])
def test_no_png_backend_stops_before_any_request(command, monkeypatch, capsys):
    request = Mock(side_effect=AssertionError("unexpected request"))
    monkeypatch.setattr(cli.ApiClient, "request_raw", request)
    monkeypatch.setattr(cli, "rasterizer_backend", lambda: None)
    argv = [*command.split(), "--png"]
    if command.startswith("render-local"):
        argv.append("out.png")
    assert cli.main(argv) == 2
    assert "PNG output requires the inku_render core wheel" in capsys.readouterr().err
    request.assert_not_called()
