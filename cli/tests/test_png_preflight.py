"""A PNG failure must never prompt a retry of an already saved work."""
from unittest.mock import Mock

import pytest

from inku_cli import cli, local_render


@pytest.mark.parametrize("command", [
    "paint circle", "paint --image sample.png", "paint --input-mode ddl circle",
    "batch --file lines.txt", "render-score {}", "replay work",
    "refine perform work --kind layout", "inspect circle --models test -o output",
    "plugin preview package.json",
])
def test_no_png_backend_stops_before_any_request(command, monkeypatch, capsys):
    request = Mock(side_effect=AssertionError("unexpected request"))
    monkeypatch.setattr(cli.ApiClient, "request_raw", request)
    monkeypatch.setattr(cli, "rasterizer_backend", lambda: None)
    argv = [*command.split(), "--png"]
    assert cli.main(argv) == 2
    assert "PNG output requires the inku_render core wheel" in capsys.readouterr().err
    request.assert_not_called()


def test_render_local_png_uses_checkout_without_wheel(monkeypatch):
    backend = Mock(return_value=None)
    render = Mock(return_value={"png_path": "out.png"})
    monkeypatch.setattr(cli, "rasterizer_backend", backend)
    monkeypatch.setattr(local_render, "render_local", render)
    assert cli.main(["render-local", "--file", "score.json", "-o", "out.svg", "--png", "out.png"]) == 0
    backend.assert_not_called()
    render.assert_called_once()
    assert render.call_args.args[0].png == "out.png"
