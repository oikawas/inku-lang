//! The synthesizer's filters, reverb and output stages.
//!
//! Every stage computes in f32 with the four operators and `libm`, so the
//! same input gives the same bits on every host. Filter, reverb and delay
//! states below 1e-20 are set to 0: denormal numbers are slow on x86 and
//! wasm32, and the comparison and assignment are themselves exact.

use std::f64::consts::PI;

use crate::types::SAMPLE_RATE;

pub const SAMPLE_RATE_HZ: f64 = SAMPLE_RATE as f64;
/// States whose magnitude falls below this become 0.
pub const DENORMAL_FLOOR: f32 = 1e-20;

/// The state-variable filter's cutoff stays inside `[20 Hz, 0.42 · fs]`,
/// where it neither oscillates nor diverges at 44.1, 48 or 96 kHz.
pub const SVF_MIN_CUTOFF_HZ: f64 = 20.0;
pub const SVF_MAX_CUTOFF_RATIO: f64 = 0.42;

/// The DC blocker: a first-order high-pass at 20 Hz.
pub const DC_BLOCK_HZ: f64 = 20.0;
const DC_POLE: f32 = (1.0 - 2.0 * PI * DC_BLOCK_HZ / SAMPLE_RATE_HZ) as f32;

/// The soft limiter passes samples up to the threshold unchanged and bends
/// the rest below the ceiling (a tanh knee). A normal Onpu never reaches it:
/// the master gain comes from the loudness bound (`loudness.rs`).
pub const LIMIT_THRESHOLD: f32 = 0.88;
pub const LIMIT_CEILING: f32 = 0.96;

/// The FDN reverb's eight delay lines, in samples at 48 kHz (primes, 32–77 ms).
pub const FDN_LINES: [usize; 8] = [1559, 1871, 2161, 2473, 2797, 3089, 3371, 3709];
/// The upper bound of each line's feedback gain. The gains come from the
/// reverb time; with the Householder mix (orthogonal) and gains below 1 the
/// loop cannot grow.
pub const FDN_FEEDBACK_MAX: f32 = 0.95;
/// The longest reverb time: 60 dB down within 8 seconds.
pub const REVERB_TIME_MAX_S: f64 = 8.0;
const FDN_OUTPUT_GAIN: f32 = 0.25;
const FDN_HP_POLE: f32 = 0.9935;
const ER_CAPACITY: usize = 1600;
const ER_TAPS: [[usize; 4]; 2] = [[419, 683, 1031, 1381], [461, 743, 1103, 1459]];
const ER_TAP_GAIN: [f32; 4] = [0.22, -0.17, 0.13, -0.09];
const ER_GAIN: f32 = 0.35;
const FDN_DIFFUSE: [usize; 4] = [149, 317, 173, 353];
const DIFFUSE_G: f32 = 0.55;

#[inline]
#[must_use]
pub fn flush(value: f32) -> f32 {
    if value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

/// Coefficients of a topology-preserving state-variable filter (the trapezoid
/// form), band-pass output normalized to unity gain at the centre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SvfCoefficients {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl SvfCoefficients {
    /// `cutoff_hz` is clamped to `[20 Hz, 0.42 · fs]`; `q` to at least 0.1.
    #[must_use]
    pub fn new(cutoff_hz: f64, q: f64) -> Self {
        let cutoff = cutoff_hz.clamp(SVF_MIN_CUTOFF_HZ, SVF_MAX_CUTOFF_RATIO * SAMPLE_RATE_HZ);
        let g = libm::tan(PI * cutoff / SAMPLE_RATE_HZ);
        let k = 1.0 / q.max(0.1);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self {
            a1: a1 as f32,
            a2: a2 as f32,
            a3: a3 as f32,
            k: k as f32,
        }
    }

    /// The band `[low, high]` Hz as a centre and a Q.
    #[must_use]
    pub fn band(low_hz: f64, high_hz: f64) -> Self {
        let low = low_hz.max(SVF_MIN_CUTOFF_HZ);
        let high = high_hz.max(low + 1.0);
        let centre = libm::sqrt(low * high);
        Self::new(centre, (centre / (high - low)).clamp(0.1, 20.0))
    }

    /// `a1`, `a2`, `a3` and `k`, for a bank of filters.
    pub(crate) const fn parts(&self) -> [f32; 4] {
        [self.a1, self.a2, self.a3, self.k]
    }

    /// The sum of the absolute impulse response (8192 samples): no input in
    /// `[-1, 1]` drives the band-pass output past it.
    #[must_use]
    pub fn band_l1(&self) -> f64 {
        let mut filter = Svf::default();
        let mut sum = 0.0_f64;
        for n in 0..8192 {
            let input = if n == 0 { 1.0 } else { 0.0 };
            sum += f64::from(filter.band(self, input).abs());
        }
        // The response beyond 8192 samples is far below this margin.
        sum * 1.01
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// One sample through the band-pass, unity gain at the centre.
    #[inline]
    pub fn band(&mut self, c: &SvfCoefficients, input: f32) -> f32 {
        let (v1, _) = self.tick(c, input);
        c.k * v1
    }

    /// One sample through the low-pass (unity gain at 0 Hz).
    #[inline]
    pub fn low(&mut self, c: &SvfCoefficients, input: f32) -> f32 {
        self.tick(c, input).1
    }

    #[inline]
    fn tick(&mut self, c: &SvfCoefficients, input: f32) -> (f32, f32) {
        let v3 = input - self.ic2;
        let v1 = c.a1 * self.ic1 + c.a2 * v3;
        let v2 = self.ic2 + c.a2 * self.ic1 + c.a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        (v1, v2)
    }
}

/// Four independent band filters with their states laid out by operation,
/// so the compiler can evaluate the lanes together without reordering sums.
pub(crate) struct BandBank {
    a1: [f32; 4],
    a2: [f32; 4],
    a3: [f32; 4],
    k: [f32; 4],
    ic1: [f32; 4],
    ic2: [f32; 4],
}

impl BandBank {
    #[inline]
    pub(crate) fn new(coefficients: [SvfCoefficients; 4], states: [Svf; 4]) -> Self {
        Self {
            a1: coefficients.map(|c| c.a1),
            a2: coefficients.map(|c| c.a2),
            a3: coefficients.map(|c| c.a3),
            k: coefficients.map(|c| c.k),
            ic1: states.map(|s| s.ic1),
            ic2: states.map(|s| s.ic2),
        }
    }

    #[inline]
    pub(crate) fn band(&mut self, input: [f32; 4]) -> [f32; 4] {
        let v3: [f32; 4] = std::array::from_fn(|i| input[i] - self.ic2[i]);
        let v1: [f32; 4] = std::array::from_fn(|i| self.a1[i] * self.ic1[i] + self.a2[i] * v3[i]);
        let v2: [f32; 4] =
            std::array::from_fn(|i| self.ic2[i] + self.a2[i] * self.ic1[i] + self.a3[i] * v3[i]);
        self.ic1 = std::array::from_fn(|i| flush(2.0 * v1[i] - self.ic1[i]));
        self.ic2 = std::array::from_fn(|i| flush(2.0 * v2[i] - self.ic2[i]));
        std::array::from_fn(|i| self.k[i] * v1[i])
    }

    #[inline]
    pub(crate) fn states(&self) -> [Svf; 4] {
        std::array::from_fn(|i| Svf {
            ic1: self.ic1[i],
            ic2: self.ic2[i],
        })
    }
}

/// The colour of a noise: pink falls 3 dB an octave, brown 6 dB (white
/// noise is not offered: it tires the ear, S5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseColor {
    Pink,
    Brown,
}

/// White noise → pink (three one-pole filters summed, the common
/// economy filter) or brown (a leaky integrator, corner about 38 Hz).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColorFilter {
    b: [f32; 3],
}

impl ColorFilter {
    #[inline]
    pub fn tick(&mut self, color: NoiseColor, white: f32) -> f32 {
        match color {
            NoiseColor::Pink => {
                self.b[0] = flush(0.997_65 * self.b[0] + white * 0.099_046);
                self.b[1] = flush(0.963 * self.b[1] + white * 0.296_516_4);
                self.b[2] = flush(0.57 * self.b[2] + white * 1.052_691_3);
                (self.b[0] + self.b[1] + self.b[2] + white * 0.1848) * 0.25
            }
            NoiseColor::Brown => {
                self.b[0] = flush(0.995 * self.b[0] + white * 0.1);
                self.b[0]
            }
        }
    }
}

/// `sin(2π·x)` for `x` in cycles, from the four operators only (no libm, so
/// it is cheap enough to call every sample and the same bits on every
/// host): the argument is folded into a quarter turn and a degree-9 Taylor
/// polynomial gives the sine within 4e-6.
#[inline]
#[must_use]
pub fn sin_cycles(x: f32) -> f32 {
    let mut r = x - (x + 0.5).floor();
    if r > 0.25 {
        r = 0.5 - r;
    } else if r < -0.25 {
        r = -0.5 - r;
    }
    let t = r * std::f32::consts::TAU;
    let t2 = t * t;
    t * (1.0
        + t2 * (-1.0 / 6.0 + t2 * (1.0 / 120.0 + t2 * (-1.0 / 5040.0 + t2 * (1.0 / 362_880.0)))))
}

/// The master low-pass that rounds the highs. At a 48 kHz sample rate the
/// critically damped response (Q 0.5) reaches −3 dB at about 9.7 kHz.
/// The discrete impulse response has a small negative tail at this cutoff.
pub const MASTER_LOWPASS_HZ: f64 = 13_000.0;
pub const MASTER_LOWPASS_Q: f64 = 0.5;
/// A presence dip on the output: −6.9 dB at 3.8 kHz (Q 0.9), where the ear
/// is most sensitive, so the highs above it can open without the 3–6 kHz
/// band that tired the ear in S5 growing.
pub const PRESENCE_DIP_HZ: f64 = 3800.0;
pub const PRESENCE_DIP_Q: f64 = 0.9;
pub const PRESENCE_DIP_CUT: f32 = 0.55;

/// A tape delay: two lines in ping-pong (the left line feeds the right and
/// back), a one-pole low-pass in the feedback, the read point wobbling
/// slowly (its offset is given per sample by the caller from the loop
/// position). The lines hold the longest delay and wobble.
#[derive(Clone, Debug)]
pub struct TapeDelayLine {
    lines: [Vec<f32>; 2],
    write: usize,
    feedback: f32,
    lowpass_coefficient: f32,
    lowpass: [f32; 2],
}

impl TapeDelayLine {
    #[must_use]
    pub fn new(capacity: usize, feedback: f32, lowpass_coefficient: f32) -> Self {
        Self {
            lines: [vec![0.0; capacity], vec![0.0; capacity]],
            write: 0,
            feedback,
            lowpass_coefficient: lowpass_coefficient.clamp(0.01, 1.0),
            lowpass: [0.0; 2],
        }
    }

    /// Forget every echo.
    pub fn clear(&mut self) {
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.lowpass = [0.0; 2];
    }

    /// One sample in (mono), the two echoes out; `delay` in samples
    /// (fractional, at least 2, below the capacity).
    #[inline]
    pub fn tick(&mut self, input: f32, delay: f32) -> (f32, f32) {
        let capacity = self.lines[0].len();
        let whole = delay.floor();
        let fraction = delay - whole;
        let read = (self.write + 2 * capacity - whole as usize) % capacity;
        let before = (read + capacity - 1) % capacity;
        let out: [f32; 2] = std::array::from_fn(|line| {
            let samples = &self.lines[line];
            samples[read] + fraction * (samples[before] - samples[read])
        });
        for (state, echo) in self.lowpass.iter_mut().zip(out) {
            *state = flush(*state + self.lowpass_coefficient * (echo - *state));
        }
        // Ping-pong: the input enters the left line; each line is fed by the other.
        self.lines[0][self.write] = flush(input + self.feedback * self.lowpass[1]);
        self.lines[1][self.write] = flush(self.feedback * self.lowpass[0]);
        self.write = (self.write + 1) % capacity;
        (out[0], out[1])
    }
}

/// The first-order 20 Hz high-pass on the output.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DcBlocker {
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = flush(x - self.x1 + DC_POLE * self.y1);
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// The soft limiter; the flag tells whether the sample was bent.
#[inline]
#[must_use]
pub fn soft_limit(x: f32) -> (f32, bool) {
    let magnitude = x.abs();
    if magnitude <= LIMIT_THRESHOLD {
        return (x, false);
    }
    let knee = LIMIT_CEILING - LIMIT_THRESHOLD;
    let bent = LIMIT_THRESHOLD + knee * libm::tanhf((magnitude - LIMIT_THRESHOLD) / knee);
    (if x < 0.0 { -bent } else { bent }, true)
}

/// The reverb time (60 dB down) from the ground's absorbency: a more
/// absorbent ground is a drier room (S6d: a second longer, 2.6 s on paper;
/// the author found the instruments hard, short of reverb; S6e: back to
/// 2.0 s, the author found everything sounding too much and the theme blurred).
#[must_use]
pub fn reverb_time_s(absorb_milli: u32) -> f64 {
    (3.6 - 1.6 * f64::from(absorb_milli) / 1000.0).clamp(1.4, REVERB_TIME_MAX_S)
}

/// A feedback delay network: eight delay lines mixed by a Householder matrix,
/// a one-pole low-pass in each line's feedback (the ground's damping).
#[derive(Clone, Debug)]
pub struct Fdn {
    buffer: Vec<f32>,
    starts: [usize; 8],
    index: [usize; 8],
    gain: [f32; 8],
    lowpass: [f32; 8],
    lowpass_coefficient: f32,
    hp_x: [f32; 2],
    hp_y: [f32; 2],
    er_lines: [Vec<f32>; 2],
    er_write: usize,
    ap_lines: [Vec<f32>; 4],
    ap_write: [usize; 4],
}

impl Fdn {
    /// `lowpass_milli` is the one-pole coefficient × 1000 (≈ 2 kHz at 270).
    #[must_use]
    pub fn new(reverb_time_s: f64, lowpass_milli: u16) -> Self {
        let mut starts = [0_usize; 8];
        let mut total = 0;
        for (start, length) in starts.iter_mut().zip(FDN_LINES) {
            *start = total;
            total += length;
        }
        let time = reverb_time_s.clamp(0.1, REVERB_TIME_MAX_S);
        let gain = FDN_LINES.map(|length| {
            let gain = libm::exp(-3.0 * libm::log(10.0) * length as f64 / (SAMPLE_RATE_HZ * time));
            (gain as f32).min(FDN_FEEDBACK_MAX)
        });
        Self {
            buffer: vec![0.0; total],
            starts,
            index: [0; 8],
            gain,
            lowpass: [0.0; 8],
            lowpass_coefficient: (f32::from(lowpass_milli) / 1000.0).clamp(0.01, 1.0),
            hp_x: [0.0; 2],
            hp_y: [0.0; 2],
            er_lines: std::array::from_fn(|_| vec![0.0; ER_CAPACITY]),
            er_write: 0,
            ap_lines: FDN_DIFFUSE.map(|length| vec![0.0; length]),
            ap_write: [0; 4],
        }
    }

    /// The feedback gains (for the tests of the upper bound).
    #[must_use]
    pub fn feedback_gains(&self) -> [f32; 8] {
        self.gain
    }

    /// Forget everything that rings.
    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.lowpass = [0.0; 8];
        self.hp_x = [0.0; 2];
        self.hp_y = [0.0; 2];
        for line in self.er_lines.iter_mut().chain(&mut self.ap_lines) {
            line.fill(0.0);
        }
    }

    #[inline]
    pub fn tick(&mut self, left: f32, right: f32) -> (f32, f32) {
        // The high-pass belongs to the send, not the feedback: low frequencies
        // enter more quietly but retain the room's original decay time.
        let mut input = [left, right];
        for (channel, sample) in input.iter_mut().enumerate() {
            let original = *sample;
            *sample = flush(
                0.5 * (1.0 + FDN_HP_POLE) * (original - self.hp_x[channel])
                    + FDN_HP_POLE * self.hp_y[channel],
            );
            self.hp_x[channel] = original;
            self.hp_y[channel] = *sample;
        }
        let mut early = [0.0; 2];
        for channel in 0..2 {
            self.er_lines[channel][self.er_write] = input[channel];
            for (delay, gain) in ER_TAPS[channel].iter().zip(ER_TAP_GAIN) {
                let read = (self.er_write + ER_CAPACITY - delay) % ER_CAPACITY;
                early[channel] += self.er_lines[channel][read] * gain;
            }
        }
        self.er_write += 1;
        if self.er_write == ER_CAPACITY {
            self.er_write = 0;
        }
        for (channel, sample) in input.iter_mut().enumerate() {
            for (line, &length) in FDN_DIFFUSE.iter().enumerate().skip(2 * channel).take(2) {
                let index = self.ap_write[line];
                let delayed = self.ap_lines[line][index];
                let output = -DIFFUSE_G * *sample + delayed;
                self.ap_lines[line][index] = flush(*sample + DIFFUSE_G * output);
                self.ap_write[line] += 1;
                if self.ap_write[line] == length {
                    self.ap_write[line] = 0;
                }
                *sample = output;
            }
        }
        let out: [f32; 8] =
            std::array::from_fn(|line| self.buffer[self.starts[line] + self.index[line]]);
        let sum = out[0] + out[1] + out[2] + out[3] + out[4] + out[5] + out[6] + out[7];
        let householder = sum * 0.25;
        for line in 0..8 {
            let feedback = (out[line] - householder) * self.gain[line];
            let state = &mut self.lowpass[line];
            *state = flush(*state + self.lowpass_coefficient * (feedback - *state));
            self.buffer[self.starts[line] + self.index[line]] = flush(*state + input[line % 2]);
            self.index[line] += 1;
            if self.index[line] == FDN_LINES[line] {
                self.index[line] = 0;
            }
        }
        (
            (out[0] + out[2] + out[4] + out[6]) * FDN_OUTPUT_GAIN
                + ER_GAIN * (early[0] + 0.30 * early[1]),
            (out[1] + out[3] + out[5] + out[7]) * FDN_OUTPUT_GAIN
                + ER_GAIN * (early[1] + 0.30 * early[0]),
        )
    }
}

/// The choir's hall: the time it takes to fall 60 dB, its feedback's low-pass
/// coefficient × 1000, and the pause before it answers (samples), which keeps
/// the words ahead of it.
pub const HALL_TIME_S: f64 = 4.4;
const HALL_LOWPASS_MILLI: u16 = 420;
const HALL_PREDELAY: usize = 1920;
/// How far the hall draws back while the choir sings (it blooms when a phrase
/// ends), and how fast it hears the choir begin and stop (one-pole, a sample).
const HALL_DUCK: f32 = 0.82;
const HALL_LEVEL: f32 = 0.05;
const HALL_HEAR: [f32; 2] = [1.0 / 1200.0, 1.0 / 12_000.0];
/// The doubling: each side's taps (samples), how far each strays (samples) and
/// how fast (Hz, rounded to whole turns of the loop).
const CROWD_TAPS: [[f64; 3]; 2] = [[823.0, 1489.0, 2141.0], [1097.0, 1693.0, 2459.0]];
const CROWD_STRAY: f64 = 62.0;
const CROWD_HZ: [[f64; 3]; 2] = [[0.41, 0.57, 0.33], [0.49, 0.37, 0.61]];
const CROWD_GAIN: f32 = 0.577;
const CHOIR_LINE: usize = 4096;
const CROWD_STEP: usize = 32;

/// One of the doubling's delays: where it lies (samples), its turns a loop and
/// where they begin, the delay now and its step a sample.
#[derive(Clone, Copy, Debug)]
struct CrowdTap {
    base: f64,
    turns: f64,
    phase: f64,
    delay: f32,
    step: f32,
}

/// What stands around a leading choir: more singers (delayed copies that stray
/// in pitch, each by itself) and a hall of its own, longer than the ground's.
#[derive(Clone, Debug)]
pub struct Choir {
    hall: Fdn,
    lines: [Vec<f32>; 2],
    before: [Vec<f32>; 2],
    write: usize,
    taps: [[CrowdTap; 3]; 2],
    until: usize,
    /// The power sent to the hall and coming back, smoothed.
    sung: f32,
    ringing: f32,
    /// The share of the loop between two reckonings of the delays.
    step: f64,
}

impl Choir {
    #[must_use]
    pub fn new(length: u64) -> Self {
        let seconds = length as f64 / SAMPLE_RATE_HZ;
        Self {
            hall: Fdn::new(HALL_TIME_S, HALL_LOWPASS_MILLI),
            lines: std::array::from_fn(|_| vec![0.0; CHOIR_LINE]),
            before: std::array::from_fn(|_| vec![0.0; HALL_PREDELAY]),
            write: 0,
            taps: [0, 1].map(|side: usize| {
                [0, 1, 2].map(|tap: usize| CrowdTap {
                    base: CROWD_TAPS[side][tap],
                    turns: libm::round(CROWD_HZ[side][tap] * seconds).max(1.0),
                    phase: (3 * side + tap) as f64 / 6.0,
                    delay: 0.0,
                    step: 0.0,
                })
            }),
            until: 0,
            sung: 0.0,
            ringing: 0.0,
            step: CROWD_STEP as f64 / length.max(1) as f64,
        }
    }

    /// Forget everything that rings, and stand where `tick` stands after
    /// `frames` samples, the next one at `place` of the loop.
    pub fn restart(&mut self, frames: u64, place: f64) {
        self.hall.clear();
        for line in self.lines.iter_mut().chain(&mut self.before) {
            line.fill(0.0);
        }
        self.sung = 0.0;
        self.ringing = 0.0;
        // The delays are reckoned every CROWD_STEP samples from the first.
        self.until = 0;
        let into = (frames % CROWD_STEP as u64) as usize;
        if into > 0 {
            self.stray(place - self.step * into as f64 / CROWD_STEP as f64);
            self.until -= into;
            for tap in self.taps.iter_mut().flatten() {
                for _ in 0..into {
                    tap.delay += tap.step;
                }
            }
        }
    }

    /// Reckon the delays of the next [`CROWD_STEP`] samples, from `place` on.
    #[inline]
    fn stray(&mut self, place: f64) {
        self.until = CROWD_STEP;
        let (next, tau) = (place + self.step, core::f64::consts::TAU);
        for tap in self.taps.iter_mut().flatten() {
            let at = |place: f64| {
                let turn = place * tap.turns + tap.phase;
                tap.base + CROWD_STRAY * libm::sin(tau * (turn - libm::floor(turn)))
            };
            let (from, to) = (at(place), at(next));
            tap.delay = from as f32;
            tap.step = ((to - from) / CROWD_STEP as f64) as f32;
        }
    }

    /// One sample of what the hall and the crowd are sent (left, right) at a
    /// place of the loop (0 to 1): both channels of what comes back.
    #[inline]
    pub fn tick(&mut self, hall: [f32; 2], crowd: [f32; 2], place: f64) -> [f32; 2] {
        if self.until == 0 {
            self.stray(place);
        }
        self.until -= 1;
        let write = self.write % CHOIR_LINE;
        for (line, sent) in self.lines.iter_mut().zip(crowd) {
            line[write] = sent;
        }
        let lines = &self.lines;
        let mut side = 0;
        let around = self.taps.each_mut().map(|taps| {
            let mut sum = 0.0;
            for (index, tap) in taps.iter_mut().enumerate() {
                // The middle tap hears the other side.
                let line = &lines[if index == 1 { 1 - side } else { side }];
                let whole = tap.delay as usize;
                let fraction = tap.delay - whole as f32;
                tap.delay += tap.step;
                let read = (write + CHOIR_LINE - whole) % CHOIR_LINE;
                let further = (read + CHOIR_LINE - 1) % CHOIR_LINE;
                sum += line[read] + fraction * (line[further] - line[read]);
            }
            side += 1;
            CROWD_GAIN * sum
        });
        let slot = self.write % HALL_PREDELAY;
        let late = [0, 1].map(|side| std::mem::replace(&mut self.before[side][slot], hall[side]));
        self.write = (self.write + 1) % (CHOIR_LINE * HALL_PREDELAY);
        let (left, right) = self.hall.tick(late[0], late[1]);
        let sung = hall[0] * hall[0] + hall[1] * hall[1];
        let hear = HALL_HEAR[usize::from(sung < self.sung)];
        self.sung = flush(self.sung + hear * (sung - self.sung));
        let ringing = left * left + right * right;
        self.ringing = flush(self.ringing + HALL_HEAR[1] * (ringing - self.ringing));
        let share = self.sung / (self.sung + HALL_LEVEL * self.ringing + 1e-12);
        let gain = 1.0 - HALL_DUCK * share;
        [around[0] + gain * left, around[1] + gain * right]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_reflections_cross_channels_before_the_first_fdn_delay() {
        let mut fdn = Fdn::new(2.0, 270);
        let mut left_energy = 0.0_f64;
        let mut right_energy = 0.0_f64;
        for i in 0..FDN_LINES[0] {
            let (left, right) = fdn.tick(if i == 0 { 1.0 } else { 0.0 }, 0.0);
            left_energy += f64::from(left) * f64::from(left);
            right_energy += f64::from(right) * f64::from(right);
        }
        assert!(left_energy > 0.0 && right_energy > 0.0);
        assert!((right_energy / left_energy - 0.09).abs() < 1e-5);
    }

    #[test]
    fn the_safety_stages_hold_their_limits() {
        // The SVF never takes a cutoff above 0.42 fs.
        assert_eq!(
            SvfCoefficients::new(30_000.0, 0.7),
            SvfCoefficients::new(SVF_MAX_CUTOFF_RATIO * SAMPLE_RATE_HZ, 0.7)
        );
        assert_eq!(
            SvfCoefficients::new(1.0, 0.7),
            SvfCoefficients::new(SVF_MIN_CUTOFF_HZ, 0.7)
        );
        // The FDN's gains stay below the cap even for the longest time.
        let fdn = Fdn::new(1000.0, 300);
        assert!(
            fdn.feedback_gains()
                .iter()
                .all(|gain| *gain <= FDN_FEEDBACK_MAX)
        );
        // The DC blocker removes a constant.
        let mut blocker = DcBlocker::default();
        let mut last = 1.0;
        for _ in 0..48_000 {
            last = blocker.tick(1.0);
        }
        assert!(last.abs() < 1e-6);
        // The limiter passes the threshold and bends below the ceiling.
        assert_eq!(soft_limit(0.5), (0.5, false));
        let (bent, limited) = soft_limit(10.0);
        assert!(limited && bent <= LIMIT_CEILING && bent > LIMIT_THRESHOLD);
    }
}
