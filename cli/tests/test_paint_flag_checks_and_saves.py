"""CLI-13, 14, 17 and 18 of the 2026-12-19 review: flag checks, paper, listings, saves.

Everything here runs against a fake client; nothing reaches a server.
"""

from __future__ import annotations

import json

import pytest

from inku_cli import cli

CATALOGS = {
    "default_catalog_id": "default",
    "catalogs": [{
        "id": "default",
        "name": "inku Default",
        "map": {"white": "#ffffff", "black": "#111111", "blue": "#2c3e91", "red": "#a2342a", "green": "#2f6b3a", "gray": "#888888"},
        "palette": [],
    }],
}
WORK = "76640192-0f3e-4c1a-9a1b-2d3c4e5f6a7b"


def _args(*argv):
    return cli.build_parser().parse_args(list(argv))


# ---- CLI-13: _flag_conflicts -------------------------------------------------


@pytest.mark.parametrize("argv", [
    ["paint", "x", "--placement", "words"],
    ["paint", "x", "--placement", "words", "--route", "stages"],
    ["batch", "--file", "-", "--placement", "words"],
])
def test_words_placement_off_the_read_and_draw_route_is_refused(argv, capsys):
    with pytest.raises(cli.CliError, match="--placement words needs --route read_and_draw"):
        cli._flag_conflicts(_args(*argv))
    assert capsys.readouterr().err == ""


@pytest.mark.parametrize("argv", [
    ["paint", "x"],
    ["paint", "x", "--placement", "words", "--route", "read_and_draw"],
    ["paint", "x", "--placement", "numbers"],
    ["paint", "x", "--composition", "off", "--kotei", "off"],
    ["paint", "x", "--route", "read_and_draw", "--composition", "on", "--kotei", "on"],
    ["paint", "x", "--route", "stages", "--sketch", "--catalog-mode", "random"],
    ["paint", "x", "--input-mode", "ddl"],
], ids=lambda argv: " ".join(argv[2:]) or "no flags")
def test_the_accepted_combinations_say_nothing(argv, capsys):
    assert cli._flag_conflicts(_args(*argv)) == []
    assert capsys.readouterr().err == ""


@pytest.mark.parametrize("flags,named", [
    (["--route", "read_and_draw"], ["--route"]),
    (["--composition", "on"], ["--composition"]),
    (["--placement", "words"], ["--placement"]),
    (["--sketch", "--sketch-text", "t", "--catalog-mode", "auto"], ["--sketch", "--sketch-text", "--catalog-mode"]),
])
def test_route_flags_with_ddl_input_warn_and_still_send(flags, named, capsys):
    warned = cli._flag_conflicts(_args("paint", "x", "--input-mode", "ddl", *flags))
    err = capsys.readouterr().err
    assert len(warned) == 1 and err.startswith("warning: ")
    for flag in named:
        assert flag in err


@pytest.mark.parametrize("flags,named", [
    (["--composition", "on"], "--composition"),
    (["--kotei", "on", "--route", "stages"], "--kotei"),
    (["--composition", "on", "--kotei", "on"], "--composition, --kotei"),
])
def test_composition_or_kotei_on_without_read_and_draw_warns(flags, named, capsys):
    warned = cli._flag_conflicts(_args("paint", "x", *flags))
    err = capsys.readouterr().err
    assert len(warned) == 1
    assert named in err and "--route read_and_draw" in err


def test_the_check_does_not_change_the_request_body():
    args = _args("paint", "x", "--composition", "on")
    before = cli._paint_payload(args, "x")
    cli._flag_conflicts(args)
    assert cli._paint_payload(args, "x") == before


def test_a_refused_paint_sends_nothing(monkeypatch):
    class Boom:
        def __init__(self, *a, **k):
            raise AssertionError("no client should be built")

    monkeypatch.setattr(cli, "ApiClient", Boom)
    with pytest.raises(cli.CliError):
        cli.command_paint(_args("paint", "x", "--placement", "words"))
    with pytest.raises(cli.CliError):
        cli.command_batch(_args("batch", "--file", "-", "--placement", "words"))


# ---- CLI-14: render-score paper ---------------------------------------------


def test_render_score_leaves_the_paper_out_and_says_so_once(monkeypatch, capsys):
    sent = []

    class FakeClient:
        def __init__(self, *a, **k):
            pass

        def request(self, method, path, **kwargs):
            if path == "/api/color-catalogs":
                return CATALOGS, None
            sent.append(kwargs["data"])
            raise cli.CliError("stop here")

    monkeypatch.setattr(cli, "ApiClient", FakeClient)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    args = _args("render-score", json.dumps({"version": "0.1.0", "instructions": []}), "--color-catalog", "default")
    with pytest.raises(cli.CliError):
        cli.command_render_score(args)
    err = capsys.readouterr().err
    assert "canvas_aspect" not in sent[0]
    assert "Score's own paper" in err and "square" in err


def test_render_score_sends_the_paper_when_it_is_named(monkeypatch, capsys):
    sent = []

    class FakeClient:
        def __init__(self, *a, **k):
            pass

        def request(self, method, path, **kwargs):
            if path == "/api/color-catalogs":
                return CATALOGS, None
            sent.append(kwargs["data"])
            raise cli.CliError("stop here")

    monkeypatch.setattr(cli, "ApiClient", FakeClient)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    args = _args("render-score", json.dumps({"version": "0.1.0", "instructions": []}),
                 "--color-catalog", "default", "--canvas-aspect", "wide")
    with pytest.raises(cli.CliError):
        cli.command_render_score(args)
    assert sent[0]["canvas_aspect"] == "wide"
    assert capsys.readouterr().err == ""


def test_analyze_replay_keeps_its_own_square_default():
    assert _args("analyze", "d", "--replay", "1").canvas_aspect == "square"


# ---- CLI-17: listings without the pictures ----------------------------------


class _History:
    """One saved work; records every listing query."""

    base_url = "http://example.test"

    def __init__(self, *a, **k):
        _History.queries = []
        _History.posts = []

    def request(self, method, path, *, query=None, data=None, headers=None, **kwargs):
        if method == "POST":
            _History.posts.append((path, data))
            return {"svg": "<svg/>", "score": {"version": "0.10"}, "render_hash_short": "ABCD"}, None
        assert (method, path) == ("GET", "/api/history")
        clean = {k: v for k, v in (query or {}).items() if v is not None}
        _History.queries.append(clean)
        item = {"id": WORK, "at": 1, "input": "x", "ddl": "d", "score": {"version": "0.10"},
                "render_hash": "rh3:" + "a" * 64, "render_hash_short": "AAAA",
                "render_color_catalog_id": "default", "render_canvas_aspect_id": "square",
                "render_seed": 1, "composition_seed": 2, "lineage_node_id": "n1",
                "svg": "" if clean.get("include_svg") is False else "<svg/>"}
        return {"items": [item], "total": 1}, None


def test_census_from_history_reads_the_listing_without_svg(monkeypatch):
    monkeypatch.setattr(cli, "ApiClient", _History)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    monkeypatch.setattr(cli, "_print_json", lambda data: None)
    assert cli.command_analyze(_args("analyze", "--census", "--history")) == 0
    assert _History.queries and all(q["include_svg"] is False for q in _History.queries)


def test_export_card_matches_the_hash_without_svg(monkeypatch, tmp_path):
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    seen = {}

    class Client(_History):
        def request_raw(self, method, path, **kwargs):
            seen["data"] = kwargs["data"]
            return b"\x89PNG", None

    monkeypatch.setattr(cli, "ApiClient", Client)
    monkeypatch.setattr(cli, "_print_json", lambda data: None)
    cli.command_export_card(_args("export-card", "AAAA", "--out", str(tmp_path / "card.png")))
    assert all(q["include_svg"] is False for q in _History.queries)
    assert seen["data"]["id"] == WORK


def test_history_export_reads_svg_only_for_the_chosen_works(monkeypatch, tmp_path):
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    monkeypatch.setattr(cli, "ApiClient", _History)
    monkeypatch.setattr(cli, "_print_json", lambda data: None)
    written = {}
    monkeypatch.setattr(cli, "_write_history_export", lambda items, **kw: written.setdefault("items", items) and {})
    cli.command_history_export(_args("history-export", "AAAA", "--out-dir", str(tmp_path)))
    listing, anchored = _History.queries
    assert listing["include_svg"] is False and "anchor_id" not in listing
    assert anchored["anchor_id"] == WORK
    assert anchored.get("include_svg") is not False
    assert written["items"][0]["svg"] == "<svg/>"


def test_refine_perform_reads_one_work_not_a_hundred(monkeypatch):
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    monkeypatch.setattr(cli, "ApiClient", _History)
    monkeypatch.setattr(cli, "_print_json", lambda data: None)
    monkeypatch.setattr(cli, "_fetch_color_catalogs", lambda client: {"catalogs": {"default": {}, "other": {}}})
    assert cli.command_refine(_args("refine", "perform", WORK, "--kind", "color")) == 0
    assert _History.queries == [{"anchor_id": WORK, "limit": 1, "include_svg": False}]


# ---- CLI-18: Idempotency-Key -------------------------------------------------


def test_a_paint_key_exists_only_when_history_is_saved():
    assert cli._paint_idempotency_headers(_args("paint", "x"), batch=False) is None
    first = cli._paint_idempotency_headers(_args("paint", "x", "--save-history"), batch=False)
    second = cli._paint_idempotency_headers(_args("paint", "x", "--save-history"), batch=False)
    assert set(first) == {"Idempotency-Key"} and first != second  # a uuid per run


def test_a_batch_key_names_the_run_the_line_and_the_composition_seed():
    args = _args("batch", "--file", "-", "--save-history")
    args.batch_run_id, args.batch_line_number = "run1", 3
    assert cli._paint_idempotency_headers(args, batch=True) == {"Idempotency-Key": "run1-3-0"}
    args.composition_seed = 7
    key = cli._paint_idempotency_headers(args, batch=True)
    assert key == {"Idempotency-Key": "run1-3-7"}
    assert cli._paint_idempotency_headers(args, batch=True) == key  # a resend repeats it
    args.save_history = False
    assert cli._paint_idempotency_headers(args, batch=True) is None


def _paint_through_main(monkeypatch, tmp_path, capsys, command, *flags):
    sent = []

    class FakeClient:
        def __init__(self, *a, **k):
            pass

        def request(self, method, path, *, data=None, headers=None, **kwargs):
            if path == "/api/color-catalogs":
                return CATALOGS, None
            if path == "/api/pipeline/batches":
                return {"lease": "lease-1"}, None
            if path.startswith("/api/pipeline/batches/"):
                return {"ok": True}, None
            assert (method, path) == ("POST", "/api/paint")
            sent.append((data, headers))
            return {"svg": "<svg/>", "score": {}, "description": "x"}, None

    monkeypatch.setattr(cli, "ApiClient", FakeClient)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    if command == "batch":
        source = tmp_path / "in.txt"
        source.write_text("one\ntwo\n", encoding="utf-8")
        argv = ["batch", "--file", str(source), "--out-dir", str(tmp_path / "out")]
    else:
        argv = ["paint", "one"]
    assert cli.main([*argv, "--no-progress", *flags]) == 0
    capsys.readouterr()
    return sent


@pytest.mark.parametrize("command", ["paint", "batch"])
def test_without_save_history_the_send_carries_no_key(command, monkeypatch, tmp_path, capsys):
    sent = _paint_through_main(monkeypatch, tmp_path, capsys, command)
    assert sent and all(headers is None for _, headers in sent)


def test_a_saved_paint_carries_a_key(monkeypatch, tmp_path, capsys):
    sent = _paint_through_main(monkeypatch, tmp_path, capsys, "paint", "--save-history")
    assert len(sent[0][1]["Idempotency-Key"]) == 36


def test_a_saved_batch_carries_a_key_per_line(monkeypatch, tmp_path, capsys):
    sent = _paint_through_main(monkeypatch, tmp_path, capsys, "batch", "--save-history")
    keys = [headers["Idempotency-Key"] for _, headers in sent]
    run_id = sent[0][0]["batch_run_id"]
    assert keys == [f"{run_id}-1-0", f"{run_id}-2-0"]


def test_the_final_retry_after_a_server_timeout_repeats_the_first_key(monkeypatch, tmp_path, capsys):
    sent = []

    class FakeClient:
        def __init__(self, *a, **k):
            pass

        def request(self, method, path, *, data=None, headers=None, **kwargs):
            if path == "/api/color-catalogs":
                return CATALOGS, None
            if path == "/api/pipeline/batches":
                return {"lease": "lease-1"}, None
            if path.startswith("/api/pipeline/batches/"):
                return {"ok": True}, None
            sent.append(headers)
            reasons = ["hard_timeout"] if len(sent) == 1 else []
            return {"svg": "<svg/>", "score": {}, "description": "x",
                    "interpret_fallback_reasons": reasons}, None

    monkeypatch.setattr(cli, "ApiClient", FakeClient)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    source = tmp_path / "in.txt"
    source.write_text("one\n", encoding="utf-8")
    assert cli.main(["batch", "--file", str(source), "--out-dir", str(tmp_path / "out"),
                     "--no-progress", "--save-history"]) == 0
    capsys.readouterr()
    assert len(sent) == 2
    assert sent[0] == sent[1] and sent[0]["Idempotency-Key"].endswith("-1-0")
