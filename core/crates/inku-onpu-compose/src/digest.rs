//! Canonical JSON, digests, the Onpu seed and the composer's stateless draws.

use serde::Serialize;
use sha2::{Digest, Sha256};

use inku_onpu::Onpu;

use crate::material::OnpuMaterial;

/// The domain of a material digest.
pub const MATERIAL_DIGEST_DOMAIN: &str = "inku.onpu.material.v1";
/// The domain of an Onpu digest.
pub const ONPU_DIGEST_DOMAIN: &str = "inku.onpu.v1";
/// The domain of the Onpu seed (PLAN §10.1, legacy v1).
pub const SEED_DOMAIN: &str = "inku.onpu.seed.v1";
/// The domain of the position-independent seed source digest (I-778 / engine 11).
pub const SEED_SOURCE_DOMAIN_V2: &str = "inku.onpu.seed-source.v2";
/// The domain of the position-independent Onpu seed (I-778 / engine 11).
pub const SEED_DOMAIN_V2: &str = "inku.onpu.seed.v2";

/// Compact JSON with every object's keys in lexical order, at every depth
/// (the form of `inku_score::canonical_json_bytes`).
pub fn canonical_json_bytes<T: Serialize>(value: &T) -> serde_json::Result<Vec<u8>> {
    let mut value = serde_json::to_value(value)?;
    value.sort_all_objects();
    serde_json::to_vec(&value)
}

/// SHA-256 of the ASCII domain, one NUL byte, the length of `bytes` as a
/// big-endian u64, then `bytes`, in lowercase hexadecimal (the form of
/// `inku_score::canonical_score_digest`).
#[must_use]
pub fn domain_separated_digest(domain: &str, bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(domain.as_bytes());
    hasher.update([0]);
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn material_digest(material: &OnpuMaterial) -> serde_json::Result<String> {
    Ok(domain_separated_digest(
        MATERIAL_DIGEST_DOMAIN,
        &canonical_json_bytes(material)?,
    ))
}

pub fn onpu_digest(onpu: &Onpu) -> serde_json::Result<String> {
    Ok(domain_separated_digest(
        ONPU_DIGEST_DOMAIN,
        &canonical_json_bytes(onpu)?,
    ))
}

/// The Onpu seed (PLAN §10.1): the first eight bytes, big endian, of
/// SHA-256(domain 0 score_digest 0 render_seed 0 composition_seed), where a
/// seed is its decimal text or `none`. No clock, no counter.
#[must_use]
pub fn onpu_seed(
    score_digest: &str,
    render_seed: Option<i128>,
    composition_seed: Option<i128>,
) -> u64 {
    let text = |seed: Option<i128>| seed.map_or_else(|| "none".to_owned(), |seed| seed.to_string());
    let mut hasher = Sha256::new();
    hasher.update(SEED_DOMAIN.as_bytes());
    hasher.update([0]);
    hasher.update(score_digest.as_bytes());
    hasher.update([0]);
    hasher.update(text(render_seed).as_bytes());
    hasher.update([0]);
    hasher.update(text(composition_seed).as_bytes());
    let digest = hasher.finalize();
    u64::from_be_bytes(digest[..8].try_into().expect("eight digest bytes"))
}

/// Position-independent Onpu seed (I-778): SHA-256(SEED_DOMAIN_V2 0 seed_source_digest 0 render_seed 0 composition_seed).
#[must_use]
pub fn onpu_seed_v2(
    seed_source_digest: &str,
    render_seed: Option<i128>,
    composition_seed: Option<i128>,
) -> u64 {
    let text = |seed: Option<i128>| seed.map_or_else(|| "none".to_owned(), |seed| seed.to_string());
    let mut hasher = Sha256::new();
    hasher.update(SEED_DOMAIN_V2.as_bytes());
    hasher.update([0]);
    hasher.update(seed_source_digest.as_bytes());
    hasher.update([0]);
    hasher.update(text(render_seed).as_bytes());
    hasher.update([0]);
    hasher.update(text(composition_seed).as_bytes());
    let digest = hasher.finalize();
    u64::from_be_bytes(digest[..8].try_into().expect("eight digest bytes"))
}

/// A stateless draw in `[0, 1]` for `(index, salt)`: the drawing engine's
/// `hash01` with the Onpu seed. Changing the order of draws moves no value.
#[must_use]
pub fn hash01(index: i64, seed: u64, salt: &str) -> f64 {
    inku_render::determinism::hash01(index, i128::from(seed), salt)
}

/// `floor(hash01 · count)`, kept below `count` (`hash01` can be exactly 1).
#[must_use]
pub fn pick(index: i64, seed: u64, salt: &str, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    ((hash01(index, seed, salt) * count as f64) as usize).min(count - 1)
}
