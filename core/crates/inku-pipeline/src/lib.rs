//! Shared authoring decisions. Hosts perform network and atomic persistence effects.

#![forbid(unsafe_code)]

pub mod appearance;
pub mod authority;
mod batch_lines;
pub mod byte_envelope;
pub mod catalog_reading;
mod catalog_reading_text;
pub mod chunk_moves;
mod color_catalogs;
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
pub mod input_whitespace;
pub mod laws;
pub mod laws_record;
pub mod lineage_generations;
pub mod machine;
pub mod model_catalog;
mod pipeline_manifest;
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
mod settings_rules;
pub mod shipping_defaults;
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
