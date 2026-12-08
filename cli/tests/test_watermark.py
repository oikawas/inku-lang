"""Tests for CLI watermark helpers and core integration."""

from __future__ import annotations

import argparse
from pathlib import Path

from inku_analysis.rasterizer import svg_to_png
from inku_cli.cli import command_watermark_inspect
from inku_cli.watermark import (
    WATERMARK_DEFAULTS,
    apply_png_watermark,
    apply_svg_watermark,
    read_watermark,
    watermark_defaults,
    watermark_settings_from_args,
)

SAMPLE_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120">'
    '<rect width="120" height="120" fill="#fbfaf7"/></svg>'
)


def test_cli_watermark_defaults_match_core() -> None:
    assert WATERMARK_DEFAULTS == watermark_defaults()


def test_cli_watermark_svg_and_png_roundtrip(tmp_path: Path, capsys) -> None:
    defaults = watermark_defaults()
    assert defaults["enabled"] is True
    assert defaults["include_work_id"] is False

    ns = argparse.Namespace(
        no_watermark=False,
        watermark_include_work_id=True,
        watermark_include_created_at=False,
        watermark_include_export_kind=True,
        watermark_visible=True,
        watermark_author="CLI Author",
    )
    settings = watermark_settings_from_args(ns)
    ctx = {"render_hash": "rh3:clitest", "work_id": "cli-work-1", "export_kind": "svg"}
    wm_svg, applied, _ = apply_svg_watermark(SAMPLE_SVG, settings=settings, context=ctx)
    assert applied is True

    svg_file = tmp_path / "work.svg"
    svg_file.write_text(wm_svg, encoding="utf-8")
    rc = command_watermark_inspect(argparse.Namespace(path=str(svg_file)))
    assert rc == 0
    out = capsys.readouterr().out
    assert '"valid": true' in out
    assert '"author": "CLI Author"' in out

    png_bytes = svg_to_png(SAMPLE_SVG, width=64, height=64)
    wm_png, applied_png, _ = apply_png_watermark(
        png_bytes,
        settings=settings,
        context={"render_hash": "rh3:clitest", "work_id": "cli-work-1", "export_kind": "png"},
    )
    assert applied_png is True
    info = read_watermark(png=wm_png)
    assert info["found"] is True
    assert info["valid"] is True
    assert info["payload"]["export_kind"] == "png"
