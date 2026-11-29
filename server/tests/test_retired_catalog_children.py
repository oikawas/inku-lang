from dataclasses import asdict

import pytest
from sqlalchemy import create_engine
from sqlalchemy.orm import sessionmaker

from inku_server import db
from inku_server.color_catalogs import render_color_map_for_catalog
from inku_server.persistence.schema import Base, UserAccountRow
from inku_server.persistence.variation_authority import VariationAuthorityStore
from inku_server.pipeline_candidate import CandidateExecution, CandidateHostError, PipelineBinding
from inku_server.pipeline_defaults import default_manifest
from inku_server.pipeline_product import ProductPipelineEffects


@pytest.fixture
def retired_parent(tmp_path, monkeypatch):
    from inku_server.api_core import common, rendering, thumbnails

    engine = create_engine(f"sqlite:///{tmp_path / 'retired.db'}")
    Base.metadata.create_all(engine)
    monkeypatch.setattr(db, "engine", engine)
    monkeypatch.setattr(db, "SessionLocal", sessionmaker(bind=engine))
    monkeypatch.setattr(common, "_model_offered_to", lambda *args, **kwargs: True)
    monkeypatch.setattr(rendering, "_submit_history_artifact_save", lambda _: None)
    monkeypatch.setattr(thumbnails, "submit_thumbnail_build", lambda _: None)
    with engine.begin() as connection:
        connection.execute(UserAccountRow.__table__.insert().values(
            id="author", username="author", email="author@example.test",
            password_hash="unused", role="user", at=1,
        ))
    colors = render_color_map_for_catalog("default")
    colors["black"] = "#123456"
    db.add_item({"id": "retired-parent", "user_id": "author", "at": 1, "input": "A circle",
                 "ddl": "赤い円を置く。", "score": {}, "svg": "<svg/>",
                 "catalog_id": "desert_mineral", "render_color_catalog_id": "desert_mineral",
                 "render_color_catalog_name": "Old Desert", "render_color_catalog_sub": "recorded",
                 "render_color_map": colors})
    store = VariationAuthorityStore(engine)
    work = asdict(store.read_legacy_history("author", "retired-parent"))
    binding = PipelineBinding()
    effects = ProductPipelineEffects(binding, default_manifest(binding))
    yield effects, store, work, colors
    engine.dispose()


def test_retired_parent_colors_and_name_are_saved_with_the_child(retired_parent):
    effects, store, work, colors = retired_parent
    assert work["metadata"]["render_color_map"] == colors
    options = {"catalog_id": "desert_mineral", "catalog_mode": "fixed", "render_seed": 71,
               "stage1_model": "openai:fixture", "save_artifacts": False, "count_generation": False}
    config, context = effects.prepare("author", "direct_ddl", "赤い円を置く。", options, work)
    assert config["compiler"]["host"]["resolved_catalog_id"] == "desert_mineral"
    assert context["color_maps"]["desert_mineral"] == colors
    context.update(description="A circle", committed_description="A circle", derivation_kind="new")
    run = CandidateExecution(effects.binding, store, owner_id="author", config=config, context=context,
                             provider=lambda _: pytest.fail("a complete DDL called a provider"))
    run.start_new({"tag": "direct_ddl", "source": "赤い円を置く。"})
    run.run_effect()
    snapshot = run.snapshot()
    assert snapshot["phase"]["tag"] == "score_ready"
    effects.render_options(snapshot, run.context, {"tag": "perform"})
    rendered = {"svg": "<svg/>", "metadata": {"render_engine_id": "default", "render_engine_version": "1"}}
    result = effects.save_result("author", snapshot, run.context, rendered)
    saved = db.get_items("author", [result["history_id"]])[0]
    assert saved["catalog_id"] == saved["render_color_catalog_id"] == "desert_mineral"
    assert saved["render_color_catalog_name"] == "Old Desert"
    assert saved["render_color_catalog_sub"] == "recorded"
    assert saved["render_color_map"] == colors


def test_retired_parent_without_colors_uses_default(retired_parent):
    effects, _, work, _ = retired_parent
    work["metadata"]["render_color_map"] = None
    config, context = effects.prepare("author", "direct_ddl", "赤い円を置く。",
        {"catalog_id": "desert_mineral", "catalog_mode": "fixed", "render_seed": 71,
         "stage1_model": "openai:fixture"}, work)
    assert config["compiler"]["host"]["resolved_catalog_id"] == "default"
    assert context["host_options"]["catalog_id"] == "default"
    assert context["color_maps"]["default"] == render_color_map_for_catalog("default")


def test_other_retired_id_and_auto_are_refused_but_random_stays_current(retired_parent, monkeypatch):
    effects, _, work, _ = retired_parent
    base = {"stage1_model": "openai:fixture", "render_seed": 71}
    for selection in ({"catalog_id": "other_retired", "catalog_mode": "fixed"},
                      {"catalog_id": "desert_mineral", "catalog_mode": "auto"}):
        with pytest.raises(CandidateHostError, match="unknown_color_catalog"):
            effects.prepare("author", "direct_ddl", "赤い円を置く。", {**base, **selection}, work)
    monkeypatch.setattr("inku_server.pipeline_product.secrets.choice", lambda choices: choices[0])
    _, context = effects.prepare("author", "direct_ddl", "赤い円を置く。",
        {**base, "catalog_id": "desert_mineral", "catalog_mode": "random"}, work)
    assert context["host_options"]["catalog_id"] == "default"
