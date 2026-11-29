"""The core table must reproduce the complete pre-migration Server table."""

import json
from pathlib import Path

from inku_server import color_catalogs as catalogs
from inku_server.saved_work import saved_work


def test_core_table_matches_previous_server_literals():
    previous = json.loads(
        (Path(__file__).parent / "data" / "color-catalogs-before-core.json").read_text()
    )
    core = saved_work({"action": "color_catalogs"})
    assert catalogs.DEFAULT_COLOR_CATALOG_ID == previous["default"]
    assert list(catalogs.COLOR_KEYS) == previous["color_keys"]
    assert list(catalogs.SWATCH_KEY_ORDER) == previous["swatch_key_order"]
    assert catalogs.RENAMED_COLOR_CATALOG_IDS == previous["renamed"]
    assert list(catalogs._CATALOG_DEFINITIONS) == previous["definitions"]
    assert catalogs.color_catalogs() == previous["catalogs"]
    assert len(core["catalogs"]) == 13
    for row in core["catalogs"]:
        catalog_id = row["id"]
        expected = previous["render_maps"][catalog_id]
        assert len(expected) == 19
        assert row["render_color_map"] == expected
        assert catalogs.render_color_map_for_catalog(catalog_id) == expected


def test_renamed_ids_only_resolve_for_nameplates():
    assert catalogs.get_color_catalog("japanese") is None
    assert catalogs.render_color_map_for_catalog("japanese") is None
    assert catalogs.current_color_catalog_id("japanese") == "ink_season"
    assert catalogs.current_color_catalog_id("egyptian") is None
    assert catalogs.current_color_catalog_id("") == ""
