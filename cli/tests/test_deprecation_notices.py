"""CLI-25, 26, 27, 28 of the 2026-12-19 review: deprecated flags warn and still work.

Nothing is removed in this release; the next one deletes them. Everything runs
against a fake client, so nothing reaches a server.
"""

from __future__ import annotations

import pytest

from inku_cli import cli


class FakeClient:
    sent: list = []

    def __init__(self, *args, **kwargs):
        pass

    def request(self, method, path, *, data=None, **kwargs):
        FakeClient.sent.append((method, path, data))
        return {"ok": True}, None


def _warnings(argv):
    return cli._deprecation_warnings(cli.build_parser().parse_args(argv))


@pytest.mark.parametrize("argv,named", [
    (["paint", "x", "--sketch-grain", "fine"], "--sketch-grain"),
    (["batch", "--file", "-", "--sketch-grain", "coarse"], "--sketch-grain"),
    (["paint", "x", "--stage1-provider", "chatgpt"], "--stage1-provider"),
    (["models", "--stage1-provider", "anything"], "--stage1-provider"),
    (["models", "--vision-provider", "local"], "--vision-provider"),
    (["vision-review", "somewhere"], "vision-review"),
    (["review", "evaluate", "a.png"], "review evaluate"),
    (["refine", "generate", "work", "--kind", "color"], "refine generate"),
])
def test_a_deprecated_use_names_itself_and_the_next_release(argv, named):
    notes = _warnings(argv)
    assert len(notes) == 1
    assert named in notes[0] and "next release" in notes[0]


@pytest.mark.parametrize("argv", [
    ["paint", "x"],
    ["paint", "x", "--stage1-model", "chatgpt:gpt-6.2-sol", "--sketch"],
    ["models", "--stage1-model", "chatgpt:gpt-6.2-sol"],
    ["review", "unread", "霞む", "--context", "c"],
    ["refine", "perform", "work", "--kind", "color"],
])
def test_the_commands_that_stay_say_nothing(argv):
    assert _warnings(argv) == []


def test_main_prints_the_warning_to_stderr(monkeypatch, capsys):
    FakeClient.sent = []
    monkeypatch.setattr(cli, "ApiClient", FakeClient)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    assert cli.main(["review", "unread", "霞む", "--context", "c"]) == 0
    assert capsys.readouterr().err == ""
    assert FakeClient.sent == [("POST", "/api/feedback/unread-words", {"words": ["霞む"], "context": "c"})]


def test_the_sketch_grain_flag_still_reaches_the_body_but_its_absence_adds_nothing():
    parser = cli.build_parser()
    with_flag = cli._paint_payload(parser.parse_args(["paint", "x", "--sketch-grain", "coarse"]), "x")
    without = cli._paint_payload(parser.parse_args(["paint", "x"]), "x")
    assert with_flag["sketch_grain"] == "coarse"
    assert "sketch_grain" not in without


def test_the_provider_flag_takes_any_word_now_and_is_not_sent():
    parser = cli.build_parser()
    args = parser.parse_args(["paint", "x", "--stage1-provider", "local"])
    assert args.stage1_provider == "local"
    assert "stage1_provider" not in cli._paint_payload(args, "x")


def test_the_summary_splits_provider_and_model_from_the_reference():
    summary = cli._model_summary("chatgpt:gpt-6.2-sol", "chatgpt:gpt-6.2-sol")
    assert summary["stage1_provider"] == summary["stage2_provider"] == "chatgpt"
    assert summary["stage1_provider_display"] == "chatgpt"
    # a bare model names no provider, so the Server's default is shown
    bare = cli._model_summary("gpt-x", None)
    assert bare["stage1_provider"] is None
    assert bare["stage1_provider_display"] == "server default"
