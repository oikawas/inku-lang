//! The Skia scene (`--features skia`, macOS):
//!
//! C1: public works drawn whole match Chrome's pictures of them, fixed once.
//! C2: each compatibility rewrite makes Skia draw what Chrome draws, and without it
//!     Skia does not.
//! C4: a work drawn in tiles on several threads matches the work drawn in one piece.
//!
//! The yardstick is the author's (2026-10-06): both pictures over white, every 16px
//! block's mean difference at most 16, and at most 0.5% of pixels differing by more
//! than 32 in a channel.
#![cfg(feature = "skia")]

use inku_display::geometry::{TILE_SIDE, tiles};
use inku_display::{RasterOptions, RasterOutput, RasterRegionOptions, prepare_scene};
use skia_safe::svg::Dom;
use skia_safe::{AlphaType, ColorType, Data, FontMgr, Image, ImageInfo};

#[path = "common/difference.rs"]
mod comparison;
use comparison::{difference, over_white};

fn data(path: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/{path}", env!("CARGO_MANIFEST_DIR"))).expect(path)
}

/// RGB over white, from Chrome's PNG.
fn chrome(path: &str) -> (usize, usize, Vec<[f64; 3]>) {
    let image = Image::from_encoded(Data::new_copy(&data(path))).expect(path);
    let (width, height) = (image.width() as usize, image.height() as usize);
    let info = ImageInfo::new(
        image.dimensions(),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let mut bytes = vec![0u8; width * height * 4];
    assert!(image.read_pixels(
        &info,
        &mut bytes,
        width * 4,
        (0, 0),
        skia_safe::image::CachingHint::Disallow
    ));
    let pixels = bytes
        .chunks(4)
        .map(|p| {
            let alpha = f64::from(p[3]) / 255.0;
            [0, 1, 2].map(|i| f64::from(p[i]) * alpha + 255.0 * (1.0 - alpha))
        })
        .collect();
    (width, height, pixels)
}

fn whole(svg: &str, width: usize, height: usize) -> RasterOutput {
    let scene = prepare_scene(svg).expect("the work is inside the support table");
    let output = scene
        .rasterize(RasterOptions {
            target_width: Some(width as u32),
            target_height: Some(height as u32),
        })
        .unwrap();
    assert_eq!(
        (output.width as usize, output.height as usize),
        (width, height)
    );
    output
}

/// Skia drawing the stored SVG as it is, without the support check or the rewrite.
fn unrewritten(svg: &str, width: usize, height: usize) -> Vec<[f64; 3]> {
    let mut dom = Dom::from_str(svg, FontMgr::empty()).expect("Skia reads it");
    dom.set_container_size((width as f32, height as f32));
    let info = ImageInfo::new(
        (width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let mut pixels = vec![0; width * height * 4];
    {
        let canvas =
            skia_safe::Canvas::from_raster_direct(&info, &mut pixels, width * 4, None).unwrap();
        dom.render(&canvas);
    }
    over_white(&RasterOutput {
        width: width as u32,
        height: height as u32,
        stride: width as u32 * 4,
        pixel_format: inku_display::PIXEL_FORMAT_RGBA8_PREMULTIPLIED,
        pixels,
    })
}

/// C1. Chrome 154.0.8037.98, `<img>`, `--disable-gpu`, device scale 1 (stage 1).
#[test]
fn public_works_match_chrome() {
    let mut compared = Vec::new();
    for id in ["p00", "p02", "p07", "p11"] {
        let svg = String::from_utf8(data(&format!("public/{id}.svg"))).unwrap();
        let (width, height, reference) = chrome(&format!("public/{id}-chrome.png"));
        let drawn = over_white(&whole(&svg, width, height));
        let difference = difference(width, height, &drawn, &reference);
        eprintln!("{id}: {difference:?}");
        assert!(difference.passes(), "{id}: {difference:?}");
        compared.push(id);
    }
    assert_eq!(compared.len(), 4);
}

/// I-725. The PNG's noise (resvg) is the screen's: the same place in the noise at
/// every scale, and the same seed however large.
#[test]
fn the_raster_reads_noise_where_the_screen_does() {
    for seed in ["11", "253038826", "2507964452"] {
        for side in [130, 200, 400] {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200"><filter id="f" filterUnits="userSpaceOnUse" x="20" y="40" width="160" height="120" color-interpolation-filters="sRGB"><feTurbulence type="fractalNoise" baseFrequency="0.42 0.56" numOctaves="2" seed="{seed}"/><feColorMatrix type="matrix" values="1 0 0 0 0 0 1 0 0 0 0 0 1 0 0 0 0 0 0 1"/></filter><rect width="200" height="200" filter="url(#f)"/></svg>"##
            );
            let screen = over_white(&whole(&svg, side, side));
            let raster = over_white(
                &inku_svg_raster::rasterize(
                    &svg,
                    RasterOptions {
                        target_width: Some(side as u32),
                        target_height: Some(side as u32),
                    },
                )
                .unwrap(),
            );
            // The two round the noise's bytes differently; another place in the
            // noise, or another seed, moves most pixels by more than 32 levels.
            let changes: Vec<f64> = screen
                .iter()
                .zip(&raster)
                .map(|(a, b)| [0, 1, 2].map(|i| (a[i] - b[i]).abs()))
                .map(|change| change.into_iter().fold(0.0, f64::max))
                .collect();
            let largest = changes.iter().copied().fold(0.0, f64::max);
            let beyond = changes.iter().filter(|change| **change > 4.0).count();
            assert!(
                largest <= 12.0 && beyond * 100 < changes.len(),
                "seed {seed}, {side} px: {beyond} pixels beyond 4 levels, {largest} at most"
            );
        }
    }
}

/// I-802. A filter in a turned group is drawn unturned and then turned, by the
/// screen and by the PNG. Both must lay the unturned pixels on the same grid, or a
/// fine grain is another grain.
#[test]
fn the_raster_turns_a_grain_as_the_screen_does() {
    const GRAIN: &str = r#"<feTurbulence type="fractalNoise" baseFrequency="0.666667 0.5" numOctaves="3" seed="49485" result="noise"/><feColorMatrix in="noise" type="matrix" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0 0 0" result="level"/><feComponentTransfer in="level" result="cut"><feFuncA type="linear" slope="5" intercept="-1.690604"/></feComponentTransfer><feComposite in="SourceGraphic" in2="cut" operator="in"/>"#;
    const SHAKE: &str = r#"<feTurbulence type="fractalNoise" baseFrequency="0.45" numOctaves="2" seed="37" result="noise"/><feDisplacementMap in="SourceGraphic" in2="noise" scale="6"/>"#;
    let mut far = Vec::new();
    for (name, filter) in [("grain", GRAIN), ("shake", SHAKE)] {
        for turn in [
            "rotate(30 100 100)",
            "rotate(-71.3 96.4 103.7)",
            "rotate(90 100.3 100)",
            // Not a turned layer for the screen, though its sine is not 0 in floats.
            "rotate(180 100.3 98.85)",
            "translate(3.37 5.61) skewX(18)",
        ] {
            for side in [200, 203, 300] {
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200"><filter id="f" x="-10%" y="-10%" width="120%" height="120%" color-interpolation-filters="sRGB">{filter}</filter><rect width="200" height="200" fill="#fff"/><g transform="{turn}"><path d="M50 50H150V150H50ZM60 60V140H75V60ZM90 60V140H105V60Z" fill-rule="evenodd" fill="#224" filter="url(#f)"/></g></svg>"##
                );
                let screen = over_white(&whole(&svg, side, side));
                let raster = over_white(
                    &inku_svg_raster::rasterize(
                        &svg,
                        RasterOptions {
                            target_width: Some(side as u32),
                            target_height: Some(side as u32),
                        },
                    )
                    .unwrap(),
                );
                let beyond = screen
                    .iter()
                    .zip(&raster)
                    .filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 32.0))
                    .count();
                eprintln!("{name}, {turn}, {side} px: {beyond} of {}", screen.len());
                far.push((beyond * 1000 > screen.len(), name, turn, side, beyond));
            }
        }
    }
    far.retain(|case| case.0);
    assert!(far.is_empty(), "{far:?}");
}

/// C2. Each small SVG needs its rewrite: Skia matches Chrome with it and not without.
#[test]
fn each_rewrite_is_needed_to_match_chrome() {
    for name in [
        "pattern-href",
        "use-href",
        "ellipse-gradient",
        "seed",
        "alpha-mask-white",
    ] {
        let svg = String::from_utf8(data(&format!("compat/{name}.svg"))).unwrap();
        let (width, height, reference) = chrome(&format!("compat/{name}-chrome.png"));
        let rewritten = difference(
            width,
            height,
            &over_white(&whole(&svg, width, height)),
            &reference,
        );
        let plain = difference(width, height, &unrewritten(&svg, width, height), &reference);
        eprintln!("{name}: rewritten {rewritten:?}, as stored {plain:?}");
        assert!(rewritten.passes(), "{name}: {rewritten:?}");
        assert!(
            !plain.passes(),
            "{name} matches Chrome without the rewrite: {plain:?}"
        );
    }
}

/// C2, the control: with only `href` fixed, a white alpha mask matches Chrome and a grey
/// one does not, because Skia reads every mask as luminance. The support check sends
/// the grey one to resvg.
#[test]
fn a_grey_alpha_mask_would_not_match_chrome() {
    let href_only = |svg: &str| {
        svg.replacen(
            "<svg ",
            "<svg xmlns:xlink=\"http://www.w3.org/1999/xlink\" ",
            1,
        )
        .replace(" href=", " xlink:href=")
    };
    for (name, matches) in [("alpha-mask-white", true), ("alpha-mask-gray", false)] {
        let svg = String::from_utf8(data(&format!("compat/{name}.svg"))).unwrap();
        let (width, height, reference) = chrome(&format!("compat/{name}-chrome.png"));
        let drawn = difference(
            width,
            height,
            &unrewritten(&href_only(&svg), width, height),
            &reference,
        );
        eprintln!("{name}: {drawn:?}");
        assert_eq!(drawn.passes(), matches, "{name}: {drawn:?}");
    }
}

/// The two linear gradients the core writes, drawn large without noise (2026-10-12):
/// the ink-wash ground's bands and the computer fill. Each matches Chrome (154.0.8037.99,
/// drawn as for C1), and the control, the same SVG with its gradient fills removed, does
/// not: the yardstick sees the gradients.
#[test]
fn linear_gradients_match_chrome() {
    for (name, gradients) in [
        (
            "linear-gradient-wash",
            ["ground_ink_wash_gradient_0", "ground_ink_wash_gradient_1"],
        ),
        (
            "linear-gradient-field",
            ["tool-fill-0-0-field", "tool-fill-0-1-field"],
        ),
    ] {
        let svg = String::from_utf8(data(&format!("compat/{name}.svg"))).unwrap();
        let (width, height, reference) = chrome(&format!("compat/{name}-chrome.png"));
        let drawn = difference(
            width,
            height,
            &over_white(&whole(&svg, width, height)),
            &reference,
        );
        let without = gradients.iter().fold(svg.clone(), |svg, id| {
            assert!(svg.contains(&format!("url(#{id})")), "{name}: {id}");
            svg.replace(&format!("url(#{id})"), "none")
        });
        let control = difference(
            width,
            height,
            &over_white(&whole(&without, width, height)),
            &reference,
        );
        eprintln!("{name}: {drawn:?}, without the gradients {control:?}");
        assert!(drawn.passes(), "{name}: {drawn:?}");
        assert!(
            !control.passes(),
            "{name} matches Chrome without its gradients: {control:?}"
        );
    }
}

/// The canvas ground's dashed threads write `stroke-dashoffset` (2026-10-17, I-723),
/// here drawn large and dark. Skia shifts the dashes as Chrome (155.0.8059.80, drawn as
/// for C1) does, and the control, the same SVG without its offsets, does not match:
/// the yardstick sees the offset.
#[test]
fn dash_offsets_match_chrome() {
    let svg = String::from_utf8(data("compat/dash-offset.svg")).unwrap();
    let (width, height, reference) = chrome("compat/dash-offset-chrome.png");
    let drawn = difference(
        width,
        height,
        &over_white(&whole(&svg, width, height)),
        &reference,
    );
    let offsets = ["75", "190", "125"];
    let without = offsets.iter().fold(svg.clone(), |svg, offset| {
        let attribute = format!(r#" stroke-dashoffset="{offset}""#);
        assert!(svg.contains(&attribute), "{attribute}");
        svg.replace(&attribute, "")
    });
    let control = difference(
        width,
        height,
        &over_white(&whole(&without, width, height)),
        &reference,
    );
    eprintln!("dash-offset: {drawn:?}, without the offsets {control:?}");
    assert!(drawn.passes(), "{drawn:?}");
    assert!(
        !control.passes(),
        "matches Chrome without its offsets: {control:?}"
    );
}

/// The painting knife's thinning uses coordinates in user space (2026-11-01).
/// Removing the units restores objectBoundingBox, changing the fade. Chrome's
/// picture is captured once as for C1; the control must fail the same yardstick.
#[test]
fn user_space_gradients_match_chrome() {
    attribute_matches_chrome(
        "user-space-gradient",
        r#" gradientUnits="userSpaceOnUse""#,
        2,
    );
}

/// Etching lines and the media's ridges join with round corners (2026-11-01).
/// Thick, acute corners make the default miter visibly different from Chrome's
/// round joins, while retaining the core's round line caps.
#[test]
fn round_joins_match_chrome() {
    attribute_matches_chrome("round-join", r#" stroke-linejoin="round""#, 1);
}

fn attribute_matches_chrome(name: &str, attribute: &str, count: usize) {
    let svg = String::from_utf8(data(&format!("compat/{name}.svg"))).unwrap();
    assert_eq!(svg.matches(attribute).count(), count, "{name}: {attribute}");
    let (width, height, reference) = chrome(&format!("compat/{name}-chrome.png"));
    let drawn = difference(
        width,
        height,
        &over_white(&whole(&svg, width, height)),
        &reference,
    );
    let without = svg.replace(attribute, "");
    let control = difference(
        width,
        height,
        &over_white(&whole(&without, width, height)),
        &reference,
    );
    eprintln!("{name}: {drawn:?}, without {attribute} {control:?}");
    assert!(drawn.passes(), "{name}: {drawn:?}");
    assert!(
        !control.passes(),
        "{name} matches Chrome without {attribute}: {control:?}"
    );
}

/// C4. 512px tiles drawn on eight threads from one scene, stitched, against one piece
/// (stage 1: the window's position changes filter results slightly, so not identical).
#[test]
fn tiles_match_the_whole() {
    for (id, side) in [("p07", 1000u32), ("p11", 2000)] {
        let svg = String::from_utf8(data(&format!("public/{id}.svg"))).unwrap();
        let scene = prepare_scene(&svg).unwrap();
        let canvas = RasterRegionOptions {
            full_width: side,
            full_height: side,
            x: 0,
            y: 0,
            width: side,
            height: side,
        };
        let one = scene.region(canvas).unwrap();
        let plan = tiles(canvas, TILE_SIDE);
        let drawn: Vec<(RasterRegionOptions, RasterOutput)> = std::thread::scope(|scope| {
            let workers: Vec<_> = plan
                .chunks(plan.len().div_ceil(8))
                .map(|chunk| {
                    let scene = &scene;
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|tile| (*tile, scene.region(*tile).unwrap()))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().unwrap())
                .collect()
        });
        let side = side as usize;
        let mut stitched = vec![0; side * side * 4];
        for (tile, output) in &drawn {
            for row in 0..tile.height as usize {
                let at = ((tile.y as usize + row) * side + tile.x as usize) * 4;
                let from = row * output.stride as usize;
                stitched[at..at + output.width as usize * 4]
                    .copy_from_slice(&output.pixels[from..from + output.width as usize * 4]);
            }
        }
        let stitched = RasterOutput {
            pixels: stitched,
            ..one.clone()
        };
        let difference = difference(side, side, &over_white(&stitched), &over_white(&one));
        eprintln!("{id} at {side}px in {} tiles: {difference:?}", drawn.len());
        assert_eq!(drawn.len(), side.div_ceil(TILE_SIDE as usize).pow(2));
        assert!(difference.passes(), "{id}: {difference:?}");
    }
}

/// A work split into three pictures around held things (`LayerPart`), each drawn by
/// Skia on nothing and laid over each other, against the work drawn whole.
#[test]
fn three_layers_make_the_whole_picture() {
    use inku_pipeline::core_boundary::{ClipPolicy, render_saved_score_layer};
    use inku_render::render::{LayerPart, render};
    use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
    use serde_json::json;

    let dot = |x: f64, y: f64, width: f64, height: f64, color: &str, weight: &str| {
        json!({"primitive": "ellipse", "center": [x, y], "size": [width, height],
            "filled": true, "color": color, "weight": weight})
    };
    let line = |from: [f64; 2], to: [f64; 2], color: &str, weight: &str| json!({"primitive": "line", "from": from, "to": to, "color": color, "weight": weight});
    // A flower over its shadow with snow on it, an umbrella whose cloth is held
    // between its shadow and its bones, and a print under its plate tone.
    let mut camellia = vec![
        dot(0.52, 0.62, 0.4, 0.2, "gray", "watercolor"),
        dot(0.5, 0.5, 0.35, 0.35, "red", "gouache"),
        dot(0.5, 0.5, 0.1, 0.1, "yellow", "pencil"),
    ];
    camellia.extend((0..12).map(|i| {
        let (x, y) = (0.1 + f64::from(i) * 0.07, 0.2 + f64::from(i * 5 % 7) * 0.08);
        dot(x, y, 0.03, 0.03, "white", "gouache")
    }));
    let mut umbrella = vec![
        dot(0.5, 0.8, 0.5, 0.1, "gray", "watercolor"),
        json!({"primitive": "triangle", "position": [0.2, 0.2], "size": [0.6, 0.3],
            "filled": true, "color": "red", "weight": "watercolor"}),
    ];
    umbrella
        .extend([0.25, 0.4, 0.6, 0.75].map(|x| line([0.5, 0.2], [x, 0.5], "black", "brush_thin")));
    let print = vec![
        line([0.1, 0.3], [0.9, 0.35], "black", "burin"),
        dot(0.5, 0.5, 0.3, 0.2, "black", "burin"),
        line([0.1, 0.5], [0.9, 0.6], "black", "drypoint"),
    ];
    let dimensions = [
        "logical_objects",
        "primitive_marks",
        "object_templates",
        "maximum_per_template_primitive_marks",
        "maximum_resolved_count",
        "template_nodes",
        "anchor_instances",
        "transform_instances",
        "placement_instances",
        "fill_instances",
    ];
    let maximum: serde_json::Map<_, _> = dimensions
        .map(|name| (name.to_owned(), json!(400)))
        .into_iter()
        .collect();
    let budget = json!({"maximum": maximum});
    let hard =
        serde_json::from_value(json!({"identity": "test", "budget": budget.clone()})).unwrap();
    let operational = serde_json::from_value(budget).unwrap();
    let clip: ClipPolicy = serde_json::from_value(json!({"tolerance_pixels": 0.1,
        "max_nodes": "1000", "max_path_elements": "1000", "max_flattened_points": "1000",
        "max_work": "1000", "max_output_vertices": "1000"}))
    .unwrap();
    for (name, background, instructions, held) in [
        ("camellia", "blue", camellia, vec![0, 1, 2]),
        ("umbrella", "white", umbrella, vec![1]),
        ("print", "white", print, vec![1]),
    ] {
        let request = RenderRequest {
            score: serde_json::from_value(json!({"version": "0.25.0",
                "background": background, "instructions": instructions}))
            .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".to_owned(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(7),
                composition_seed: Some(7),
                wild: false,
                error_policy: Default::default(),
            },
        };
        let svg = render(request.clone()).unwrap().svg;
        let one = whole(&svg, 1000, 1000);
        let mut stack = vec![0u8; one.pixels.len()];
        for part in [LayerPart::Below, LayerPart::Held, LayerPart::Above] {
            let layer = render_saved_score_layer(
                request.clone(),
                &hard,
                operational,
                clip,
                None,
                &[],
                &held,
                part,
            )
            .unwrap()
            .unwrap();
            let layer = whole(&layer.svg, 1000, 1000);
            for (under, over) in stack
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(layer.pixels.as_chunks::<4>().0)
            {
                let through = 255 - u32::from(over[3]);
                for (under, over) in under.iter_mut().zip(over) {
                    let kept = (u32::from(*under) * through + 127) / 255;
                    *under = (u32::from(*over) + kept).min(255) as u8;
                }
            }
        }
        let stack = RasterOutput {
            pixels: stack,
            ..one.clone()
        };
        let difference = difference(1000, 1000, &over_white(&stack), &over_white(&one));
        eprintln!("{name}: {difference:?}");
        assert_eq!(svg.contains("layer_15_plate_tone"), name == "print");
        assert!(difference.passes(), "{name}: {difference:?}");
        // Stricter than Chrome's yardstick: both pictures are Skia's.
        assert!(difference.worst_block < 2.0, "{name}: {difference:?}");
    }
}
