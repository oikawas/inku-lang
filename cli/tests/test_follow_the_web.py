"""The opt-in flags that catch the CLI up with the Server and the Web (review C4).

Observed at the HTTP boundary with a fake server: what each flag puts on the wire,
and that a run naming none of them is the request it always was.
"""

from __future__ import annotations

import io
import json
import urllib.error

import pytest

from fake_pipeline import CATALOGS, FakePipeline
from inku_cli import cli
from test_cli import PAYLOAD_KEYS_WITHOUT_FLAGS

WORK = "76640192-0f3e-4c1a-9a1b-2d3c4e5f6a7b"
PARENT_NODE = "node-parent"

DESCRIBE = {
    "route": "read_and_draw", "sketch": "on", "composition": "on", "kotei": "on", "placement": "words",
    "wild": "on", "catalog": {"id": "default", "mode": "auto"}, "canvas_aspect": "golden",
    "models": {"stage1": "chatgpt:gpt-6.2-sol", "stage2": "chatgpt:gpt-6.2-sol"},
}
ME = {"model_settings": {"draw_defaults": {"describe": DESCRIBE, "batch_text": {**DESCRIBE, "kotei": "off"}}}}
WORK_ROW = {
    "id": WORK, "lineage_node_id": PARENT_NODE, "starred": True, "note": "old", "ddl": "円を置く。",
    "score": {"instructions": []}, "source_text": "円", "draw_options": {"route": "stages", "wild": "on"},
    "render_color_catalog_id": "default", "render_canvas_aspect_id": "square", "render_seed": 3,
}


class FakeServer:
    """Answers by (method, path); records every call as (method, path, body-or-query)."""

    def __init__(self, **routes):
        self.calls: list[tuple[str, str, object]] = []
        self.routes = {
            ("GET", "/api/color-catalogs"): CATALOGS,
            ("GET", "/api/auth/me"): ME,
            ("GET", "/api/history"): {"items": [WORK_ROW]},
            ("POST", "/api/paint"): {"description": "円", "ddl": "円。", "svg": "<svg/>", "score": {"instructions": []},
                                     "history_id": WORK},
            ("PATCH", f"/api/history/{WORK}/star"): {"id": WORK},
        }
        for key, value in routes.items():
            method, _, path = key.partition(" ")
            self.routes[(method, path)] = value

    def request(self, method, path, *, data=None, query=None, **kwargs):
        self.calls.append((method, path, data if data is not None else query))
        if (method, path) not in self.routes:
            raise AssertionError(f"unexpected request {method} {path}")
        answer = self.routes[(method, path)]
        return (answer(data) if callable(answer) else answer), None

    def sent(self, method, path):
        return [body for m, p, body in self.calls if (m, p) == (method, path)]


def run(monkeypatch, server, argv):
    monkeypatch.setattr(cli, "ApiClient", lambda *args, **kwargs: server)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    monkeypatch.setattr(cli, "PIPELINE_POLL_SECONDS", 0)
    return cli.main([*argv, "--no-progress"] if argv[0] in ("paint", "batch") else argv)


# --- CLI-1 ---------------------------------------------------------------------------------------

def test_a_bare_paint_sends_the_old_request_and_never_asks_for_the_defaults(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円"]) == 0
    assert set(server.sent("POST", "/api/paint")[0]) == PAYLOAD_KEYS_WITHOUT_FLAGS
    assert ("GET", "/api/auth/me") not in [(m, p) for m, p, _ in server.calls]


def test_defaults_web_fills_the_flags_that_were_not_written(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円", "--defaults", "web"]) == 0
    body = server.sent("POST", "/api/paint")[0]
    assert {key: body[key] for key in (
        "route", "composition", "sketch", "kotei", "placement", "wild", "catalog_mode", "canvas_aspect", "stage1_model", "stage2_model",
    )} == {
        "route": "read_and_draw", "composition": "on", "sketch": True, "kotei": "on", "placement": "words",
        "wild": True, "catalog_mode": "auto", "canvas_aspect": "golden",
        "stage1_model": "chatgpt:gpt-6.2-sol", "stage2_model": "chatgpt:gpt-6.2-sol",
    }
    assert body["catalog_id"] == "default"


def test_a_written_flag_wins_and_the_stages_route_gets_no_placement(monkeypatch, capsys):
    server = FakeServer()
    argv = ["paint", "円", "--defaults", "web", "--route", "stages", "--stage1-model", "mine:model", "--canvas-aspect", "square"]
    assert run(monkeypatch, server, argv) == 0
    body = server.sent("POST", "/api/paint")[0]
    assert body["route"] == "stages"
    assert body["stage1_model"] == "mine:model"
    assert body["canvas_aspect"] == "square"
    for key in ("placement", "composition", "kotei"):
        assert key not in body


def test_batch_reads_the_batch_text_tab(monkeypatch, capsys, tmp_path):
    lines = tmp_path / "lines.txt"
    lines.write_text("円\n", encoding="utf-8")
    def no_lease(body):
        raise cli.CliError("HTTP 404: no batches here")   # an older Server runs a batch without a lease
    server = FakeServer(**{"POST /api/pipeline/batches": no_lease})
    assert run(monkeypatch, server, ["batch", "--file", str(lines), "--defaults", "web"]) == 0
    assert server.sent("POST", "/api/paint")[0]["kotei"] == "off"


def test_a_server_without_draw_defaults_is_refused_before_anything_is_drawn(monkeypatch, capsys):
    server = FakeServer(**{"GET /api/auth/me": {"model_settings": {}}})
    assert run(monkeypatch, server, ["paint", "円", "--defaults", "web"]) == 2
    assert "draw_defaults" in capsys.readouterr().err
    assert not server.sent("POST", "/api/paint")


def test_defaults_and_like_cannot_be_combined_and_ddl_input_takes_neither(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円", "--defaults", "web", "--like", WORK]) == 2
    assert run(monkeypatch, server, ["paint", "円。", "--input-mode", "ddl", "--defaults", "web"]) == 2
    assert not server.calls


# --- CLI-2 ---------------------------------------------------------------------------------------

def test_like_takes_the_recorded_choices_through_the_server_and_not_the_wild_it_recorded(monkeypatch, capsys):
    server = FakeServer(**{"POST /api/auth/me/draw-options/for-tab": lambda body: {"options": {
        "route": "stages", "sketch": "off", "wild": "off", "catalog": {"id": "default", "mode": "fixed"},
        "canvas_aspect": "square", "models": {"stage1": "chatgpt:gpt-6-luna"},
    }}})
    assert run(monkeypatch, server, ["paint", "円", "--like", WORK]) == 0
    assert server.sent("POST", "/api/auth/me/draw-options/for-tab") == [
        {"options": WORK_ROW["draw_options"], "tab": "describe"}
    ]
    body = server.sent("POST", "/api/paint")[0]
    assert body["route"] == "stages" and body["catalog_mode"] == "fixed" and body["stage1_model"] == "chatgpt:gpt-6-luna"
    assert "wild" not in body and "sketch" not in body


def test_history_show_prints_the_recorded_choices(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["history", "show", WORK, "--part", "draw-options"]) == 0
    assert json.loads(capsys.readouterr().out) == WORK_ROW["draw_options"]
    assert run(monkeypatch, server, ["history", "show", WORK]) == 0
    assert json.loads(capsys.readouterr().out)["draw_options"] == WORK_ROW["draw_options"]


# --- CLI-3 ---------------------------------------------------------------------------------------

@pytest.mark.parametrize("argv,key,value", [
    (["--auto-title"], "auto_title", True),
    (["--no-count-generation"], "count_generation", False),
    (["--display-label", "No. 7"], "history_display_label", "No. 7"),
    (["--derivation-kind", "model_comparison"], "derivation_kind", "model_comparison"),
])
def test_the_new_marks_reach_the_body_only_when_written(argv, key, value):
    parser = cli.build_parser()
    assert cli._paint_payload(parser.parse_args(["paint", "円", *argv]), "円")[key] == value
    assert key not in cli._paint_payload(parser.parse_args(["paint", "円"]), "円")


def test_a_child_names_its_parent_node_and_gets_no_kotei_from_the_defaults(monkeypatch, capsys):
    server = FakeServer()
    argv = ["paint", "円", "--save-history", "--parent", WORK, "--derivation-kind", "language_comparison", "--defaults", "web"]
    assert run(monkeypatch, server, argv) == 0
    body = server.sent("POST", "/api/paint")[0]
    assert body["lineage_parent_node_id"] == PARENT_NODE
    assert body["derivation_kind"] == "language_comparison"
    assert "kotei" not in body and body["route"] == "read_and_draw"


def test_a_parent_needs_a_saved_work_and_a_kind_needs_a_parent(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円", "--parent", WORK]) == 2
    assert run(monkeypatch, server, ["paint", "円", "--derivation-kind", "model_comparison"]) == 2
    assert not server.sent("POST", "/api/paint")


def _http_error(monkeypatch, code, detail):
    def fail(request, **kwargs):
        raise urllib.error.HTTPError(request.full_url, code, "x", {}, io.BytesIO(json.dumps({"detail": detail}).encode()))
    monkeypatch.setattr(cli.urllib.request, "urlopen", fail)
    with pytest.raises(cli.CliError) as error:
        cli.ApiClient("http://x").request("POST", "/api/paint", data={})
    return str(error.value)


@pytest.mark.parametrize("resumable", [True, False])
def test_render_capacity_reports_retry_after_without_resending(monkeypatch, resumable):
    calls = []
    detail = {"code": "render_capacity_full", "message": "render capacity is full"}
    if resumable:
        detail.update(pipeline_variation_id="v1", pipeline_execution_id="e1")

    def fail(request, **kwargs):
        calls.append(request.full_url)
        raise urllib.error.HTTPError(request.full_url, 503, "full", {"Retry-After": "1"},
                                     io.BytesIO(json.dumps({"detail": detail}).encode()))

    monkeypatch.setattr(cli.urllib.request, "urlopen", fail)
    with pytest.raises(cli.CliError) as error:
        cli.ApiClient("http://x").request("POST", "/api/paint", data={})
    hint = (" [variation_id=v1 execution_id=e1; the run is kept: draw it with "
            "`inku-cli execution perform e1` instead of sending the request again]") if resumable else ""
    assert str(error.value) == f"HTTP 503: render capacity is full{hint} (Retry-After: 1)"
    assert calls == ["http://x/api/paint"]


def test_description_locked_is_shown_as_the_server_says_it(monkeypatch):
    message = _http_error(monkeypatch, 409, {"code": "description_locked", "message": "The parent work is held by its edited DDL."})
    assert message == "HTTP 409: The parent work is held by its edited DDL."


def test_a_409_that_waits_for_the_author_names_the_run_to_continue(monkeypatch):
    message = _http_error(monkeypatch, 409, {
        "code": "pipeline_patch_approval_required", "message": "pipeline patch approval required",
        "current_view": {"variation_id": "v1", "execution_id": "e1", "authority": {"revision": "4"}},
        "pipeline_variation_id": "v1", "pipeline_execution_id": "e1",
    })
    assert "variation_id=v1 execution_id=e1 revision=4" in message
    assert "inku-cli execution show v1" in message


# --- CLI-6 ---------------------------------------------------------------------------------------

def test_a_note_alone_keeps_the_star_it_found(monkeypatch, capsys):
    """/star takes `starred` with a default of false: a body of the note alone would take the star off."""
    server = FakeServer()
    assert run(monkeypatch, server, ["history", "mark", WORK, "--note", "test data"]) == 0
    assert server.sent("PATCH", f"/api/history/{WORK}/star") == [{"starred": True, "note": "test data"}]


def test_a_star_alone_leaves_the_note_out_and_an_explicit_no_star_removes_it(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["history", "mark", WORK, "--no-star"]) == 0
    assert server.sent("PATCH", f"/api/history/{WORK}/star") == [{"starred": False}]


def test_the_other_marks_have_their_own_routes(monkeypatch, capsys):
    base = f"/api/history/{WORK}"
    server = FakeServer(**{f"PATCH {base}/for-revision": {}, f"PATCH {base}/title": {}, f"PATCH {base}/for-share": {}})
    argv = ["history", "mark", WORK, "--for-revision", "--title", "題", "--for-share", "--share-group-id", "g1"]
    assert run(monkeypatch, server, argv) == 0
    assert server.sent("PATCH", f"{base}/for-revision") == [{"for_revision": True}]
    assert server.sent("PATCH", f"{base}/title") == [{"title": "題"}]
    assert server.sent("PATCH", f"{base}/for-share") == [{"for_share": True, "share_group_id": "g1"}]
    assert not server.sent("PATCH", f"{base}/star")


def test_mark_with_nothing_to_set_is_refused(monkeypatch, capsys):
    assert run(monkeypatch, FakeServer(), ["history", "mark", WORK]) == 2


def test_trash_and_restore_send_the_ids_as_written(monkeypatch, capsys):
    server = FakeServer(**{"POST /api/history/trash": {"ok": True, "count": 2}, "POST /api/history/restore": {"ok": True, "count": 1}})
    assert run(monkeypatch, server, ["history", "trash", "a", "b"]) == 0
    assert run(monkeypatch, server, ["history", "restore", "a"]) == 0
    assert server.sent("POST", "/api/history/trash") == [{"ids": ["a", "b"]}]
    assert server.sent("POST", "/api/history/restore") == [{"ids": ["a"]}]


def test_paint_note_is_written_after_the_save_and_keeps_the_star(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円", "--save-history", "--note", "test data"]) == 0
    assert "note" not in server.sent("POST", "/api/paint")[0]
    assert server.sent("PATCH", f"/api/history/{WORK}/star") == [{"starred": True, "note": "test data"}]


def test_a_note_without_a_saved_work_is_refused(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円", "--note", "x"]) == 2
    assert not server.calls


# --- CLI-5 ---------------------------------------------------------------------------------------

DERIVATION = {"color_arrangement_index": 2, "catalog_id": "default"}


def _refine_server(**extra):
    drawn = {"svg": "<svg/>", "score": {"instructions": []}, "ddl": "円を置く。", "derivation_metadata": DERIVATION}
    return FakeServer(**{
        "POST /api/color-arrangements/plan": {"entries": [{"index": 5}, {"index": 6}], "next_cursor": None, "total": 2},
        "POST /api/render-color-arrangement": drawn,
        "POST /api/ground-variants/plan": {"current": "paper", "entries": [{"material": "silk"}]},
        "POST /api/render-ground-variant": drawn,
        "POST /api/tool-variants/plan": {"mode": "uniform", "tools": {}, "sentences": [], "entries": [
            {"tools": {"0": "brush"}, "changes": []}, {"tools": {"0": "pen"}, "changes": []}]},
        "POST /api/render-tool-variant": drawn,
        "POST /api/render-canvas-fit": drawn,
        "POST /api/history": {"id": "child", "lineage_node_id": "n2"},
        **extra,
    })


@pytest.mark.parametrize("argv,route,body,kind", [
    (["--kind", "arrangement"], "/api/render-color-arrangement", {"work_id": WORK, "index": 5}, "color_arrangement_change"),
    (["--kind", "arrangement", "--index", "9", "--wild"], "/api/render-color-arrangement", {"work_id": WORK, "index": 9, "wild": True}, "color_arrangement_change"),
    (["--kind", "ground", "--material", "silk"], "/api/render-ground-variant", {"work_id": WORK, "material": "silk"}, "ground_change"),
    (["--kind", "tool", "--index", "1"], "/api/render-tool-variant", {"work_id": WORK, "mode": "uniform", "tools": {"0": "pen"}}, "tool_change"),
    (["--kind", "tool", "--mode", "per_sentence", "--tool", "0=brush", "--tool", "2=pen"], "/api/render-tool-variant",
     {"work_id": WORK, "mode": "per_sentence", "tools": {"0": "brush", "2": "pen"}}, "tool_change"),
    (["--kind", "fit", "--canvas-aspect", "golden"], "/api/render-canvas-fit", {"work_id": WORK, "canvas_aspect": "golden"}, "canvas_fit"),
])
def test_each_new_refinement_asks_the_server_and_saves_what_it_answered(monkeypatch, capsys, argv, route, body, kind):
    server = _refine_server()
    assert run(monkeypatch, server, ["refine", "perform", WORK, *argv]) == 0
    assert server.sent("POST", route) == [body]
    saved = server.sent("POST", "/api/history")[0]
    assert saved["derivation_kind"] == kind
    assert saved["derivation_metadata"] == DERIVATION   # as the Server wrote it
    assert saved["lineage_parent_node_id"] == PARENT_NODE


@pytest.mark.parametrize("kind,written,expected", [
    ("arrangement", [], False), ("arrangement", ["--wild"], True),
    ("ground", ["--material", "silk"], False), ("ground", ["--material", "silk", "--wild"], True),
    ("tool", [], False), ("tool", ["--wild"], True),
])
def test_the_saved_child_is_drawn_wild_only_when_the_flag_was_written(monkeypatch, capsys, kind, written, expected):
    """The Server draws these children again at save, from the body's render_wild; a parent drawn
    wild must not make the child wild unless --wild was written."""
    server = _refine_server(**{"GET /api/history": {"items": [{**WORK_ROW, "render_wild": True}]}})
    assert run(monkeypatch, server, ["refine", "perform", WORK, "--kind", kind, *written]) == 0
    saved = server.sent("POST", "/api/history")[0]
    assert saved.get("render_wild", False) is expected


def test_a_fit_takes_the_parents_wild_at_the_server_so_the_cli_sends_the_parents_record(monkeypatch, capsys):
    server = _refine_server(**{"GET /api/history": {"items": [{**WORK_ROW, "render_wild": True}]}})
    assert run(monkeypatch, server, ["refine", "perform", WORK, "--kind", "fit", "--canvas-aspect", "golden"]) == 0
    assert server.sent("POST", "/api/history")[0]["render_wild"] is True


def test_list_prints_the_plan_and_draws_nothing(monkeypatch, capsys):
    server = _refine_server()
    assert run(monkeypatch, server, ["refine", "perform", WORK, "--kind", "ground", "--list"]) == 0
    assert json.loads(capsys.readouterr().out)["entries"] == [{"material": "silk"}]
    assert not server.sent("POST", "/api/render-ground-variant") and not server.sent("POST", "/api/history")


@pytest.mark.parametrize("argv", [
    ["--kind", "fit"], ["--kind", "ground"], ["--kind", "color", "--material", "silk"],
    ["--kind", "fit", "--canvas-aspect", "golden", "--wild"], ["--kind", "tool", "--tool", "0=a", "--index", "1"],
])
def test_a_flag_on_the_wrong_kind_is_refused_before_anything_is_sent(monkeypatch, capsys, argv):
    server = _refine_server()
    assert run(monkeypatch, server, ["refine", "perform", WORK, *argv]) == 2
    assert not server.calls


TOOL_PLAN = {
    "tools": {"oil_paint": {"ja": "油絵具", "en": "oil paint"}, "pen": {"ja": "ペン", "en": "pen"}},
    "sentences": [{"index": 1, "tool": "pen"}, {"index": 4, "tool": "pen"}],
}


@pytest.mark.parametrize("word", ["oil_paint", "油絵具", "oil paint"])
def test_all_tools_uses_every_planned_index(monkeypatch, word):
    server = _refine_server(**{"POST /api/tool-variants/plan": TOOL_PLAN})
    assert run(monkeypatch, server, ["refine", "perform", WORK, "--kind", "tool", "--all-tools", word, "--no-save"]) == 0
    assert server.sent("POST", "/api/render-tool-variant") == [
        {"work_id": WORK, "mode": "uniform", "tools": {"1": "oil_paint", "4": "oil_paint"}}
    ]
    assert not server.sent("POST", "/api/history")


def test_unknown_tool_lists_names_without_drawing(monkeypatch, capsys):
    server = _refine_server(**{"POST /api/tool-variants/plan": TOOL_PLAN})
    assert run(monkeypatch, server, ["refine", "perform", WORK, "--kind", "tool", "--all-tools", "?"]) == 2
    error = capsys.readouterr().err
    assert all(word in error for word in ("oil_paint", "油絵具", "oil paint", "ペン"))
    assert not server.sent("POST", "/api/render-tool-variant")


@pytest.mark.parametrize("options", [
    ["tool", "--tool", "0=pen"], ["tool", "--index", "0"], ["tool", "--mode", "per_sentence"],
    ["tool", "--list"], ["layout"],
])
def test_all_tools_rejects_conflicts(monkeypatch, options):
    server = _refine_server()
    assert run(monkeypatch, server, ["refine", "perform", WORK, "--all-tools", "pen", "--kind", *options]) == 2
    assert not server.calls


def test_saved_output_prints_full_child_work_id(monkeypatch, tmp_path, capsys):
    child = "ba5eba11-1111-4222-8333-444444444444"
    server = _refine_server(**{"POST /api/history": {"id": child, "lineage_node_id": "n2"}})
    assert run(monkeypatch, server, ["refine", "perform", WORK, "--kind", "arrangement", "-o", str(tmp_path)]) == 0
    assert capsys.readouterr().out.splitlines() == [
        f"Saved: {tmp_path}/refine-arrangement-item.[json|svg]", f"history_id: {child}",
    ]


# --- CLI-7 ---------------------------------------------------------------------------------------

def test_execution_commands_send_what_the_web_buttons_send(monkeypatch, capsys, tmp_path):
    view = {"variation_id": "v1", "execution_id": "e1", "busy": False, "phase": {"tag": "score_ready"}}
    server = FakeServer(**{
        "GET /api/pipeline/variations/v1": view,
        "POST /api/pipeline/executions/e1/commands": view,
        "POST /api/pipeline/executions/e1/author-ddl": view,
    })
    ddl = tmp_path / "a.ddl"
    ddl.write_text("円を置く。", encoding="utf-8")
    for argv in (
        ["show", "v1"],
        ["approve", "e1", "--revision", "4", "--digest", "D"],
        ["decline", "e1", "--digest", "D"],
        ["edit", "e1", "--revision", "4", "--file", str(ddl)],
        ["perform", "e1"],
        ["cancel", "e1"],
    ):
        assert run(monkeypatch, server, ["execution", *argv]) == 0
    assert server.sent("POST", "/api/pipeline/executions/e1/commands") == [
        {"tag": "approve_patch", "expected_revision": "4", "proposal_digest": "D"},
        {"tag": "decline_patch", "proposal_digest": "D"},
        {"tag": "perform"},
        {"tag": "cancel"},
    ]
    assert server.sent("POST", "/api/pipeline/executions/e1/author-ddl") == [{"expected_revision": "4", "source": "円を置く。"}]


def test_execution_wait_polls_until_the_run_is_not_busy(monkeypatch, capsys):
    pipeline = FakePipeline()
    assert run(monkeypatch, pipeline, ["execution", "perform", "e1", "--wait"]) == 0
    assert pipeline.polls >= 1
    assert json.loads(capsys.readouterr().out)["phase"]["tag"] == "delivered"
