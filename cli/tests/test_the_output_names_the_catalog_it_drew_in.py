"""The paint output names the color catalog the work was drawn in (I-771).

`--catalog-mode auto` lets the server pick the catalog from the description,
and a failed pick draws in `default`. The CLI used to build
`resolved_color_catalog`, `color_catalog_name`, `color_map` and the color
trace from `--color-catalog` alone, so a work drawn in `default` was printed as
drawn in the catalog that was asked for. These fields now come from the
catalog the server reports it drew in (`render_color_catalog_id`);
`requested_color_catalog` stays what was asked for.

Observed at the HTTP boundary with a server that answers like the 5173 work
86e15a5d (neon_plate asked for, the automatic pick failed, drawn in default).
"""

from __future__ import annotations

import json

import pytest

from inku_cli import cli

DEFAULT_MAP = {
    "white": "#ffffff", "black": "#111111", "blue": "#2c3e91", "red": "#a2342a",
    "green": "#2f6b3a", "gray": "#888888",
}
NEON_MAP = {
    "white": "#f4f8fb", "black": "#0d0d10", "blue": "#2f52d9", "red": "#e5004b",
    "green": "#00c853", "gray": "#777c82",
}
CATALOGS = {
    "default_catalog_id": "default",
    "catalogs": [
        {"id": "default", "name": "inku Default", "map": DEFAULT_MAP,
         "palette": [{"name": "Blue", "code": "#2c3e91"}]},
        {"id": "neon_plate", "name": "Neon & Plate", "map": NEON_MAP,
         "palette": [{"name": "Discharge Blue", "code": "#2f52d9"}]},
    ],
}
DESCRIPTION = "青いネオンの看板"


def _drawn_in(catalog_id: str | None) -> dict:
    """What the server reports about the catalog it drew in."""
    if catalog_id is None:  # a server from before the field
        return {}
    catalog = next(item for item in CATALOGS["catalogs"] if item["id"] == catalog_id)
    color_map = dict(catalog["map"])
    color_map.update({f"palette:{item['name']}": item["code"] for item in catalog["palette"]})
    return {
        "render_color_catalog_id": catalog_id,
        "render_color_catalog_name": catalog["name"],
        "render_color_map": color_map,
    }


class FakeServer:
    def __init__(self, drawn: str | None):
        self.drawn = drawn
        self.calls: list[tuple[str, str, object]] = []

    def __call__(self, *args, **kwargs):
        return self

    def request(self, method, path, *, data=None, **kwargs):
        self.calls.append((method, path, data))
        if (method, path) == ("GET", "/api/color-catalogs"):
            return CATALOGS, None
        if path == "/api/pipeline/batches":
            return {"lease": "lease-1"}, None
        if path.startswith("/api/pipeline/batches/"):
            return {"ok": True}, None
        if (method, path) == ("POST", "/api/paint"):
            return {
                "description": data["description"], "ddl": "青い円を置く。", "svg": "<svg/>",
                "score": {"instructions": [{"primitive": "circle", "color": "blue"}]},
                "history_id": "86e15a5d", **_drawn_in(self.drawn),
            }, None
        if (method, path) == ("POST", "/api/compose"):
            return {"svg": "<svg/>", "score": {"instructions": []}, **_drawn_in(self.drawn)}, None
        if (method, path) == ("POST", "/api/history"):
            return {"id": "saved", **_drawn_in(self.drawn)}, None
        raise AssertionError(f"unexpected request {method} {path}")


def _paint(monkeypatch, capsys, tmp_path, server, *flags):
    monkeypatch.setattr(cli, "ApiClient", server)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    argv = ["paint", DESCRIPTION, "--no-progress", "--out-dir", str(tmp_path / "out"), *flags]
    assert cli.main(argv) == 0
    captured = capsys.readouterr()
    return json.loads(captured.out), captured.err


@pytest.mark.parametrize("full_json", [False, True], ids=["summary", "full-json"])
def test_a_failed_automatic_pick_is_printed_as_drawn_in_default(full_json, monkeypatch, capsys, tmp_path):
    flags = ["--color-catalog", "neon_plate", "--catalog-mode", "auto", "--save-history"]
    output, err = _paint(monkeypatch, capsys, tmp_path, FakeServer("default"),
                         *flags, *(["--full-json"] if full_json else []))

    assert output["requested_color_catalog"] == "neon_plate"
    assert output["resolved_color_catalog"] == "default"
    assert output["color_catalog_name"] == "inku Default"
    assert output["color_map"]["blue"] == "#2c3e91"
    assert output["color_map"]["palette:Blue"] == "#2c3e91"
    assert "palette:Discharge Blue" not in output["color_map"]
    trace = output["color_trace"]
    assert trace["requested_color_catalog"] == "neon_plate"
    assert trace["resolved_color_catalog"] == "default"
    assert trace["resolved_palette"]["blue"] == "#2c3e91"
    assert "Requested color catalog: neon_plate (Neon & Plate)" in err
    assert "--catalog-mode auto" in err and "not used" in err
    assert "Drawn in color catalog: default (inku Default), not the requested neon_plate" in err


def test_a_work_drawn_as_asked_prints_the_catalog_it_asked_for(monkeypatch, capsys, tmp_path):
    output, err = _paint(monkeypatch, capsys, tmp_path, FakeServer("neon_plate"),
                         "--color-catalog", "neon_plate")

    neon = {**NEON_MAP, "palette:Discharge Blue": "#2f52d9"}
    assert output["requested_color_catalog"] == output["resolved_color_catalog"] == "neon_plate"
    assert output["color_catalog_name"] == "Neon & Plate"
    assert output["color_map"] == neon
    assert output["color_trace"]["resolved_color_catalog"] == "neon_plate"
    assert output["color_trace"]["resolved_palette"] == neon
    assert "Drawn in color catalog" not in err
    assert "--catalog-mode auto" not in err


def test_a_server_that_does_not_say_what_it_drew_in_keeps_the_requested_catalog(monkeypatch, capsys, tmp_path):
    output, err = _paint(monkeypatch, capsys, tmp_path, FakeServer(None), "--color-catalog", "neon_plate")

    assert output["resolved_color_catalog"] == "neon_plate"
    assert output["color_map"]["blue"] == "#2f52d9"
    assert output["render_color_catalog_id"] is None
    assert "Drawn in color catalog" not in err


def test_a_ddl_drawing_saved_in_another_catalog_is_printed_as_drawn(monkeypatch, capsys, tmp_path):
    output, _ = _paint(monkeypatch, capsys, tmp_path, FakeServer("default"),
                       "--input-mode", "ddl", "--color-catalog", "neon_plate", "--save-history")

    assert output["requested_color_catalog"] == "neon_plate"
    assert output["resolved_color_catalog"] == "default"
    assert output["color_trace"]["resolved_color_catalog"] == "default"


def test_each_batch_line_is_printed_as_drawn(monkeypatch, capsys, tmp_path):
    server = FakeServer("default")
    monkeypatch.setattr(cli, "ApiClient", server)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    source = tmp_path / "input.txt"
    source.write_text(DESCRIPTION + "\n", encoding="utf-8")
    argv = ["batch", "--file", str(source), "--no-progress", "--out-dir", str(tmp_path / "out"),
            "--color-catalog", "neon_plate", "--catalog-mode", "auto"]
    assert cli.main(argv) == 0
    captured = capsys.readouterr()
    [line] = json.loads(captured.out)["results"]

    assert line["requested_color_catalog"] == "neon_plate"
    assert line["resolved_color_catalog"] == "default"
    assert line["color_map"]["blue"] == "#2c3e91"
    assert line["color_trace"]["resolved_color_catalog"] == "default"
    assert "--catalog-mode auto" in captured.err


def test_a_catalog_saved_in_the_settings_gives_no_auto_warning(monkeypatch, capsys, tmp_path):
    """The warning is for a flag given on this command, not for the saved default."""
    monkeypatch.setattr(cli, "ApiClient", FakeServer("default"))
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig(color_catalog="neon_plate"))
    assert cli.main(["paint", DESCRIPTION, "--no-progress", "--out-dir", str(tmp_path / "out"),
                     "--catalog-mode", "auto"]) == 0
    assert "not used" not in capsys.readouterr().err


def test_an_image_run_is_printed_as_drawn(monkeypatch, capsys, tmp_path):
    from test_paint_from_an_image import IMAGE, FakePipeline

    class Pipeline(FakePipeline):
        def request(self, method, path, *, data=None, content=None, **kwargs):
            if (method, path) == ("GET", "/api/color-catalogs"):
                self.calls.append((method, path, data))
                return CATALOGS, None
            body, response = super().request(method, path, data=data, content=content, **kwargs)
            if isinstance(body, dict) and isinstance(body.get("result"), dict):
                body["result"].update(_drawn_in("default"))
            return body, response

    image = tmp_path / "photo.png"
    image.write_bytes(IMAGE)
    monkeypatch.setattr(cli, "ApiClient", lambda *args, **kwargs: Pipeline())
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig(vision_model="chatgpt:gpt-6-luna"))
    monkeypatch.setattr(cli, "PIPELINE_POLL_SECONDS", 0)
    assert cli.main(["paint", "--image", str(image), "--no-progress", "--out-dir", str(tmp_path / "out"),
                     "--color-catalog", "neon_plate", "--catalog-mode", "auto"]) == 0
    captured = capsys.readouterr()
    output = json.loads(captured.out)

    assert output["requested_color_catalog"] == "neon_plate"
    assert output["resolved_color_catalog"] == "default"
    assert output["color_map"]["blue"] == "#2c3e91"
    assert "--catalog-mode auto" in captured.err
    assert "Drawn in color catalog: default (inku Default), not the requested neon_plate" in captured.err
