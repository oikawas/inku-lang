//! Every mark and every work has its own grain (render engine 116): a renderer
//! reads a `feTurbulence` seed as an `f32`, exact only up to 2^24.

use std::collections::BTreeSet;

use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile};
use serde_json::json;

/// The noise seeds of three dots of `weight` with an ink spread.
fn seeds(weight: &str, render_seed: u64) -> BTreeSet<u64> {
    let dot = |x: f64| {
        json!({"primitive": "circle", "center": [x, 0.5], "radius": 0.1, "color": "blue",
            "weight": weight, "filled": true, "ink_spread": "bleed"})
    };
    let score = json!({"version": "0.27.0", "background": "white",
        "instructions": [dot(0.2), dot(0.5), dot(0.8)]});
    let svg = render(RenderRequest {
        score: serde_json::from_value::<Score>(score).unwrap(),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(render_seed.into()),
            composition_seed: Some(render_seed.into()),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    svg.split("<feTurbulence")
        .skip(1)
        .map(|noise| {
            let value = noise.split(" seed=\"").nth(1).expect("a seed");
            value[..value.find('"').unwrap()].parse().expect("a number")
        })
        .collect()
}

#[test]
fn seeds_stay_distinct_where_a_renderer_reads_them_exactly() {
    // The low 32 bits lie below 2^24, between it and 2^31, and past 2^31.
    let works = [
        1_000_000,
        1_900_000_000,
        2_507_964_452,
        (7 << 32) + 4_000_000_000,
    ];
    for weight in ["pencil", "chalk"] {
        let mut all = BTreeSet::new();
        let mut count = 0;
        for work in works {
            let seeds = seeds(weight, work);
            assert!(seeds.len() >= 3, "{weight}, {work}: {seeds:?}");
            assert!(
                seeds.iter().all(|seed| *seed < 1 << 24),
                "{weight}, {work}: {seeds:?}"
            );
            // The tool's own texture has the same small seed in every work.
            let own: Vec<_> = seeds.into_iter().filter(|seed| *seed > 9_973).collect();
            count += own.len();
            all.extend(own);
        }
        assert_eq!(all.len(), count, "{weight}: two works share a seed");
    }
}
