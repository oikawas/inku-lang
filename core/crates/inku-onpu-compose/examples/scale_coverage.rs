//! For every combination of one to three chromatic colours (41), how many
//! scale traditions stay after the fit (PLAN §8.3 item 4). Colours are taken
//! with equal area; where several pairs of colours could be the two largest,
//! the worst pair is reported.
//!
//! ```text
//! cargo run -p inku-onpu-compose --example scale_coverage
//! ```

use inku_onpu_compose::select::{
    chord_combination_coverage, chromatic_combinations, color_combination_coverage,
};
use inku_onpu_compose::{mapping_asset, scales_asset};

fn main() {
    let mapping = mapping_asset();
    let scales = &scales_asset().scales;
    println!(
        "threshold {} cents, at least {} candidates, {} scales",
        mapping.selection.fit_threshold_cents,
        mapping.selection.min_candidates,
        scales.len()
    );
    println!("colours\t|P|\twithin\tkept\ttraditions(min-max)\tfewest");
    let mut short = 0;
    for colors in chromatic_combinations(mapping) {
        let names: Vec<&str> = colors.iter().map(String::as_str).collect();
        let coverage = color_combination_coverage(mapping, scales, &names);
        if coverage.traditions_min < 2 {
            short += 1;
        }
        println!(
            "{}\t{}\t{}\t{}\t{}-{}\t{}",
            names.join("+"),
            coverage.pitch_classes,
            coverage.within_threshold_min,
            coverage.candidates_min,
            coverage.traditions_min,
            coverage.traditions_max,
            coverage.fewest.join(","),
        );
    }
    println!("combinations with fewer than 2 traditions: {short}");
    // S6c: the harmony side, counting chord classes.
    println!("colours\tchord scales kept\tclasses(min-max)\tfewest");
    let mut short = 0;
    for colors in chromatic_combinations(mapping) {
        let names: Vec<&str> = colors.iter().map(String::as_str).collect();
        let coverage = chord_combination_coverage(mapping, scales, &names);
        if coverage.traditions_min < 2 {
            short += 1;
        }
        println!(
            "{}\t{}\t{}-{}\t{}",
            names.join("+"),
            coverage.candidates_min,
            coverage.traditions_min,
            coverage.traditions_max,
            coverage.fewest.join(","),
        );
    }
    println!("combinations with fewer than 2 chord classes: {short}");
}
