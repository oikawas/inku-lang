//! Flat fills as pictures: a wash lies on its shape.
//!
//! The pictures are drawn by resvg through `inku-svg-raster`, the Server's
//! rasterizer.

use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile};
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
/// square of its size, on the page's axes even when the shape was turned.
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
