"""Tests for CLI `export-card` argument parsing and payload forwarding."""

from __future__ import annotations

import argparse
from pathlib import Path
from unittest.mock import MagicMock, patch

from inku_cli.cli import build_parser, command_export_card


def test_export_card_parser_defaults_and_optional_metadata_flags() -> None:
    parser = build_parser()
    default_args = parser.parse_args(["export-card", "abcd", "--out", "card.png"])
    assert default_args.no_seal is False
    assert default_args.include_title is False
    assert default_args.include_date is False
    assert default_args.include_model is False

    opt_args = parser.parse_args(
        [
            "export-card",
            "abcd",
            "--out",
            "card.png",
            "--no-seal",
            "--include-title",
            "--include-date",
            "--include-model",
        ]
    )
    assert opt_args.no_seal is True
    assert opt_args.include_title is True
    assert opt_args.include_date is True
    assert opt_args.include_model is True


def test_command_export_card_forwards_optional_metadata(tmp_path: Path) -> None:
    out_path = tmp_path / "out.png"
    parser = build_parser()
    args: argparse.Namespace = parser.parse_args(
        [
            "export-card",
            "abcd1234",
            "--out",
            str(out_path),
            "--include-title",
            "--include-date",
            "--include-model",
        ]
    )
    fake_client = MagicMock()
    fake_client.request_raw.return_value = (b"\x89PNG\r\n\x1a\nfake", {})

    with (
        patch("inku_cli.cli.load_config", return_value={}),
        patch("inku_cli.cli._configured_client", return_value=fake_client),
        patch(
            "inku_cli.cli._fetch_all_history",
            return_value=[{"id": "work-1", "render_hash": "0000abcd1234"}],
        ),
    ):
        rc = command_export_card(args)

    assert rc == 0
    assert out_path.read_bytes() == b"\x89PNG\r\n\x1a\nfake"
    method, path = fake_client.request_raw.call_args.args[:2]
    data = fake_client.request_raw.call_args.kwargs["data"]
    assert method == "POST"
    assert path == "/api/history/export-card"
    assert data["id"] == "work-1"
    assert data["seal"] is True
    assert data["include_title"] is True
    assert data["include_date"] is True
    assert data["include_model"] is True
