//! Flat fills as pictures: a wash lies on its shape, a faint fill thins its
//! whole face, and the face a pair of arcs encloses is as dense as a circle's.
//!
//! The pictures are drawn by resvg through `inku-svg-raster`, the Server's
//! rasterizer.

use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile, Weight};
use inku_svg_raster::{RasterOptions, rasterize};
use serde_json::{Value, json};

const SIDE: usize = 500;

/// How dark each pixel is, 0 for the white paper to 255, on a 500 pixel square.
fn ink(instructions: &Value, profile: SvgProfile, seed: u64) -> Vec<f64> {
    let score = json!({"version": "0.27.0", "background": "white", "instructions": instructions});
    let svg = render(RenderRequest {
        score: serde_json::from_value::<Score>(score).unwrap(),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(seed.into()),
            composition_seed: Some(seed.into()),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    let side = SIDE as u32;
    let output = rasterize(
        &svg,
        RasterOptions {
            target_width: Some(side),
            target_height: Some(side),
        },
    )
    .unwrap();
    output
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| 255.0 - (f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2])) / 3.0)
        .collect()
}

/// The centre of the ink, from the middle of the paper, in canvas units.
fn drift(ink: &[f64]) -> (f64, f64) {
    let (mut x, mut y, mut total) = (0.0, 0.0, 0.0);
    for (index, ink) in ink.iter().enumerate().filter(|(_, ink)| **ink > 8.0) {
        x += ink * ((index % SIDE) as f64 + 0.5);
        y += ink * ((index / SIDE) as f64 + 0.5);
        total += ink;
    }
    let unit = 1000.0 / SIDE as f64;
    (x / total * unit - 500.0, y / total * unit - 500.0)
}

/// The mean ink of the middle 70 by 50 pixels.
fn middle(ink: &[f64]) -> f64 {
    let rows = 225..275;
    let sum: f64 = rows
        .clone()
        .map(|y| ink[y * SIDE + 215..y * SIDE + 285].iter().sum::<f64>())
        .sum();
    sum / (rows.len() * 70) as f64
}

fn circle(weight: &str, intensity: &str) -> Value {
    json!([{"primitive": "circle", "center": [0.5, 0.5], "radius": 0.15, "color": "blue",
            "weight": weight, "filled": true, "surface_intensity": intensity}])
}

/// Two arcs that close a lens over the middle of the paper.
fn pair(weight: &str, intensity: &str) -> Value {
    let arc = json!({"primitive": "arc", "center": [0.5, 0.65], "radius": 0.3,
        "angle_start": 30, "angle_end": 150, "color": "blue", "weight": weight});
    let mut follower = arc.clone();
    follower["filled"] = true.into();
    follower["surface_intensity"] = intensity.into();
    follower["relation"] = json!({"type": "touching", "target_instruction_index": 0,
        "position_authority": "named_movable",
        "touching_constraints": {"dimensions_fixed": true, "direction_fixed": false}});
    json!([arc, follower])
}

/// The displacement that frays a wash's edge carried it right and down by the
/// square of its size, along the shape's own axes when it was turned.
#[test]
fn a_wash_lies_on_its_shape() {
    let square = |turn: f64| {
        json!([{"primitive": "square", "position": [0.3, 0.3], "size": [0.4, 0.4],
                "rotation": turn, "color": "blue", "weight": "watercolor", "filled": true}])
    };
    for (name, shape) in [
        ("circle", circle("watercolor", "normal")),
        ("pair", pair("watercolor", "normal")),
        ("square", square(0.0)),
        ("turned square", square(180.0)),
    ] {
        let seeds = 1..=4;
        let count = seeds.clone().count() as f64;
        let (x, y) = seeds
            .map(|seed| drift(&ink(&shape, SvgProfile::Display, seed)))
            .fold((0.0, 0.0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
        let (x, y) = (x / count, y / count);
        assert!(x.abs() < 8.0 && y.abs() < 8.0, "{name}: {x} {y}");
    }
}

/// The pair's fill took the intensity twice, and Compat's plain face of the
/// media that own their marks took none in a closed shape.
#[test]
fn a_pair_of_arcs_is_as_dense_as_a_circle() {
    for &weight in Weight::ALL {
        // A tool's grain differs from place to place; a wash's blooms are as
        // wide as the part measured, so it is measured in several works.
        let seeds = if weight == Weight::Watercolor {
            1..=6
        } else {
            71..=71
        };
        for profile in [SvgProfile::Display, SvgProfile::Compat] {
            let dense = |shape: Value| {
                let count = seeds.clone().count() as f64;
                let sum: f64 = seeds
                    .clone()
                    .map(|seed| middle(&ink(&shape, profile, seed)))
                    .sum();
                sum / count
            };
            for intensity in ["faint", "dense"] {
                let name = format!("{} {profile:?} {intensity}", weight.as_str());
                let one = dense(circle(weight.as_str(), intensity));
                let other = dense(pair(weight.as_str(), intensity));
                let ratio = other / one;
                assert!((0.7..1.35).contains(&ratio), "{name}: {one} {other}");
                if intensity == "faint" {
                    let normal = dense(circle(weight.as_str(), "normal"));
                    assert!(one < normal * 0.95, "{name}: {one} of {normal}");
                }
            }
        }
    }
}

/// A faint oil fill lets the paper through and keeps its passes; its body lay
/// opaque under them.
#[test]
fn a_faint_oil_fill_lets_the_paper_through() {
    let shapes = [
        json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.15}),
        json!({"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.4, 0.3]}),
        json!({"primitive": "square", "position": [0.35, 0.35], "size": [0.3, 0.3]}),
        json!({"primitive": "triangle", "position": [0.2, 0.2], "size": [0.6, 0.45]}),
        json!({"primitive": "polygon", "center": [0.5, 0.5], "radius": 0.17, "sides": 6}),
        json!({"primitive": "cloudform", "center": [0.5, 0.5], "size": [0.5, 0.4]}),
        json!({"primitive": "point", "center": [0.5, 0.5], "radius": 0.15}),
        // The body of the crescent, its left part, brought to the middle.
        json!({"primitive": "arc", "arc_form": "crescent", "center": [0.85, 0.5], "size": [0.9, 0.9]}),
    ];
    for shape in shapes {
        for profile in [SvgProfile::Display, SvgProfile::Compat] {
            let draw = |intensity: &str| {
                let mut mark = shape.clone();
                mark["color"] = "blue".into();
                mark["weight"] = "oil_paint".into();
                mark["filled"] = true.into();
                mark["surface_intensity"] = intensity.into();
                ink(&json!([mark]), profile, 71)
            };
            let (normal, faint) = (draw("normal"), draw("faint"));
            let share = middle(&faint) / middle(&normal);
            assert!(
                (0.45..0.65).contains(&share),
                "{shape} {profile:?}: {share}"
            );
            let mut tones = (225..275)
                .flat_map(|y| faint[y * SIDE + 215..y * SIDE + 285].iter())
                .map(|ink| ink.round() as i64)
                .collect::<Vec<_>>();
            tones.sort_unstable();
            tones.dedup();
            assert!(tones.len() > 2, "{shape} {profile:?}: {tones:?}");
        }
    }
}

/// Count four-connected patches of at least six pixels, ignoring isolated
/// specks at the edge of the wash.
#[test]
fn a_large_watercolor_square_keeps_its_edge_on_the_body() {
    let square = json!([{"primitive":"square", "position":[0.2,0.2], "size":[0.6,0.6],
                         "color":"blue", "weight":"watercolor", "filled":true}]);
    let mut wet: Vec<_> = ink(&square, SvgProfile::Display, 11)
        .into_iter()
        .map(|darkness| darkness > 16.0)
        .collect();
    let mut patches = Vec::new();
    for i in 0..wet.len() {
        if !std::mem::take(&mut wet[i]) {
            continue;
        }
        let mut stack = vec![i];
        let mut area = 0;
        while let Some(p) = stack.pop() {
            area += 1;
            for q in [
                p.checked_sub(SIDE),
                (p + SIDE < wet.len()).then_some(p + SIDE),
                (p % SIDE != 0).then(|| p - 1),
                (p % SIDE + 1 < SIDE).then_some(p + 1),
            ]
            .into_iter()
            .flatten()
            {
                if std::mem::take(&mut wet[q]) {
                    stack.push(q);
                }
            }
        }
        if area >= 6 {
            patches.push(area);
        }
    }
    assert_eq!(patches.len(), 1, "patch areas: {patches:?}");
}
