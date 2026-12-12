//! PLAN §8.3 item 4: for every combination of one to three chromatic colours,
//! at least two scale traditions stay to choose from (the same computation as
//! `examples/scale_coverage.rs`).

use inku_onpu_compose::select::{
    chord_combination_coverage, chromatic_combinations, color_combination_coverage,
};
use inku_onpu_compose::{mapping_asset, scales_asset};

#[test]
fn every_colour_combination_keeps_two_traditions() {
    let mapping = mapping_asset();
    let scales = &scales_asset().scales;
    let combinations = chromatic_combinations(mapping);
    assert_eq!(combinations.len(), 41);
    let short: Vec<String> = combinations
        .iter()
        .filter(|colors| {
            let names: Vec<&str> = colors.iter().map(String::as_str).collect();
            color_combination_coverage(mapping, scales, &names).traditions_min < 2
        })
        .map(|colors| colors.join("+"))
        .collect();
    assert!(short.is_empty(), "{short:?}");
}

/// S6c: on the harmony side too, every combination keeps scales of at
/// least two chord classes (a major and a minor one, or so).
#[test]
fn every_colour_combination_keeps_two_chord_classes() {
    let mapping = mapping_asset();
    let scales = &scales_asset().scales;
    let short: Vec<String> = chromatic_combinations(mapping)
        .iter()
        .filter(|colors| {
            let names: Vec<&str> = colors.iter().map(String::as_str).collect();
            chord_combination_coverage(mapping, scales, &names).traditions_min < 2
        })
        .map(|colors| colors.join("+"))
        .collect();
    assert!(short.is_empty(), "{short:?}");
}

/// The light pitches of PLAN §4.6: c/λ, 40 octaves down.
#[test]
fn light_pitches_are_the_wavelengths_forty_octaves_down() {
    use inku_onpu_compose::select::light_pitch_hz;
    for (nm, hz) in [
        (680, 401.0),
        (610, 447.0),
        (580, 470.1),
        (530, 514.5),
        (470, 580.1),
    ] {
        assert!(
            (light_pitch_hz(nm) - hz).abs() < 0.05,
            "{nm}: {}",
            light_pitch_hz(nm)
        );
    }
    assert!((light_pitch_hz(750) - 363.5).abs() < 0.05);
}
