"""Color catalogs supplied by the shared saved-work contract."""

from __future__ import annotations

from typing import Any

from inku_server.saved_work import saved_work, shipping_rule

_CATALOG_TABLE = shipping_rule({"action": "color_catalogs"})
COLOR_KEYS: tuple[str, ...] = tuple(_CATALOG_TABLE["color_key_order"])
DEFAULT_COLOR_CATALOG_ID: str = _CATALOG_TABLE["default_catalog_id"]
SWATCH_KEY_ORDER: tuple[str, ...] = tuple(_CATALOG_TABLE["swatch_key_order"])
# Catalogs that were renamed. Works saved before a rename still carry the old
# id, and this table is the only thing that can read it back.
#
# It is a nameplate table, never a color one. The colors a work was drawn in
# live in that work's own snapshot, and the id is also seed material for the
# chromatic work-color assignment (renderer._WORK_COLOR_SEED_FIELDS), so
# rewriting the id a work was DRAWN with would repaint it out of the very same
# map -- measured 2026-08-09: 38-70% of seeds land on a different assignment
# across these nine pairs. Hence the migration that uses this touches the
# display column only, and this table is otherwise read at display time.
RENAMED_COLOR_CATALOG_IDS: dict[str, str] = dict(_CATALOG_TABLE["renamed_catalog_ids"])

# Preserve the existing public catalog shape and map order. The core table also
# carries render_color_map, which is not part of the catalog API response.
_CATALOG_DEFINITIONS: tuple[dict[str, Any], ...] = tuple(
    {
        "id": catalog["id"],
        "name": catalog["name"],
        "sub": catalog["sub"],
        "sub_ja": catalog["sub_ja"],
        "map": {key: catalog["map"][key] for key in COLOR_KEYS},
        "palette": catalog["palette"],
    }
    for catalog in _CATALOG_TABLE["catalogs"]
)

COLOR_CATALOGS: tuple[dict[str, Any], ...] = tuple(
    {
        **{key: catalog[key] for key in ("id", "name", "sub", "sub_ja", "map")},
        "swatches": row["swatches"],
        "palette": catalog["palette"],
    }
    for catalog, row in zip(_CATALOG_DEFINITIONS, _CATALOG_TABLE["catalogs"], strict=True)
)


def color_catalog_ids() -> tuple[str, ...]:
    return tuple(str(catalog["id"]) for catalog in COLOR_CATALOGS)


def color_catalogs() -> list[dict[str, Any]]:
    return [dict(catalog) for catalog in COLOR_CATALOGS]


def get_color_catalog(catalog_id: str | None) -> dict[str, Any] | None:
    resolved = catalog_id or DEFAULT_COLOR_CATALOG_ID
    for catalog in COLOR_CATALOGS:
        if catalog["id"] == resolved:
            return dict(catalog)
    return None


def current_color_catalog_id(catalog_id: str | None) -> str | None:
    """Resolve a historical nameplate without changing a work's color snapshot."""
    if catalog_id is None:
        return DEFAULT_COLOR_CATALOG_ID
    # The old nameplate lookup preserves an empty string, even though the
    # catalog lookup treats it as the default.
    if catalog_id == "":
        return ""
    answer = saved_work({"action": "color_catalog", "id": catalog_id})
    if answer.get("outcome") == "ok":
        return answer["catalog_id"]
    if answer.get("code") == "unknown_color_catalog":
        return None
    raise ValueError(f"color catalog core: {answer!r}")


def render_color_map_for_catalog(catalog_id: str | None) -> dict[str, str] | None:
    catalog = get_color_catalog(catalog_id)
    if catalog is None:
        return None
    color_map: dict[str, str] = dict(catalog["map"])
    for color in catalog["palette"]:
        color_map[f"palette:{color['name']}"] = color["code"]
    return color_map
