"""Description redraw resolves current plugins; DDL redraw retains saved ones."""
from copy import deepcopy
import json
from pathlib import Path

import pytest

from inku_server import db, macro_catalog
from inku_server.api_core import common
from inku_server.model_settings import normalize_model_settings
from inku_server.pipeline_candidate import PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_product import ProductPipelineEffects

FIXTURE = json.loads((Path(__file__).resolve().parents[2] / "persistence/fixtures/plugin-work-host-context.json").read_text())


@pytest.mark.parametrize("kind,expected_count", [("description", 0), ("direct_ddl", 1)])
def test_redrawing_after_plugin_disabled(monkeypatch, kind, expected_count):
    binding = PipelineBinding()
    manifest = default_manifest(binding)
    effects = ProductPipelineEffects(binding, manifest)
    context = deepcopy(FIXTURE["base"]["context"])
    saved_config = context["config"]
    current_config = deepcopy(manifest["pipeline"])
    monkeypatch.setattr(effects.settings, "config_for", lambda _owner, work, _limits=None:
                        deepcopy(saved_config if work else current_config))
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "packages", lambda: ())
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "is_enabled", lambda _name: False)
    monkeypatch.setattr(db, "get_user", lambda _owner, **_settings: {"id": "author"})
    monkeypatch.setattr(db, "get_model_settings", lambda: normalize_model_settings({}))
    monkeypatch.setattr(common, "_model_offered_to", lambda *_args, **_kwargs: True)
    work = {"saved_config": saved_config, "plugin_context_bytes": json.dumps(context).encode(),
            "host_options": {}, "metadata": {}}
    config, result = effects.prepare("author", kind, "若葉", {
        "instruction_lang": "ja", "stage1_model": "openai:fixture", "render_seed": 17,
    }, work)
    assert len(config["definitions"]) == expected_count
    assert len(result["macro_catalog"]["definition_locks"]) == expected_count
    if kind == "direct_ddl":
        assert config["definitions"] == saved_config["definitions"]
        assert config["compiler"] == saved_config["compiler"]


def test_new_work_keeps_server_selected_compiler_policy(monkeypatch):
    config = deepcopy(FIXTURE["base"]["context"]["config"])
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "packages", lambda: ())
    monkeypatch.setattr(macro_catalog.PLUGIN_PACKAGE_MANAGER, "is_enabled", lambda _name: False)
    result = macro_catalog.work_plugin_context(work_kind="new", language="ja", config=config)
    assert result["compiler"] == config["compiler"]
