//! The composer's tables: the mapping from Score values to musical quantities
//! (`onpu-mapping-v1.json`), the scales (`onpu-scales-v1.json`) and the
//! rhythm cycles (`onpu-rhythms-v1.json`).
//!
//! Each table is a build-time invariant: embedded, parsed once per process,
//! and never replaced by an empty fallback. The mapping is keyed by the
//! Score's enum values (not by Saijiki word ids); `tests/mapping_covers_enums.rs`
//! checks that every value has a row (T-MAP-1).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAPPING_SCHEMA: &str = "inku.onpu.mapping.v1";
pub const SCALES_SCHEMA: &str = "inku.onpu.scales.v1";
pub const RHYTHMS_SCHEMA: &str = "inku.onpu.rhythms.v1";

pub const MAPPING_ASSET_BYTES: &[u8] = include_bytes!("../assets/onpu-mapping-v1.json");
pub const SCALES_ASSET_BYTES: &[u8] = include_bytes!("../assets/onpu-scales-v1.json");
pub const RHYTHMS_ASSET_BYTES: &[u8] = include_bytes!("../assets/onpu-rhythms-v1.json");

/// The traditions a scale or rhythm may name (more than the first table uses,
/// so the rows added before S6 need no code change).
pub const TRADITIONS: &[&str] = &[
    "western",
    "japanese",
    "chinese",
    "korean",
    "javanese",
    "balinese",
    "thai",
    "hindustani",
    "carnatic",
    "arabic",
    "turkish",
    "persian",
    "ethiopian",
    "shona",
    "west_african",
    "chopi",
    "afro_cuban",
];
pub const REGIONS: &[&str] = &[
    "europe",
    "east_asia",
    "southeast_asia",
    "south_asia",
    "middle_east",
    "africa",
    "americas",
];
/// `none`: a single line; `drone`: over a held tonic; `stacked`: chords.
pub const HARMONIES: &[&str] = &["none", "drone", "stacked"];

static MAPPING: OnceLock<MappingAsset> = OnceLock::new();
static SCALES: OnceLock<ScalesAsset> = OnceLock::new();
static RHYTHMS: OnceLock<RhythmsAsset> = OnceLock::new();
static MAPPING_SHA256: OnceLock<String> = OnceLock::new();
static SCALES_SHA256: OnceLock<String> = OnceLock::new();
static RHYTHMS_SHA256: OnceLock<String> = OnceLock::new();
static VOICES_SHA256: OnceLock<String> = OnceLock::new();

pub fn mapping_asset() -> &'static MappingAsset {
    MAPPING.get_or_init(|| {
        serde_json::from_slice(MAPPING_ASSET_BYTES)
            .expect("embedded inku.onpu.mapping.v1 asset must remain valid JSON")
    })
}

pub fn scales_asset() -> &'static ScalesAsset {
    SCALES.get_or_init(|| {
        serde_json::from_slice(SCALES_ASSET_BYTES)
            .expect("embedded inku.onpu.scales.v1 asset must remain valid JSON")
    })
}

pub fn rhythms_asset() -> &'static RhythmsAsset {
    RHYTHMS.get_or_init(|| {
        serde_json::from_slice(RHYTHMS_ASSET_BYTES)
            .expect("embedded inku.onpu.rhythms.v1 asset must remain valid JSON")
    })
}

fn lowercase_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The lowercase SHA-256 of the exact embedded mapping bytes.
pub fn mapping_asset_sha256_hex() -> &'static str {
    MAPPING_SHA256.get_or_init(|| lowercase_sha256(MAPPING_ASSET_BYTES))
}

pub fn scales_asset_sha256_hex() -> &'static str {
    SCALES_SHA256.get_or_init(|| lowercase_sha256(SCALES_ASSET_BYTES))
}

pub fn rhythms_asset_sha256_hex() -> &'static str {
    RHYTHMS_SHA256.get_or_init(|| lowercase_sha256(RHYTHMS_ASSET_BYTES))
}

/// The voices table lives with the synthesizer (`inku-onpu`, which has no
/// SHA-256); its digest for an Onpu's provenance is taken here.
pub fn voices_asset_sha256_hex() -> &'static str {
    VOICES_SHA256.get_or_init(|| lowercase_sha256(inku_onpu::VOICES_ASSET_BYTES))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Localized {
    pub ja: String,
    pub en: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalesAsset {
    pub schema: String,
    pub scales: Vec<ScaleEntry>,
}

/// One scale and how it is used. Pitches are cents above the tonic, so no
/// step is ever rounded to 12-tone equal temperament.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleEntry {
    pub id: String,
    pub tradition: String,
    pub region: String,
    pub name: Localized,
    /// From 0, ascending, each below 1200.
    pub degrees_cents: Vec<f64>,
    /// Degrees for the drone and the bass (0-based).
    pub stable_degrees: Vec<u8>,
    /// The degrees that give the scale its character.
    pub color_degrees: Vec<u8>,
    /// The degree heard before the close.
    pub cadence_degree: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center_degrees: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phrase_finals: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascending: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descending: Option<Vec<u8>>,
    /// One of [`HARMONIES`].
    pub harmony: String,
    /// `false` when the cents are a representative value of a tuning that
    /// varies by player, instrument or region.
    pub exact: bool,
    /// Degrees whose pitch moves within a range (cents).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inflections: Option<Vec<Inflection>>,
    /// The beating of paired instruments (Balinese gamelan only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair_beat_hz: Option<f64>,
    /// A scale added in S6c is a variant of one of the first eighteen (the
    /// nearest by its intervals, within its region first): a work that
    /// draws that scale may take one of its variants instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant_of: Option<String>,
    /// A scale the harmony side may choose (S6c): its progressions' class
    /// and its weight among those scales.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chords: Option<ScaleChords>,
    /// The source of the values; 【推】 marks what was not checked in one.
    pub note: Localized,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScaleChords {
    /// A key of the mapping's `harmony.progressions`.
    pub class: String,
    pub weight_milli: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inflection {
    pub degree: u8,
    pub range_cents: [i32; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RhythmsAsset {
    pub schema: String,
    pub rhythms: Vec<RhythmEntry>,
}

/// One rhythm cycle of `pulses` equal pulses; positions are 0-based pulses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RhythmEntry {
    pub id: String,
    pub tradition: String,
    pub pulses: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onsets: Option<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Vec<u32>>,
    /// Pulse groups whose sum is `pulses` (2+2+2+3…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<u32>>,
    /// The empty beat (khali).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty: Option<Vec<u32>>,
    /// One stroke name per pulse (`D`, `T`, `.` for none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strokes: Option<Vec<String>>,
    /// Instrument → pulses it strikes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<BTreeMap<String, Vec<u32>>>,
    /// Two interlocking parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interlock: Option<Vec<Vec<u32>>>,
    pub note: Localized,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappingAsset {
    pub schema: String,
    /// Colour → representative wavelengths (nm). Purple, not in the spectrum,
    /// sounds red and blue together.
    pub light_wavelength_nm: BTreeMap<String, Vec<u32>>,
    /// Colours with no pitch.
    pub achromatic: Vec<String>,
    pub tonic: TonicTable,
    pub ground: GroundCoefficients,
    /// Ground material → the material whose support it sounds as (plain → paper).
    pub ground_alias: BTreeMap<String, String>,
    /// `white`, `black`, `gray` and `chromatic` → the ground drone.
    pub background_drone: BTreeMap<String, BackgroundDrone>,
    pub weight_voice: BTreeMap<String, String>,
    /// A slow-attack voice → the voice its quick figures (notes shorter
    /// than its attack) take instead, so they do not blur (S3b).
    pub quick_voice: BTreeMap<String, String>,
    /// Tool → the tool a material records (the six older tools → their successors).
    pub weight_alias: BTreeMap<String, String>,
    /// Thinness (and `none`) → octaves.
    pub thinness_octave: BTreeMap<String, i32>,
    pub style_gate_milli: BTreeMap<String, Vec<u32>>,
    pub primitive_rule: BTreeMap<String, String>,
    pub texture_rule: BTreeMap<String, Option<String>>,
    pub surface_direction_rule: BTreeMap<String, String>,
    pub spacing_gradient_rule: BTreeMap<String, String>,
    pub intensity_milli: BTreeMap<String, u32>,
    pub layout_rule: BTreeMap<String, String>,
    pub path_rule: BTreeMap<String, String>,
    pub rhythm_spacing_rule: BTreeMap<String, String>,
    pub fade_rule: BTreeMap<String, String>,
    /// Arrangement density → notes per bar of the pulse grid.
    pub density_subdivision: BTreeMap<String, u32>,
    pub process_rule: BTreeMap<String, String>,
    pub carve_depth_cdb: BTreeMap<String, i32>,
    pub variation: VariationTable,
    pub presence_voice: BTreeMap<String, Option<String>>,
    /// A vowel voice → more voices of its family; each vowel layer takes
    /// one of the voice and these by the seed and its number (S6b).
    pub vocal_alternates: BTreeMap<String, Vec<String>>,
    /// The Shepard glide's voices; a work takes one by its seed (S6b).
    pub shepard_voices: Vec<String>,
    pub presence_peak_milli: BTreeMap<String, u32>,
    pub relation_rule: BTreeMap<String, String>,
    pub technique_weights: TechniqueWeights,
    pub selection: Selection,
    /// The strength toward harmony and the harmony side (S6c).
    pub harmony: HarmonyTable,
    /// The ground's layer of nature sounds (S6d).
    pub nature: NatureTable,
}

/// S6d: the ground's layer of nature sounds (the author found the ground
/// monotonous, "like a hearing test", and wished for backgrounds with the
/// taste of nature sounds). Each work takes one kind by its seed; a kind
/// the work's material favours weighs `1 + favour_weight` per match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NatureTable {
    pub favour_weight: u32,
    /// S6e: how far the nature layer sinks while the other layers sound
    /// (the author: heard where the others fall silent).
    pub duck_milli: u16,
    pub kinds: BTreeMap<String, NatureKind>,
    /// `background.<colour>`, `ground.<ground>`, `texture.<texture>` or
    /// `color.<colour>` → the kinds it favours.
    pub favour: BTreeMap<String, Vec<String>>,
}

/// A kind of nature sound: a band of noise moved by a motion, or a cloud of
/// noise grains (rain).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NatureKind {
    /// S6e: a kind still drawn as before that now sounds as another (rain
    /// as the stream, leaves as the waves), so the other works keep theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub becomes: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub voice_id: String,
    /// The layer's gain (1/100 dB) against the other layers' gain.
    #[serde(default)]
    pub gain_cdb: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub band_hz: Option<[u16; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grains_per_beat_milli: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<NatureMotion>,
    /// S6e: waves written as notes (the swell of `voice_id`, then the
    /// breaking foam).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waves: Option<NatureWaves>,
    /// S6g: the broad kind this one becomes in some works (the stream a
    /// great river).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broad: Option<NatureBroad>,
}

/// S6g (the author: "a great river's version, vaster, with more low
/// sound, apart"): a work becomes `kind` when one of its keys (as
/// [`NatureTable::favour`]'s) is in `when` or its canvas is at least
/// `wide_milli`/1000 times as wide as high.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NatureBroad {
    pub when: Vec<String>,
    pub wide_milli: u32,
    pub kind: Box<NatureKind>,
}

/// S6e (the author: the waves should come and go every 8 to 14 seconds,
/// break and fizz): one wave every `spacing_ms` on average, each moved by
/// up to `jitter_milli` of that, swelling for a share `rise_milli` of it,
/// then the foam for `foam_ms`, each wave as strong as a draw in
/// `strength_milli`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NatureWaves {
    pub foam_voice_id: String,
    pub foam_gain_cdb: i32,
    pub spacing_ms: u32,
    pub jitter_milli: u32,
    pub rise_milli: [u32; 2],
    pub foam_ms: u32,
    pub strength_milli: [u32; 2],
    /// S6f: the backwash after the break (`wash_voice_id`, from
    /// `wash_delay_ms` after the foam's start, lasting a drawn share
    /// `wash_milli` of the time to the next wave), and the far waves under
    /// them all (a procedural band moved slowly), so the sea never stops.
    pub wash_voice_id: String,
    pub wash_gain_cdb: i32,
    pub wash_delay_ms: u32,
    pub wash_milli: [u32; 2],
    /// S6h: the paper grain is silent under the waves (its steady band
    /// filled the troughs between them: the author heard noise in the
    /// waves that was not the sea).
    #[serde(default)]
    pub silences_grain: bool,
    pub far: NatureFar,
}

/// S6f: the far waves under the near ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NatureFar {
    pub voice_id: String,
    pub gain_cdb: i32,
    pub band_hz: [u16; 2],
    pub motion: NatureMotion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NatureMotion {
    /// `Gain` or `Brightness`.
    pub target: String,
    /// A motion shape (`Sine`, `Smooth`, `Pink`, `Jitter`).
    pub shape: String,
    pub depth_milli: u16,
    /// The cycles a loop, drawn between these.
    pub cycles: [u32; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TonicTable {
    /// The low end of the visible-light octave (750 nm / 2^40), mHz; a work
    /// without chromatic colours takes its tonic in this octave by its seed.
    pub visible_low_millihz: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundCoefficients {
    pub lowpass_base_milli: u32,
    pub lowpass_per_absorb_milli: u32,
    pub lowpass_max_milli: u32,
    pub send_base_milli: u32,
    pub send_per_absorb_milli: u32,
    pub tooth_noise_mdb_per_milli: u32,
    /// The paper-grain noise level with no tooth, 1/100 dB.
    pub tooth_noise_base_cdb: i32,
    pub tooth_noise_max_cdb: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundDrone {
    pub voice_id: String,
    /// More ground drones of the same family; a work takes one of
    /// `voice_id` and these by its seed (S6b).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternates: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise_cdb: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lowpass_hz: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_layer_interval_degrees: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariationTable {
    /// Amplitude → depth (cents).
    pub depth_cents: BTreeMap<String, u32>,
    /// Frequency → k of L/k.
    pub cycles_per_loop: BTreeMap<String, u32>,
    /// Quality → motion shape (`null` for none).
    pub quality_shape: BTreeMap<String, Option<String>>,
}

/// The coefficients of the three technique scores (PLAN §7.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TechniqueWeights {
    /// The weight of each of a score's three terms, 1/1000.
    pub term_milli: [u32; 3],
    /// Added to each score before normalizing, 1/1000.
    pub floor_milli: u32,
    /// Above this weight one technique leads, 1/1000.
    pub dominant_milli: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub fit_threshold_cents: u32,
    pub min_candidates: u32,
}

/// One term of the strength toward harmony: `weight · (value − center)`,
/// both 1/1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonyTerm {
    pub weight_milli: i32,
    pub center_milli: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonyTerms {
    pub brightness: HarmonyTerm,
    pub chroma: HarmonyTerm,
    pub density: HarmonyTerm,
    pub sharpness: HarmonyTerm,
}

/// A chord's colour: its steps above the root, in scale degrees.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChordColor {
    pub name: String,
    pub steps: Vec<i32>,
    pub weight: u32,
}

/// The strength toward harmony (S6c): from the material's brightness,
/// chroma, density and sharpness, 0 to 1000. A work at `side_milli` or
/// more is on the harmony side; at `full_milli` or more its notes are
/// pulled to the chords more fully.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonyTable {
    pub background_lightness_milli: BTreeMap<String, u32>,
    pub ground_lightness_milli: BTreeMap<String, u32>,
    /// The share of the background (the rest is the marks) in brightness.
    pub background_share_milli: u32,
    pub tool_sharpness_milli: BTreeMap<String, u32>,
    pub primitive_sharpness_milli: BTreeMap<String, u32>,
    /// The share of the tool (the rest is the shape) in sharpness.
    pub tool_share_milli: u32,
    /// The marks' chroma (OKLab × 1000) that counts as full.
    pub chroma_full_milli: u32,
    /// log2 of the marks' count that counts as full density, × 1000.
    pub density_full_log2_milli: u32,
    pub terms: HarmonyTerms,
    pub side_milli: u32,
    pub full_milli: u32,
    /// About how long one chord lasts (whole bars, 1 to 4).
    pub chord_seconds_milli: u32,
    /// The key change on the harmony side: a switch this short.
    pub switch_ramp_samples: u32,
    /// A scale's chord class → progressions of chord roots (scale degrees).
    pub progressions: BTreeMap<String, Vec<Vec<i32>>>,
    pub colors: Vec<ChordColor>,
    /// A voice → the voice the harmony side sounds instead (integer ratios).
    pub tuned_voices: BTreeMap<String, String>,
}
