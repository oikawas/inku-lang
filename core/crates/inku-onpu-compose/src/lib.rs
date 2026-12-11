//! From a saved work to its material, and from the material to an Onpu (音譜).
//!
//! S1 holds the tables the composer reads (the mapping, the scales, the
//! rhythms) and the scale fit that chooses a scale from the drawn colours.
//! Every table is embedded and parsed once per process; its SHA-256 is part
//! of an Onpu's provenance.

#![forbid(unsafe_code)]

pub mod select;
pub mod tables;

pub use tables::{
    MAPPING_SCHEMA, MappingAsset, RHYTHMS_SCHEMA, RhythmEntry, RhythmsAsset, SCALES_SCHEMA,
    ScaleEntry, ScalesAsset, mapping_asset, mapping_asset_sha256_hex, rhythms_asset,
    rhythms_asset_sha256_hex, scales_asset, scales_asset_sha256_hex, voices_asset_sha256_hex,
};
