//! Parts of Scores whose placements are resolved, as the compiler writes them.

use serde_json::{Value, json};

/// A resource policy no test reaches.
pub fn unlimited(identity: &str) -> Value {
    let maximum: Value = [
        "logical_objects",
        "primitive_marks",
        "object_templates",
        "maximum_per_template_primitive_marks",
        "maximum_resolved_count",
        "template_nodes",
        "anchor_instances",
        "transform_instances",
        "placement_instances",
        "fill_instances",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), json!(4096)))
    .collect::<serde_json::Map<_, _>>()
    .into();
    json!({
        "accounting_id": "inku.resource-accounting.v1",
        "hard_policy": {"identity": identity, "budget": {"maximum": maximum}},
        "operational_budget": {"maximum": maximum}
    })
}

pub fn arrangement(owner: usize, count: u32, anchor: Value, recipe: Value) -> Value {
    let origin = match anchor["kind"].as_str() {
        Some("enclosing_group") => "template_single",
        _ if count == 1 => "omitted_default",
        _ => "explicit",
    };
    json!({
        "count": count, "layout": "horizontal", "jitter": 0.0,
        "resolved": {
            "owner": {"kind": "source_instruction", "instruction_index": owner},
            "count_origin": {"kind": origin},
            "anchor": anchor, "recipe": recipe, "domain": [1.0, 1.0],
            "first_instance_ordinal": 0,
            "ordinal_scheme": "source_member_then_instance_v1"
        }
    })
}
