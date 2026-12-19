//! Shared authoring decisions. Hosts perform network and atomic persistence effects.

#![forbid(unsafe_code)]

pub mod appearance;
pub mod authority;
pub mod byte_envelope;
pub mod card_headnote;
pub mod catalog_reading;
mod catalog_reading_text;
pub mod chunk_moves;
pub mod colors;
pub mod completion_ranges;
pub mod composition;
pub mod composition_names;
pub mod composition_reading;
pub mod composition_rules;
pub mod composition_theses;
pub mod core_boundary;
pub mod ddl3d;
pub mod description_colors;
pub mod description_composition;
pub mod description_ddl;
pub mod description_laws;
pub mod draw_options;
mod hole_completion;
pub mod identity;
pub mod image_ddl;
pub mod laws;
pub mod laws_record;
pub mod lineage_generations;
pub mod machine;
pub mod model_catalog;
pub mod pipeline_view;
pub mod placement;
pub mod plugin_offer;
pub mod prompts;
pub mod protocol;
pub mod provider_admission;
mod provider_url;
pub mod provider_wire;
pub mod recompose;
pub mod replay;
pub mod retouch;
pub mod saved_variants;
pub mod work_title;
pub mod workpack;

#[cfg(test)]
mod composition_server_cases;
#[cfg(test)]
mod focused_flow;
#[cfg(test)]
mod identity_table_tests;
#[cfg(test)]
mod object_word_tests;

/// Recorded sketch states, including those kept by older works.
pub const SKETCH_STATES: [&str; 7] = [
    "fine",
    "coarse",
    "fallback",
    "off",
    "not_applicable",
    "not_needed",
    "supplemented",
];

/// The ordered identifiers and kinds of the steps shown for a drawing route.
#[must_use]
pub fn draw_flow(
    route: &str,
    sketch: bool,
    composition: bool,
) -> Vec<(&'static str, &'static str)> {
    let mut steps = vec![("description", "end")];
    if sketch {
        steps.push(("sketch", "switch"));
    }
    if route == draw_options::ROUTE_STAGES {
        steps.extend([
            ("fill", "fixed"),
            ("composition", "fixed"),
            ("colors", "fixed"),
        ]);
    } else {
        if composition {
            steps.push(("composition", "switch"));
        }
        steps.extend([("write", "fixed"), ("review", "fixed")]);
        if composition {
            steps.push(("colors", "switch"));
        }
    }
    steps.push(("picture", "end"));
    steps
}
