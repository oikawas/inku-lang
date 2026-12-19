"""CLI-25, 26, 27, 28 of the 2026-12-19 review: what C3 announced is gone.

`review unread` stays; a config file written before the provider flags left
still loads, and the old keys are not written back.
"""

from __future__ import annotations

import json

import pytest

from inku_cli import cli


@pytest.mark.parametrize("argv", [
    ["paint", "x", "--sketch-grain", "fine"],
    ["batch", "--file", "-", "--sketch-grain", "coarse"],
    ["paint", "x", "--stage1-provider", "chatgpt"],
    ["models", "--stage1-provider", "anything"],
    ["models", "--vision-provider", "local"],
    ["vision-review", "somewhere"],
    ["review", "evaluate", "a.png"],
    ["refine", "generate", "work", "--kind", "color"],
])
def test_a_removed_flag_or_command_is_refused_by_the_parser(argv, capsys):
    with pytest.raises(SystemExit) as exc:
        cli.build_parser().parse_args(argv)
    assert exc.value.code == 2


def test_review_unread_stays():
    args = cli.build_parser().parse_args(["review", "unread", "霞む", "--context", "c"])
    assert args.review_cmd == "unread"


def test_a_config_with_the_old_provider_keys_loads_and_is_not_written_back(tmp_path):
    path = tmp_path / "config.json"
    path.write_text(json.dumps({
        "base_url": "http://example.test", "stage1_provider": "nvidia", "stage1_model": "nvidia:m",
        "vision_provider": "nvidia", "vision_model": "v",
    }))
    config = cli.load_config(path)
    assert config.stage1_model == "nvidia:m" and config.vision_model == "v"
    cli.save_config(config, path)
    saved = json.loads(path.read_text())
    assert "stage1_provider" not in saved and "vision_provider" not in saved
    assert saved["stage1_model"] == "nvidia:m"


def test_the_summary_splits_provider_and_model_from_the_reference():
    summary = cli._model_summary("chatgpt:gpt-6.2-sol", "chatgpt:gpt-6.2-sol")
    assert summary["stage1_provider"] == summary["stage2_provider"] == "chatgpt"
    bare = cli._model_summary("gpt-x", None)
    assert bare["stage1_provider"] is None
    assert bare["stage1_provider_display"] == "server default"
