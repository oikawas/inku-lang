//! Deterministic hashes, seed payloads, and scalar noise.

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::types::{
    Amplitude, Arrangement, CarveDepth, Dimension, Frequency, Instruction, InstructionMode,
    LineStyle, Point, Primitive, Quality, Seed, SurfaceDirection, SurfaceSpacingGradient,
    SurfaceSpec, SurfaceTexture, Thinness, Variation, Weight,
};

fn sha256(payload: &[u8]) -> [u8; 32] {
    Sha256::digest(payload).into()
}

/// Derive the Server-compatible word-touch seed and its recorded text.
///
/// Only leading and trailing Python `str.strip()` whitespace is removed. The
/// remaining UTF-8 bytes are hashed unchanged; the first eight SHA-256 bytes
/// form an unsigned big-endian seed. Empty text leaves seed issuance to the host.
#[must_use]
pub fn render_seed_from_text(seed_text: &str) -> Option<(u64, &str)> {
    let normalized = seed_text.trim_matches(|character| {
        matches!(character,
            '\u{0009}'..='\u{000d}' | '\u{001c}'..='\u{0020}' | '\u{0085}' |
            '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' |
            '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        )
    });
    if normalized.is_empty() {
        return None;
    }
    let digest = sha256(normalized.as_bytes());
    let seed = u64::from_be_bytes(digest[..8].try_into().expect("eight digest bytes"));
    Some((seed, normalized))
}

/// The `Display` text of one integer, written into a stack buffer.
///
/// Seeded hashes are defined over decimal text. Writing the digits directly
/// avoids a heap string per sample while hashing exactly the same bytes.
struct DecimalText {
    // 39 digits of u128::MAX plus a sign.
    buffer: [u8; 40],
    start: usize,
}

impl DecimalText {
    fn new(value: i128) -> Self {
        let mut buffer = [0_u8; 40];
        let mut start = buffer.len();
        let magnitude = value.unsigned_abs();
        // Seeds are usually u64-derived; u64 division is much cheaper than u128.
        if let Ok(mut rest) = u64::try_from(magnitude) {
            loop {
                start -= 1;
                buffer[start] = b'0' + (rest % 10) as u8;
                rest /= 10;
                if rest == 0 {
                    break;
                }
            }
        } else {
            let mut rest = magnitude;
            loop {
                start -= 1;
                buffer[start] = b'0' + (rest % 10) as u8;
                rest /= 10;
                if rest == 0 {
                    break;
                }
            }
        }
        if value < 0 {
            start -= 1;
            buffer[start] = b'-';
        }
        Self { buffer, start }
    }

    fn as_bytes(&self) -> &[u8] {
        &self.buffer[self.start..]
    }
}

/// SHA-256 of the text `"{seed}:{index}"`.
fn seed_index_digest(seed: Seed, index: i128) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(DecimalText::new(seed).as_bytes());
    hasher.update(b":");
    hasher.update(DecimalText::new(index).as_bytes());
    hasher.finalize().into()
}

/// SHA-256 of the text `"{seed}:{salt}:{index}"`.
///
/// The pieces are streamed in order, so the digest equals the digest of the
/// formatted string. Every seeded stream keeps its identity; only the
/// per-call string allocation of the hot stroke and noise paths is gone.
pub(crate) fn seed_salt_index_digest(seed: Seed, salt: &str, index: i128) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(DecimalText::new(seed).as_bytes());
    hasher.update(b":");
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(DecimalText::new(index).as_bytes());
    hasher.finalize().into()
}

/// Digests of `"{seed}:{salt}:{index}"` for one seed and salt and many indices.
///
/// The hasher state after the shared prefix is kept and cloned for each
/// index, so a loop over samples formats the seed and writes the prefix once.
/// The hashed bytes are those of [`seed_salt_index_digest`].
#[derive(Clone)]
pub(crate) struct SaltedStream {
    prefix: Sha256,
}

impl SaltedStream {
    pub(crate) fn new(seed: Seed, salt: &str) -> Self {
        let mut prefix = Sha256::new();
        prefix.update(DecimalText::new(seed).as_bytes());
        prefix.update(b":");
        prefix.update(salt.as_bytes());
        prefix.update(b":");
        Self { prefix }
    }

    pub(crate) fn digest(&self, index: i128) -> [u8; 32] {
        let mut hasher = self.prefix.clone();
        hasher.update(DecimalText::new(index).as_bytes());
        hasher.finalize().into()
    }

    pub(crate) fn unit(&self, index: i64) -> f64 {
        let digest = self.digest(i128::from(index));
        let value = u32::from_le_bytes(digest[..4].try_into().expect("four digest bytes"));
        f64::from(value) / f64::from(u32::MAX)
    }
}

/// Map an integer and seed to the same signed unit interval used by Engine 40.
#[must_use]
pub fn hash_to_unit(index: i64, seed: Seed) -> f64 {
    let digest = seed_index_digest(seed, i128::from(index));
    let value = i64::from_le_bytes(digest[..8].try_into().expect("eight digest bytes"));
    value as f64 / 2_f64.powi(63)
}

/// Map a salted integer and seed to the closed interval from zero to one.
#[must_use]
pub fn hash01(index: i64, seed: Seed, salt: &str) -> f64 {
    let digest = seed_salt_index_digest(seed, salt, i128::from(index));
    let value = u32::from_le_bytes(digest[..4].try_into().expect("four digest bytes"));
    f64::from(value) / f64::from(u32::MAX)
}

/// Smoothly interpolate deterministic lattice values around `x`.
#[must_use]
pub fn value_noise_1d(x: f64, seed: Seed) -> f64 {
    let xi = x.floor();
    let xf = x - xi;
    let lower = hash_to_unit(xi as i64, seed);
    let upper = hash_to_unit(xi as i64 + 1, seed);
    let smooth = xf * xf * (3.0 - 2.0 * xf);
    lower * (1.0 - smooth) + upper * smooth
}

/// Value noise whose lattice closes after `period` cells.
#[must_use]
pub fn periodic_value_noise_1d(x: f64, seed: Seed, period: i64) -> f64 {
    assert!(period > 0, "periodic noise requires a positive period");
    let xi = x.floor() as i64;
    let xf = x - xi as f64;
    let lower = hash_to_unit(xi.rem_euclid(period), seed);
    let upper = hash_to_unit((xi + 1).rem_euclid(period), seed);
    let smooth = xf * xf * (3.0 - 2.0 * xf);
    lower * (1.0 - smooth) + upper * smooth
}

/// Seed-derived phase that preserves an integer-frequency periodic seam.
#[must_use]
pub fn wave_phase(seed: Seed) -> f64 {
    // A wave line asks this for every point it samples with one seed; the
    // phase depends on the seed alone, so the last one is kept per thread.
    thread_local! {
        static LAST: std::cell::Cell<Option<(Seed, f64)>> = const { std::cell::Cell::new(None) };
    }
    LAST.with(|last| match last.get() {
        Some((kept, phase)) if kept == seed => phase,
        _ => {
            let phase = hash01(0, seed, "wave-phase") * std::f64::consts::TAU;
            last.set(Some((seed, phase)));
            phase
        }
    })
}

#[derive(Clone, Copy)]
enum VariationSeedFields {
    None,
    AmplitudeQuality,
    AmplitudeFrequencyQuality,
    All,
}

#[must_use]
pub fn needs_blur(variation: &Variation) -> bool {
    variation.quality == Quality::Pink
}

#[must_use]
pub fn needs_path_variation(variation: &Variation) -> bool {
    !matches!(variation.quality, Quality::None | Quality::Pink)
        && variation
            .dimensions
            .iter()
            .any(|dimension| matches!(dimension, Dimension::PositionX | Dimension::PositionY))
}

#[must_use]
pub fn needs_contour_variation(variation: &Variation) -> bool {
    !matches!(variation.quality, Quality::None | Quality::Pink)
        && variation.dimensions.iter().any(|dimension| {
            matches!(
                dimension,
                Dimension::PositionX | Dimension::PositionY | Dimension::Radius
            )
        })
}

fn variation_seed_fields(instruction: &Instruction) -> VariationSeedFields {
    let Some(variation) = instruction.variation.as_ref() else {
        return VariationSeedFields::None;
    };
    if instruction.primitive == Primitive::Cloudform {
        return VariationSeedFields::AmplitudeFrequencyQuality;
    }
    if needs_blur(variation) {
        return VariationSeedFields::AmplitudeQuality;
    }
    if matches!(instruction.primitive, Primitive::Line | Primitive::FreeLine) {
        return if needs_path_variation(variation) {
            VariationSeedFields::All
        } else {
            VariationSeedFields::None
        };
    }
    if needs_contour_variation(variation) {
        VariationSeedFields::All
    } else {
        VariationSeedFields::None
    }
}

#[derive(Serialize)]
struct SeedVariation {
    #[serde(skip_serializing_if = "Option::is_none")]
    amplitude: Option<Amplitude>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency: Option<Frequency>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quality: Option<Quality>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dimensions: Option<Vec<Dimension>>,
}

impl SeedVariation {
    fn filtered(variation: &Variation, fields: VariationSeedFields) -> Option<Self> {
        match fields {
            VariationSeedFields::None => None,
            VariationSeedFields::AmplitudeQuality => Some(Self {
                amplitude: Some(variation.amplitude),
                frequency: None,
                quality: Some(variation.quality),
                dimensions: None,
            }),
            VariationSeedFields::AmplitudeFrequencyQuality => Some(Self {
                amplitude: Some(variation.amplitude),
                frequency: Some(variation.frequency),
                quality: Some(variation.quality),
                dimensions: None,
            }),
            VariationSeedFields::All => Some(Self {
                amplitude: Some(variation.amplitude),
                frequency: Some(variation.frequency),
                quality: Some(variation.quality),
                dimensions: Some(variation.dimensions.clone()),
            }),
        }
    }
}

#[derive(Serialize)]
struct SeedArrangement {
    jitter: f64,
}

impl From<&Arrangement> for SeedArrangement {
    fn from(value: &Arrangement) -> Self {
        Self {
            jitter: value.jitter,
        }
    }
}

#[derive(Serialize)]
struct SeedSurface {
    texture: SurfaceTexture,
    density: f64,
    scale: f64,
    opacity: f64,
    bleed: f64,
    direction: SurfaceDirection,
    #[serde(skip_serializing_if = "Option::is_none")]
    spacing_gradient: Option<SurfaceSpacingGradient>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tone_steps: Option<u8>,
    seed: Option<Seed>,
}

impl From<&SurfaceSpec> for SeedSurface {
    fn from(value: &SurfaceSpec) -> Self {
        Self {
            texture: value.texture,
            density: value.density,
            scale: value.scale,
            opacity: value.opacity,
            bleed: value.bleed,
            direction: value.direction,
            spacing_gradient: (value.spacing_gradient != SurfaceSpacingGradient::None)
                .then_some(value.spacing_gradient),
            tone_steps: (value.tone_steps != 3).then_some(value.tone_steps),
            seed: value.seed,
        }
    }
}

#[derive(Serialize)]
struct SeedPayload {
    // Surface intensity changes deposition only, never geometry or the seeded field placement.
    primitive: Primitive,
    from_: Option<Point>,
    to: Option<Point>,
    center: Option<Point>,
    radius: Option<f64>,
    sides: Option<u8>,
    position: Option<Point>,
    size: Option<Point>,
    angle_start: Option<f64>,
    angle_end: Option<f64>,
    rotation: Option<f64>,
    filled: bool,
    style: LineStyle,
    weight: Weight,
    thinness: Option<Thinness>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<InstructionMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    carve_depth: Option<CarveDepth>,
    variation: Option<SeedVariation>,
    arrangement: Option<SeedArrangement>,
    surface: Option<SeedSurface>,
}

impl From<&Instruction> for SeedPayload {
    fn from(instruction: &Instruction) -> Self {
        let solid = instruction
            .surface
            .as_ref()
            .is_some_and(|surface| surface.texture == SurfaceTexture::Solid);
        Self {
            primitive: instruction.primitive,
            from_: instruction.from_,
            to: instruction.to,
            center: instruction.center,
            radius: instruction.radius,
            sides: instruction.sides,
            position: instruction.position,
            size: instruction.size,
            angle_start: instruction.angle_start,
            angle_end: instruction.angle_end,
            rotation: instruction.rotation,
            filled: instruction.filled || solid,
            style: instruction.style,
            weight: instruction.weight,
            thinness: instruction.thinness,
            mode: (instruction.mode_ != InstructionMode::Additive).then_some(instruction.mode_),
            carve_depth: instruction.carve_depth,
            variation: instruction.variation.as_ref().and_then(|variation| {
                SeedVariation::filtered(variation, variation_seed_fields(instruction))
            }),
            arrangement: instruction.arrangement.as_ref().map(SeedArrangement::from),
            surface: if solid {
                None
            } else {
                instruction.surface.as_ref().map(SeedSurface::from)
            },
        }
    }
}

/// Derive the stable instruction seed from Engine 40's canonical payload.
#[must_use]
pub fn instruction_seed(instruction: &Instruction, performance_seed: Option<Seed>) -> Seed {
    let mut key = serde_json::to_vec(&SeedPayload::from(instruction))
        .expect("seed payload contains only serializable canonical values");
    if let Some(seed) = performance_seed {
        key.extend_from_slice(format!(":render:{seed}").as_bytes());
    }
    let digest = sha256(&key);
    i128::from(u64::from_le_bytes(
        digest[..8].try_into().expect("eight digest bytes"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_touch_seed_keeps_server_trim_and_unsigned_identity() {
        // A combining accent and zero-width space remain bytes of the words;
        // Python also strips U+001C/U+001F, beyond Rust's Unicode whitespace.
        let words = "春風e\u{0301}\u{200b}";
        let padded = "\u{001c}\u{3000}春風e\u{0301}\u{200b}\u{00a0}\u{001f}";
        let expected = Some((14_859_340_650_796_947_346, words));
        assert_eq!(render_seed_from_text(padded), expected);
        assert_eq!(render_seed_from_text(words), expected);
        assert_eq!(render_seed_from_text(padded), render_seed_from_text(padded));
        assert_eq!(
            render_seed_from_text("\u{001c}\u{3000}\u{00a0}\u{001f}"),
            None
        );
    }

    #[test]
    fn streamed_seed_digest_hashes_the_formatted_text() {
        let values = [
            0,
            7,
            -1,
            i128::from(i64::MIN),
            i128::from(u64::MAX),
            i128::from(u64::MAX) + 1,
            i128::MIN,
            i128::MAX,
        ];
        for seed in values {
            for index in values {
                assert_eq!(
                    seed_salt_index_digest(seed, "salt", index),
                    sha256(format!("{seed}:salt:{index}").as_bytes())
                );
                assert_eq!(
                    seed_index_digest(seed, index),
                    sha256(format!("{seed}:{index}").as_bytes())
                );
                assert_eq!(
                    SaltedStream::new(seed, "salt").digest(index),
                    sha256(format!("{seed}:salt:{index}").as_bytes())
                );
            }
        }
    }
}
