"""The rest of the catch-up (review C5): composition choices, history filters, `models --list`,
`render-score --wild`, the SVG ceiling, and the paint flags of `inspect`.

Observed at the HTTP boundary with a fake server; a run naming none of the new flags is the request it was.
"""

from __future__ import annotations

import json

import pytest

from fake_pipeline import FakePipeline
from inku_cli import cli
from test_cli import PAYLOAD_KEYS_WITHOUT_FLAGS
from test_follow_the_web import FakeServer


def run(monkeypatch, server, argv, **config):
    monkeypatch.setattr(cli, "ApiClient", lambda *args, **kwargs: server)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig(**config))
    monkeypatch.setattr(cli, "PIPELINE_POLL_SECONDS", 0)
    return cli.main([*argv, "--no-progress"] if argv[0] in ("paint", "batch") else argv)


def sent(server, method, path):
    return [body for m, p, body in server.calls if (m, p) == (method, path)]


READ_AND_DRAW = ["--route", "read_and_draw", "--composition", "on"]


# --- CLI-4 ---------------------------------------------------------------------------------------

def test_a_composition_form_and_a_main_law_run_as_a_pipeline_run(monkeypatch, capsys):
    server = FakePipeline()
    code = run(monkeypatch, server, ["paint", "円", *READ_AND_DRAW, "--composition-form", "grid", "--main-law", "B3", "--save-history"])
    assert code == 0
    [start] = sent(server, "POST", "/api/pipeline/variations")
    assert start["kind"] == "description" and start["text"] == "円"
    options = start["options"]
    assert (options["composition_form"], options["composition_main_law"]) == ("grid", "B3")
    assert (options["route"], options["composition"], options["save_history"]) == ("read_and_draw", "on", True)
    assert "composition_thesis" not in options
    assert sent(server, "POST", "/api/pipeline/executions/e1/commands") == [{"tag": "perform"}]
    assert sent(server, "POST", "/api/pipeline/executions/e1/discard") == []
    assert not [c for c in server.calls if c[1] == "/api/paint"]
    assert json.loads(capsys.readouterr().out)["history_id"] == "h1"


def test_a_thesis_is_the_authors_and_an_unsaved_run_is_dropped(monkeypatch, capsys):
    server = FakePipeline(saved=False)
    assert run(monkeypatch, server, ["paint", "円", *READ_AND_DRAW, "--thesis", "  余白が主役  "]) == 0
    [start] = sent(server, "POST", "/api/pipeline/variations")
    assert start["options"]["composition_thesis"] == "余白が主役"
    assert start["options"]["composition_thesis_source"] == "author"
    assert start["options"]["save_history"] is False
    assert len(sent(server, "POST", "/api/pipeline/executions/e1/discard")) == 1


@pytest.mark.parametrize("argv,said", [
    (["--thesis", "x", "--composition-form", "grid", *READ_AND_DRAW], "cannot be combined"),
    (["--thesis", "x" * 401, *READ_AND_DRAW], "1 to 400"),
    (["--composition-form", "grid"], "need --route read_and_draw and --composition on"),
    (["--main-law", "B1", "--route", "read_and_draw"], "need --route read_and_draw and --composition on"),
    (["--composition-form", "grid", "--input-mode", "ddl"], "no place with --input-mode ddl"),
])
def test_composition_choices_that_cannot_work_are_refused_before_anything_is_sent(monkeypatch, capsys, argv, said):
    server = FakePipeline()
    assert run(monkeypatch, server, ["paint", "円", *argv]) == 2
    assert said in capsys.readouterr().err
    assert not [c for c in server.calls if c[1] in ("/api/paint", "/api/pipeline/variations")]


def test_defaults_web_can_supply_the_route_a_composition_choice_needs(monkeypatch, capsys):
    server = FakeServer(**{
        "POST /api/pipeline/variations": lambda body: {"variation_id": "v1", "execution_id": "e1", "busy": False,
            "phase": {"tag": "performed"}, "authority": {"revision": "1"},
            "result": {"description": "円", "svg": "<svg/>", "score": {"instructions": []}, "history_id": "h1"}},
    })
    assert run(monkeypatch, server, ["paint", "円", "--defaults", "web", "--composition-form", "bands", "--save-history"]) == 0
    [start] = server.sent("POST", "/api/pipeline/variations")
    assert start["options"]["composition_form"] == "bands" and start["options"]["route"] == "read_and_draw"


def test_a_bare_paint_still_posts_the_old_body_to_api_paint(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円"]) == 0
    assert set(server.sent("POST", "/api/paint")[0]) == PAYLOAD_KEYS_WITHOUT_FLAGS


# --- CLI-8 ---------------------------------------------------------------------------------------

class _Captured:
    def __init__(self):
        self.urls = []

    def __call__(self, req, timeout=None):
        self.urls.append(req.full_url)

        class Response:
            def read(self):
                return b'{"items": []}'

            def __enter__(self):
                return self

            def __exit__(self, *exc):
                return False

        return Response()


def test_history_filters_reach_the_query_and_a_model_may_repeat(monkeypatch, capsys):
    captured = _Captured()
    monkeypatch.setattr(cli.urllib.request, "urlopen", captured)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    argv = ["history", "--batch-run-id", "run1", "--trashed", "--model", "a:b", "--model", "c:d"]
    assert cli.main(argv) == 0
    url = captured.urls[0]
    assert "batch_run_id=run1" in url and "trashed=True" in url
    assert "model=a%3Ab" in url and "model=c%3Ad" in url


def test_a_plain_history_listing_names_none_of_them(monkeypatch, capsys):
    captured = _Captured()
    monkeypatch.setattr(cli.urllib.request, "urlopen", captured)
    monkeypatch.setattr(cli, "load_config", lambda: cli.CliConfig())
    assert cli.main(["history"]) == 0
    assert not any(name in captured.urls[0] for name in ("batch_run_id", "trashed", "model"))


# --- CLI-9 ---------------------------------------------------------------------------------------

CATALOGS_OFFERED = {
    "drawing_catalog": [{"id": "chatgpt", "models": [
        {"id": "gpt-6.2-sol", "routing_available": True},
        {"id": "gpt-6-luna", "routing_available": False, "routing_reason": "plan"},
    ]}, {"id": "nvidia", "models": [{"id": "gemma", "enabled": True}]}],
}
CATALOGS_OFFERED["vision_catalog"] = CATALOGS_OFFERED["drawing_catalog"]


def _models_server(**extra):
    def reference(body):
        ref = body["queries"][0]["ref"]
        provider, _, model = ref.partition(":")
        return {"results": [{"outcome": "ok", "provider": provider, "model": model}]}
    return FakeServer(**{"GET /api/models": CATALOGS_OFFERED, "POST /api/model-references": reference, **extra})


def test_models_list_shares_the_published_models(monkeypatch, capsys):
    server = _models_server()
    assert run(monkeypatch, server, ["models", "--list", "--purpose", "drawing"]) == 0
    offered = json.loads(capsys.readouterr().out)["offered_models"]
    assert list(offered) == ["drawing"]
    assert run(monkeypatch, server, ["models", "--list", "--purpose", "vision"]) == 0
    assert json.loads(capsys.readouterr().out)["offered_models"] == {"vision": offered["drawing"]}
    assert offered["drawing"] == [
        {"ref": "chatgpt:gpt-6.2-sol", "available": True},
        {"ref": "chatgpt:gpt-6-luna", "available": False, "reason": "plan"},
        {"ref": "nvidia:gemma", "available": True},
    ]


def test_a_listed_model_saves_quietly_an_unlisted_or_unusable_one_saves_with_a_warning(monkeypatch, capsys):
    saved = []
    monkeypatch.setattr(cli, "save_config", lambda config: saved.append(config))
    server = _models_server()
    assert run(monkeypatch, server, ["models", "--stage1-model", "chatgpt:gpt-6.2-sol"]) == 0
    assert saved[0].stage1_model == "chatgpt:gpt-6.2-sol"
    assert "warning" not in capsys.readouterr().err
    # a developer-only provider is not in the list, yet the gate that draws accepts it
    assert run(monkeypatch, server, ["models", "--stage1-model", "ollama:llama"]) == 0
    assert saved[1].stage1_model == "ollama:llama"
    assert "not in the models this Server lists" in capsys.readouterr().err
    assert run(monkeypatch, server, ["models", "--stage1-model", "chatgpt:gpt-6-luna"]) == 0
    assert saved[2].stage1_model == "chatgpt:gpt-6-luna"
    err = capsys.readouterr().err
    assert "cannot be used" in err and "plan" in err


def _real_reference_server(known=("chatgpt", "nvidia", "ollama"), catalogs=CATALOGS_OFFERED):
    def reference(body):
        ref = body["queries"][0]["ref"]
        head, _, rest = ref.partition(":")
        if head in known and rest:
            return {"results": [{"provider": head, "model": rest}]}
        return {"results": [{"provider": "nvidia", "model": ref, "outcome": "ok"}]}
    return FakeServer(**{"GET /api/models": catalogs, "POST /api/model-references": reference})


def test_an_unknown_provider_is_refused_and_not_saved(monkeypatch, capsys):
    saved = []
    monkeypatch.setattr(cli, "save_config", lambda config: saved.append(config))
    server = _real_reference_server()
    assert run(monkeypatch, server, ["models", "--stage1-model", "nosuchprovider:xyz"]) == 2
    err = capsys.readouterr().err
    assert "does not know the provider nosuchprovider" in err
    assert saved == []
    # developer-only providers are known: a warning, saved
    for ref in ("ollama:xxx", "nvidia:xxx"):
        assert run(monkeypatch, server, ["models", "--stage1-model", ref]) == 0
        assert "not in the models this Server lists" in capsys.readouterr().err
    assert [c.stage1_model for c in saved] == ["ollama:xxx", "nvidia:xxx"]


def test_a_listed_bare_name_holding_a_colon_is_saved(monkeypatch, capsys):
    saved = []
    monkeypatch.setattr(cli, "save_config", lambda config: saved.append(config))
    catalogs = {"drawing_catalog": [{"id": "ollama-cloud", "models": [{"id": "llama3.2:3b"}]}], "vision_catalog": []}
    server = _real_reference_server(catalogs=catalogs)
    assert run(monkeypatch, server, ["models", "--stage1-model", "llama3.2:3b"]) == 0
    assert saved[0].stage1_model == "llama3.2:3b"
    assert "does not know" not in capsys.readouterr().err


def test_without_the_catalog_an_unknown_provider_is_saved_as_before(monkeypatch, capsys):
    saved = []
    monkeypatch.setattr(cli, "save_config", lambda config: saved.append(config))

    def missing(body):
        raise cli.CliError("HTTP 404: not found")
    routes = _real_reference_server().routes
    server = FakeServer(**{"GET /api/models": missing, "POST /api/model-references": routes[("POST", "/api/model-references")]})
    assert run(monkeypatch, server, ["models", "--stage1-model", "nosuchprovider:xyz"]) == 0
    assert saved[0].stage1_model == "nosuchprovider:xyz"


def test_a_reference_the_server_cannot_resolve_is_refused_and_not_saved(monkeypatch, capsys):
    saved = []
    monkeypatch.setattr(cli, "save_config", lambda config: saved.append(config))
    server = _models_server(**{"POST /api/model-references": {"results": [{"outcome": "refused", "reason": "unknown_action"}]}})
    assert run(monkeypatch, server, ["models", "--stage1-model", ":::"]) == 2
    assert "can read" in capsys.readouterr().err
    assert saved == []


def test_a_server_without_the_catalog_route_saves_as_before(monkeypatch, capsys):
    saved = []
    monkeypatch.setattr(cli, "save_config", lambda config: saved.append(config))

    def missing(body):
        raise cli.CliError("HTTP 404: not found")
    server = FakeServer(**{"GET /api/models": missing, "POST /api/model-references": missing})
    assert run(monkeypatch, server, ["models", "--vision-model", "whatever:model"]) == 0
    assert saved[0].vision_model == "whatever:model"


def test_purpose_alone_is_refused(monkeypatch, capsys):
    assert run(monkeypatch, FakeServer(), ["models", "--purpose", "vision"]) == 2


# --- CLI-10 / CLI-11 -----------------------------------------------------------------------------

def test_render_score_sends_wild_only_when_written(monkeypatch, capsys):
    rendered = {"score": {}, "svg": "<svg/>", "render_hash": "h", "render_hash_short": "h", "render_build_number": 1,
                "render_engine_id": "e", "render_engine_version": "1", "ddl_version": "1", "ddl_engine_version": "1",
                "render_color_catalog_id": "default", "render_color_source": "x", "render_canvas_aspect": "s",
                "render_canvas_aspect_id": "square", "render_canvas_aspect_ratio": 1.0, "render_seed": 1}
    server = FakeServer(**{"POST /api/render-score": rendered})
    assert run(monkeypatch, server, ["render-score", "{}", "--from-work", "w1"]) == 0
    assert "wild" not in server.sent("POST", "/api/render-score")[0]
    assert run(monkeypatch, server, ["render-score", "{}", "--from-work", "w1", "--wild"]) == 0
    assert server.sent("POST", "/api/render-score")[1]["wild"] is True


def test_the_svg_ceiling_flag_reaches_the_limits_body_and_stays_in_1_to_32(monkeypatch, capsys):
    server = FakeServer(**{"PUT /api/settings/limits": {}})
    assert run(monkeypatch, server, ["config", "update", "--limit-max-generated-svg-mib", "20"]) == 0
    assert server.sent("PUT", "/api/settings/limits") == [{"max_generated_svg_mib": 20}]
    assert run(monkeypatch, server, ["config", "update", "--limit-max-generated-svg-mib", "33"]) == 2
    assert "1 to 32" in capsys.readouterr().err
    assert len(server.sent("PUT", "/api/settings/limits")) == 1


def test_the_svg_ceiling_is_not_a_work_limit():
    assert "max_generated_svg_mib" not in cli.RENDER_LIMIT_FIELDS


# --- CLI-12 --------------------------------------------------------------------------------------

def _inspect(monkeypatch, tmp_path, extra):
    server = FakeServer(**{"POST /api/paint": {"ddl": "円。", "svg": "<svg/>", "render_hash_short": "ab"}})
    argv = ["inspect", "円", "--models", "m1,m2", "-o", str(tmp_path), *extra]
    assert run(monkeypatch, server, argv) == 0
    return server.sent("POST", "/api/paint")


def test_inspect_without_paint_flags_sends_the_request_it_always_did(monkeypatch, tmp_path, capsys):
    bodies = _inspect(monkeypatch, tmp_path, [])
    assert bodies[0] == {"description": "円", "stage1_model": "m1", "stage2_model": "m1",
                         "save_history": False, "count_generation": False}


def test_inspect_takes_paint_flags_through_the_paint_payload(monkeypatch, tmp_path, capsys):
    bodies = _inspect(monkeypatch, tmp_path, ["--route", "read_and_draw", "--composition", "on", "--sketch",
                                              "--canvas-aspect", "golden", "--render-seed", "5"])
    assert [b["stage1_model"] for b in bodies] == ["m1", "m2"]
    body = bodies[0]
    assert (body["route"], body["composition"], body["sketch"], body["canvas_aspect"], body["render_seed"]) == (
        "read_and_draw", "on", True, "golden", 5)
    assert body["save_history"] is False and body["count_generation"] is False


def test_inspect_defaults_web_fills_the_unwritten_flags(monkeypatch, tmp_path, capsys):
    bodies = _inspect(monkeypatch, tmp_path, ["--defaults", "web", "--route", "stages"])
    assert bodies[0]["route"] == "stages" and bodies[0]["sketch"] is True and bodies[0]["wild"] is True
    assert [b["stage1_model"] for b in bodies] == ["m1", "m2"]


# --- CLI-20 --------------------------------------------------------------------------------------

def test_a_canvas_id_the_cli_does_not_list_goes_to_the_server(monkeypatch, capsys):
    server = FakeServer()
    assert run(monkeypatch, server, ["paint", "円", "--canvas-aspect", "future_paper"]) == 0
    assert server.sent("POST", "/api/paint")[0]["canvas_aspect"] == "future_paper"
    assert "future_paper" not in cli.CANVAS_ASPECTS


# --- a composition choice and a parent ------------------------------------------------------------

def test_composition_flags_are_refused_with_a_parent(monkeypatch, capsys):
    server = FakePipeline()
    argv = ["paint", "円", *READ_AND_DRAW, "--save-history", "--parent", "w1", "--thesis", "余白"]
    assert run(monkeypatch, server, argv) == 2
    err = capsys.readouterr().err
    assert "without --parent" in err and "paint --parent" in err
    assert server.calls == []
