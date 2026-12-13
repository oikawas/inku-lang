//! The voices table (`onpu-voices-v1.json`): each voice is the design of one
//! instrument sound, made by one of ten synthesis methods. No recorded samples
//! are kept; a new instrument is a new row of data.
//!
//! The table is a build-time invariant, embedded and parsed once per process
//! (the same shape as the Saijiki asset in `inku-ddl`). `validate` checks every
//! parameter against the ranges in [`VoiceAlgorithm::parameters`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const VOICES_SCHEMA: &str = "inku.onpu.voices.v1";
pub const VOICES_ASSET_BYTES: &[u8] = include_bytes!("../assets/onpu-voices-v1.json");
/// The SHA-256 of [`VOICES_ASSET_BYTES`]. The synthesizer refuses an Onpu
/// made with another table (an old cache); this crate has no SHA-256, so
/// `inku-onpu-compose`'s tests check the value against the bytes.
pub const VOICES_ASSET_SHA256: &str =
    "2d4f67dcb56fc403b4a27a5638e604368bd001af41f0e17450262d46d44c8f40";

static VOICES_ASSET: OnceLock<VoicesAsset> = OnceLock::new();

/// The parsed embedded voices table, parsed once per process.
pub fn voices_asset() -> &'static VoicesAsset {
    VOICES_ASSET.get_or_init(|| {
        serde_json::from_slice(VOICES_ASSET_BYTES)
            .expect("embedded inku.onpu.voices.v1 asset must remain valid JSON")
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoicesAsset {
    pub schema: String,
    pub voices: Vec<VoicePatch>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoicePatch {
    pub id: String,
    pub algorithm: VoiceAlgorithm,
    pub params: BTreeMap<String, Value>,
    pub envelope: VoiceEnvelope,
    /// The range this voice may play, in cents from the tonic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub register_cents: Option<[i32; 2]>,
    /// The voice's measured level (1/100 dB): the power the synthesizer
    /// gives its reference notes over the power the loudness estimate
    /// reckons for them (`loudness::measured_level_cdb`). The master gain
    /// is set from the estimate times this, so a quiet voice (a plucked
    /// string, far below its peak bound) counts as quiet. A test measures
    /// every voice again; change a voice's sound and measure it again.
    pub level_cdb: i32,
    /// The share of the voice sent to the reverb, 1/1000 of the ground's
    /// send (S6d; 1000 when left out): the plucked strings, keys and voices
    /// ring longer, the ground and the growl stay drier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverb_milli: Option<u32>,
    /// S6e: how wide the voice sounds, 1/1000 (0 when left out): its
    /// oscillators, partials or singers fall in two groups, one leaning
    /// left and one right (noise: two streams), the power kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_milli: Option<u32>,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceEnvelope {
    pub attack_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decay_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustain_milli: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_ms: Option<u32>,
}

/// The ten synthesis methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceAlgorithm {
    /// Sines (recursive oscillators) summed into partials.
    Additive,
    /// Band-limited saw or square waves cut by a state-variable filter.
    Subtractive,
    /// One sine moving the frequency of another (metallic partials).
    Fm2,
    /// Noise circulating in a short delay line (a plucked string).
    KarplusStrong,
    /// A plucked string with the buzzing bridge of a shamisen, biwa or sitar.
    Sawari,
    /// A table of resonant modes and decays (struck wood, metal, gongs).
    Modal,
    /// Formant filters on a pulse (voices, choirs).
    Formant,
    /// Band-limited coloured noise hits (ticks, shakers).
    Noise,
    /// A low struck membrane whose pitch falls after the hit.
    Membrane,
    /// Octave-spaced sines under a bell-shaped weight (an endless glide).
    Shepard,
}

/// The allowed values of one parameter.
#[derive(Clone, Copy, Debug)]
pub enum ParameterRange {
    /// An integer in `min..=max`.
    Integer(i64, i64),
    /// One of the names.
    Choice(&'static [&'static str]),
    /// A list of `count` (min..=max) rows of integers, each in its range.
    Rows(usize, usize, &'static [(i64, i64)]),
}

impl VoiceAlgorithm {
    pub const ALL: [Self; 10] = [
        Self::Additive,
        Self::Subtractive,
        Self::Fm2,
        Self::KarplusStrong,
        Self::Sawari,
        Self::Modal,
        Self::Formant,
        Self::Noise,
        Self::Membrane,
        Self::Shepard,
    ];

    /// Every parameter the method takes; a voice names each exactly once.
    #[must_use]
    pub const fn parameters(self) -> &'static [(&'static str, ParameterRange)] {
        use ParameterRange::{Choice, Integer, Rows};
        match self {
            // [ratio × 1000, strength × 1000, offset mHz]; each partial's
            // pitch drifts slowly by up to `chorus_cents_x100` (a chorus).
            Self::Additive => &[
                (
                    "partials",
                    Rows(1, 16, &[(1, 32_000), (0, 1000), (-20_000, 20_000)]),
                ),
                ("chorus_cents_x100", Integer(0, 5000)),
                // Each overtone's level swells and sinks slowly by up to
                // this share (S6d: a held drone sounded like a hearing test).
                ("shimmer_milli", Integer(0, 1000)),
            ],
            Self::Subtractive => &[
                ("waveform", Choice(&["saw", "square"])),
                ("oscillators", Integer(1, 8)),
                ("detune_cents_x100", Integer(0, 5000)),
                ("cutoff_hz", Integer(20, 20_000)),
                ("resonance_milli", Integer(0, 990)),
                ("drive_milli", Integer(0, 8000)),
                // The cutoff opens this far over the attack and closes
                // again with this time constant (S6b: a braam's sweep).
                ("sweep_cents_x100", Integer(0, 600_000)),
                ("sweep_ms", Integer(0, 20_000)),
                // S6d: each oscillator's slow drift; a vibrato that sets in
                // after a delay; pink noise under the drive and the filter
                // (a bow, an analogue hiss); a square an octave below; the
                // pitch rising into the note from below (a scoop).
                ("drift_cents_x100", Integer(0, 5000)),
                ("vibrato_cents_x100", Integer(0, 5000)),
                ("vibrato_delay_ms", Integer(0, 20_000)),
                ("noise_milli", Integer(0, 1000)),
                ("sub_milli", Integer(0, 1000)),
                ("scoop_cents_x100", Integer(0, 120_000)),
                ("scoop_ms", Integer(0, 5000)),
            ],
            Self::Fm2 => &[
                ("ratio_milli", Integer(1, 32_000)),
                ("index_milli", Integer(0, 20_000)),
                ("index_decay_milli", Integer(0, 20_000)),
                ("noise_milli", Integer(0, 1000)),
                // S6h: an FM piano (0 for none): the engine's own decay,
                // a bell pair on the same carrier and the touch.
                ("body_decay_ms", Integer(0, 20_000)),
                ("bell_ratio_milli", Integer(0, 32_000)),
                ("bell_index_milli", Integer(0, 20_000)),
                ("bell_milli", Integer(0, 1000)),
                ("bell_decay_ms", Integer(0, 20_000)),
                ("touch_milli", Integer(0, 1000)),
            ],
            // The pick's noise at the strike and the finger's scrape while
            // the pitch moves (S6b), 1/1000 of the string's level.
            Self::KarplusStrong => &[
                ("damping_milli", Integer(0, 1000)),
                ("brightness_milli", Integer(0, 1000)),
                ("pick_position_milli", Integer(1, 999)),
                ("pick_noise_milli", Integer(0, 1000)),
                ("slide_noise_milli", Integer(0, 1000)),
            ],
            Self::Sawari => &[
                ("damping_milli", Integer(0, 1000)),
                ("brightness_milli", Integer(0, 1000)),
                ("pick_position_milli", Integer(1, 999)),
                ("buzz_milli", Integer(0, 1000)),
                ("pick_noise_milli", Integer(0, 1000)),
                ("slide_noise_milli", Integer(0, 1000)),
                // S6g: two sympathetic strings (the tonic and the scale's
                // fifth) ringing with the notes whose partials meet theirs,
                // at this share.
                ("sympathetic_milli", Integer(0, 1000)),
            ],
            // [ratio × 1000, strength × 1000, decay ms]
            // S6e: a hammer's short thump of noise at the strike.
            Self::Modal => &[
                ("modes", Rows(1, 16, &[(1, 32_000), (0, 1000), (1, 20_000)])),
                ("hammer_milli", Integer(0, 1000)),
                // S6f (a piano): the strings' stiffness B at 262 Hz in
                // millionths (each partial n at n·√((1+Bn²)/(1+B)), B
                // moving with the pitch; 0 for none), how much softer notes
                // lose their upper partials (the hammer's felt), and the
                // soundboard's resonances [Hz, strength × 1000, decay ms],
                // struck by the hammer whatever the note.
                ("stretch_ppm", Integer(0, 20_000)),
                ("hardness_milli", Integer(0, 3000)),
                ("board", Rows(0, 6, &[(20, 5000), (0, 1000), (1, 20_000)])),
                // S6g: the mallet's or hammer's contact, thousandths of the
                // note's period (250 before; a piano's hammer is quicker and
                // harder: the half-sine's first null at 1.5/contact partials).
                ("mallet_milli", Integer(50, 1000)),
            ],
            // The vowel moves to `vowel_to` and back `vowel_cycles` times a
            // loop; `breath_milli` mixes breath noise in (S6b).
            Self::Formant => &[
                ("vowel", Choice(&["a", "i", "u", "e", "o"])),
                ("vowel_to", Choice(&["a", "i", "u", "e", "o"])),
                ("vowel_cycles", Integer(0, 64)),
                ("voices", Integer(1, 16)),
                ("spread_cents_x100", Integer(0, 5000)),
                ("breath_milli", Integer(0, 1000)),
                // S6d: an irregular vibrato, each singer's slow drift, the
                // singers entering one after another and a breath at the
                // onset (this many thousandths more breath, dying in 0.12 s).
                ("vibrato_cents_x100", Integer(0, 5000)),
                ("drift_cents_x100", Integer(0, 5000)),
                ("stagger_ms", Integer(0, 2000)),
                ("onset_breath_milli", Integer(0, 5000)),
                // S6e: a note following the layer's note before it (within
                // 0.3 s) slides in from that pitch over about this long.
                ("portamento_ms", Integer(0, 2000)),
                // S6f: the formants scaled (a man's voice lower), the chest's
                // resonance (the source through a low-pass, this share), and
                // the breath taking over from the tone as a note dies (this
                // many thousandths more breath at its end).
                ("formant_scale_milli", Integer(500, 2000)),
                ("chest_milli", Integer(0, 1000)),
                ("release_breath_milli", Integer(0, 3000)),
            ],
            // Coloured noise only: white noise tires the ear (S5).
            Self::Noise => &[
                ("color", Choice(&["pink", "brown"])),
                ("band_low_hz", Integer(20, 20_000)),
                ("band_high_hz", Integer(20, 20_000)),
                // S6f: 0 holds the level (a wave's swell).
                ("decay_ms", Integer(0, 10_000)),
                // S6e: the noise's level flickers finely and irregularly by
                // up to this share (the fizz of foam).
                ("fizz_milli", Integer(0, 1000)),
                // S6f: brown noise below `low_hz` (a swell's rumble), the
                // band's centre falling this far with this time constant
                // after the onset (a wave drawing back), and bubbles: short
                // sines that rise in pitch as they die (a stream), this many
                // a second between the two pitches, at this share.
                ("low_hz", Integer(20, 400)),
                ("low_milli", Integer(0, 1000)),
                ("fall_cents_x100", Integer(0, 360_000)),
                ("fall_ms", Integer(0, 20_000)),
                ("bubbles_per_s", Integer(0, 1000)),
                ("bubble_low_hz", Integer(50, 8000)),
                ("bubble_high_hz", Integer(50, 8000)),
                ("bubble_milli", Integer(0, 1000)),
                // S6g: the band this far below while the note is quiet,
                // opening with its envelope (a wave brightening as it rises
                // and darkening as it draws back), and the level churning
                // irregularly by up to this share, a new value every
                // `churn_ms` (the author heard a wave that only swelled as a
                // PSG's noise).
                ("rise_cents_x100", Integer(0, 360_000)),
                ("churn_milli", Integer(0, 900)),
                ("churn_ms", Integer(0, 10_000)),
                ("hits_per_s", Integer(0, 20_000)),
                ("hits_ms", Integer(0, 10_000)),
                ("foam_per_s", Integer(0, 20_000)),
                ("swells", Integer(0, 12)),
                ("swell_ms", Integer(0, 60_000)),
                ("swell_milli", Integer(0, 1000)),
            ],
            Self::Membrane => &[
                ("pitch_drop_cents_x100", Integer(0, 120_000)),
                ("drop_ms", Integer(1, 2000)),
                ("decay_ms", Integer(1, 10_000)),
            ],
            // Each component's harmonics [multiple, strength × 1000] (S6b:
            // a glide of sines alone sounds like a cloud of pure tones).
            Self::Shepard => &[
                ("octaves", Integer(1, 10)),
                ("weight_width_octave_x100", Integer(50, 1000)),
                ("harmonics", Rows(1, 6, &[(1, 16), (0, 1000)])),
                // S6d: the partials weighted by a vowel's formants, each
                // component's pitch and level moving slowly on its own.
                ("vowel", Choice(&["none", "a", "i", "u", "e", "o"])),
                ("drift_cents_x100", Integer(0, 5000)),
                ("tremble_milli", Integer(0, 900)),
            ],
        }
    }
}

impl VoicePatch {
    /// Check every parameter against [`VoiceAlgorithm::parameters`] and the
    /// envelope and register against their ranges.
    pub fn validate(&self) -> Result<(), String> {
        let expected = self.algorithm.parameters();
        for key in self.params.keys() {
            if !expected.iter().any(|(name, _)| name == key) {
                return Err(format!("{}: unknown parameter {key}", self.id));
            }
        }
        for (name, range) in expected {
            let value = self
                .params
                .get(*name)
                .ok_or_else(|| format!("{}: missing parameter {name}", self.id))?;
            check(value, *range).map_err(|error| format!("{}: {name}: {error}", self.id))?;
        }
        let envelope = &self.envelope;
        if envelope.attack_ms > 20_000
            || envelope.decay_ms.is_some_and(|ms| ms > 60_000)
            || envelope.sustain_milli.is_some_and(|milli| milli > 1000)
            || envelope.release_ms.is_some_and(|ms| ms > 60_000)
        {
            return Err(format!("{}: envelope out of range", self.id));
        }
        if self.reverb_milli.is_some_and(|milli| milli > 3000) {
            return Err(format!("{}: reverb send out of range", self.id));
        }
        if self.width_milli.is_some_and(|milli| milli > 1000) {
            return Err(format!("{}: width out of range", self.id));
        }
        if !(-9000..=1000).contains(&self.level_cdb) {
            return Err(format!("{}: level out of range", self.id));
        }
        if let Some([low, high]) = self.register_cents
            && (!(-4800..=4800).contains(&low) || !(-4800..=4800).contains(&high) || low >= high)
        {
            return Err(format!("{}: register out of range", self.id));
        }
        Ok(())
    }
}

fn check(value: &Value, range: ParameterRange) -> Result<(), String> {
    match range {
        ParameterRange::Integer(min, max) => {
            let number = value.as_i64().ok_or("not an integer")?;
            if !(min..=max).contains(&number) {
                return Err(format!("{number} outside {min}..={max}"));
            }
        }
        ParameterRange::Choice(names) => {
            let name = value.as_str().ok_or("not a name")?;
            if !names.contains(&name) {
                return Err(format!("{name} not one of {names:?}"));
            }
        }
        ParameterRange::Rows(min_rows, max_rows, columns) => {
            let rows = value.as_array().ok_or("not a list")?;
            if !(min_rows..=max_rows).contains(&rows.len()) {
                return Err(format!(
                    "{} rows outside {min_rows}..={max_rows}",
                    rows.len()
                ));
            }
            for row in rows {
                let row = row.as_array().ok_or("row is not a list")?;
                if row.len() != columns.len() {
                    return Err(format!(
                        "row of {} values, not {}",
                        row.len(),
                        columns.len()
                    ));
                }
                for (cell, (min, max)) in row.iter().zip(columns) {
                    check(cell, ParameterRange::Integer(*min, *max))?;
                }
            }
        }
    }
    Ok(())
}
