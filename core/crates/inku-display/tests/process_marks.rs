//! The making processes (相の筆 P4a) as pictures: what a reserve leaves bare,
//! and that every process's SVG is inside the Skia support table
//! (`check.rs`: an alpha mask of white content, none on a `<line>`).
//!
//! The pictures are drawn by resvg through `inku-svg-raster`, the Server's
//! rasterizer.

use inku_display::display_svg;
use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile};
use inku_svg_raster::{RasterOptions, rasterize};
use serde_json::{Value, json};

fn svg(score: &Value, profile: SvgProfile) -> String {
    render(RenderRequest {
        score: serde_json::from_value::<Score>(score.clone()).unwrap(),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(7),
            composition_seed: Some(7),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg
}

fn pixels(svg: &str) -> Vec<u8> {
    let output = rasterize(
        svg,
        RasterOptions {
            target_width: Some(1000),
            target_height: Some(1000),
        },
    )
    .unwrap();
    assert_eq!((output.width, output.height), (1000, 1000));
    output.pixels
}

fn at(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * 1000 + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

/// The score: one big square of paint the reserves cut into.
fn work(reserves: &[[f64; 4]]) -> Value {
    let mut instructions = vec![json!({"primitive": "square", "position": [0.05, 0.05],
        "size": [0.9, 0.9], "filled": true, "color": "red", "weight": "gouache"})];
    for [cx, cy, width, height] in reserves {
        instructions.push(json!({"primitive": "ellipse", "center": [cx, cy],
            "size": [width, height], "process": "reserved"}));
    }
    json!({"version": "0.25.0", "instructions": instructions})
}

/// How far a pixel lies from the ellipses, as a signed distance in pixels
/// (negative inside): the nearest ellipse's normalized radius scaled by its
/// shorter radius, which is exact enough at the margins tested.
fn margin(reserves: &[[f64; 4]], x: usize, y: usize) -> f64 {
    reserves
        .iter()
        .map(|[cx, cy, width, height]| {
            let (rx, ry) = (width * 500.0, height * 500.0);
            let (dx, dy) = (x as f64 + 0.5 - cx * 1000.0, y as f64 + 0.5 - cy * 1000.0);
            let radius = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt();
            (radius - 1.0) * rx.min(ry)
        })
        .fold(f64::INFINITY, f64::min)
}

/// A reserve leaves the paper bare inside its shape and the paint as it was
/// outside it. `slack` is how far the touch filter of a Display export may
/// move the edge.
fn check(reserves: &[[f64; 4]], profile: SvgProfile, slack: f64) {
    let with_reserves = pixels(&svg(&work(reserves), profile));
    let without = pixels(&svg(&work(&[]), profile));
    let (mut bare, mut kept) = (0, 0);
    for y in 0..1000 {
        for x in 0..1000 {
            let distance = margin(reserves, x, y);
            if distance < -slack {
                assert_eq!(
                    at(&with_reserves, x, y),
                    [255, 255, 255, 255],
                    "{profile:?} bare at {x},{y}"
                );
                bare += 1;
            } else if distance > slack + 1.0 {
                assert_eq!(
                    at(&with_reserves, x, y),
                    at(&without, x, y),
                    "{profile:?} paint kept at {x},{y}"
                );
                kept += 1;
            }
        }
    }
    assert!(bare > 1000 && kept > 100_000, "{bare} {kept}");
}

#[test]
fn a_reserve_leaves_no_paint_inside_its_shape_and_no_loss_outside() {
    let one = [[0.5, 0.5, 0.4, 0.2]];
    check(&one, SvgProfile::Editable, 1.0);
    check(&one, SvgProfile::Live, 1.0);
    // A Display export's touch filter moves an edge by up to 3 px.
    check(&one, SvgProfile::Display, 4.0);
}

#[test]
fn reserves_apart_overlapping_and_side_by_side_leave_the_union_bare() {
    let sets: [Vec<[f64; 4]>; 3] = [
        vec![[0.3, 0.3, 0.2, 0.15], [0.7, 0.7, 0.2, 0.15]],
        vec![[0.45, 0.5, 0.3, 0.2], [0.58, 0.5, 0.3, 0.2]],
        vec![
            [0.3, 0.5, 0.2, 0.2],
            [0.5, 0.5, 0.2, 0.2],
            [0.7, 0.5, 0.2, 0.2],
        ],
    ];
    for reserves in &sets {
        // The shape is a polygon of the ellipse, so its edge lies up to 2 px inside.
        check(reserves, SvgProfile::Editable, 2.5);
        check(reserves, SvgProfile::Live, 2.5);
    }
}

#[test]
fn every_process_is_inside_the_skia_table() {
    let work = json!({"version": "0.25.0", "instructions": [
        {"primitive": "square", "position": [0.1, 0.1], "size": [0.4, 0.3], "filled": true,
         "color": "red", "weight": "gouache", "process": "scraped"},
        {"primitive": "line", "from": [0.1, 0.8], "to": [0.9, 0.8], "color": "black",
         "process": "scraped"},
        {"primitive": "free_line", "from": [0.1, 0.9], "to": [0.9, 0.9], "color": "black",
         "process": "scraped"},
        {"primitive": "circle", "center": [0.7, 0.3], "radius": 0.1, "filled": true,
         "color": "blue", "process": "restated"},
        {"primitive": "cloudform", "center": [0.3, 0.6], "size": [0.3, 0.2], "filled": true,
         "color": "green", "process": "restated"},
        {"primitive": "ellipse", "center": [0.3, 0.2], "size": [0.2, 0.1], "process": "reserved"},
        {"primitive": "ellipse", "center": [0.35, 0.2], "size": [0.2, 0.1], "process": "reserved"},
    ]});
    for profile in [SvgProfile::Display, SvgProfile::Live, SvgProfile::Editable] {
        let drawn = svg(&work, profile);
        assert!(drawn.contains("process-reserve") && drawn.contains("process-scrape-0-0"));
        if let Err(error) = display_svg(&drawn) {
            panic!("{profile:?}: outside the Skia table: {error}");
        }
    }
}

#[test]
fn a_scraped_mark_only_loses_paint() {
    let plain = json!({"version": "0.25.0", "instructions": [
        {"primitive": "square", "position": [0.2, 0.2], "size": [0.6, 0.5], "filled": true,
         "color": "red", "weight": "gouache"}]});
    let mut scraped = plain.clone();
    scraped["instructions"][0]["process"] = json!("scraped");
    for profile in [SvgProfile::Editable, SvgProfile::Live] {
        let before = pixels(&svg(&plain, profile));
        let after = pixels(&svg(&scraped, profile));
        let mut changed = 0;
        for (a, b) in before.chunks(4).zip(after.chunks(4)) {
            // Red paint on white: taking paint away raises green and blue.
            assert!(
                u16::from(b[1]) + 1 >= u16::from(a[1]) && u16::from(b[2]) + 1 >= u16::from(a[2]),
                "{profile:?}: paint added"
            );
            if a != b {
                changed += 1;
            }
        }
        assert!(
            changed > 5_000,
            "{profile:?}: the knife took {changed} pixels"
        );
        // Paint remains too: the scraping is not an erasure.
        assert!(after.chunks(4).any(|p| p[1] < 120), "{profile:?}");
    }
}
