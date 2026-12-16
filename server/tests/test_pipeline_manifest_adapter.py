from copy import deepcopy

import pytest

from inku_server.pipeline_candidate import PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_product import ProductPipelineEffects, RunOptions
from inku_server.pipeline_settings import PipelineSettings


def test_custom_manifest_render_values_are_preserved(monkeypatch):
    monkeypatch.setenv("INKU_PIPELINE_CONFIG", "custom.json")
    binding = PipelineBinding()
    manifest = default_manifest(binding)
    manifest["render"]["options"]["canvas"] = {"width": 800, "height": 800}
    manifest["render"]["options"]["custom_option"] = "configured"
    manifest["render"]["clip"]["max_iterations"] = 73
    settings = PipelineSettings(binding, manifest, admin_limits_for=lambda _: {})
    result = settings.render_for({"delivery": {"compiler_options": manifest["pipeline"]["compiler"]}})
    assert result["options"]["canvas"] == {"width": 800, "height": 800}
    assert result["options"]["custom_option"] == "configured"
    assert result["clip"]["max_iterations"] == 73


def test_run_options_advertise_both_canvas_fit_values():
    field = RunOptions.model_json_schema()["properties"]["canvas_fit"]
    assert field["anyOf"][0]["enum"] == ["contain", "none"]


@pytest.mark.parametrize(("requested", "expected"), [
    ("none", None), (None, "contain"), ("contain", "contain"),
])
def test_child_can_clear_or_inherit_parent_canvas_fit(monkeypatch, requested, expected):
    from inku_server import db
    from inku_server.api_core import common
    from inku_server.model_settings import normalize_model_settings

    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    monkeypatch.setattr(db, "get_model_settings", lambda: normalize_model_settings({}))
    monkeypatch.setattr(db, "get_user", lambda *args, **kwargs: None)
    binding = PipelineBinding()
    manifest = default_manifest(binding)
    parent = deepcopy(manifest["pipeline"])
    parent["compiler"]["host"]["canvas_fit"] = "contain"
    options = {"catalog_mode": "auto", "render_seed": 71, "stage1_model": "openai:fixture"}
    if requested is not None:
        options["canvas_fit"] = requested
    config, _ = ProductPipelineEffects(binding, manifest).prepare(
        "author", "direct_ddl", "赤い円を置く。", options, {"saved_config": parent, "metadata": {}})
    assert config["compiler"]["host"].get("canvas_fit") == expected
    assert all(entry["resolved"].get("canvas_fit") == expected for entry in config["catalogs"])


def _description_config(monkeypatch, options):
    from inku_server import db
    from inku_server.api_core import common
    from inku_server.model_settings import normalize_model_settings

    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    monkeypatch.setattr(db, "get_model_settings", lambda: normalize_model_settings({}))
    monkeypatch.setattr(db, "get_user", lambda *args, **kwargs: None)
    binding = PipelineBinding()
    manifest = default_manifest(binding)
    config, _ = ProductPipelineEffects(binding, manifest).prepare(
        "author", "description", "赤い円が消えかけている。",
        {"catalog_mode": "auto", "render_seed": 71, "stage1_model": "openai:fixture", **options},
        None)
    return config


def test_a_paint_request_without_kotei_makes_the_same_run_options():
    from inku_server.pipeline_compat import _options

    base = {"route": "read_and_draw", "composition": "on"}
    assert "kotei" not in _options(dict(base), save_history=True)
    assert RunOptions(**_options(dict(base), save_history=True)).kotei is None
    assert _options({**base, "kotei": "on"}, save_history=True)["kotei"] == "on"


def test_kotei_on_reaches_the_manifest_only_for_read_and_draw(monkeypatch):
    without = _description_config(monkeypatch, {"route": "read_and_draw"})
    assert without["description_ddl"] == {"review": without["description_ddl"]["review"], "colors": True, "placement": "words"}
    off = _description_config(monkeypatch, {"route": "read_and_draw", "kotei": "off"})
    assert off["description_ddl"] == without["description_ddl"]
    on = _description_config(monkeypatch, {"route": "read_and_draw", "kotei": "on"})
    assert on["description_ddl"] == {**without["description_ddl"], "kotei": True}
    stages = _description_config(monkeypatch, {"route": "stages", "kotei": "on"})
    assert "description_ddl" not in stages


@pytest.mark.parametrize("mode", [None, "words", "numbers"])
def test_position_notation_is_a_run_choice(monkeypatch, mode):
    config = _description_config(monkeypatch, {"route": "read_and_draw", "placement": mode})
    assert config["description_ddl"]["placement"] == (mode or "words")
    assert "description_ddl" not in _description_config(monkeypatch, {"route": "stages"})
