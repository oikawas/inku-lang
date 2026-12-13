//! S6e: the theme in front (the author found 014adbe3's theme blurred,
//! "everything sounding too much", and 7479cbac's melody weak) and the
//! layers spread from left to right (the author chose "wider").
//!
//! - [`main_melody`] picks one melody of the work by rule;
//! - [`cap`] takes out the lowest-ranked layers wherever more than
//!   [`MELODIC_AT_ONCE`] melodic or [`HELD_AT_ONCE`] held layers would
//!   sound at once;
//! - [`pans`] spreads the layers by the horizontal place of their marks.

use inku_onpu::{Layer, LayerRole};

use crate::rules::RuleContext;

/// The main melody's lift and every other layer's cut (1/100 dB), and the
/// main melody's share of its voice's reverb send (it stays nearer).
pub const MAIN_LIFT_CDB: i32 = 300;
pub const OTHER_CUT_CDB: i32 = -200;
pub const MAIN_SEND_MILLI: u16 = 600;

/// Melodic layers (notes of a voice that does not hold) and held layers
/// (pads, strings, choirs, drones, the growl) that may sound at once (S6f:
/// 4 and 3 before; the author found 11276002 thinned too far).
pub const MELODIC_AT_ONCE: usize = 6;
pub const HELD_AT_ONCE: usize = 4;
/// S6f: the layers the S6e caps (4 and 3) would have taken out or ended
/// stay, this much further back (1/100 dB), so the theme keeps its place
/// in front (the author found S6e's balance good).
pub const EARLIER_AT_ONCE: (usize, usize) = (4, 3);
pub const BACK_CUT_CDB: i16 = -700;

/// The voices that hold a sound rather than strike notes: never the main
/// melody, and capped apart.
pub const HELD_FAMILIES: [&str; 9] = [
    "pad.",
    "strings.",
    "drone.",
    "braam",
    "formant.choir",
    "bell.glass",
    "noise.",
    "membrane.",
    "shepard.",
];

/// The rules that may carry the main melody, best first: the figures'
/// own melodies, then the held figures, the sequenced scales and a solo
/// voice, then the figures that repeat or glide.
pub const MAIN_TIERS: [&[&str]; 3] = [
    &["motif.walk", "motif.arch", "motif.line"],
    &[
        "motif.sustain",
        "motif.points",
        "tech.sequenced_scales",
        "tech.layered_vocal",
    ],
    &[
        "motif.gliss",
        "motif.ostinato.closed",
        "motif.ostinato.pair",
        "motif.group.n",
        "tech.phase_loops",
        "tech.ostinato_build",
    ],
];

/// The widest a layer is panned from the work's middle place, how far the
/// widest place is taken at least (so a work whose marks all sit together
/// stays together), the offsets tried for a layer too near one already
/// placed (S6e: right, left, further right…), the nearest two layers may
/// stand, and the widest pan of all.
pub const PAN_REACH: f64 = 0.85;
pub const PAN_LEAST_SPREAD: f64 = 0.15;
pub const PAN_OFFSETS: [f64; 7] = [0.0, 0.45, -0.45, 0.9, -0.9, 0.7, -0.7];
pub const PAN_NEAREST: f64 = 0.25;
pub const PAN_MOST: f64 = 0.9;

/// A main melody quieter than the other layers that share most of its
/// window is raised (at most twice) so its notes' mean strength reaches
/// this share of theirs (the loudest such layer's mean): a quiet figure
/// (a6879a0f's sequenced scales at 0.24–0.32 under an ostinato at 0.7)
/// stays behind otherwise. A layer shares the window when it sounds over
/// at least half of it.
pub const MAIN_STRENGTH_SHARE: f64 = 0.8;
pub const MAIN_STRENGTH_MOST: f64 = 2.0;

/// Whether a voice holds its sound ([`HELD_FAMILIES`]).
#[must_use]
pub fn held(voice_id: &str) -> bool {
    HELD_FAMILIES
        .iter()
        .any(|family| voice_id.starts_with(family))
}

/// Whether a layer is capped with the held layers: a holding voice that
/// does not play a repeated figure (an ostinato or a pulse of strings is
/// melodic, as df08241b's stacked strings).
fn held_layer(layer: &Layer) -> bool {
    held(&layer.voice_id) && !matches!(layer.role, LayerRole::Ostinato | LayerRole::Pulse)
}

/// A layer the cap and the main melody look at: an instruction's layer of
/// notes (not the ground, a procedure, a rest, a cloud of grains or the
/// growl, which sounds a few times as an accent).
fn counted(layer: &Layer) -> bool {
    layer.origin.instruction_index.is_some()
        && !layer.origin.rule.starts_with("ground.")
        && layer.origin.rule != "tech.braam"
        && layer.procedural.is_none()
        && !layer.events.is_empty()
        && !matches!(
            layer.role,
            LayerRole::Rest | LayerRole::Grain | LayerRole::Noise | LayerRole::Shepard
        )
}

/// The tier (0 best) of a layer that may carry the main melody.
fn tier(layer: &Layer) -> Option<usize> {
    if !counted(layer) || held(&layer.voice_id) {
        return None;
    }
    // A solo voice may carry it, not a choir nor the men's voice under it
    // (S6f).
    if layer.origin.rule == "tech.layered_vocal"
        && (!layer.voice_id.starts_with("formant.solo") || layer.voice_id.ends_with(".male"))
    {
        return None;
    }
    MAIN_TIERS
        .iter()
        .position(|rules| rules.contains(&layer.origin.rule.as_str()))
}

/// The samples of the loop a window covers.
fn span(window: [u64; 2], length: u64) -> u64 {
    let [enter, leave] = window;
    match (leave + length - enter) % length {
        0 => length,
        span => span,
    }
}

fn covers(window: [u64; 2], position: u64, length: u64) -> bool {
    (position + length - window[0]) % length < span(window, length)
}

/// Place an optional melodic ornament only where the existing arrangement
/// has room throughout its window. Pick the side farthest from nearby layers.
pub(crate) fn ornament_pan(layers: &[Layer], window: [u64; 2], length: u64) -> Option<i16> {
    let nearby: Vec<_> = layers
        .iter()
        .filter(|layer| {
            layer.role != LayerRole::Rest
                && (covers(window, layer.window[0], length)
                    || covers(layer.window, window[0], length))
        })
        .collect();
    let melodic: Vec<_> = nearby
        .iter()
        .copied()
        .filter(|layer| counted(layer) && !held_layer(layer))
        .collect();
    // Counts can rise only at a window opening.
    let openings = std::iter::once(window[0]).chain(
        melodic
            .iter()
            .map(|layer| layer.window[0])
            .filter(|&start| covers(window, start, length)),
    );
    for at in openings {
        if melodic
            .iter()
            .filter(|layer| covers(layer.window, at, length))
            .count()
            >= MELODIC_AT_ONCE
        {
            return None;
        }
    }
    let side = (PAN_REACH * 1000.0) as i16;
    let clearance = |pan: i16| {
        nearby
            .iter()
            .map(|layer| pan.abs_diff(layer.pan_milli))
            .min()
            .unwrap_or(u16::MAX)
    };
    Some(if clearance(-side) > clearance(side) {
        -side
    } else {
        side
    })
}

/// The loop position of a layer's first onset in its window (from the
/// loop's start), `None` without one.
fn first_onset(layer: &Layer, length: u64) -> Option<u64> {
    layer
        .events
        .iter()
        .filter(|event| covers(layer.window, event.at, length))
        .map(|event| event.at)
        .min()
}

/// The kinds of pitch a layer plays in its window (at most 7).
fn pitches(layer: &Layer, length: u64) -> usize {
    let mut degrees: Vec<i16> = layer
        .events
        .iter()
        .filter(|event| covers(layer.window, event.at, length))
        .map(|event| event.degree)
        .collect();
    degrees.sort_unstable();
    degrees.dedup();
    degrees.len().min(7)
}

/// The rank of a layer for [`cap`] (higher stays): the main melody, then
/// its tier, a singing voice (the author: deepen the choir), the window's
/// length and the earlier layer (not its pitches, so a work in another key
/// keeps the same layers).
fn rank(
    layer: &Layer,
    index: usize,
    main: Option<usize>,
    length: u64,
) -> (bool, usize, bool, u64, std::cmp::Reverse<usize>) {
    (
        main == Some(index),
        tier(layer).map_or(0, |tier| MAIN_TIERS.len() - tier),
        layer.role == LayerRole::Vocal,
        span(layer.window, length),
        std::cmp::Reverse(index),
    )
}

/// The main melody: the best-ranked layer that may carry it (its tier, the
/// kinds of pitch it plays in its window, its window's length, the earlier
/// layer). `None` when no layer may.
#[must_use]
pub fn main_melody(context: &RuleContext, layers: &[Layer]) -> Option<usize> {
    let length = context.length;
    (0..layers.len())
        .filter(|&index| tier(&layers[index]).is_some())
        .max_by_key(|&index| {
            let layer = &layers[index];
            (
                tier(layer).map_or(0, |tier| MAIN_TIERS.len() - tier),
                pitches(layer, length),
                span(layer.window, length),
                std::cmp::Reverse(index),
            )
        })
}

/// What [`cap`] did: the layers taken out (indices, ascending) and the
/// layers whose windows it ended early.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capped {
    pub out: Vec<usize>,
    pub ended: Vec<usize>,
    /// S6f: the layers set back by [`BACK_CUT_CDB`] (their `gain_cdb`).
    pub back: Vec<usize>,
}

/// The shortest a window [`cap`] ends early may keep (bars).
pub const CAP_LEAST_BARS: u64 = 2;

/// Wherever more than [`MELODIC_AT_ONCE`] melodic layers or
/// [`HELD_AT_ONCE`] held layers ([`held_layer`]) would sound at once (the
/// most crowded place is where a window opens, the earliest of equals),
/// the lowest-ranked layer sounding there (never the main melody) gives
/// way: a layer that entered earlier ends its window there (it hands over
/// to the one entering), if it keeps at least [`CAP_LEAST_BARS`] and a note
/// starting in its window; else it is taken out. Until no place is too
/// crowded. The layer whose first note opens the loop gives way last, a
/// chunk's last counted layer next, then an instruction's, and ending
/// rather than taking out keeps the head of the loop sounding (the first
/// notes within 10 s, S6a).
///
/// S6f: the layers the caps of [`EARLIER_AT_ONCE`] would have taken out or
/// ended (and these caps keep) are set back: their `gain_cdb` is
/// [`BACK_CUT_CDB`] (the final gains add it).
pub fn cap(context: &RuleContext, layers: &mut [Layer], main: Option<usize>) -> Capped {
    let mut trial = layers.to_vec();
    let earlier = cap_with(context, &mut trial, main, EARLIER_AT_ONCE);
    let mut capped = cap_with(context, layers, main, (MELODIC_AT_ONCE, HELD_AT_ONCE));
    capped.back = earlier
        .out
        .iter()
        .chain(&earlier.ended)
        .copied()
        .filter(|index| !capped.out.contains(index))
        .collect();
    capped.back.sort_unstable();
    capped.back.dedup();
    for &index in &capped.back {
        layers[index].gain_cdb = BACK_CUT_CDB;
    }
    capped
}

fn cap_with(
    context: &RuleContext,
    layers: &mut [Layer],
    main: Option<usize>,
    (melodic_most, held_most): (usize, usize),
) -> Capped {
    let length = context.length.max(1);
    let least = CAP_LEAST_BARS * context.bar_samples();
    let mut capped = Capped::default();
    for (held_layers, most) in [(false, melodic_most), (true, held_most)] {
        loop {
            let group: Vec<usize> = (0..layers.len())
                .filter(|index| !capped.out.contains(index))
                .filter(|&index| {
                    counted(&layers[index]) && held_layer(&layers[index]) == held_layers
                })
                .collect();
            let crowded = group
                .iter()
                .map(|&index| {
                    let at = layers[index].window[0];
                    let sounding: Vec<usize> = group
                        .iter()
                        .copied()
                        .filter(|&other| covers(layers[other].window, at, length))
                        .collect();
                    (sounding.len(), std::cmp::Reverse(at), sounding)
                })
                .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((count, std::cmp::Reverse(at), sounding)) = crowded else {
                break;
            };
            if count <= most {
                break;
            }
            // The layer whose first note opens the loop gives way last, so
            // the loop's head keeps sounding (S6a).
            let opening = (0..layers.len())
                .filter(|&index| counted(&layers[index]))
                .filter_map(|index| first_onset(&layers[index], length).map(|at| (at, index)))
                .min()
                .map(|(_, index)| index);
            // A chunk's (a sentence's) last layer gives way after the
            // others, then an instruction's (each stays heard where it can).
            let last_of = |index: usize, same: &dyn Fn(&Layer) -> bool| {
                !(0..layers.len()).any(|other| {
                    other != index
                        && !capped.out.contains(&other)
                        && counted(&layers[other])
                        && same(&layers[other])
                })
            };
            let alone = |index: usize| {
                let origin = &layers[index].origin;
                let chunk = origin.chunk.is_some()
                    && last_of(index, &|other: &Layer| other.origin.chunk == origin.chunk);
                let instruction = last_of(index, &|other: &Layer| {
                    other.origin.instruction_index == origin.instruction_index
                });
                (chunk, instruction)
            };
            let Some(lowest) = sounding
                .into_iter()
                .filter(|&index| Some(index) != main)
                .min_by_key(|&index| {
                    (
                        Some(index) == opening,
                        alone(index),
                        rank(&layers[index], index, main, length),
                    )
                })
            else {
                break;
            };
            let layer = &mut layers[lowest];
            let enter = layer.window[0];
            let kept = (at + length - enter) % length;
            let starts = layer
                .events
                .iter()
                .any(|event| (event.at + length - enter) % length < kept);
            if kept >= least && starts {
                layer.window[1] = at;
                if !capped.ended.contains(&lowest) {
                    capped.ended.push(lowest);
                }
            } else {
                capped.out.push(lowest);
            }
        }
    }
    capped.out.sort_unstable();
    capped.ended.retain(|index| !capped.out.contains(index));
    capped.ended.sort_unstable();
    capped
}

/// The pans (1/1000) of the layers: each layer at the horizontal place
/// `x` it reads (`places`, `None` for the ground) measured from the
/// work's middle place (the median of the places), spread so the farthest
/// reaches ±[`PAN_REACH`] (its distance taken as at least
/// [`PAN_LEAST_SPREAD`]). The main melody stands in the middle; in order,
/// each other layer takes the first of [`PAN_OFFSETS`] that leaves it
/// [`PAN_NEAREST`] from every layer placed before (else the one farthest
/// from them), within ±[`PAN_MOST`]. The ground stays in the middle.
#[must_use]
pub fn pans(places: &[Option<f64>], main: &[bool]) -> Vec<i16> {
    let mut known: Vec<f64> = places
        .iter()
        .zip(main)
        .filter(|(_, main)| !**main)
        .filter_map(|(place, _)| *place)
        .collect();
    known.sort_by(f64::total_cmp);
    let middle = if known.is_empty() {
        0.5
    } else {
        0.5 * (known[(known.len() - 1) / 2] + known[known.len() / 2])
    };
    let spread = known
        .iter()
        .map(|x| (x - middle).abs())
        .fold(PAN_LEAST_SPREAD, f64::max);
    let mut placed: Vec<f64> = main
        .iter()
        .filter(|main| **main)
        .map(|_| 0.0)
        .take(1)
        .collect();
    places
        .iter()
        .zip(main)
        .map(|(place, main)| match place {
            Some(x) if !*main => {
                let pan = ((x - middle) / spread * PAN_REACH).clamp(-PAN_REACH, PAN_REACH);
                let room = |at: f64| {
                    placed
                        .iter()
                        .map(|other| (other - at).abs())
                        .fold(f64::INFINITY, f64::min)
                };
                let candidates: Vec<f64> = PAN_OFFSETS
                    .iter()
                    .map(|offset| (pan + offset).clamp(-PAN_MOST, PAN_MOST))
                    .collect();
                let chosen = candidates
                    .iter()
                    .copied()
                    .find(|&at| room(at) >= PAN_NEAREST - 1e-9)
                    .unwrap_or_else(|| {
                        candidates
                            .iter()
                            .copied()
                            .max_by(|a, b| room(*a).total_cmp(&room(*b)))
                            .unwrap_or(pan)
                    });
                placed.push(chosen);
                (chosen * 1000.0).round() as i16
            }
            _ => 0,
        })
        .collect()
}

/// Mirror the positioned parts or space them evenly, keeping the main and
/// the unpositioned ground in the centre.
pub(crate) fn symmetrize_pans(
    pans: &mut [i16],
    places: &[Option<f64>],
    main: &[bool],
    symmetry: &str,
) {
    if !matches!(symmetry, "bilateral" | "radial") {
        return;
    }
    let mut parts: Vec<usize> = (0..pans.len())
        .filter(|&index| places[index].is_some() && !main[index])
        .collect();
    parts.sort_by_key(|&index| (pans[index], index));
    if parts.len() < 2 {
        for index in parts {
            pans[index] = 0;
        }
        return;
    }
    if symmetry == "bilateral" {
        for pair in 0..parts.len() / 2 {
            let left = parts[pair];
            let right = parts[parts.len() - 1 - pair];
            let distance = (pans[right] - pans[left]) / 2;
            pans[left] = -distance;
            pans[right] = distance;
        }
        if parts.len() % 2 == 1 {
            pans[parts[parts.len() / 2]] = 0;
        }
    } else {
        let last = (parts.len() - 1) as f64;
        for (position, index) in parts.into_iter().enumerate() {
            pans[index] =
                (1000.0 * PAN_REACH * (2.0 * position as f64 / last - 1.0)).round() as i16;
        }
    }
}

/// S6e: raises the main melody `main`'s notes so their mean strength in its
/// window is at least [`MAIN_STRENGTH_SHARE`] of the largest mean of the
/// other counted layers sounding over at least half of that window (by at
/// most [`MAIN_STRENGTH_MOST`] times, each note at most 1000). Returns the
/// factor.
pub fn lift_main(context: &RuleContext, layers: &mut [Layer], main: usize) -> f64 {
    let length = context.length.max(1);
    let mean_inside = |layer: &Layer| {
        let inside: Vec<f64> = layer
            .events
            .iter()
            .filter(|event| covers(layer.window, event.at, length))
            .map(|event| f64::from(event.velocity_milli))
            .collect();
        (!inside.is_empty()).then(|| inside.iter().sum::<f64>() / inside.len() as f64)
    };
    let Some(mean) = mean_inside(&layers[main]) else {
        return 1.0;
    };
    let window = layers[main].window;
    let main_span = span(window, length);
    // The share of the main window another window covers, on 64 points.
    let shared = |other: [u64; 2]| {
        (0..64_u64)
            .filter(|point| covers(other, (window[0] + main_span * point / 64) % length, length))
            .count()
            * 2
            >= 64
    };
    let loudest = layers
        .iter()
        .enumerate()
        .filter(|(index, layer)| *index != main && counted(layer) && shared(layer.window))
        .filter_map(|(_, layer)| mean_inside(layer))
        .fold(0.0, f64::max);
    let factor = (MAIN_STRENGTH_SHARE * loudest / mean.max(1.0)).clamp(1.0, MAIN_STRENGTH_MOST);
    if factor > 1.0 {
        for event in &mut layers[main].events {
            event.velocity_milli = (f64::from(event.velocity_milli) * factor)
                .round()
                .min(1000.0) as u16;
        }
    }
    factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ornament_respects_later_openings_and_uses_the_free_side() {
        let score: inku_onpu::Onpu = serde_json::from_str(include_str!(
            "../../inku-onpu/tests/fixtures/onpu/example.json"
        ))
        .unwrap();
        let mut melodic = score.layers[1].clone();
        melodic.window = [10, 30];
        melodic.pan_milli = 600;
        let mut layers = vec![melodic.clone(); MELODIC_AT_ONCE - 1];
        melodic.window = [20, 25];
        layers.push(melodic);

        assert_eq!(ornament_pan(&layers, [15, 20], 100), Some(-850));
        assert_eq!(ornament_pan(&layers, [15, 23], 100), None);
        assert_eq!(ornament_pan(&layers, [25, 35], 100), Some(-850));
    }
}
