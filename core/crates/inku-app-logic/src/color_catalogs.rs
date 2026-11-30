//! Shared color catalogs and display-name resolution.
use std::sync::OnceLock;

use serde_json::{Map, Value, json};

use crate::shipping_defaults::{Refused, refused};

const DATA: &str = include_str!("../../inku-pipeline/data/color-catalogs.json");

fn table() -> &'static Value {
    static TABLE: OnceLock<Value> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(DATA).expect("bundled color catalogs are valid JSON"))
}

/// Add the same swatches the Server API returns and the map used by renderers.
fn enriched(catalog: &Value, order: &[Value]) -> Value {
    let mut catalog = catalog.clone();
    let map = catalog["map"].as_object().expect("catalog map");
    let swatches: Vec<Value> = order
        .iter()
        .map(|key| map[key.as_str().expect("swatch key")].clone())
        .collect();
    let mut render_map = map.clone();
    for color in catalog["palette"].as_array().expect("catalog palette") {
        let name = color["name"].as_str().expect("palette name");
        render_map.insert(format!("palette:{name}"), color["code"].clone());
    }
    catalog["swatches"] = json!(swatches);
    catalog["render_color_map"] = Value::Object(render_map);
    catalog
}

pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Option<Result<Value, Refused>> {
    if action != "color_catalogs" && action != "color_catalog" {
        return None;
    }
    let data = table();
    let catalogs = data["catalogs"].as_array().expect("catalogs");
    let order = data["swatch_key_order"]
        .as_array()
        .expect("swatch key order");
    if action == "color_catalogs" {
        let catalogs: Vec<Value> = catalogs
            .iter()
            .map(|catalog| enriched(catalog, order))
            .collect();
        return Some(Ok(json!({
            "outcome": "ok",
            "schema": data["schema"],
            "default_catalog_id": data["default_catalog_id"],
            "color_key_order": data["color_key_order"],
            "swatch_key_order": order,
            "renamed_catalog_ids": data["renamed_catalog_ids"],
            "catalogs": catalogs
        })));
    }
    let Some(id) = request.get("id").and_then(Value::as_str) else {
        return Some(Err(refused("unknown_color_catalog", "id")));
    };
    let renamed = data["renamed_catalog_ids"].get(id).and_then(Value::as_str);
    let resolved = renamed.unwrap_or(id);
    let Some(catalog) = catalogs.iter().find(|catalog| catalog["id"] == resolved) else {
        return Some(Err(refused("unknown_color_catalog", id)));
    };
    let catalog = enriched(catalog, order);
    Some(Ok(json!({
        "outcome": "ok",
        "catalog_id": resolved,
        "renamed_from": renamed.map(|_| id),
        "render_color_map": catalog["render_color_map"],
        "catalog": catalog
    })))
}
