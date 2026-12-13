//! The relations and the mirror (PLAN §6.5, S2d).
//!
//! An instruction `a` with a relation to `b` changes its figure by `b`'s.
//! Most relations work on one period of the figure (a [`Pattern`]), so the
//! layer stays periodic and the seam holds (PLAN §6.2); `rel.connected`
//! works on the windows and `rel.cutting` on the written notes, after the
//! windows are given. Where the PLAN leaves a choice, the gentler side is
//! taken (the author's S5 ruling): the copies sound softer than what they
//! copy, the pedal is soft and long, and every figure keeps S2b's ceiling.

use inku_onpu::Event;

use crate::rules::{MINIMUM_NOTE_SAMPLES, Note, Pattern, RuleContext, pattern_offset, wrap};

/// The relations that change `a`'s figure (one period at a time).
pub const PATTERN_RELATIONS: [&str; 8] = [
    "overlapping",
    "touching",
    "inside",
    "crossing",
    "along",
    "between",
    "resting_on",
    "not_touching",
];
/// `rel.overlapping`: the copy's detune (+10 cents, 1/100 cents).
pub const OVERLAP_DETUNE_CENTS_X100: i32 = 1000;
/// `rel.overlapping`: the copy's delay, a fraction of a beat (1/32).
pub const OVERLAP_DELAY_BEATS: f64 = 1.0 / 32.0;
/// `rel.along`: the degrees above `b` the parallel figure moves (a third:
/// the "3" of the PLAN counted as its "1・3・5 段" count degrees, the
/// softest parallel).
pub const ALONG_DEGREES: i32 = 2;
/// The strength of a copy against what it copies (`rel.overlapping`,
/// `rel.along`, `rel.mirror`): softer, so the second voice does not crowd.
pub const COPY_STRENGTH: f64 = 0.8;
/// `rel.resting_on`: the pedal's strength against `a`'s notes.
pub const PEDAL_STRENGTH: f64 = 0.6;
/// `rel.not_touching`: onsets this close (1/32 beat) count as touching,
/// and `a`'s moves 1/16 beat later.
pub const TOUCH_BEATS: f64 = 1.0 / 32.0;
pub const NOT_TOUCHING_SHIFT_BEATS: f64 = 1.0 / 16.0;
/// `rel.not_touching`: the fewest degrees between `a` and `b`.
pub const NOT_TOUCHING_DEGREES: i32 = 4;
/// `rel.connected`: the fewest bars `a` sounds after `b` leaves.
pub const CONNECTED_MINIMUM_BARS: u64 = 2;

/// The figure of an instruction a relation reads.
#[derive(Clone, Copy, Debug)]
pub struct Voice<'a> {
    pub index: u32,
    /// The instruction's centre degree (colour and thinness).
    pub center: i32,
    pub patterns: &'a [Pattern],
}

/// The degree of `voice`'s main figure (its first pattern) at loop position
/// `at`: the note sounding there (the latest to start), else the last to
/// start before it (round the period). `None` for a figure without notes.
#[must_use]
pub fn degree_at(context: &RuleContext, voice: &Voice, at: f64) -> Option<i32> {
    let pattern = voice.patterns.first()?;
    let period = pattern.period(context);
    let local = wrap(
        at - pattern_offset(context, Some(voice.index), pattern),
        period,
    );
    let start = |note: &Note| wrap(note.at, period);
    let sounding = pattern
        .notes
        .iter()
        .filter(|note| {
            let begin = start(note);
            let end = begin + note.dur;
            (begin <= local && local < end) || (end > period && local < end - period)
        })
        .max_by(|left, right| start(left).total_cmp(&start(right)));
    let before = || {
        pattern
            .notes
            .iter()
            .max_by(|left, right| {
                let key = |note: &Note| wrap(local - start(note), period);
                key(right).total_cmp(&key(left))
            })
            .map(|note| note.degree)
    };
    sounding.map(|note| note.degree).or_else(before)
}

fn degrees(voice: &Voice) -> Vec<i32> {
    voice
        .patterns
        .first()
        .map(|pattern| pattern.notes.iter().map(|note| note.degree).collect())
        .unwrap_or_default()
}

/// `b`'s figures written for `a`: the same notes at the same loop positions
/// (the offsets of free layers differ by instruction), in `a`'s voice,
/// `delay` samples later, each note changed by `change`.
fn copies(
    context: &RuleContext,
    a_index: u32,
    voice_id: &str,
    b: &Voice,
    rule: &str,
    delay: f64,
    change: impl Fn(&mut Note),
) -> Vec<Pattern> {
    b.patterns
        .iter()
        .map(|pattern| {
            let mut copy = pattern.clone();
            copy.rule = rule.into();
            copy.voice_id = voice_id.into();
            let period = copy.period(context);
            let shift = pattern_offset(context, Some(b.index), pattern)
                - pattern_offset(context, Some(a_index), &copy)
                + delay;
            for note in &mut copy.notes {
                note.at = wrap(note.at + shift, period);
                note.velocity_milli *= COPY_STRENGTH;
                note.mark = None;
                change(note);
            }
            copy
        })
        .collect()
}

/// Every onset of `voice`'s figures in the loop, sorted.
fn onsets(context: &RuleContext, voice: &Voice) -> Vec<f64> {
    let length = context.length as f64;
    let mut onsets: Vec<f64> = voice
        .patterns
        .iter()
        .flat_map(|pattern| {
            let period = pattern.period(context);
            let offset = pattern_offset(context, Some(voice.index), pattern);
            (0..pattern.cycles).flat_map(move |repeat| {
                pattern
                    .notes
                    .iter()
                    .map(move |note| wrap(offset + f64::from(repeat) * period + note.at, length))
            })
        })
        .collect();
    onsets.sort_by(f64::total_cmp);
    onsets
}

/// PLAN §6.5 S2d: `a`'s figures (`patterns`) changed by its relation `kind`
/// to `b`; `other` is the second voice of `rel.between` (the ground when
/// `None`). Returns whether the relation changed anything it can work on
/// (`false`: `a` or `b` has no figure, or the relation is not one of
/// [`PATTERN_RELATIONS`]).
pub fn relate(
    context: &RuleContext,
    kind: &str,
    a_index: u32,
    patterns: &mut Vec<Pattern>,
    b: &Voice,
    other: Option<&Voice>,
) -> bool {
    let Some(first) = patterns.first() else {
        return false;
    };
    if degrees(b).is_empty() {
        return false;
    }
    let n = context.degrees.max(1);
    let beat = context.beat_samples as f64;
    let voice_id = first.voice_id.clone();
    let a_voice = |patterns: &[Pattern]| -> Vec<(f64, f64)> {
        // Each pattern's offset and period.
        patterns
            .iter()
            .map(|pattern| {
                (
                    pattern_offset(context, Some(a_index), pattern),
                    pattern.period(context),
                )
            })
            .collect()
    };
    match kind {
        // A copy of b's figure, 10 cents up and 1/32 beat later.
        "overlapping" => {
            *patterns = copies(
                context,
                a_index,
                &voice_id,
                b,
                "rel.overlapping",
                OVERLAP_DELAY_BEATS * beat,
                |note| note.detune_cents_x100 += OVERLAP_DETUNE_CENTS_X100,
            );
        }
        // b's figure a third higher, in parallel.
        "along" => {
            *patterns = copies(context, a_index, &voice_id, b, "rel.along", 0.0, |note| {
                note.degree += ALONG_DEGREES;
            });
        }
        // Each note within a degree of b's note at the same time.
        "touching" => {
            let places = a_voice(patterns);
            for (pattern, (offset, _)) in patterns.iter_mut().zip(places) {
                for note in &mut pattern.notes {
                    if let Some(degree) = degree_at(context, b, offset + note.at) {
                        note.degree = note.degree.clamp(degree - 1, degree + 1);
                    }
                }
            }
        }
        // Inside b's range: moved by octaves to b's middle, then held in it.
        "inside" => {
            let notes = degrees(b);
            let low = *notes.iter().min().unwrap_or(&0);
            let high = *notes.iter().max().unwrap_or(&0);
            for pattern in patterns.iter_mut() {
                if pattern.notes.is_empty() {
                    continue;
                }
                let mean = pattern
                    .notes
                    .iter()
                    .map(|note| f64::from(note.degree))
                    .sum::<f64>()
                    / pattern.notes.len() as f64;
                let octaves = ((f64::from(low + high) / 2.0 - mean) / f64::from(n)).round() as i32;
                for note in &mut pattern.notes {
                    note.degree = (note.degree + octaves * n).clamp(low, high);
                }
            }
        }
        // Above b in the first half of the period, below it in the second,
        // moved by the fewest octaves.
        "crossing" => {
            let notes = degrees(b);
            let middle =
                notes.iter().map(|&degree| f64::from(degree)).sum::<f64>() / notes.len() as f64;
            for pattern in patterns.iter_mut() {
                let period = pattern.period(context);
                for note in &mut pattern.notes {
                    if wrap(note.at, period) < period / 2.0 {
                        while f64::from(note.degree) <= middle {
                            note.degree += n;
                        }
                    } else {
                        while f64::from(note.degree) >= middle {
                            note.degree -= n;
                        }
                    }
                }
            }
        }
        // Passing notes rising and falling between b and the other voice
        // (the ground's drone two octaves below the tonic without one).
        "between" => {
            let places = a_voice(patterns);
            for (pattern, (offset, _)) in patterns.iter_mut().zip(places) {
                let mut order: Vec<usize> = (0..pattern.notes.len()).collect();
                order.sort_by(|&left, &right| {
                    pattern.notes[left]
                        .at
                        .total_cmp(&pattern.notes[right].at)
                        .then(left.cmp(&right))
                });
                let last = order.len().saturating_sub(1);
                for (step, index) in order.into_iter().enumerate() {
                    let note = &mut pattern.notes[index];
                    let at = offset + note.at;
                    let upper = degree_at(context, b, at).unwrap_or(0);
                    let lower = other
                        .and_then(|other| degree_at(context, other, at))
                        .unwrap_or(-2 * n);
                    let (low, high) = (upper.min(lower), upper.max(lower));
                    let gap = high - low - 1;
                    note.degree = if gap >= 1 {
                        let rise = 2 * step.min(last - step);
                        let span = last.max(1);
                        low + 1 + ((gap - 1) as usize * rise + span / 2) as i32 / span as i32
                    } else {
                        low
                    };
                }
            }
        }
        // A pedal an octave below b's most frequent degree, held for 9/10 of
        // each of a's periods.
        "resting_on" => {
            let mut notes = degrees(b);
            notes.sort_unstable();
            let mut main = notes[0];
            let mut best = 0;
            for &degree in &notes {
                let count = notes.iter().filter(|&&other| other == degree).count();
                if count > best {
                    best = count;
                    main = degree;
                }
            }
            let strength = patterns
                .iter()
                .flat_map(|pattern| &pattern.notes)
                .map(|note| note.velocity_milli)
                .sum::<f64>()
                / patterns
                    .iter()
                    .map(|pattern| pattern.notes.len())
                    .sum::<usize>()
                    .max(1) as f64;
            let mut pedal = first.clone();
            pedal.rule = "rel.resting_on".into();
            let period = pedal.period(context);
            pedal.notes = vec![Note {
                at: 0.0,
                dur: (period * 9.0 / 10.0).floor(),
                degree: main - n,
                detune_cents_x100: 0,
                velocity_milli: strength * PEDAL_STRENGTH,
                mark: None,
            }];
            *patterns = vec![pedal];
        }
        // a's onsets off b's (1/16 beat later where they meet) and a's notes
        // at least four degrees from b's.
        "not_touching" => {
            let theirs = onsets(context, b);
            let length = context.length as f64;
            let touches = |at: f64| {
                theirs.iter().any(|&onset| {
                    let gap = (at - onset).abs();
                    gap.min(length - gap) <= TOUCH_BEATS * beat
                })
            };
            let places = a_voice(patterns);
            for (pattern, (offset, period)) in patterns.iter_mut().zip(places) {
                let cycles = pattern.cycles;
                for note in &mut pattern.notes {
                    let meets = (0..cycles).any(|repeat| {
                        touches(wrap(offset + f64::from(repeat) * period + note.at, length))
                    });
                    if meets {
                        note.at = wrap(note.at + NOT_TOUCHING_SHIFT_BEATS * beat, period);
                    }
                    if let Some(degree) = degree_at(context, b, offset + note.at)
                        && (note.degree - degree).abs() < NOT_TOUCHING_DEGREES
                    {
                        note.degree = if note.degree > degree {
                            degree + NOT_TOUCHING_DEGREES
                        } else {
                            degree - NOT_TOUCHING_DEGREES
                        };
                    }
                }
            }
        }
        _ => return false,
    }
    true
}

/// `rel.mirror`: the follower plays the target's figure upside down about
/// the target's centre degree (its contrary motion), in its own voice.
/// Returns `false` when either has no figure.
pub fn mirror(
    context: &RuleContext,
    follower_index: u32,
    patterns: &mut Vec<Pattern>,
    target: &Voice,
) -> bool {
    let Some(first) = patterns.first() else {
        return false;
    };
    if degrees(target).is_empty() {
        return false;
    }
    let voice_id = first.voice_id.clone();
    let axis = target.center;
    *patterns = copies(
        context,
        follower_index,
        &voice_id,
        target,
        "rel.mirror",
        0.0,
        |note| note.degree = 2 * axis - note.degree,
    );
    true
}

/// `rel.connected`: `a`'s window starts where `b`'s ends and lasts at least
/// [`CONNECTED_MINIMUM_BARS`], inside the seam margins (`first`..`last`,
/// bar heads). `None` when no such window fits.
#[must_use]
pub fn connect(a: [u64; 2], b: [u64; 2], bar_samples: u64, last: u64) -> Option<[u64; 2]> {
    let enter = b[1];
    let leave = a[1]
        .max(enter + CONNECTED_MINIMUM_BARS * bar_samples)
        .min(last);
    (leave >= enter + CONNECTED_MINIMUM_BARS * bar_samples).then_some([enter, leave])
}

/// `rel.cutting`: each of `b`'s notes ends at the first of `a`'s onsets
/// (sorted loop positions) it would sound through (a gate), at least
/// [`MINIMUM_NOTE_SAMPLES`] long. Returns the notes cut.
pub fn cut(events: &mut [Event], onsets: &[u64], length: u64) -> usize {
    let mut cut = 0;
    for event in events.iter_mut() {
        let end = event.at + event.dur;
        let next = onsets
            .iter()
            .map(|&onset| {
                if onset > event.at {
                    onset
                } else {
                    onset + length
                }
            })
            .filter(|&onset| onset < end)
            .min();
        if let Some(onset) = next {
            let dur = (onset - event.at).max(MINIMUM_NOTE_SAMPLES);
            if dur < event.dur {
                event.dur = dur;
                cut += 1;
            }
        }
    }
    cut
}
