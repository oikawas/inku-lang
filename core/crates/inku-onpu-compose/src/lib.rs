//! From a saved work to its material, and from the material to an Onpu (音譜).
//!
//! `onpu_material_from_work` reads the saved Score, its drawn geometry and
//! the DDL's chunks (PLAN §4); `onpu_from_material` composes the Onpu with
//! the rules of the stage (§6.5); `onpu_from_work_bytes` is the bytes → bytes
//! boundary the hosts call. Every table is embedded and parsed once per
//! process; its SHA-256 is part of an Onpu's provenance.

#![forbid(unsafe_code)]

pub mod compose;
pub mod digest;
pub mod form;
pub mod geometry;
pub mod material;
pub mod rules;
pub mod select;
pub mod tables;

use inku_onpu::Onpu;
use serde_json::json;

pub use material::{MATERIAL_SCHEMA, OnpuFromWorkInput, OnpuMaterial};
pub use tables::{
    MAPPING_SCHEMA, MappingAsset, RHYTHMS_SCHEMA, RhythmEntry, RhythmsAsset, SCALES_SCHEMA,
    ScaleEntry, ScalesAsset, mapping_asset, mapping_asset_sha256_hex, rhythms_asset,
    rhythms_asset_sha256_hex, scales_asset, scales_asset_sha256_hex, voices_asset_sha256_hex,
};

/// The largest input `onpu_from_work_bytes` reads (that of `render_saved`).
pub const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;

/// Why no Onpu was made. `code` is one of `invalid_onpu_input`,
/// `score_unreadable` and `internal_invariant`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposeError {
    pub code: &'static str,
    pub message: String,
}

impl ComposeError {
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self {
            code: "invalid_onpu_input",
            message: message.into(),
        }
    }

    pub fn score_unreadable(message: impl Into<String>) -> Self {
        Self {
            code: "score_unreadable",
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: "internal_invariant",
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ComposeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ComposeError {}

/// A saved work → its material (PLAN §4). A failed geometry export does not
/// fail: the material is made from the Score alone (`score_only`).
pub fn onpu_material_from_work(input: &OnpuFromWorkInput) -> Result<OnpuMaterial, ComposeError> {
    material::material_from_work(input, mapping_asset())
}

/// A material → its Onpu.
pub fn onpu_from_material(material: &OnpuMaterial) -> Result<Onpu, ComposeError> {
    compose::onpu_from_material(material, mapping_asset(), &scales_asset().scales)
}

/// A saved work → its Onpu.
pub fn onpu_from_work(input: &OnpuFromWorkInput) -> Result<Onpu, ComposeError> {
    onpu_from_material(&onpu_material_from_work(input)?)
}

/// Read an [`OnpuFromWorkInput`] JSON.
pub fn read_input(bytes: &[u8]) -> Result<OnpuFromWorkInput, ComposeError> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(ComposeError::invalid_input("input_budget_exceeded"));
    }
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|error| ComposeError::invalid_input(error.to_string()))?;
    let Some(score) = value
        .get("request")
        .and_then(|request| request.get("score"))
    else {
        return Err(ComposeError::invalid_input("missing request.score"));
    };
    // A Score that cannot be read is the Score's fault, not the frame's.
    serde_json::from_value::<inku_score::Score>(score.clone())
        .map_err(|error| ComposeError::score_unreadable(error.to_string()))?;
    serde_json::from_value(value).map_err(|error| ComposeError::invalid_input(error.to_string()))
}

/// The bytes → bytes boundary: an [`OnpuFromWorkInput`] JSON → the Onpu
/// JSON, or `{"error": code, "message": …}`.
#[must_use]
pub fn onpu_from_work_bytes(input_bytes: Vec<u8>) -> Vec<u8> {
    let answer = read_input(&input_bytes).and_then(|input| onpu_from_work(&input));
    match answer.and_then(|onpu| {
        serde_json::to_vec(&onpu).map_err(|error| ComposeError::internal(error.to_string()))
    }) {
        Ok(bytes) => bytes,
        Err(error) => json!({"error": error.code, "message": error.message})
            .to_string()
            .into_bytes(),
    }
}
