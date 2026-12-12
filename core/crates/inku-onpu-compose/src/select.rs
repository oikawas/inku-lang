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

/// The coverage of a combination of chromatic colours drawn with equal area,
/// on the modes side: the first eighteen scales are fitted, and each kept
/// scale brings the variants that fit as well (S6c). With one pitch class
/// every scale stays; otherwise each possible pair of tonic candidates is
/// tried and the worst is reported.
#[must_use]
pub fn color_combination_coverage(
    mapping: &MappingAsset,
    scales: &[ScaleEntry],
    colors: &[&str],
) -> Coverage {
    let pool = original_scales(scales);
    coverage_over(mapping, scales, &pool, true, colors, |scale| {
        scale.tradition.clone()
    })
}

/// The same on the harmony side (S6c): the scales with `chords` are fitted,
/// and the "traditions" counted are their chord classes.
#[must_use]
pub fn chord_combination_coverage(
    mapping: &MappingAsset,
    scales: &[ScaleEntry],
    colors: &[&str],
) -> Coverage {
    let pool = chord_scales(scales);
    coverage_over(mapping, scales, &pool, false, colors, |scale| {
        scale
            .chords
            .as_ref()
            .map_or_else(String::new, |chords| chords.class.clone())
    })
}

fn coverage_over(
    mapping: &MappingAsset,
    scales: &[ScaleEntry],
    pool: &[usize],
    with_variants: bool,
    colors: &[&str],
    label: impl Fn(&ScaleEntry) -> String,
) -> Coverage {
    let pitches = equal_area_pitches(mapping, colors);
    let threshold = f64::from(mapping.selection.fit_threshold_cents);
    let pool_scales: Vec<ScaleEntry> = pool.iter().map(|&index| scales[index].clone()).collect();
    let labels_of = |chosen: &[Candidate]| {
        let mut names: Vec<String> = Vec::new();
        for candidate in chosen {
            let scale = pool[candidate.scale];
            names.push(label(&scales[scale]));
            if with_variants {
                for variant in variants(scales, scale) {
                    let fits = pitches.len() <= 1
                        || fit_cents(&scales[variant], candidate.tonic_cents, &pitches)
                            <= candidate.fit_cents.max(threshold);
                    if fits {
                        names.push(label(&scales[variant]));
                    }
                }
            }
        }
        names.sort();
        names.dedup();
        names
    };
    if pitches.len() <= 1 {
        let all: Vec<Candidate> = (0..pool.len())
            .map(|scale| Candidate {
                scale,
                tonic_cents: pitches.first().map_or(0.0, |pitch| pitch.0),
                fit_cents: 0.0,
            })
            .collect();
        let names = labels_of(&all);
        return Coverage {
            pitch_classes: pitches.len(),
            within_threshold_min: all.len(),
            candidates_min: all.len(),
            traditions_min: names.len(),
            traditions_max: names.len(),
            fewest: names,
        };
    }
    let minimum = mapping.selection.min_candidates as usize;
    let mut coverage: Option<Coverage> = None;
    for tonics in top_two_choices(&pitches) {
        let (chosen, within) = candidates(&pool_scales, &tonics, &pitches, threshold, minimum);
        let names = labels_of(&chosen);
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

/// With two or more colours: the tonic (cents), the fit of the scale drawn
/// and the weighted pitch classes, which its variants must fit as well.
type Fitted = (f64, f64, Vec<(f64, f64)>);

/// The scale and tonic chosen for a material (PLAN §8.3).
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// Index into the scales table.
    pub scale: usize,
    pub tonic_hz: f64,
    /// `0`, `1` or `2` for |P| = 0, 1, ≥ 2.
    pub path: u8,
}

/// The drawn colours' pitch classes, each weighted by the area of its marks
/// (the square of a mark's box diagonal; purple splits over red and blue),
/// with the audible pitch of each. Sorted by pitch class.
#[must_use]
pub fn material_pitches(
    material: &crate::material::OnpuMaterial,
    mapping: &MappingAsset,
) -> Vec<(f64, f64, f64)> {
    let mut pitches: Vec<(f64, f64, f64)> = Vec::new();
    for instruction in &material.instructions {
        for mark in &instruction.marks {
            let Some(wavelengths) = mapping.light_wavelength_nm.get(&mark.color) else {
                continue;
            };
            let area = f64::from(mark.size_q) * f64::from(mark.size_q);
            let share = area.max(1.0) / wavelengths.len().max(1) as f64;
            for &nm in wavelengths {
                let hz = light_pitch_hz(nm);
                let class = pitch_class_cents(hz);
                match pitches
                    .iter_mut()
                    .find(|(pitch, _, _)| octave_distance(*pitch, class) < 1e-9)
                {
                    Some((_, weight, _)) => *weight += share,
                    None => pitches.push((class, share, hz)),
                }
            }
        }
    }
    pitches.sort_by(|left, right| left.0.total_cmp(&right.0));
    pitches
}

/// The first eighteen scales (those that are no other's variant), as
/// indices into the table, in table order.
#[must_use]
pub fn original_scales(scales: &[ScaleEntry]) -> Vec<usize> {
    (0..scales.len())
        .filter(|&index| scales[index].variant_of.is_none())
        .collect()
}

/// The scales the harmony side may choose (those with `chords`).
#[must_use]
pub fn chord_scales(scales: &[ScaleEntry]) -> Vec<usize> {
    (0..scales.len())
        .filter(|&index| scales[index].chords.is_some())
        .collect()
}

/// The variants of the scale at `original`, in table order.
#[must_use]
pub fn variants(scales: &[ScaleEntry], original: usize) -> Vec<usize> {
    let id = &scales[original].id;
    (0..scales.len())
        .filter(|&index| scales[index].variant_of.as_ref() == Some(id))
        .collect()
}

/// A draw of one of `weights.len()` items, each as likely as its weight.
#[must_use]
pub fn pick_weighted(index: i64, seed: u64, salt: &str, weights: &[u64]) -> usize {
    let total: u64 = weights.iter().sum();
    if total == 0 || weights.is_empty() {
        return 0;
    }
    let target = crate::digest::hash01(index, seed, salt) * total as f64;
    let mut sum = 0_u64;
    for (item, &weight) in weights.iter().enumerate() {
        sum += weight;
        if target < sum as f64 {
            return item;
        }
    }
    weights.len() - 1
}

/// The tonic moved to the nearest pitch of 12-tone equal temperament
/// (A4 = 440 Hz), for the harmony side (S6c).
#[must_use]
pub fn equal_tempered(hz: f64) -> f64 {
    let semitones = (12.0 * (hz / 440.0).dln() / std::f64::consts::LN_2).round();
    440.0 * 2.0_f64.dpowf(semitones / 12.0)
}

/// PLAN §8.3: no chromatic colour → a tonic in the visible-light octave and a
/// uniform scale, both by the seed; one pitch → that tonic and a uniform
/// scale; two or more → the fitting (scale, tonic) pairs, one chosen
/// uniformly by the seed.
///
/// S6c: on the modes side the draw is made over the first eighteen scales
/// exactly as before, then the scale drawn or one of its variants is taken:
/// the scale itself half the time, each variant an equal share of the other
/// half (with two or more colours, only the variants that fit as well as
/// the scale or within the threshold). On the harmony side (`harmony`) the
/// draw is made over the scales with `chords`, by their weights, and the
/// tonic moves to the nearest equal-tempered pitch.
#[must_use]
pub fn choose(
    material: &crate::material::OnpuMaterial,
    mapping: &MappingAsset,
    scales: &[ScaleEntry],
    harmony: bool,
) -> Choice {
    use crate::digest::{hash01, pick};
    let seed = material.seed.0;
    let pitches = material_pitches(material, mapping);
    let pool = if harmony {
        chord_scales(scales)
    } else {
        original_scales(scales)
    };
    let pool_scales: Vec<ScaleEntry> = pool.iter().map(|&index| scales[index].clone()).collect();
    let weight_of = |index: usize| {
        u64::from(
            scales[index]
                .chords
                .as_ref()
                .map_or(1000, |chords| chords.weight_milli),
        )
    };
    let draw = |count: usize, salt: &str, members: &[usize]| -> usize {
        if harmony {
            let weights: Vec<u64> = members.iter().map(|&index| weight_of(index)).collect();
            pick_weighted(0, seed, salt, &weights)
        } else {
            pick(0, seed, salt, count)
        }
    };
    let (scale, tonic_cents_hz, path, fit): (usize, f64, u8, Option<Fitted>) = match pitches.len() {
        0 => {
            let low = f64::from(mapping.tonic.visible_low_millihz) / 1000.0;
            // The offset in the octave, rounded to 1/100 cent.
            let cents = (hash01(0, seed, "onpu:tonic") * 120_000.0).round() / 100.0;
            let scale = pool[draw(pool.len(), "onpu:scale", &pool)];
            (scale, low * 2.0_f64.dpowf(cents / 1200.0), 0, None)
        }
        1 => {
            let scale = pool[draw(pool.len(), "onpu:scale", &pool)];
            (scale, pitches[0].2, 1, None)
        }
        _ => {
            // The two heaviest pitches; equal weights keep the lower pitch class first.
            let mut by_weight = pitches.clone();
            by_weight
                .sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.total_cmp(&right.0)));
            let tonics = [by_weight[0].0, by_weight[1].0];
            let weighted: Vec<(f64, f64)> = pitches
                .iter()
                .map(|(class, weight, _)| (*class, *weight))
                .collect();
            let (kept, _) = candidates(
                &pool_scales,
                &tonics,
                &weighted,
                f64::from(mapping.selection.fit_threshold_cents),
                mapping.selection.min_candidates as usize,
            );
            let members: Vec<usize> = kept.iter().map(|candidate| pool[candidate.scale]).collect();
            let chosen = kept[draw(kept.len(), "onpu:scale", &members)];
            let tonic_hz = by_weight
                .iter()
                .find(|(class, _, _)| octave_distance(*class, chosen.tonic_cents) < 1e-9)
                .map_or(by_weight[0].2, |(_, _, hz)| *hz);
            (
                pool[chosen.scale],
                tonic_hz,
                2,
                Some((chosen.tonic_cents, chosen.fit_cents, weighted)),
            )
        }
    };
    if harmony {
        return Choice {
            scale,
            tonic_hz: equal_tempered(tonic_cents_hz),
            path,
        };
    }
    // The scale drawn, or one of its variants.
    let threshold = f64::from(mapping.selection.fit_threshold_cents);
    let fitting: Vec<usize> = variants(scales, scale)
        .into_iter()
        .filter(|&variant| match &fit {
            Some((tonic, fit, weighted)) => {
                fit_cents(&scales[variant], *tonic, weighted) <= fit.max(threshold)
            }
            None => true,
        })
        .collect();
    let mut weights = vec![fitting.len().max(1) as u64];
    weights.extend(std::iter::repeat_n(1, fitting.len()));
    let taken = pick_weighted(0, seed, "onpu:scale.variant", &weights);
    Choice {
        scale: if taken == 0 {
            scale
        } else {
            fitting[taken - 1]
        },
        tonic_hz: tonic_cents_hz,
        path,
    }
}

/// The scale degree (0..=n, n meaning the octave) nearest a colour's pitch
/// above the tonic.
#[must_use]
pub fn nearest_degree(scale: &ScaleEntry, tonic_hz: f64, pitch_hz: f64) -> i32 {
    let above = (pitch_class_cents(pitch_hz) - pitch_class_cents(tonic_hz)).rem_euclid(1200.0);
    let mut best = (f64::INFINITY, 0_i32);
    for (index, degree) in scale
        .degrees_cents
        .iter()
        .copied()
        .chain(std::iter::once(1200.0))
        .enumerate()
    {
        let distance = (above - degree).abs();
        if distance < best.0 {
            best = (distance, index as i32);
        }
    }
    best.1
}
