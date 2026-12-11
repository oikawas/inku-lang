//! Choosing a scale from the drawn colours (PLAN §4.6, §8.3).
//!
//! A chromatic colour has a pitch: its representative wavelength λ gives the
//! light frequency c/λ, and 40 octaves down that is an audible pitch (the
//! visible spectrum fills about one octave). The pitches of a work's colours,
//! weighted by drawn area, make a pitch-class set P. Every scale M and tonic
//! candidate t gets a fit
//!
//! ```text
//! fit(M, t) = Σ w_p · min_d |p − (t + d)|₁₂₀₀ / Σ w_p
//! ```
//!
//! (distance in cents round the octave; smaller fits better). The pairs with
//! `fit <= fit_threshold_cents` stay; when fewer than `min_candidates` stay,
//! the best pairs fill up to that count. The composer then chooses uniformly
//! among them by the seed, so the same few scales do not always win.

use inku_score::math::DetFloat;

use crate::tables::{MappingAsset, ScaleEntry};

/// The speed of light, m/s.
const LIGHT_METRES_PER_SECOND: f64 = 299_792_458.0;
/// 2^40: light is heard 40 octaves down.
const FORTY_OCTAVES: f64 = 1_099_511_627_776.0;

/// The audible pitch (Hz) of a wavelength (nm), 40 octaves below the light.
#[must_use]
pub fn light_pitch_hz(wavelength_nm: u32) -> f64 {
    LIGHT_METRES_PER_SECOND / (f64::from(wavelength_nm) * 1e-9) / FORTY_OCTAVES
}

/// The pitch class of a frequency: cents above 1 Hz, in `[0, 1200)`.
#[must_use]
pub fn pitch_class_cents(hz: f64) -> f64 {
    (1200.0 * hz.dln() / std::f64::consts::LN_2).rem_euclid(1200.0)
}

/// The pitch classes of a colour (none for an achromatic colour or an unknown name).
#[must_use]
pub fn color_pitch_classes(mapping: &MappingAsset, color: &str) -> Vec<f64> {
    mapping
        .light_wavelength_nm
        .get(color)
        .map(|wavelengths| {
            wavelengths
                .iter()
                .map(|&nm| pitch_class_cents(light_pitch_hz(nm)))
                .collect()
        })
        .unwrap_or_default()
}

/// The distance of two pitch classes round the octave, in `[0, 600]`.
#[must_use]
pub fn octave_distance(a: f64, b: f64) -> f64 {
    let difference = (a - b).rem_euclid(1200.0);
    difference.min(1200.0 - difference)
}

/// `fit(M, t)` for the weighted pitch classes `pitches` (`(cents, weight)`).
#[must_use]
pub fn fit_cents(scale: &ScaleEntry, tonic: f64, pitches: &[(f64, f64)]) -> f64 {
    let total: f64 = pitches.iter().map(|(_, weight)| weight).sum();
    if total <= 0.0 {
        return 0.0;
    }
    pitches
        .iter()
        .map(|&(pitch, weight)| {
            let nearest = scale
                .degrees_cents
                .iter()
                .map(|degree| octave_distance(pitch, tonic + degree))
                .fold(f64::INFINITY, f64::min);
            weight * nearest
        })
        .sum::<f64>()
        / total
}

/// One (scale, tonic) pair that may be chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    /// Index into the scales table.
    pub scale: usize,
    pub tonic_cents: f64,
    pub fit_cents: f64,
}

/// What stays for a work: the pairs within the threshold, filled up with the
/// best pairs to `min_candidates`. Ties are broken by scale order, then tonic
/// order, so the list is the same on every host.
#[must_use]
pub fn candidates(
    scales: &[ScaleEntry],
    tonics: &[f64],
    pitches: &[(f64, f64)],
    fit_threshold_cents: f64,
    min_candidates: usize,
) -> (Vec<Candidate>, usize) {
    let mut all: Vec<Candidate> = scales
        .iter()
        .enumerate()
        .flat_map(|(index, scale)| {
            tonics.iter().map(move |&tonic| Candidate {
                scale: index,
                tonic_cents: tonic,
                fit_cents: fit_cents(scale, tonic, pitches),
            })
        })
        .collect();
    let within = all
        .iter()
        .filter(|candidate| candidate.fit_cents <= fit_threshold_cents)
        .count();
    // A stable sort keeps the table order among equal fits.
    all.sort_by(|left, right| left.fit_cents.total_cmp(&right.fit_cents));
    let keep = within.max(min_candidates).min(all.len());
    all.truncate(keep);
    (all, within)
}

/// The weighted pitch classes of colours drawn with equal area: each colour
/// weighs 1, split evenly over its pitches (purple: red and blue, 1/2 each);
/// equal pitch classes add up. Sorted by pitch.
#[must_use]
pub fn equal_area_pitches(mapping: &MappingAsset, colors: &[&str]) -> Vec<(f64, f64)> {
    let mut pitches: Vec<(f64, f64)> = Vec::new();
    for color in colors {
        let classes = color_pitch_classes(mapping, color);
        let share = 1.0 / classes.len().max(1) as f64;
        for class in classes {
            match pitches
                .iter_mut()
                .find(|(pitch, _)| octave_distance(*pitch, class) < 1e-9)
            {
                Some((_, weight)) => *weight += share,
                None => pitches.push((class, share)),
            }
        }
    }
    pitches.sort_by(|left, right| left.0.total_cmp(&right.0));
    pitches
}

/// Every pair of pitch classes that can be "the two largest": each member
/// weighs at least as much as every pitch left out (ties give several pairs).
#[must_use]
pub fn top_two_choices(pitches: &[(f64, f64)]) -> Vec<[f64; 2]> {
    let mut choices = Vec::new();
    for first in 0..pitches.len() {
        for second in first + 1..pitches.len() {
            let floor = pitches[first].1.min(pitches[second].1);
            let others_lighter = pitches
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != first && *index != second)
                .all(|(_, (_, weight))| *weight <= floor);
            if others_lighter {
                choices.push([pitches[first].0, pitches[second].0]);
            }
        }
    }
    choices
}

/// How many traditions stay for one colour combination (PLAN §8.3 item 4).
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// |P|, the number of pitch classes.
    pub pitch_classes: usize,
    /// The pairs within the threshold, fewest over the tonic choices.
    pub within_threshold_min: usize,
    /// The pairs that stay after filling, fewest over the tonic choices.
    pub candidates_min: usize,
    /// The traditions among the pairs that stay: fewest and most over the tonic choices.
    pub traditions_min: usize,
    pub traditions_max: usize,
    /// The traditions of the choice with the fewest.
    pub fewest: Vec<String>,
}

/// The coverage of a combination of chromatic colours drawn with equal area.
/// With one pitch class every scale stays; otherwise each possible pair of
/// tonic candidates is tried and the worst is reported.
#[must_use]
pub fn color_combination_coverage(
    mapping: &MappingAsset,
    scales: &[ScaleEntry],
    colors: &[&str],
) -> Coverage {
    let pitches = equal_area_pitches(mapping, colors);
    let traditions_of = |chosen: &[Candidate]| {
        let mut names: Vec<String> = chosen
            .iter()
            .map(|candidate| scales[candidate.scale].tradition.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    };
    if pitches.len() <= 1 {
        let all: Vec<Candidate> = (0..scales.len())
            .map(|scale| Candidate {
                scale,
                tonic_cents: pitches.first().map_or(0.0, |pitch| pitch.0),
                fit_cents: 0.0,
            })
            .collect();
        let names = traditions_of(&all);
        return Coverage {
            pitch_classes: pitches.len(),
            within_threshold_min: all.len(),
            candidates_min: all.len(),
            traditions_min: names.len(),
            traditions_max: names.len(),
            fewest: names,
        };
    }
    let threshold = f64::from(mapping.selection.fit_threshold_cents);
    let minimum = mapping.selection.min_candidates as usize;
    let mut coverage: Option<Coverage> = None;
    for tonics in top_two_choices(&pitches) {
        let (chosen, within) = candidates(scales, &tonics, &pitches, threshold, minimum);
        let names = traditions_of(&chosen);
        let next = match coverage.take() {
            None => Coverage {
                pitch_classes: pitches.len(),
                within_threshold_min: within,
                candidates_min: chosen.len(),
                traditions_min: names.len(),
                traditions_max: names.len(),
                fewest: names,
            },
            Some(previous) => {
                let fewer = names.len() < previous.traditions_min;
                Coverage {
                    pitch_classes: previous.pitch_classes,
                    within_threshold_min: previous.within_threshold_min.min(within),
                    candidates_min: previous.candidates_min.min(chosen.len()),
                    traditions_min: previous.traditions_min.min(names.len()),
                    traditions_max: previous.traditions_max.max(names.len()),
                    fewest: if fewer { names } else { previous.fewest },
                }
            }
        };
        coverage = Some(next);
    }
    coverage.expect("two or more pitch classes give at least one tonic pair")
}

/// Every combination of one to three chromatic colours (41 of them), in the
/// mapping's colour order.
#[must_use]
pub fn chromatic_combinations(mapping: &MappingAsset) -> Vec<Vec<String>> {
    let colors: Vec<&String> = mapping.light_wavelength_nm.keys().collect();
    let mut combinations: Vec<Vec<String>> = Vec::new();
    for mask in 1_u32..(1 << colors.len()) {
        if (1..=3).contains(&mask.count_ones()) {
            combinations.push(
                colors
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| mask & (1 << index) != 0)
                    .map(|(_, color)| (*color).clone())
                    .collect(),
            );
        }
    }
    combinations.sort_by(|left, right| left.len().cmp(&right.len()).then(left.cmp(right)));
    combinations
}
