//! The synthesizer: an Onpu → interleaved stereo f32 at 48 kHz, the same bits
//! on every host and for every call length.
//!
//! - **Blocks.** The synthesizer works in blocks that end at every loop
//!   position divisible by 128 and at the loop's end, whatever length
//!   `render` is called with; `render` copies from the current block. Control
//!   values (window, swell, motions) are computed by their position formula at
//!   each block's ends and drawn straight between them.
//! - **Oscillators.** Every additive partial runs a whole number of cycles per
//!   loop (its frequency is rounded to a multiple of 1/L Hz: at most 0.3 cents
//!   off at 20 Hz in a three-minute loop). Its phase at a block's start is then
//!   an exact integer formula of the loop position; inside the block a
//!   recursive oscillator (`y[n] = 2cos(ω)·y[n−1] − y[n−2]`) runs from it. A
//!   note held over the seam keeps its phase, and the loop's second turn
//!   equals its third.
//! - **Notes.** A note starts at its loop position and sounds on in absolute
//!   time, across the seam, until its end and release. A note that ends where
//!   the same pitch of the same layer starts again is tied: the voice goes on
//!   without a new attack (a ground drone over the whole loop never restarts).
//!   Noise starts from the layer, the note and the loop position, never the
//!   clock. A note's pitch is fixed at its start, including a key change in
//!   progress.
//! - **Output.** Dry mix → FDN reverb → master gain (from the loudness bound,
//!   `loudness.rs`: loud Onpu down, quiet ones up) → 20 Hz DC blocker → soft limiter → fades.
//! - `render` allocates nothing; `new` allocates every buffer.

use std::f64::consts::TAU;

use crate::dsp::{
    DcBlocker, Fdn, SAMPLE_RATE_HZ, Svf, SvfCoefficients, flush, reverb_time_s, soft_limit,
};
use crate::loudness::{NoteSpan, master_gain, peak_bound};
use crate::rng::SplitMix64;
use crate::types::{
    Layer, MAX_EVENTS, MAX_LAYERS, MotionShape, MotionTarget, ONPU_ENGINE_VERSION, ONPU_SCHEMA,
    Onpu, Procedural, SAMPLE_RATE,
};
pub use crate::voice::KARPLUS_LINE;
use crate::voice::{
    Engine, Envelope, MAX_PARTIALS, PreparedVoice, Stage, decay_factor, karplus_period,
};
use crate::voices::{VOICES_ASSET_SHA256, VoicesAsset, voices_asset};

/// Control values are drawn straight between block ends this far apart.
pub const BLOCK: usize = 128;
/// Notes that sound at once; a further note steals the quietest (PLAN §9.3
/// said the oldest; that cut a ground held since the start).
pub const MAX_VOICES: usize = 48;
/// Voice slots: the sounding notes and the stolen ones fading out.
pub const VOICE_SLOTS: usize = 64;
/// A stolen voice fades out over 10 ms.
pub const STEAL_FADE_SAMPLES: u32 = 480;
/// Partials above this fraction of the sample rate are left out (no aliasing).
const PARTIAL_CEILING_RATIO: f64 = 0.45;

/// Why an Onpu cannot be played.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SynthError {
    /// `schema`, `engine_version`, `voices_asset` or `invalid`.
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for SynthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SynthError {}

fn invalid(message: impl Into<String>) -> SynthError {
    SynthError {
        code: "invalid",
        message: message.into(),
    }
}

/// The loudness bound and the master gain made from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// The largest dry mix the Onpu can reach (before the master gain).
    pub dry_bound: f64,
    pub master_gain: f32,
}

/// What the synthesizer measured while it ran.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SynthStats {
    /// Samples the soft limiter bent.
    pub limited_samples: u64,
    /// The largest absolute dry mix (before the master gain).
    pub peak_dry: f32,
    /// The largest absolute output.
    pub peak_output: f32,
    /// Notes that stole a voice.
    pub steals: u64,
}

#[derive(Clone, Copy, Debug)]
struct ShapeMotion {
    target: MotionTarget,
    shape: MotionShape,
    depth: f64,
    cycles: u64,
    phase: f64,
}

#[derive(Clone, Debug)]
struct PreparedLayer {
    id: u16,
    voice: usize,
    gain: f64,
    pan: f64,
    window_enter: u64,
    /// 0 for a layer that always sounds.
    window_length: u64,
    window_fade: u64,
    motion: Option<ShapeMotion>,
    /// A procedural noise layer's band.
    noise: Option<(SvfCoefficients, f64)>,
}

#[derive(Clone, Copy, Debug)]
struct Scheduled {
    at: u64,
    dur: u64,
    layer: u16,
    frequency: f64,
    velocity: f32,
    /// The note this one continues without a new attack.
    tied_from: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    active: bool,
    event: u32,
    layer: u16,
    voice: u16,
    start: u64,
    end: u64,
    /// The first sample inside the current block (only the start block).
    offset: usize,
    velocity: f32,
    envelope: Envelope,
    /// 1 until stolen, then down to 0 over the steal fade.
    steal_gain: f32,
    stolen: bool,
    // Additive.
    partials: usize,
    cycles: [u64; MAX_PARTIALS],
    amplitude: [f32; MAX_PARTIALS],
    partial_decay: [f32; MAX_PARTIALS],
    /// Pitch modulation depth per partial, in cycles.
    pitch_depth: [f64; MAX_PARTIALS],
    norm: f32,
    /// The first stored partial is the table's first (brightness leaves it alone).
    has_fundamental: bool,
    // Karplus–Strong.
    delay_int: usize,
    delay_frac: f32,
    write: usize,
    last: f32,
    damping: f32,
    smoothing: f32,
    // Noise.
    rng: SplitMix64,
    filter: Svf,
    filter_coefficients: SvfCoefficients,
    noise_decay: f32,
    noise_level: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Fade {
    gain: f32,
    step: f32,
    remaining: u32,
}

/// Values of one layer at a block's two ends.
#[derive(Clone, Copy, Debug, Default)]
struct LayerBlock {
    gain: [[f32; 2]; 2],
    bright: [f32; 2],
    shape: [f64; 2],
}

pub struct Synth {
    length: u64,
    voices_table: Vec<PreparedVoice>,
    layers: Vec<PreparedLayer>,
    layer_block: Vec<LayerBlock>,
    noise_filters: Vec<Svf>,
    events: Vec<Scheduled>,
    cursor: usize,
    swell: Vec<(f64, f64)>,
    voices: Vec<Voice>,
    karplus: Vec<f32>,
    fdn: Fdn,
    reverb_send: f32,
    dc: [DcBlocker; 2],
    loudness: Loudness,
    stats: SynthStats,
    /// The loop position of the next block, and its absolute frame.
    position: u64,
    absolute: u64,
    block: Vec<f32>,
    block_frames: usize,
    block_read: usize,
    dry: [Vec<f32>; 2],
    buffer: Vec<f32>,
    overtones: Vec<f32>,
    fade: Fade,
    faded_out: bool,
}

impl Synth {
    /// Read an Onpu. Refuses another schema, another engine version or another
    /// voices table (an old Web cache), and an Onpu outside its limits.
    pub fn new(onpu: &Onpu) -> Result<Self, SynthError> {
        if onpu.schema != ONPU_SCHEMA {
            return Err(SynthError {
                code: "schema",
                message: format!("{} is not {ONPU_SCHEMA}", onpu.schema),
            });
        }
        if onpu.engine_version != ONPU_ENGINE_VERSION {
            return Err(SynthError {
                code: "engine_version",
                message: format!(
                    "engine {} is not {ONPU_ENGINE_VERSION}",
                    onpu.engine_version
                ),
            });
        }
        if onpu.provenance.voices_asset_sha256 != VOICES_ASSET_SHA256 {
            return Err(SynthError {
                code: "voices_asset",
                message: "the Onpu was made with another voices table".into(),
            });
        }
        Self::with_voices(onpu, voices_asset())
    }

    /// Read an Onpu against a given voices table (no version check): the
    /// worst-case measurements use a table of their own.
    pub fn with_voices(onpu: &Onpu, table: &VoicesAsset) -> Result<Self, SynthError> {
        let cycle = &onpu.cycle;
        let length = cycle.length_samples;
        if cycle.sample_rate != SAMPLE_RATE
            || length == 0
            || length > u64::from(SAMPLE_RATE) * 600
            || length
                != u64::from(cycle.beat_samples)
                    * u64::from(cycle.beats_per_bar)
                    * u64::from(cycle.bars)
        {
            return Err(invalid("cycle"));
        }
        let tuning = &onpu.tuning;
        let degrees = &tuning.degrees_cents_x100;
        if degrees.first() != Some(&0)
            || degrees.windows(2).any(|pair| pair[0] >= pair[1])
            || degrees.last().is_some_and(|last| *last >= 120_000)
            || !(1000..=20_000_000).contains(&tuning.tonic_millihz)
        {
            return Err(invalid("tuning"));
        }
        if onpu.layers.len() > MAX_LAYERS
            || onpu
                .layers
                .iter()
                .map(|layer| layer.events.len())
                .sum::<usize>()
                > MAX_EVENTS
        {
            return Err(invalid("too many layers or events"));
        }
        let shifts = &onpu.tonic_shifts;
        if shifts.windows(2).any(|pair| pair[0].at >= pair[1].at)
            || shifts.iter().any(|shift| shift.at >= length)
            || shifts.last().is_some_and(|last| last.cents_x100 != 0)
        {
            return Err(invalid("tonic shifts"));
        }
        let swell = prepare_swell(onpu)?;
        let swell_max = swell.iter().map(|point| point.1).fold(0.0, f64::max);

        let mut voices_table = Vec::new();
        let mut layers = Vec::with_capacity(onpu.layers.len());
        for layer in &onpu.layers {
            let voice = match voices_table
                .iter()
                .position(|voice: &PreparedVoice| voice.id == layer.voice_id)
            {
                Some(index) => index,
                None => {
                    let patch = table
                        .voices
                        .iter()
                        .find(|patch| patch.id == layer.voice_id)
                        .ok_or_else(|| invalid(format!("no voice {}", layer.voice_id)))?;
                    voices_table.push(PreparedVoice::from_patch(patch).map_err(invalid)?);
                    voices_table.len() - 1
                }
            };
            layers.push(prepare_layer(layer, voice, length)?);
        }

        // Every note, in loop order, with its pitch fixed at its start.
        let tonic_hz = f64::from(tuning.tonic_millihz) / 1000.0;
        let steps = degrees.len() as i64;
        let mut events = Vec::new();
        for (layer_index, layer) in onpu.layers.iter().enumerate() {
            let voice = &voices_table[layers[layer_index].voice];
            for event in &layer.events {
                if event.at >= length || event.dur == 0 || event.velocity_milli > 1000 {
                    return Err(invalid(format!("event of layer {}", layer.id)));
                }
                let degree = i64::from(event.degree);
                let cents_x100 = degrees[degree.rem_euclid(steps) as usize] as i64
                    + 120_000 * degree.div_euclid(steps)
                    + i64::from(event.detune_cents_x100)
                    + tonic_shift_at(onpu, event.at);
                events.push(Scheduled {
                    at: event.at,
                    dur: event.dur,
                    layer: layer_index as u16,
                    frequency: note_frequency(tonic_hz, cents_x100, voice),
                    velocity: f32::from(event.velocity_milli) / 1000.0,
                    tied_from: None,
                });
            }
        }
        events.sort_by_key(|event| (event.at, event.layer));
        tie_notes(&mut events, &layers, length);

        // The loudness bound.
        let mut spans = Vec::with_capacity(events.len());
        let mut everywhere = [0.0_f64; 2];
        let tied_into: Vec<bool> = {
            let mut tied = vec![false; events.len()];
            for event in &events {
                if let Some(from) = event.tied_from {
                    tied[from as usize] = true;
                }
            }
            tied
        };
        for layer in &layers {
            if let Some((_, l1)) = layer.noise {
                let pan = pan_bound(layer);
                for channel in 0..2 {
                    everywhere[channel] += layer.gain * swell_max * l1 * pan[channel];
                }
            }
        }
        for (index, event) in events.iter().enumerate() {
            let layer = &layers[event.layer as usize];
            if !in_window(layer, event.at, length) {
                continue;
            }
            let voice = &voices_table[layer.voice];
            let tail = if tied_into[index] {
                u64::from(STEAL_FADE_SAMPLES)
            } else {
                u64::from(voice.envelope.release) + u64::from(STEAL_FADE_SAMPLES)
            };
            let scale = layer.gain * f64::from(event.velocity) * voice.peak() * swell_max;
            let pan = pan_bound(layer);
            let life = event.dur + tail;
            let steps = voice.decay_steps(event.frequency);
            for (step, &(from, factor)) in steps.iter().enumerate() {
                if from >= life {
                    break;
                }
                let until = steps.get(step + 1).map_or(life, |next| next.0.min(life));
                spans.push(NoteSpan {
                    start: event.at + from,
                    length: until - from,
                    bound: [scale * factor * pan[0], scale * factor * pan[1]],
                });
            }
        }
        let dry_bound = peak_bound(length, &spans, everywhere, VOICE_SLOTS);
        if !dry_bound.is_finite() {
            return Err(invalid("loudness bound"));
        }
        let loudness = Loudness {
            dry_bound,
            master_gain: master_gain(dry_bound) as f32,
        };

        let space = &onpu.space;
        Ok(Self {
            length,
            noise_filters: vec![Svf::default(); layers.len()],
            layer_block: vec![LayerBlock::default(); layers.len()],
            voices_table,
            layers,
            events,
            cursor: 0,
            swell,
            voices: vec![Voice::default(); VOICE_SLOTS],
            karplus: vec![0.0; VOICE_SLOTS * KARPLUS_LINE],
            fdn: Fdn::new(
                reverb_time_s(space.absorb_milli),
                space.reverb_lowpass_milli,
            ),
            reverb_send: f32::from(space.reverb_send_milli.min(1000)) / 1000.0,
            dc: [DcBlocker::default(); 2],
            loudness,
            stats: SynthStats::default(),
            position: 0,
            absolute: 0,
            block: vec![0.0; 2 * BLOCK],
            block_frames: 0,
            block_read: 0,
            dry: [vec![0.0; BLOCK], vec![0.0; BLOCK]],
            buffer: vec![0.0; BLOCK],
            overtones: vec![0.0; BLOCK],
            fade: Fade {
                gain: 1.0,
                step: 0.0,
                remaining: 0,
            },
            faded_out: false,
        })
    }

    #[must_use]
    pub fn loudness(&self) -> Loudness {
        self.loudness
    }

    #[must_use]
    pub fn stats(&self) -> SynthStats {
        self.stats
    }

    /// The loop length L, samples.
    #[must_use]
    pub fn cycle_length(&self) -> u64 {
        self.length
    }

    /// The loop position of the next frame `render` writes (0..L).
    #[must_use]
    pub fn cycle_position(&self) -> u64 {
        self.absolute_frames() % self.length
    }

    /// Frames written since the start.
    #[must_use]
    pub fn absolute_frames(&self) -> u64 {
        self.absolute - self.block_frames as u64 + self.block_read as u64
    }

    /// The voices this Onpu plays with an additive stand-in (S3a).
    #[must_use]
    pub fn stand_in_voices(&self) -> Vec<&str> {
        self.voices_table
            .iter()
            .filter(|voice| voice.stand_in)
            .map(|voice| voice.id.as_str())
            .collect()
    }

    /// Ramp the output from silence to full over `frames`.
    pub fn fade_in(&mut self, frames: u32) {
        self.faded_out = false;
        self.fade.gain = 0.0;
        self.set_fade(1.0, frames);
    }

    /// Ramp the output down to silence over `frames`; silence after that.
    pub fn fade_out(&mut self, frames: u32) {
        self.set_fade(0.0, frames);
        self.faded_out = true;
    }

    fn set_fade(&mut self, target: f32, frames: u32) {
        if frames == 0 {
            self.fade = Fade {
                gain: target,
                step: 0.0,
                remaining: 0,
            };
        } else {
            self.fade.step = (target - self.fade.gain) / frames as f32;
            self.fade.remaining = frames;
        }
    }

    /// The fade-out has finished: everything written from now on is silence.
    #[must_use]
    pub fn is_silent_after_fade(&self) -> bool {
        self.faded_out && self.fade.remaining == 0
    }

    /// Write interleaved stereo (L, R, L, R…) for `out.len() / 2` frames.
    /// Call it as often as needed; the samples do not depend on the lengths.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut written = 0;
        let frames = out.len() / 2;
        while written < frames {
            if self.block_read == self.block_frames {
                self.next_block();
            }
            let count = (self.block_frames - self.block_read).min(frames - written);
            for frame in 0..count {
                let gain = self.fade.gain;
                if self.fade.remaining > 0 {
                    self.fade.remaining -= 1;
                    self.fade.gain = if self.fade.remaining == 0 {
                        if self.faded_out { 0.0 } else { 1.0 }
                    } else {
                        self.fade.gain + self.fade.step
                    };
                }
                let source = 2 * (self.block_read + frame);
                let target = 2 * (written + frame);
                out[target] = self.block[source] * gain;
                out[target + 1] = self.block[source + 1] * gain;
            }
            self.block_read += count;
            written += count;
        }
    }

    fn next_block(&mut self) {
        let start = self.position;
        let to_grid = BLOCK as u64 - start % BLOCK as u64;
        let frames = to_grid.min(self.length - start) as usize;
        let end = start + frames as u64;
        let block_absolute = self.absolute;

        self.prepare_layers(start, end);
        self.start_notes(start, end, block_absolute);

        self.dry[0][..frames].fill(0.0);
        self.dry[1][..frames].fill(0.0);
        for slot in 0..VOICE_SLOTS {
            if self.voices[slot].active {
                self.render_voice(slot, start, frames, block_absolute);
            }
        }
        self.render_noise_layers(start, frames);

        // Output stages.
        let master = self.loudness.master_gain;
        let mut peak_dry = self.stats.peak_dry;
        let mut peak_output = self.stats.peak_output;
        for frame in 0..frames {
            let dry_left = self.dry[0][frame];
            let dry_right = self.dry[1][frame];
            peak_dry = peak_dry.max(dry_left.abs()).max(dry_right.abs());
            let (wet_left, wet_right) = self
                .fdn
                .tick(dry_left * self.reverb_send, dry_right * self.reverb_send);
            for (channel, (dry, wet)) in [(dry_left, wet_left), (dry_right, wet_right)]
                .into_iter()
                .enumerate()
            {
                let blocked = self.dc[channel].tick((dry + wet) * master);
                let (sample, limited) = soft_limit(blocked);
                if limited {
                    self.stats.limited_samples += 1;
                }
                peak_output = peak_output.max(sample.abs());
                self.block[2 * frame + channel] = sample;
            }
        }
        self.stats.peak_dry = peak_dry;
        self.stats.peak_output = peak_output;

        self.block_frames = frames;
        self.block_read = 0;
        self.absolute += frames as u64;
        self.position = if end == self.length { 0 } else { end };
    }

    fn prepare_layers(&mut self, start: u64, end: u64) {
        let length = self.length;
        let swell = [
            swell_at(&self.swell, start, length),
            swell_at(&self.swell, end, length),
        ];
        for (index, layer) in self.layers.iter().enumerate() {
            let mut values = LayerBlock::default();
            for (side, position) in [start, end].into_iter().enumerate() {
                let window = window_gain(layer, position, length);
                let mut gain = layer.gain * window * swell[side];
                let mut pan = layer.pan;
                let mut bright = 1.0;
                if let Some(motion) = layer.motion {
                    let shape = shape_at(&motion, position, length);
                    values.shape[side] = shape;
                    match motion.target {
                        MotionTarget::Gain => {
                            gain *= (1.0 + motion.depth * shape) / (1.0 + motion.depth);
                        }
                        MotionTarget::Pan => pan = (pan + motion.depth * shape).clamp(-1.0, 1.0),
                        MotionTarget::Brightness => bright = 1.0 + motion.depth * shape,
                        MotionTarget::Pitch => {}
                    }
                }
                let [left, right] = equal_power(pan);
                values.gain[side] = [(gain * left) as f32, (gain * right) as f32];
                values.bright[side] = bright.max(0.0) as f32;
            }
            self.layer_block[index] = values;
        }
    }

    fn start_notes(&mut self, start: u64, end: u64, block_absolute: u64) {
        if start == 0 {
            self.cursor = 0;
        }
        while self.cursor < self.events.len() && self.events[self.cursor].at < end {
            let index = self.cursor;
            self.cursor += 1;
            let event = self.events[index];
            let layer = &self.layers[event.layer as usize];
            if !in_window(layer, event.at, self.length) {
                continue;
            }
            let note_start = block_absolute + (event.at - start);
            // A tie continues the voice of the note it follows.
            if let Some(from) = event.tied_from
                && let Some(voice) = self.voices.iter_mut().find(|voice| {
                    voice.active
                        && !voice.stolen
                        && voice.event == from
                        && voice.end == note_start
                        && !matches!(voice.envelope.stage, Stage::Release | Stage::Done)
                })
            {
                voice.event = index as u32;
                voice.end = note_start + event.dur;
                continue;
            }
            let slot = self.free_slot(note_start);
            self.start_voice(slot, index as u32, note_start, (event.at - start) as usize);
        }
    }

    fn free_slot(&mut self, now: u64) -> usize {
        let sounding = self
            .voices
            .iter()
            .filter(|voice| voice.active && !voice.stolen)
            .count();
        if sounding >= MAX_VOICES {
            // Steal the quietest sounding voice (the oldest of equals), so a
            // held ground is not cut for a decayed pluck.
            let levels: [f32; VOICE_SLOTS] =
                std::array::from_fn(|slot| self.level_estimate(slot, now));
            if let Some(quietest) = (0..VOICE_SLOTS)
                .filter(|&slot| self.voices[slot].active && !self.voices[slot].stolen)
                .min_by(|&a, &b| {
                    levels[a]
                        .total_cmp(&levels[b])
                        .then(self.voices[a].start.cmp(&self.voices[b].start))
                        .then(a.cmp(&b))
                })
            {
                self.voices[quietest].stolen = true;
                self.stats.steals += 1;
            }
        }
        if let Some(free) = (0..VOICE_SLOTS).find(|&slot| !self.voices[slot].active) {
            return free;
        }
        // Every slot is busy: the quietest fading voice gives way at once.
        (0..VOICE_SLOTS)
            .filter(|&slot| self.voices[slot].stolen)
            .min_by(|&a, &b| {
                self.voices[a]
                    .steal_gain
                    .total_cmp(&self.voices[b].steal_gain)
                    .then(a.cmp(&b))
            })
            .unwrap_or(0)
    }

    /// A voice's level now: envelope × velocity, and for a plucked string the
    /// loop gain over the passes since its start (its own decay).
    fn level_estimate(&self, slot: usize, now: u64) -> f32 {
        let voice = &self.voices[slot];
        let mut level = voice.envelope.level * voice.velocity;
        if let Engine::Karplus { damping, .. } = self.voices_table[voice.voice as usize].engine {
            let passes = now.saturating_sub(voice.start) as f32 / (voice.delay_int + 2) as f32;
            level *= libm::powf(damping, passes);
        }
        level
    }

    fn start_voice(&mut self, slot: usize, index: u32, note_start: u64, offset: usize) {
        let event = self.events[index as usize];
        let layer = &self.layers[event.layer as usize];
        let prepared = &self.voices_table[layer.voice];
        let mut voice = Voice {
            active: true,
            event: index,
            layer: event.layer,
            voice: layer.voice as u16,
            start: note_start,
            end: note_start + event.dur,
            offset,
            velocity: event.velocity,
            envelope: Envelope::start(&prepared.envelope),
            steal_gain: 1.0,
            ..Voice::default()
        };
        let frequency = event.frequency;
        let length = self.length as f64;
        match &prepared.engine {
            Engine::Additive {
                partials,
                lowpass_hz,
            } => {
                let pitch_depth = match layer.motion {
                    Some(motion) if motion.target == MotionTarget::Pitch => {
                        pitch_cycles(motion, frequency, self.length)
                    }
                    _ => 0.0,
                };
                let bright_depth = match layer.motion {
                    Some(motion) if motion.target == MotionTarget::Brightness => motion.depth,
                    _ => 0.0,
                };
                let mut count = 0;
                let mut fundamental = 0.0;
                let mut overtones = 0.0;
                for (rank, partial) in partials.iter().enumerate() {
                    let hz = frequency * partial.ratio + partial.offset_hz;
                    let cycles = libm::round(hz * length / SAMPLE_RATE_HZ);
                    if cycles < 1.0 || hz > PARTIAL_CEILING_RATIO * SAMPLE_RATE_HZ {
                        continue;
                    }
                    let mut strength = partial.strength;
                    if let Some(cutoff) = lowpass_hz {
                        let ratio = hz / cutoff.max(1.0);
                        strength /= libm::sqrt(1.0 + ratio * ratio * ratio * ratio);
                    }
                    if strength <= 0.0 {
                        continue;
                    }
                    if rank == 0 {
                        fundamental += strength;
                    } else {
                        overtones += strength;
                    }
                    voice.cycles[count] = cycles as u64;
                    voice.amplitude[count] = strength as f32;
                    voice.partial_decay[count] = decay_factor(partial.decay_s);
                    voice.pitch_depth[count] = pitch_depth * hz / frequency;
                    count += 1;
                }
                voice.partials = count;
                let norm = fundamental + overtones * (1.0 + bright_depth);
                voice.norm = if norm > 0.0 { (1.0 / norm) as f32 } else { 0.0 };
                voice.has_fundamental = fundamental > 0.0;
            }
            Engine::Karplus {
                damping,
                smoothing,
                excitation,
                pick_milli,
            } => {
                let (whole, fraction) = karplus_period(frequency, *smoothing);
                voice.delay_int = whole;
                voice.delay_frac = fraction;
                voice.damping = *damping;
                voice.smoothing = *smoothing;
                let line = &mut self.karplus[slot * KARPLUS_LINE..(slot + 1) * KARPLUS_LINE];
                line.fill(0.0);
                let mut noise = SplitMix64::from_parts(&[
                    u64::from(self.layers[event.layer as usize].id),
                    u64::from(index),
                    event.at,
                ]);
                let mut smooth = 0.0_f32;
                let count = voice.delay_int + 1;
                for sample in line.iter_mut().take(count) {
                    smooth += excitation * (noise.next_signed_f32() - smooth);
                    *sample = smooth;
                }
                // The pick position: a comb that removes the harmonics with a
                // node at the pick.
                let pick = ((count as u64 * u64::from(*pick_milli)) / 1000).max(1) as usize;
                for position in (pick..count).rev() {
                    line[position] = 0.5 * (line[position] - line[position - pick]);
                }
                for sample in line.iter_mut().take(pick.min(count)) {
                    *sample *= 0.5;
                }
                voice.write = count;
                voice.last = 0.0;
            }
            Engine::Noise {
                filter, decay_s, ..
            } => {
                voice.rng = SplitMix64::from_parts(&[
                    u64::from(self.layers[event.layer as usize].id),
                    u64::from(index),
                    event.at,
                ]);
                voice.filter_coefficients = *filter;
                voice.noise_decay = decay_factor(*decay_s);
                voice.noise_level = 1.0;
            }
        }
        self.voices[slot] = voice;
    }

    fn render_voice(&mut self, slot: usize, start: u64, frames: usize, block_absolute: u64) {
        let length = self.length;
        let mut voice = self.voices[slot];
        let values = self.layer_block[voice.layer as usize];
        let offset = voice.offset.min(frames);
        voice.offset = 0;
        let buffer = &mut self.buffer[..frames];
        buffer.fill(0.0);
        match &self.voices_table[voice.voice as usize].engine {
            Engine::Additive { .. } => {
                let overtones = &mut self.overtones[..frames];
                overtones.fill(0.0);
                let span = (frames - offset) as f64;
                let first = start + offset as u64;
                let shape_first = values.shape[0]
                    + (values.shape[1] - values.shape[0]) * offset as f64 / frames as f64;
                for partial in 0..voice.partials {
                    let cycles = voice.cycles[partial];
                    let depth = voice.pitch_depth[partial];
                    let phase = cycle_fraction(cycles, first, length) + depth * shape_first;
                    let advance = cycles as f64 * span / length as f64
                        + depth * (values.shape[1] - shape_first);
                    let omega = TAU * advance / span;
                    let mut y1 = libm::sin(TAU * phase) as f32;
                    let mut y0 = libm::sin(TAU * phase - omega) as f32;
                    let coefficient = (2.0 * libm::cos(omega)) as f32;
                    let mut amplitude = voice.amplitude[partial];
                    let decay = voice.partial_decay[partial];
                    let target = if partial == 0 && voice.has_fundamental {
                        &mut *buffer
                    } else {
                        &mut *overtones
                    };
                    if decay < 1.0 {
                        for sample in &mut target[offset..] {
                            *sample += amplitude * y1;
                            let next = coefficient * y1 - y0;
                            y0 = y1;
                            y1 = next;
                            amplitude *= decay;
                        }
                        voice.amplitude[partial] = flush(amplitude);
                    } else {
                        for sample in &mut target[offset..] {
                            *sample += amplitude * y1;
                            let next = coefficient * y1 - y0;
                            y0 = y1;
                            y1 = next;
                        }
                    }
                }
                let step = (values.bright[1] - values.bright[0]) / frames as f32;
                for (frame, (sample, overtone)) in buffer
                    .iter_mut()
                    .zip(overtones.iter())
                    .enumerate()
                    .skip(offset)
                {
                    let bright = values.bright[0] + step * frame as f32;
                    *sample = (*sample + bright * overtone) * voice.norm;
                }
            }
            Engine::Karplus { .. } => {
                let line = &mut self.karplus[slot * KARPLUS_LINE..(slot + 1) * KARPLUS_LINE];
                for sample in &mut buffer[offset..] {
                    let read = (voice.write + 2 * KARPLUS_LINE - voice.delay_int) % KARPLUS_LINE;
                    let before = (read + KARPLUS_LINE - 1) % KARPLUS_LINE;
                    let delayed = line[read] + voice.delay_frac * (line[before] - line[read]);
                    let filtered = (1.0 - voice.smoothing) * delayed + voice.smoothing * voice.last;
                    voice.last = delayed;
                    line[voice.write % KARPLUS_LINE] = flush(voice.damping * filtered);
                    voice.write = (voice.write + 1) % KARPLUS_LINE;
                    *sample = delayed;
                }
            }
            Engine::Noise { .. } => {
                for sample in &mut buffer[offset..] {
                    let white = voice.rng.next_signed_f32();
                    *sample =
                        voice.filter.band(&voice.filter_coefficients, white) * voice.noise_level;
                    voice.noise_level = flush(voice.noise_level * voice.noise_decay);
                }
            }
        }

        // Envelope, velocity, steal fade, layer gain and pan.
        let release_at = voice.end.saturating_sub(block_absolute);
        let inverse = 1.0 / frames as f32;
        let [[left0, right0], [left1, right1]] = values.gain;
        let steal_step = 1.0 / STEAL_FADE_SAMPLES as f32;
        let (dry_left, dry_right) = {
            let [left, right] = &mut self.dry;
            (&mut left[..frames], &mut right[..frames])
        };
        for frame in offset..frames {
            if frame as u64 == release_at {
                voice.envelope.release();
            }
            let mut level = voice.envelope.step() * voice.velocity;
            if voice.stolen {
                level *= voice.steal_gain;
                voice.steal_gain = (voice.steal_gain - steal_step).max(0.0);
            }
            let t = frame as f32 * inverse;
            let sample = buffer[frame] * level;
            dry_left[frame] += sample * (left0 + (left1 - left0) * t);
            dry_right[frame] += sample * (right0 + (right1 - right0) * t);
        }
        if voice.envelope.stage == Stage::Done || (voice.stolen && voice.steal_gain <= 0.0) {
            voice.active = false;
        }
        self.voices[slot] = voice;
    }

    fn render_noise_layers(&mut self, start: u64, frames: usize) {
        let inverse = 1.0 / frames as f32;
        for (index, layer) in self.layers.iter().enumerate() {
            let Some((coefficients, _)) = layer.noise else {
                continue;
            };
            let values = self.layer_block[index];
            let [[left0, right0], [left1, right1]] = values.gain;
            let mut noise = SplitMix64::from_parts(&[u64::from(layer.id), start]);
            let filter = &mut self.noise_filters[index];
            for frame in 0..frames {
                let sample = filter.band(&coefficients, noise.next_signed_f32());
                let t = frame as f32 * inverse;
                self.dry[0][frame] += sample * (left0 + (left1 - left0) * t);
                self.dry[1][frame] += sample * (right0 + (right1 - right0) * t);
            }
        }
    }
}

/// The steady turn of the loop (for files): the first turn is discarded, so
/// the tails of the loop's end are heard at its head and the result loops
/// without a seam.
pub fn render_steady_cycle(onpu: &Onpu) -> Result<Vec<f32>, SynthError> {
    let mut synth = Synth::new(onpu)?;
    let frames = synth.cycle_length() as usize;
    let mut out = vec![0.0; 2 * frames];
    synth.render(&mut out);
    synth.render(&mut out);
    Ok(out)
}

fn prepare_swell(onpu: &Onpu) -> Result<Vec<(f64, f64)>, SynthError> {
    let length = onpu.cycle.length_samples as f64;
    let swell = &onpu.swell;
    if swell.is_empty() {
        return Ok(vec![(0.0, 1.0), (length, 1.0)]);
    }
    let first = &swell[0];
    let last = &swell[swell.len() - 1];
    if first.at_milli != 0
        || last.at_milli != 1000
        || first.gain_milli != last.gain_milli
        || swell
            .windows(2)
            .any(|pair| pair[0].at_milli > pair[1].at_milli)
        || swell.iter().any(|point| point.gain_milli > 1000)
    {
        return Err(invalid("swell"));
    }
    Ok(swell
        .iter()
        .map(|point| {
            (
                length * f64::from(point.at_milli) / 1000.0,
                f64::from(point.gain_milli) / 1000.0,
            )
        })
        .collect())
}

fn swell_at(points: &[(f64, f64)], position: u64, length: u64) -> f64 {
    let position = position.min(length) as f64;
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        if position <= to.0 {
            if to.0 <= from.0 {
                return to.1;
            }
            return from.1 + (to.1 - from.1) * (position - from.0) / (to.0 - from.0);
        }
    }
    points.last().map_or(1.0, |point| point.1)
}

fn prepare_layer(layer: &Layer, voice: usize, length: u64) -> Result<PreparedLayer, SynthError> {
    let [enter, leave] = layer.window;
    if enter > length || leave > length || layer.cycles_per_loop == 0 {
        return Err(invalid(format!("window of layer {}", layer.id)));
    }
    if !(-12_000..=0).contains(&layer.gain_cdb) || !(-1000..=1000).contains(&layer.pan_milli) {
        return Err(invalid(format!("gain or pan of layer {}", layer.id)));
    }
    let motion = match &layer.motion {
        Some(motion) => {
            if motion.cycles_per_loop == 0 || motion.depth_milli > 1000 {
                return Err(invalid(format!("motion of layer {}", layer.id)));
            }
            Some(ShapeMotion {
                target: motion.target,
                shape: motion.shape,
                depth: if motion.target == MotionTarget::Pitch {
                    f64::from(motion.depth_cents_x100) / 100.0
                } else {
                    f64::from(motion.depth_milli) / 1000.0
                },
                cycles: u64::from(motion.cycles_per_loop),
                phase: f64::from(motion.phase_milli % 1000) / 1000.0,
            })
        }
        None => None,
    };
    let noise = match &layer.procedural {
        Some(Procedural::Noise {
            band_low_hz,
            band_high_hz,
        }) => {
            let filter = SvfCoefficients::band(f64::from(*band_low_hz), f64::from(*band_high_hz));
            Some((filter, filter.band_l1()))
        }
        // Shepard and grain layers come with S2c and S3b.
        _ => None,
    };
    Ok(PreparedLayer {
        id: layer.id,
        voice,
        gain: libm::exp(f64::from(layer.gain_cdb) / 2000.0 * libm::log(10.0)),
        pan: f64::from(layer.pan_milli) / 1000.0,
        window_enter: enter,
        window_length: (leave + length - enter) % length,
        window_fade: u64::from(layer.window_fade_samples),
        motion,
        noise,
    })
}

/// Equal-power pan; −1 is left.
fn equal_power(pan: f64) -> [f64; 2] {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f64::consts::FRAC_PI_4;
    [libm::cos(angle), libm::sin(angle)]
}

fn pan_bound(layer: &PreparedLayer) -> [f64; 2] {
    match layer.motion {
        Some(motion) if motion.target == MotionTarget::Pan => [1.0, 1.0],
        _ => equal_power(layer.pan),
    }
}

fn window_distance(layer: &PreparedLayer, position: u64, length: u64) -> u64 {
    (position % length + length - layer.window_enter) % length
}

fn in_window(layer: &PreparedLayer, position: u64, length: u64) -> bool {
    layer.window_length == 0 || window_distance(layer, position, length) < layer.window_length
}

fn window_gain(layer: &PreparedLayer, position: u64, length: u64) -> f64 {
    if layer.window_length == 0 {
        return 1.0;
    }
    let distance = window_distance(layer, position, length);
    if distance >= layer.window_length {
        return 0.0;
    }
    if layer.window_fade == 0 {
        return 1.0;
    }
    let fade = layer.window_fade as f64;
    (distance as f64 / fade)
        .min((layer.window_length - distance) as f64 / fade)
        .min(1.0)
}

/// `(cycles · position mod L) / L`, exactly.
fn cycle_fraction(cycles: u64, position: u64, length: u64) -> f64 {
    ((u128::from(cycles) * u128::from(position)) % u128::from(length)) as f64 / length as f64
}

/// A motion's shape at a position, in [-1, 1], periodic in L.
fn shape_at(motion: &ShapeMotion, position: u64, length: u64) -> f64 {
    let angle = |multiple: u64, shift: f64| {
        libm::sin(
            TAU * (cycle_fraction(motion.cycles * multiple, position, length)
                + motion.phase
                + shift),
        )
    };
    match motion.shape {
        MotionShape::Sine => angle(1, 0.0),
        MotionShape::Smooth => 0.7 * angle(1, 0.0) + 0.3 * angle(2, 0.21),
        MotionShape::Pink => (angle(1, 0.0) + 0.5 * angle(2, 0.11) + 0.25 * angle(4, 0.3)) / 1.75,
        MotionShape::Jitter => {
            (angle(1, 0.0) + angle(3, 0.07) + angle(7, 0.35) + angle(13, 0.66)) / 4.0
        }
    }
}

/// The phase-modulation depth (cycles) that swings the pitch by the motion's
/// cents at its rate (phase modulation keeps the loop's phase exact).
fn pitch_cycles(motion: ShapeMotion, frequency: f64, length: u64) -> f64 {
    let swing = frequency * (libm::exp2(motion.depth / 1200.0) - 1.0);
    let rate = motion.cycles as f64 * SAMPLE_RATE_HZ / length as f64;
    (swing.min(0.5 * frequency)) / (TAU * rate)
}

/// The tonic shift (1/100 cents) at a loop position.
fn tonic_shift_at(onpu: &Onpu, position: u64) -> i64 {
    let shifts = &onpu.tonic_shifts;
    if shifts.is_empty() {
        return 0;
    }
    let length = onpu.cycle.length_samples;
    // The shift in force is the last one at or before the position (the last
    // of the loop, back to 0, before the first).
    let current = shifts.iter().rposition(|shift| shift.at <= position);
    let (index, since) = match current {
        Some(index) => (index, position - shifts[index].at),
        None => (
            shifts.len() - 1,
            position + length - shifts[shifts.len() - 1].at,
        ),
    };
    let to = i64::from(shifts[index].cents_x100);
    let from = i64::from(shifts[(index + shifts.len() - 1) % shifts.len()].cents_x100);
    let ramp = u64::from(shifts[index].ramp_samples);
    if since >= ramp || ramp == 0 {
        to
    } else {
        from + (to - from) * since as i64 / ramp as i64
    }
}

/// A note's frequency, folded by octaves into the voice's register and the
/// range it can play.
fn note_frequency(tonic_hz: f64, cents_x100: i64, voice: &PreparedVoice) -> f64 {
    let mut cents = cents_x100;
    if let Some([low, high]) = voice.register_cents {
        let (low, high) = (i64::from(low) * 100, i64::from(high) * 100);
        while cents < low {
            cents += 120_000;
        }
        while cents > high && cents - 120_000 >= low {
            cents -= 120_000;
        }
    }
    let mut frequency = tonic_hz * libm::exp2(cents as f64 / 120_000.0);
    let lowest = match voice.engine {
        Engine::Karplus { .. } => SAMPLE_RATE_HZ / (KARPLUS_LINE - 4) as f64,
        _ => 20.0,
    };
    while frequency < lowest {
        frequency *= 2.0;
    }
    while frequency > PARTIAL_CEILING_RATIO * SAMPLE_RATE_HZ {
        frequency /= 2.0;
    }
    frequency
}

/// Tie each note to the note of its layer that ends where it starts with the
/// same pitch and strength (over the seam too).
fn tie_notes(events: &mut [Scheduled], layers: &[PreparedLayer], length: u64) {
    // (layer, end position, index) of every note that may be followed.
    let mut ends: Vec<(u16, u64, usize)> = events
        .iter()
        .enumerate()
        .filter(|(_, event)| in_window(&layers[event.layer as usize], event.at, length))
        .map(|(index, event)| (event.layer, (event.at + event.dur) % length, index))
        .collect();
    ends.sort_unstable();
    for index in 0..events.len() {
        let next = events[index];
        if !in_window(&layers[next.layer as usize], next.at, length) {
            continue;
        }
        let first = ends.partition_point(|&(layer, end, _)| (layer, end) < (next.layer, next.at));
        events[index].tied_from = ends[first..]
            .iter()
            .take_while(|&&(layer, end, _)| (layer, end) == (next.layer, next.at))
            .map(|&(_, _, other)| other)
            .find(|&other| {
                let previous = events[other];
                (other != index || previous.dur == length)
                    && previous.frequency == next.frequency
                    && previous.velocity == next.velocity
            })
            .map(|other| other as u32);
    }
}
