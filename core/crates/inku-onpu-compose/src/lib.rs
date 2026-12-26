//! From a saved work to its material, and from the material to an Onpu (音譜).
//!
//! `onpu_material_from_work` reads the saved Score, its drawn geometry and
//! the DDL's chunks (PLAN §4); `onpu_from_material` composes the Onpu with
//! the rules of the stage (§6.5); `song::song` writes the work's song from
//! that Onpu and the drawn shapes; `onpu_from_work_bytes` is the bytes →
//! bytes boundary the hosts call. Every table is embedded and parsed once per
//! process; its SHA-256 is part of an Onpu's provenance.

#![forbid(unsafe_code)]

pub mod chunks;
pub mod compose;
pub mod digest;
pub mod focus;
pub mod form;
pub mod gaze;
pub mod geometry;
pub mod harmony;
pub mod material;
pub mod relations;
pub mod rules;
pub mod select;
pub mod shapes;
pub mod song;
pub mod tables;
pub mod techniques;

pub use inku_onpu::ONPU_ENGINE_VERSION;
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
/// The deepest nesting of objects and arrays the input may have. A saved
/// Score of the 11-26 production copy nests 11 deep at most; serde_json stops
/// at 128. Checked on the bytes before anything is parsed.
pub const MAX_INPUT_DEPTH: usize = 64;
/// The most JSON tokens (objects, arrays, member names, strings, numbers and
/// literals) the input may have. A 16 MiB input at the density of the 11-26
/// production copy's Scores holds about 1.8 million; one made of the smallest
/// tokens could hold eight million.
pub const MAX_INPUT_TOKENS: usize = 2 * 1024 * 1024;

/// Why no Onpu was made. `code` is one of `invalid_onpu_input`,
/// `input_budget_exceeded`, `score_unreadable` and `internal_invariant`.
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

    pub fn budget_exceeded(message: impl Into<String>) -> Self {
        Self {
            code: "input_budget_exceeded",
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

/// A saved work → its Onpu: the song written around one melody
/// ([`song::song`]), or the performance of its material
/// ([`onpu_from_material`]) when no song can be written.
pub fn onpu_from_work(input: &OnpuFromWorkInput) -> Result<Onpu, ComposeError> {
    let (material, scene) = material::material_and_scene(input, mapping_asset())?;
    let performance = onpu_from_material(&material)?;
    let song = scene.and_then(|scene| song::song(&performance, &shapes::song_shapes(&scene)));
    Ok(song.unwrap_or(performance))
}

/// Read an [`OnpuFromWorkInput`] JSON.
pub fn read_input(bytes: &[u8]) -> Result<OnpuFromWorkInput, ComposeError> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(ComposeError::budget_exceeded("input is larger than 16 MiB"));
    }
    check_structure(bytes)?;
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

/// The nesting and the number of tokens of a JSON text, counted on its bytes
/// so that a deep or a swollen input is refused before it is parsed. Not a
/// validator: a malformed text passes here and fails in the parser.
fn check_structure(bytes: &[u8]) -> Result<(), ComposeError> {
    let mut depth = 0_usize;
    let mut tokens = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut in_scalar = false;
    for &byte in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => {
                in_string = true;
                in_scalar = false;
                tokens += 1;
            }
            b'{' | b'[' => {
                depth += 1;
                in_scalar = false;
                tokens += 1;
                if depth > MAX_INPUT_DEPTH {
                    return Err(ComposeError::budget_exceeded(format!(
                        "input nests deeper than {MAX_INPUT_DEPTH}"
                    )));
                }
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                in_scalar = false;
            }
            b',' | b':' | b' ' | b'\n' | b'\r' | b'\t' => in_scalar = false,
            _ => {
                if !in_scalar {
                    in_scalar = true;
                    tokens += 1;
                }
            }
        }
        if tokens > MAX_INPUT_TOKENS {
            return Err(ComposeError::budget_exceeded(format!(
                "input has more than {MAX_INPUT_TOKENS} tokens"
            )));
        }
    }
    Ok(())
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
