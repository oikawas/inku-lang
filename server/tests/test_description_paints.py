"""A paint the description names outright, from the prepared run to a child of the saved work."""
import pytest

from inku_server import db
from inku_server.color_catalogs import render_color_map_for_catalog
from inku_server.pipeline_api import saved_work_parent
from inku_server.pipeline_candidate import CandidateExecution

from .test_retired_catalog_children import retired_parent  # noqa: F401  (the store and effects fixture)

CATALOG = "ink_porcelain"
# The seed alone picks the bright vermilion for this catalog's red.
SEED = 2
OPTIONS = {"catalog_id": CATALOG, "catalog_mode": "fixed", "render_seed": SEED,
           "stage1_model": "openai:fixture", "save_artifacts": False, "count_generation": False}


def _red(config):
    return next(color["concrete_rgb"] for color in config["compiler"]["host"]["palette"]["observations"]
                if color["abstract_color"] == "red")


def _drawn(effects, store, description, ddl, work=None, options=OPTIONS):
    """Draw instructions for a description through the real compiler and renderer, and save the work."""
    source = work or {"description": description}
    config, context = effects.prepare("author", "direct_ddl", ddl, options, source)
    context.update(description=description, committed_description=description, derivation_kind="new")
    run = CandidateExecution(effects.binding, store, owner_id="author", config=config, context=context,
                             provider=lambda _: pytest.fail("a complete DDL called a provider"), allow_render=True)
    run.start_new({"tag": "direct_ddl", "source": ddl})
    run.run_effect()
    snapshot = run.snapshot()
    assert snapshot["phase"]["tag"] == "score_ready"
    # The core refuses here when the map and the compiled palette differ.
    run.command({"tag": "render", **effects.render_options(snapshot, run.context, {"tag": "perform"})})
    return effects.save_result("author", run.snapshot(), run.context, run._rendered), _red(config)


def test_the_description_fixes_the_paint_of_a_new_work(retired_parent):  # noqa: F811
    effects, *_ = retired_parent
    plain = render_color_map_for_catalog(CATALOG)
    for description, red in (("赤い丸", [255, 77, 0]), ("真っ赤な丸", [201, 31, 36])):
        config, context = effects.prepare("author", "description", description, OPTIONS, None)
        assert _red(config) == red
        assert (context["color_maps"][CATALOG] == plain) is (description == "赤い丸")
    # Instructions with no description keep the seed's paint.
    config, context = effects.prepare("author", "direct_ddl", "赤い円を置く。", OPTIONS, None)
    assert _red(config) == [255, 77, 0] and context["color_maps"][CATALOG] == plain


def test_editing_the_instructions_keeps_the_red_of_the_saved_work(retired_parent):  # noqa: F811
    effects, store, *_ = retired_parent
    result, red = _drawn(effects, store, "真っ赤な丸", "赤い円を置く。")
    assert red == [201, 31, 36] and "#c91f24" in result["svg"]
    saved = db.get_items("author", [result["history_id"]])[0]
    assert saved["render_color_map"]["recolor:#ff4d00"] == "#c91f24"
    _, work = saved_work_parent(store, "author", result["history_id"])
    child, red = _drawn(effects, store, "真っ赤な丸", "赤い四角を置く。", work)
    assert red == [201, 31, 36] and "#c91f24" in child["svg"] and "#ff4d00" not in child["svg"]
    # A changed color arrangement is kept the same way, and another catalog takes neither.
    work["metadata"]["render_color_map"] = {**saved["render_color_map"],
                                            "recolor:#c91f24": "#0057a8", "recolor:#ff4d00": "#0057a8"}
    config, _ = effects.prepare("author", "direct_ddl", "赤い円を置く。", OPTIONS, work)
    assert _red(config) == [0, 87, 168]
    _, context = effects.prepare("author", "direct_ddl", "赤い円を置く。", {**OPTIONS, "catalog_id": "default"}, work)
    assert "recolor:#c91f24" not in context["color_maps"]["default"]
