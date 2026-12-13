//! The harmony side (S6c; `HARMONY-STUDY.md` route H3, the author's ruling of
//! 2026-12-12): each work takes a strength toward harmony from its material
//! (brightness, chroma, density and sharpness, 0 to 1000). A work at the
//! mapping's `harmony.side_milli` or more chooses a major, minor or other
//! chord-bearing scale, moves its tonic to the nearest equal-tempered pitch,
//! lays its layers over a short progression of soft chords and switches its
//! key instead of gliding. A weaker work keeps its modes and their
//! dissonance.

use std::collections::{BTreeMap, BTreeSet};

use inku_onpu::{Event, Layer, LayerRole, MAX_EVENTS};
use inku_score::math::DetFloat;

use crate::digest::pick;
use crate::material::OnpuMaterial;
use crate::rules::RuleContext;
use crate::select::pick_weighted;
use crate::tables::{HarmonyTable, HarmonyTerm, ScaleEntry};
use crate::techniques::build::{LOW_STRINGS_VOICE, STRINGS_VOICE};

/// The strength toward harmony and its four values, each 0 to 1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strength {
    pub milli: u32,
    pub brightness: u32,
    pub chroma: u32,
    pub density: u32,
    pub sharpness: u32,
}

/// The closest a cut at a chord change may come to another onset of its
/// layer (0.25 s; the techniques keep their onsets so far apart).
pub const MINIMUM_ONSET_GAP: u64 = 12_000;

/// How fully a harmony-side work's notes are pulled to its chords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The middle (from `side_milli`): notes on a bar's strong beats or a
    /// chord's head and notes of a beat or longer.
    Strong,
    /// A strong work (from `full_milli`): half-beat notes too.
    Full,
}

fn weighted_mean(pairs: impl Iterator<Item = (u64, u64)>) -> u64 {
    let (sum, total) = pairs.fold((0_u64, 0_u64), |(sum, total), (weight, value)| {
        (sum + weight * value, total + weight)
    });
    sum.checked_div(total).unwrap_or(0)
}

/// The strength toward harmony of a material, 0 to 1000, in whole numbers
/// but for the density's logarithm:
///
/// ```text
/// brightness = share·background·ground + (1 − share)·marks' lightness
/// chroma     = min(marks' chroma / full, 1)
/// density    = min(log2(marks) / full, 1)
/// sharpness  = mean over the instructions of share·tool + (1 − share)·shape
/// strength   = clamp(500 + Σ weight·(value − center) / 1000, 0, 1000)
/// ```
///
/// The marks' lightness and chroma are weighted by each mark's area.
#[must_use]
pub fn strength(material: &OnpuMaterial, table: &HarmonyTable) -> Strength {
    let marks: Vec<_> = material
        .instructions
        .iter()
        .flat_map(|instruction| &instruction.marks)
        .collect();
    let area = |size: u16| {
        let size = u64::from(size.max(1));
        size * size
    };
    let background = u64::from(
        table
            .background_lightness_milli
            .get(&material.background)
            .copied()
            .unwrap_or(500),
    );
    let ground = u64::from(
        table
            .ground_lightness_milli
            .get(&material.ground)
            .copied()
            .unwrap_or(1000),
    );
    let lightness = weighted_mean(
        marks
            .iter()
            .map(|mark| (area(mark.size_q), u64::from(mark.lightness_milli))),
    );
    let share = u64::from(table.background_share_milli.min(1000));
    let brightness =
        ((share * background * ground / 1000 + (1000 - share) * lightness) / 1000).min(1000);
    let chroma = weighted_mean(
        marks
            .iter()
            .map(|mark| (area(mark.size_q), u64::from(mark.chroma_milli))),
    );
    let chroma = (chroma * 1000 / u64::from(table.chroma_full_milli.max(1))).min(1000);
    let density = if marks.len() > 1 {
        let log2 = (marks.len() as f64).dln() / std::f64::consts::LN_2;
        ((log2 * 1_000_000.0 / f64::from(table.density_full_log2_milli.max(1))).round() as u64)
            .min(1000)
    } else {
        0
    };
    let tool_share = u64::from(table.tool_share_milli.min(1000));
    let drawn: Vec<u64> = material
        .instructions
        .iter()
        .filter(|instruction| !instruction.marks.is_empty())
        .map(|instruction| {
            let tool = u64::from(
                table
                    .tool_sharpness_milli
                    .get(&instruction.weight)
                    .copied()
                    .unwrap_or(500),
            );
            let shape = u64::from(
                table
                    .primitive_sharpness_milli
                    .get(&instruction.primitive)
                    .copied()
                    .unwrap_or(500),
            );
            (tool_share * tool + (1000 - tool_share) * shape) / 1000
        })
        .collect();
    let sharpness = if drawn.is_empty() {
        500
    } else {
        drawn.iter().sum::<u64>() / drawn.len() as u64
    };
    let term = |term: &HarmonyTerm, value: u64| -> i64 {
        i64::from(term.weight_milli) * (value as i64 - i64::from(term.center_milli))
    };
    let terms = &table.terms;
    let sum = term(&terms.brightness, brightness)
        + term(&terms.chroma, chroma)
        + term(&terms.density, density)
        + term(&terms.sharpness, sharpness);
    Strength {
        milli: (500 + sum.div_euclid(1000)).clamp(0, 1000) as u32,
        brightness: brightness as u32,
        chroma: chroma as u32,
        density: density as u32,
        sharpness: sharpness as u32,
    }
}

/// The side a strength puts a work on: `None` for the modes side.
#[must_use]
pub fn scope(strength: u32, table: &HarmonyTable) -> Option<Scope> {
    if strength >= table.full_milli {
        Some(Scope::Full)
    } else if strength >= table.side_milli {
        Some(Scope::Strong)
    } else {
        None
    }
}

/// One chord shared by every slot that plays it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub root: i32,
    pub color: String,
    pub tones: Vec<i32>,
    triad: [i32; 3],
}

/// A chord over a half-open range of bars in the loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordSlot {
    pub from_bar: u64,
    pub to_bar: u64,
    pub chord: usize,
    pub turn_start: bool,
}

/// The two chord progressions and their A–B–A schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progression {
    chords: Vec<Chord>,
    a_len: usize,
    pub slots: Vec<ChordSlot>,
    pub section_b: [u64; 2],
    pub rotated_b: bool,
    /// Bars a chord lasts.
    pub chord_bars: u64,
}

impl Progression {
    #[must_use]
    pub fn span(&self, context: &RuleContext) -> u64 {
        (self.chord_bars * context.bar_samples()).max(1)
    }

    #[must_use]
    pub fn a(&self) -> &[Chord] {
        &self.chords[..self.a_len]
    }

    #[must_use]
    pub fn b(&self) -> &[Chord] {
        &self.chords[self.a_len..]
    }

    fn slot_at(&self, context: &RuleContext, at: u64) -> &ChordSlot {
        let bar = (at % context.length) / context.bar_samples();
        let index = self.slots.partition_point(|slot| slot.to_bar <= bar);
        &self.slots[index]
    }

    /// The chord sounding at a loop position (unwrapped positions wrap).
    #[must_use]
    pub fn chord_at(&self, context: &RuleContext, at: u64) -> &Chord {
        &self.chords[self.slot_at(context, at).chord]
    }

    /// The most occupied chord slot, breaking ties toward the first one.
    fn chord_for_note(&self, context: &RuleContext, at: u64, end: u64) -> &Chord {
        let mut start = at;
        let mut best = self.slot_at(context, at);
        let mut overlap = 0;
        while start < end {
            let slot = self.slot_at(context, start);
            let stop =
                (start - start % context.length + slot.to_bar * context.bar_samples()).min(end);
            if stop - start > overlap {
                best = slot;
                overlap = stop - start;
            }
            start = stop;
        }
        &self.chords[best.chord]
    }

    /// The next chord boundary after `at` (the loop's start counts as one).
    #[must_use]
    pub fn next_boundary(&self, context: &RuleContext, at: u64) -> u64 {
        let base = at - at % context.length;
        base + self.slot_at(context, at).to_bar * context.bar_samples()
    }
}

/// Whether a chord of `steps` above `root` is soft: no two of its tones a
/// tritone apart (560 to 640 cents), none a semitone apart (under 150
/// cents, folded into the octave) but the root and its seventh, and no
/// major seventh over a minor third (the minor-major seventh chord).
#[must_use]
pub fn soft_chord(context: &RuleContext, root: i32, steps: &[i32]) -> bool {
    let cents: Vec<i64> = steps
        .iter()
        .map(|step| context.cents_x100(root + step))
        .collect();
    let above = |step: i32| context.cents_x100(root + step) - context.cents_x100(root);
    if steps.contains(&6) && steps.contains(&2) && above(6) >= 105_000 && above(2) < 35_000 {
        return false;
    }
    for i in 0..cents.len() {
        for j in i + 1..cents.len() {
            let interval = (cents[j] - cents[i]).rem_euclid(120_000);
            let folded = interval.min(120_000 - interval);
            if 56_000 < folded && folded < 64_000 {
                return false;
            }
            let seventh = steps[i] == 0 && steps[j] == 6;
            if folded < 15_000 && !seventh {
                return false;
            }
        }
    }
    true
}

/// Whether the triad on `root` is a major or minor triad: a third of 280 to
/// 420 cents and a fifth of 690 to 714 (a just or tempered fifth, not the
/// wolf of some just scales).
#[must_use]
pub fn plain_triad(context: &RuleContext, root: i32) -> bool {
    let base = context.cents_x100(root);
    let third = context.cents_x100(root + 2) - base;
    let fifth = context.cents_x100(root + 4) - base;
    (28_000..=42_000).contains(&third) && (69_000..=71_400).contains(&fifth)
}

/// The work's progression: one of its scale class's progressions whose
/// chords are all plain triads in the scale, by the seed; each chord about
/// `chord_seconds_milli` long (whole bars, 1 to 4) and of a soft colour
/// drawn by the seed. `None` for a scale without
/// `chords` or a class without progressions.
#[must_use]
pub fn progression(
    context: &RuleContext,
    scale: &ScaleEntry,
    table: &HarmonyTable,
) -> Option<Progression> {
    let class = &scale.chords.as_ref()?.class;
    let list = table
        .progressions
        .get(class)
        .filter(|list| !list.is_empty())?;
    // The class's progressions whose every chord is a plain triad in this
    // scale (a just scale may have a wolf fifth on one degree).
    let plain: Vec<&Vec<i32>> = list
        .iter()
        .filter(|roots| roots.iter().all(|&root| plain_triad(context, root)))
        .collect();
    let list: Vec<&Vec<i32>> = if plain.is_empty() {
        list.iter().collect()
    } else {
        plain
    };
    let a = list[pick(0, context.seed, "onpu:harmony.progression", list.len())];
    if a.is_empty() {
        return None;
    }
    let alternatives: Vec<_> = list
        .iter()
        .copied()
        .filter(|roots| {
            roots != &a
                && !roots.is_empty()
                && roots.iter().all(|&root| {
                    plain_triad(context, root)
                        && table
                            .colors
                            .iter()
                            .any(|color| soft_chord(context, root, &color.steps))
                })
        })
        .collect();
    let rotated_b = alternatives.is_empty();
    let b = (!rotated_b).then(|| {
        alternatives[pick(
            0,
            context.seed,
            "onpu:harmony.progression.b",
            alternatives.len(),
        )]
    });
    let b_len = b.map_or(a.len(), Vec::len);
    let bar_seconds = context.bar_samples() as f64 / 48_000.0;
    let chord_bars = (f64::from(table.chord_seconds_milli) / 1000.0 / bar_seconds.max(1e-9))
        .round()
        .clamp(1.0, 4.0) as u64;
    let n = context.degrees.max(1);
    let mut chords = Vec::with_capacity(a.len() + b_len);
    for (index, &root) in a.iter().chain(b.into_iter().flatten()).enumerate() {
        let allowed: Vec<_> = table
            .colors
            .iter()
            .filter(|color| soft_chord(context, root, &color.steps))
            .collect();
        let color = if allowed.is_empty() {
            table.colors.first()?
        } else {
            let weights: Vec<u64> = allowed
                .iter()
                .map(|color| u64::from(color.weight))
                .collect();
            allowed[pick_weighted(index as i64, context.seed, "onpu:harmony.color", &weights)]
        };
        let mut classes: Vec<i32> = color
            .steps
            .iter()
            .map(|step| (root + step).rem_euclid(n))
            .collect();
        classes.sort_unstable();
        classes.dedup();
        chords.push(Chord {
            root,
            color: color.name.clone(),
            tones: classes,
            triad: std::array::from_fn(|index| root + color.steps[index]),
        });
    }
    if rotated_b {
        // Rotate the chosen chords, carrying their colors along with the roots.
        let mut rotated = chords.clone();
        rotated.rotate_left(1);
        chords.append(&mut rotated);
    }
    let section_b = [38, 72].map(|percent| {
        (context.bars * percent + 50 * chord_bars) / (100 * chord_bars) * chord_bars
    });
    let [b_start, b_end] = section_b;
    let mut slots = Vec::new();
    for (start, end, first, size) in [
        (0, b_start, 0, a.len()),
        (b_start, b_end, a.len(), b_len),
        (b_end, context.bars, 0, a.len()),
    ] {
        for (index, from_bar) in (start..end).step_by(chord_bars as usize).enumerate() {
            slots.push(ChordSlot {
                from_bar,
                to_bar: (from_bar + chord_bars).min(end),
                chord: first + index % size,
                turn_start: index.is_multiple_of(size),
            });
        }
    }
    Some(Progression {
        chords,
        a_len: a.len(),
        slots,
        section_b,
        rotated_b,
        chord_bars,
    })
}

/// The tone of `tones` (degree classes) nearest `degree` in pitch, within
/// three degrees; ties go down. `degree` itself when it is a tone.
#[must_use]
pub fn nearest_tone(context: &RuleContext, degree: i32, tones: &[i32]) -> i32 {
    let n = context.degrees.max(1);
    let here = context.cents_x100(degree);
    (-3..=3)
        .map(|step| degree + step)
        .filter(|candidate| tones.contains(&candidate.rem_euclid(n)))
        .min_by_key(|&candidate| ((context.cents_x100(candidate) - here).abs(), candidate))
        .unwrap_or(degree)
}

/// Whether `degree` lies a semitone (under 150 cents, in any octave) from a
/// tone of `tones` other than itself.
#[must_use]
pub fn clashes(context: &RuleContext, degree: i32, tones: &[i32]) -> bool {
    let n = context.degrees.max(1);
    if tones.contains(&degree.rem_euclid(n)) {
        return false;
    }
    let here = context.cents_x100(degree);
    tones.iter().any(|&tone| {
        let interval = (context.cents_x100(tone) - here).rem_euclid(120_000);
        interval.min(120_000 - interval) < 15_000
    })
}

/// What [`harmonize`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Harmonized {
    /// Notes moved to a chord tone (or found on one).
    pub snapped: usize,
    /// Held notes divided at the chord changes (pieces added).
    pub divided: usize,
    /// Layers whose voice took its whole-number-ratio twin.
    pub tuned: usize,
    /// Simultaneous unisons separated within one layer.
    pub unisons: usize,
}

/// The rules whose notes [`harmonize`] never divides at a chord change: a
/// divided braam struck its growl again in the middle of its note (S6d,
/// df08241b at 84 and 120 s). The ground and the procedural layers are not
/// laid over the chords at all.
pub const UNDIVIDED_RULES: [&str; 1] = ["tech.braam"];

/// The inversion and octave that minimize upper-voice travel above the bass.
pub(crate) fn voice_triad(
    context: &RuleContext,
    chord: [i32; 3],
    previous: [i32; 3],
    bass_max: i32,
) -> [i32; 3] {
    let octave = context.degrees.max(1);
    (0..3)
        .flat_map(|inversion| {
            let notes: [i32; 3] = std::array::from_fn(|voice| {
                let index = voice + inversion;
                chord[index % 3] + (index / 3) as i32 * octave
            });
            let mut distances: [i64; 3] = std::array::from_fn(|voice| {
                context.cents_x100(previous[voice]) - context.cents_x100(notes[voice])
            });
            distances.sort_unstable();
            // The median of the three pitch displacements minimizes their
            // sum of absolute distances. Try the adjacent whole octaves.
            let middle = distances[1].div_euclid(120_000) as i32;
            let floor = (bass_max - notes[0]).div_euclid(octave) + 1;
            [middle.max(floor), (middle + 1).max(floor)]
                .map(|shift| notes.map(|degree| degree + shift * octave))
        })
        .min_by_key(|voiced| {
            let movement: u64 = voiced
                .iter()
                .zip(previous)
                .map(|(&next, prev)| context.cents_x100(next).abs_diff(context.cents_x100(prev)))
                .sum();
            (movement, *voiced)
        })
        .unwrap_or(chord)
}

fn harmonizable(layer: &Layer) -> bool {
    // The ground, the shō's clusters, and the glides keep their own shapes.
    layer.origin.instruction_index.is_some()
        && layer.procedural.is_none()
        && !matches!(layer.role, LayerRole::Shepard | LayerRole::Rest)
        && !layer.events.is_empty()
        && layer.origin.rule != "motif.gliss"
        && !layer.voice_id.starts_with("noise.")
}

fn voice_and_separate(
    context: &RuleContext,
    progression: &Progression,
    layer: &mut Layer,
    bass_max: Option<i32>,
) -> (usize, bool) {
    let octave = context.degrees.max(1);
    let floor = bass_max.map_or(i32::from(i16::MIN), |bass| bass + 1);
    let mut previous = None;
    let mut changes = false;
    let mut unisons = 0;
    for group in layer.events.chunk_by_mut(|left, right| left.at == right.at) {
        if let (Some(bass), [first, second, third]) = (bass_max, &mut *group) {
            let chord = progression.chord_for_note(context, first.at, first.at + first.dur);
            let mut original = [first.degree, second.degree, third.degree].map(i32::from);
            original.sort_unstable();
            let voiced = voice_triad(context, chord.triad, previous.unwrap_or(original), bass);
            for (note, degree) in group.iter_mut().zip(voiced) {
                changes |= i32::from(note.degree) != degree;
                note.degree = degree as i16;
            }
            previous = Some(voiced);
            continue;
        }
        for note in &mut *group {
            let degree = i32::from(note.degree);
            if degree < floor {
                note.degree = (degree + (floor - degree + octave - 1) / octave * octave) as i16;
                changes = true;
            }
        }
        if group.len() < 2 || group.windows(2).all(|pair| pair[0].degree < pair[1].degree) {
            continue;
        }
        let mut occupied: BTreeSet<_> = group.iter().map(|note| i32::from(note.degree)).collect();
        let mut seen = BTreeSet::new();
        for note in group {
            let degree = i32::from(note.degree);
            if seen.insert(degree) {
                continue;
            }
            let chord = progression.chord_for_note(context, note.at, note.at + note.dur);
            let unavailable = &occupied;
            let nearest = chord
                .tones
                .iter()
                .flat_map(|&class| {
                    let center = context.nearest_of_class(degree, class);
                    [-octave, octave].into_iter().filter_map(move |step| {
                        let mut candidate = center;
                        if step > 0 && candidate < floor {
                            candidate += (floor - candidate + octave - 1) / octave * octave;
                        }
                        while (floor..=i32::from(i16::MAX)).contains(&candidate) {
                            if !unavailable.contains(&candidate) {
                                return Some(candidate);
                            }
                            candidate += step;
                        }
                        None
                    })
                })
                .min_by_key(|&candidate| {
                    (
                        context
                            .cents_x100(candidate)
                            .abs_diff(context.cents_x100(degree)),
                        candidate,
                    )
                });
            if let Some(nearest) = nearest {
                note.degree = nearest as i16;
                occupied.insert(nearest);
                changes = true;
                unisons += 1;
            }
        }
    }
    (unisons, changes)
}

/// Lays the layers over the progression (S6c). The ground, the procedural
/// layers (Shepard, grains, noise), rests and glides (`motif.gliss`) keep
/// their notes. Of the others:
/// - a note across a chord change that is a chord long or more, or any such
///   note of a held part (`Texture`, `Vocal`), is divided at the changes
///   (each piece at least a beat, each cut at least [`MINIMUM_ONSET_GAP`]
///   from the layer's other onsets), each piece on the chord tone nearest the
///   piece before (a common tone stays and is tied); a braam
///   ([`UNDIVIDED_RULES`]) is never divided, so it never strikes again
///   inside its note (S6d: the author wanted it held back);
/// - a note on a bar's strong beat or a chord's head, or of a beat or more
///   (with [`Scope::Full`], half a beat or more), moves to the nearest tone
///   of the chord it overlaps most; in a melody (`Melody`) only its notes
///   on those beats, its notes of two beats or more and its notes of a beat
///   or more a semitone from a chord tone (avoid notes), so its other steps
///   stay;
/// - other notes (passing notes) stay.
///
/// A changed layer takes the whole A–B–A loop as its period. A voice of the
/// table's `tuned_voices` takes its twin.
pub fn harmonize(
    context: &RuleContext,
    layers: &mut [Layer],
    progression: &Progression,
    scope: Scope,
    table: &HarmonyTable,
    stacked: bool,
) -> Harmonized {
    let mut done = Harmonized::default();
    let beat = context.beat_samples.max(1);
    let bar = context.bar_samples().max(1);
    let length = context.length.max(1);
    let span = progression.span(context);
    let mut total: usize = layers.iter().map(|layer| layer.events.len()).sum();
    let strong = |at: u64| {
        let within = at % length;
        let in_bar = within % bar;
        let tolerance = beat / 8;
        in_bar < tolerance
            || (context.beats_per_bar.is_multiple_of(2)
                && context.beats_per_bar >= 4
                && in_bar.abs_diff(bar / 2) < tolerance)
            || within - progression.slot_at(context, at).from_bar * bar < beat / 2
    };
    for layer in layers.iter_mut() {
        if let Some(tuned) = table.tuned_voices.get(&layer.voice_id) {
            layer.voice_id.clone_from(tuned);
            done.tuned += 1;
        }
        if !harmonizable(layer) {
            continue;
        }
        let held_part = matches!(layer.role, LayerRole::Texture | LayerRole::Vocal);
        let divisible = !UNDIVIDED_RULES.contains(&layer.origin.rule.as_str());
        let melody = layer.role == LayerRole::Melody;
        let onsets: Vec<u64> = layer.events.iter().map(|event| event.at).collect();
        // A cut makes a new onset: not within a quarter second of another.
        let crowded = |at: u64| {
            let at = at % length;
            onsets.iter().any(|&onset| {
                let gap = onset.abs_diff(at).min(length - onset.abs_diff(at));
                0 < gap && gap < MINIMUM_ONSET_GAP
            })
        };
        let mut events: Vec<Event> = Vec::with_capacity(layer.events.len());
        let mut changed = false;
        for event in &layer.events {
            let end = event.at + event.dur;
            // Where the note is cut: chord changes with a beat on each side.
            let mut cuts = Vec::new();
            if divisible && (held_part || event.dur >= span) {
                let mut boundary = progression.next_boundary(context, event.at);
                let mut last = event.at;
                while boundary < end {
                    if boundary - last >= beat && end - boundary >= beat && !crowded(boundary) {
                        cuts.push(boundary);
                        last = boundary;
                    }
                    boundary = progression.next_boundary(context, boundary);
                }
            }
            if !cuts.is_empty() && total + cuts.len() <= MAX_EVENTS {
                total += cuts.len();
                done.divided += cuts.len();
                let mut previous = event.degree;
                let mut start = event.at;
                for stop in cuts.iter().copied().chain(std::iter::once(end)) {
                    let tones = &progression.chord_at(context, start).tones;
                    let degree = nearest_tone(context, i32::from(previous), tones);
                    let degree = i16::try_from(degree).unwrap_or(previous);
                    events.push(Event {
                        at: start % length,
                        dur: stop - start,
                        degree,
                        detune_cents_x100: 0,
                        ..event.clone()
                    });
                    previous = degree;
                    start = stop;
                }
                done.snapped += 1;
                changed = true;
                continue;
            }
            let tones = &progression.chord_for_note(context, event.at, end).tones;
            // A melody keeps its steps between the strong beats: only its
            // notes on them, its held notes (two beats or more) and its notes
            // of a beat or more a semitone from a chord tone (an avoid note)
            // move.
            let pulled = if melody {
                strong(event.at)
                    || event.dur >= 2 * beat
                    || (event.dur >= beat && clashes(context, i32::from(event.degree), tones))
            } else {
                strong(event.at)
                    || event.dur >= beat
                    || (scope == Scope::Full && 2 * event.dur >= beat)
            };
            if !pulled {
                events.push(event.clone());
                continue;
            }
            let degree = nearest_tone(context, i32::from(event.degree), tones);
            let degree = i16::try_from(degree).unwrap_or(event.degree);
            if degree != event.degree || event.detune_cents_x100 != 0 {
                changed = true;
            }
            done.snapped += 1;
            events.push(Event {
                degree,
                detune_cents_x100: 0,
                ..event.clone()
            });
        }
        if changed {
            events.sort_by_key(|event| (event.at, event.degree, event.detune_cents_x100));
            layer.events = events;
            layer.cycles_per_loop = 1;
        }
    }
    let mut bass_by_instruction = BTreeMap::<_, i32>::new();
    if stacked {
        for layer in layers.iter().filter(|layer| {
            layer.origin.rule == "tech.pedal_chords" && layer.voice_id == LOW_STRINGS_VOICE
        }) {
            if let Some(degree) = layer.events.iter().map(|note| i32::from(note.degree)).max() {
                let highest = bass_by_instruction
                    .entry(layer.origin.instruction_index)
                    .or_insert(degree);
                *highest = (*highest).max(degree);
            }
        }
    }
    for layer in layers.iter_mut().filter(|layer| harmonizable(layer)) {
        let bass_max =
            if layer.origin.rule == "tech.pedal_chords" && layer.voice_id == STRINGS_VOICE {
                bass_by_instruction
                    .get(&layer.origin.instruction_index)
                    .copied()
            } else {
                None
            };
        let (unisons, changed) = voice_and_separate(context, progression, layer, bass_max);
        done.unisons += unisons;
        if changed {
            layer
                .events
                .sort_by_key(|event| (event.at, event.degree, event.detune_cents_x100));
            layer.cycles_per_loop = 1;
        }
    }
    done
}

/// Let the modes have a contrasting middle and their own inflections.
pub(crate) fn color_modes(context: &RuleContext, layers: &mut [Layer], scale: &ScaleEntry) {
    let middle = context.length * 38..=context.length * 72;
    let second = scale.stable_degrees.get(1).copied().map(i32::from);
    for layer in layers {
        if layer.origin.rule == "motif.sustain"
            && let Some(class) = second
        {
            let mut changed = false;
            for note in &mut layer.events {
                if middle.contains(&(note.at * 100)) {
                    let degree = context.nearest_of_class(i32::from(note.degree), class);
                    let moved = i16::try_from(degree).unwrap_or(note.degree);
                    changed |= moved != note.degree;
                    note.degree = moved;
                }
            }
            if changed {
                layer.cycles_per_loop = 1;
            }
        }
        if layer.origin.rule == "motif.gliss"
            || !matches!(layer.role, LayerRole::Melody | LayerRole::Vocal)
        {
            continue;
        }
        if let Some(inflections) = &scale.inflections {
            inflect_notes(context, &mut layer.events, inflections);
        }
    }
}

fn inflect_notes(
    context: &RuleContext,
    events: &mut [Event],
    inflections: &[crate::tables::Inflection],
) {
    let Some(last) = events.last() else { return };
    // For simultaneous notes, read the previous onset, not another note
    // in the current chord. Use the closest preceding pitch as its voice.
    let mut previous: Vec<i32> = events
        .iter()
        .rev()
        .take_while(|note| note.at == last.at)
        .map(|note| i32::from(note.degree))
        .collect();
    for group in events.chunk_by_mut(|left, right| left.at == right.at) {
        for note in &mut *group {
            let degree = i32::from(note.degree);
            let class = degree.rem_euclid(context.degrees.max(1));
            if let Some(inflection) = inflections
                .iter()
                .find(|item| i32::from(item.degree) == class)
            {
                let prior = previous
                    .iter()
                    .copied()
                    .min_by_key(|&candidate| {
                        (
                            context
                                .cents_x100(candidate)
                                .abs_diff(context.cents_x100(degree)),
                            candidate,
                        )
                    })
                    .unwrap_or(degree);
                let cents = match degree.cmp(&prior) {
                    std::cmp::Ordering::Less => inflection.range_cents[0],
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => inflection.range_cents[1],
                };
                note.detune_cents_x100 += cents * 100;
            }
        }
        previous.clear();
        previous.extend(group.iter().map(|note| i32::from(note.degree)));
    }
}
