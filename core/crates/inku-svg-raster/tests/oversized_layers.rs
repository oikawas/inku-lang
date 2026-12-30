//! A layer's size limit is told from the layer it is used in, not from the canvas
//! (INKU_PATCHES.md, the layer limit patch; upstream #1238, in resvg 0.51.0).
//! Where the published 0.50.0 leaves a gap, the test wants to see that gap too: an
//! update of `resvg-upstream` that brings the fix fails here, and the patch can go.

use inku_svg_raster::{RasterOptions, RasterRegionOptions, prepare_scene, rasterize};
use resvg_upstream::{tiny_skia, usvg};

const SIDE: u32 = 200;
/// 5.2 canvases wide, so its layer is cut to the limit of 5 on every side.
const LARGE: &str = r##"<rect x="-420" y="-420" width="1040" height="1040" fill="#0a0"/>"##;
/// The same rect to be drawn with an attribute of its own.
fn large(attribute: &str) -> String {
    LARGE.replace("/>", &format!(" {attribute}/>"))
}

fn sheet(defs: &str, body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{SIDE}" height="{SIDE}"><defs>
<filter id="f" filterUnits="userSpaceOnUse" x="-20" y="-20" width="240" height="240"><feOffset/></filter>
<filter id="wide" filterUnits="userSpaceOnUse" x="-420" y="-420" width="1040" height="1040"><feOffset/></filter>
<filter id="blur" filterUnits="userSpaceOnUse" x="-420" y="-420" width="1040" height="1040"><feGaussianBlur stdDeviation="1"/></filter>
<clipPath id="c"><rect x="-420" y="-420" width="1040" height="1040"/></clipPath>{defs}</defs>{body}</svg>"##
    )
}

fn ours(svg: &str) -> Vec<u8> {
    let options = RasterOptions {
        target_width: Some(SIDE),
        target_height: Some(SIDE),
    };
    rasterize(svg, options).expect("raster").pixels
}

fn upstream(svg: &str) -> Vec<u8> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("upstream parse");
    let mut canvas = tiny_skia::Pixmap::new(SIDE, SIDE).expect("upstream pixels");
    resvg_upstream::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut canvas.as_mut(),
    );
    canvas.take()
}

/// Pixels that differ from the one in the top left corner by more than 2 levels;
/// all of them when nothing is drawn there.
fn gap(pixels: &[u8]) -> usize {
    if pixels[3] == 0 {
        return pixels.len() / 4;
    }
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| {
            pixel
                .iter()
                .zip(&pixels[..4])
                .any(|(a, b)| a.abs_diff(*b) > 2)
        })
        .count()
}

/// One colour covers the canvas in every case. The last item says whether the
/// published 0.50.0 leaves a gap: it does not turn a filter as ours does
/// (INKU_PATCHES.md, the turned grid patch), so one turned case is ours alone.
#[test]
fn nested_layers_larger_than_the_limit_reach_every_edge() {
    let mask = |content: &str| {
        format!(
            r##"<mask id="m" maskUnits="userSpaceOnUse" x="-420" y="-420" width="1040" height="1040">{content}</mask>"##
        )
    };
    let white = LARGE.replace("#0a0", "#fff");
    let faint = |content: &str| format!(r#"<g opacity="0.9">{content}</g>"#);
    let twice = faint(&faint(LARGE));
    let cases = [
        (
            "two groups under a filter",
            String::new(),
            format!(r#"<g filter="url(#f)">{twice}</g>"#),
            true,
        ),
        ("three groups", String::new(), faint(&twice), true),
        (
            // The mask is drawn in the layer of what it is put on.
            "a mask on a large shape",
            mask(&faint(&faint(&white))),
            format!(
                r#"<g filter="url(#f)">{}</g>"#,
                faint(&large(r#"mask="url(#m)""#))
            ),
            true,
        ),
        (
            // Without a filter a mask's layers are cut to its pixmap, and never
            // reach the limit.
            "a filter in a mask",
            mask(&format!(
                r#"<g filter="url(#wide)">{}</g>"#,
                faint(&faint(&white))
            )),
            r##"<rect width="200" height="200" fill="#0a0" mask="url(#m)"/>"##.to_owned(),
            true,
        ),
        (
            "a turned filter",
            String::new(),
            format!(r#"<g filter="url(#wide)" transform="rotate(90 100 100)">{twice}</g>"#),
            true,
        ),
        (
            "a turned filter in a turned filter",
            String::new(),
            format!(
                r#"<g filter="url(#wide)" transform="rotate(30 100 100)"><g filter="url(#wide)" transform="rotate(20 100 100)">{twice}</g></g>"#
            ),
            false,
        ),
        (
            "a blur in a clip",
            String::new(),
            format!(
                r#"<g filter="url(#f)">{}</g>"#,
                faint(&format!(
                    r#"<g clip-path="url(#c)">{}</g>"#,
                    large(r#"filter="url(#blur)""#)
                ))
            ),
            true,
        ),
    ];
    for (name, defs, body, upstream_has_a_gap) in cases {
        let svg = sheet(&defs, &body);
        let (ours, upstream) = (gap(&ours(&svg)), gap(&upstream(&svg)));
        println!("{name}: {ours} pixels, upstream {upstream}");
        assert_eq!(ours, 0, "{name}");
        assert_eq!(upstream > 0, upstream_has_a_gap, "{name}: resvg 0.50.0");
    }
}

/// Upstream's own test of #1238 (`nested-on-content-far-above-the-canvas.svg`).
#[test]
fn nested_clips_on_content_far_above_the_canvas_keep_their_content() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200"><clipPath id="clip1"><rect x="0" y="-2000" width="200" height="2200"/></clipPath><g clip-path="url(#clip1)"><g clip-path="url(#clip1)"><rect x="0" y="-2000" width="200" height="1900" fill="red"/><g clip-path="url(#clip1)"><rect x="20" y="20" width="160" height="160" fill="green"/></g></g></g></svg>"##;
    let green = |pixels: &[u8]| {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| **pixel == [0, 128, 0, 255])
            .count()
    };
    assert_eq!(green(&ours(svg)), 160 * 160);
    assert_eq!(green(&upstream(svg)), 0, "resvg 0.50.0 draws the square");
}

/// A tile of a larger picture (the export of the Apple apps): the limit is told
/// from the tile, so a group as large as the sheet is already past it, and the
/// tiles of the fourth column and row lost what lies in three groups.
#[test]
fn every_tile_of_a_large_picture_is_drawn() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><g opacity="0.9"><g opacity="0.9"><g opacity="0.9"><rect width="200" height="200" fill="#0a0"/></g></g></g></svg>"##;
    let scene = prepare_scene(svg).expect("scene");
    for y in (0..1000).step_by(200) {
        for x in (0..1000).step_by(200) {
            let tile = scene
                .region(RasterRegionOptions {
                    full_width: 1000,
                    full_height: 1000,
                    x,
                    y,
                    width: 200,
                    height: 200,
                })
                .expect("tile");
            assert_eq!(gap(&tile.pixels), 0, "tile {x},{y}");
        }
    }
}

/// A pattern's tile is a canvas of its own: the limit of the layer the pattern is
/// painted into means nothing there. resvg 0.50.0 draws this one whole, and #1238
/// alone cuts it.
#[test]
fn a_group_in_a_wide_pattern_tile_is_whole_in_a_layer_off_the_corner() {
    let svg = sheet(
        r##"<pattern id="p" patternUnits="userSpaceOnUse" x="-380" y="0" width="590" height="200"><g opacity="0.9"><rect width="590" height="200" fill="#0a0"/></g></pattern>"##,
        r#"<g opacity="0.9"><rect x="100" width="100" height="200" fill="url(#p)"/></g>"#,
    );
    for (name, pixels) in [("ours", ours(&svg)), ("upstream", upstream(&svg))] {
        let empty = (0..200 * 200)
            .filter(|at| at % 200 >= 101 && pixels[at * 4 + 3] == 0)
            .count();
        assert_eq!(empty, 0, "{name}");
    }
}
