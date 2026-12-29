//! Run on the Linux testbox: compare the vendored renderer with pinned upstream.
//! INKU_RASTER_EQUIVALENCE_CASE optionally selects one named case below.

use std::time::Instant;

use inku_svg_raster::{RasterOptions, rasterize};
use resvg_upstream::{tiny_skia, usvg};
use sha2::{Digest, Sha256};

/// The optimized noise is upstream's to the bit, one pixel further along both
/// axes: at scale 1 the position patch (INKU_PATCHES.md) reads it there. The
/// upstream picture has the same content moved by that pixel under a moved view.
#[test]
fn optimized_turbulence_preserves_upstream_images() {
    let cases = [
        (
            "parallel-full-region",
            (320, 256),
            (0.0, 0.0),
            r#"type="fractalNoise" baseFrequency="0.07 0.11" numOctaves="3" seed="11""#,
        ),
        (
            "stitched-negative-seed",
            (37, 29),
            (-13.5, 7.25),
            r#"type="turbulence" baseFrequency="0.13 0.09" numOctaves="3" seed="-17" stitchTiles="stitch""#,
        ),
        (
            "zero-octaves",
            (7, 5),
            (0.0, 0.0),
            r#"type="fractalNoise" baseFrequency="0" numOctaves="0" seed="0""#,
        ),
    ];

    let selected = std::env::var_os("INKU_RASTER_EQUIVALENCE_CASE").map(|value| {
        value
            .into_string()
            .expect("INKU_RASTER_EQUIVALENCE_CASE must be UTF-8")
    });
    if let Some(selected) = selected.as_deref() {
        assert!(
            cases.iter().any(|(name, ..)| *name == selected),
            "unknown INKU_RASTER_EQUIVALENCE_CASE: {selected}"
        );
    }
    for (name, (width, height), (x, y), noise) in cases {
        if selected.as_deref().is_some_and(|selected| selected != name) {
            continue;
        }
        let svg = |by: f64| {
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{by} {by} {width} {height}"><defs><filter id="n" x="{}" y="{}" width="{width}" height="{height}" filterUnits="userSpaceOnUse"><feTurbulence {noise}/></filter></defs><rect x="{by}" y="{by}" width="{width}" height="{height}" filter="url(#n)"/></svg>"##,
                x + by,
                y + by
            )
        };
        compare_with(name, &svg(0.0), &svg(1.0), width, 0);
    }
}

/// The layers of the groups inside a mask are cut to the mask's pixmap
/// (INKU_PATCHES.md). Every content reaches over nine times the sheet, as a
/// brush fill's mask does. A cut layer has another whole-pixel origin, so f32
/// rounds its coordinates otherwise, and tiny-skia chops a curve at the layer's
/// edge: the curve and the turned pattern have a bound, the rest stay upstream's
/// to the bit. The displacement map here and in the next test is a blurred patch
/// at a fixed place, since our noise is read elsewhere than upstream's.
#[test]
fn layers_cut_inside_a_mask_preserve_upstream_images() {
    const DEFS: &str = r##"
<pattern id="p" patternUnits="userSpaceOnUse" width="16" height="16"><rect width="8" height="16" fill="#fff"/><g opacity="0.5"><rect x="8" width="8" height="8" fill="#fff"/></g></pattern>
<pattern id="turned" href="#p" patternTransform="rotate(31.7) scale(1.13)"/>
<clipPath id="c"><rect x="50" y="56.25" width="50" height="40.5"/></clipPath>
<filter id="f" filterUnits="userSpaceOnUse" x="-200" y="-200" width="600" height="600"><feFlood flood-color="#f40" x="70" y="60" width="40" height="30"/><feGaussianBlur stdDeviation="6" result="n"/><feDisplacementMap in="SourceGraphic" in2="n" scale="12" xChannelSelector="R" yChannelSelector="G"/><feGaussianBlur stdDeviation="3"/></filter>
<mask id="inner" maskUnits="userSpaceOnUse" x="-200" y="-200" width="600" height="600"><g opacity="0.75"><rect x="-200" y="-200" width="600" height="600" fill="#fff"/><rect x="60" y="60" width="30" height="24.5"/></g></mask>"##;
    const FIELD: &str = r#"<rect x="-200" y="-200" width="600" height="600" fill="url(#p)"/><rect x="60.25" y="61.5" width="33.5" height="30.25" fill="white"/>"#;
    let cases = [
        (
            "mask-group",
            "",
            format!(r#"<g opacity="0.55">{FIELD}</g>"#),
        ),
        (
            "mask-curve",
            "",
            format!(
                r#"<g opacity="0.55">{FIELD}<circle cx="72.5" cy="81.25" r="33.5" fill="black"/></g>"#
            ),
        ),
        (
            "mask-turned-pattern",
            "",
            r#"<g opacity="0.55"><rect x="-200" y="-200" width="600" height="600" fill="url(#turned)"/></g>"#
                .to_owned(),
        ),
        (
            "svg-image-in-a-mask",
            "",
            r##"<g opacity="0.55"><rect x="-200" y="-200" width="600" height="600" fill="#888"/><image x="-200" y="-200" width="600" height="600" href="data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='600' height='600'%3E%3Cfilter id='b'%3E%3CfeGaussianBlur stdDeviation='9'/%3E%3C/filter%3E%3Crect x='250' y='255' width='30' height='40' fill='white' filter='url(%23b)'/%3E%3C/svg%3E"/></g>"##
                .to_owned(),
        ),
        (
            "mask-nested-groups",
            "",
            format!(
                r#"<g opacity="0.9"><g opacity="0.55" transform="translate(5 -7)">{FIELD}</g></g>"#
            ),
        ),
        (
            "mask-turned-group",
            "",
            format!(r#"<g opacity="0.55" transform="rotate(90 80 80) scale(1.5)">{FIELD}</g>"#),
        ),
        (
            "mask-on-a-mask",
            r#" mask="url(#inner)""#,
            format!(r#"<g opacity="0.55">{FIELD}</g>"#),
        ),
        (
            "masked-and-clipped-group-in-a-mask",
            "",
            format!(r#"<g opacity="0.55" mask="url(#inner)" clip-path="url(#c)">{FIELD}</g>"#),
        ),
        (
            "filters-in-a-mask",
            "",
            format!(
                r#"<g opacity="0.9"><g filter="url(#f)"><g opacity="0.55">{FIELD}</g></g></g><g opacity="0.5" filter="url(#f)">{FIELD}</g>"#
            ),
        ),
    ];
    std::thread::scope(|scope| {
        for (name, mask, content) in &cases {
            scope.spawn(move || {
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><defs>{DEFS}<mask id="m" maskUnits="userSpaceOnUse" x="-200" y="-200" width="600" height="600"{mask}>{content}</mask></defs><rect width="200" height="200" fill="#eee"/><rect x="40" y="50" width="70" height="64" fill="#246" mask="url(#m)"/><g transform="translate(90 100)"><circle cx="60" cy="50" r="40" fill="#a33" mask="url(#m)"/></g></svg>"##
                );
                let levels = match *name {
                    // Two of the 16 samples of an antialiased pixel.
                    "mask-curve" => 32,
                    "mask-turned-pattern" => 2,
                    _ => 0,
                };
                compare(name, &svg, 200, levels);
                compare(name, &svg, 400, levels);
            });
        }
    });
}

/// The layer of a plain blur in a clipped group is cut to the clip's layer and
/// the blur's reach (INKU_PATCHES.md), as in the scan lines of a computer fill.
/// The cut moves the layer's origin, so a pattern sampled at a scale or an angle
/// may round to the next level. A group outside the condition keeps upstream's
/// layer, and its pixels, to the bit. A turned group's
/// layer lies on another grid than upstream's (I-802): the skewed case has a blur
/// too wide to show it, and the turned one is compared with its own uncut layer.
#[test]
fn blurs_cut_inside_a_clip_preserve_upstream_images() {
    const DEFS: &str = r##"
<pattern id="p" patternUnits="userSpaceOnUse" width="3" height="8"><rect y="2.8" width="3" height="1.2" fill="#fff" fill-opacity="0.42"/><rect y="6.8" width="3" height="1.2" fill="#fff" fill-opacity="0.26"/></pattern>
<filter id="glow" x="-2%" y="-2%" width="104%" height="104%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="0.65"/></filter>
<filter id="wide" x="-2%" y="-2%" width="104%" height="104%"><feGaussianBlur stdDeviation="5 3"/></filter>
<filter id="flat" x="-2%" y="-2%" width="104%" height="104%"><feGaussianBlur stdDeviation="2 0"/></filter>
<filter id="two" x="-2%" y="-2%" width="104%" height="104%"><feGaussianBlur stdDeviation="2"/><feOffset dx="3" dy="2"/></filter>
<filter id="alpha" x="-2%" y="-2%" width="104%" height="104%"><feGaussianBlur in="SourceAlpha" stdDeviation="2"/></filter>
<filter id="noise" x="-2%" y="-2%" width="104%" height="104%"><feFlood flood-color="#f40" x="70" y="60" width="40" height="30"/><feGaussianBlur stdDeviation="6" result="n"/><feDisplacementMap in="SourceGraphic" in2="n" scale="8" xChannelSelector="R" yChannelSelector="G"/></filter>
<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="200"><rect width="200" height="200" fill="#999"/></mask>
<clipPath id="half"><rect width="93.5" height="200"/></clipPath>
<clipPath id="c"><path d="M62 47h54v18h-54zM80 65h54v36h-54z"/></clipPath>
<clipPath id="dot"><rect x="90" y="90" width="1.5" height="2"/></clipPath>
<clipPath id="edge"><path d="M-20 -9h54v36h-54zM170 180h60v50h-60z"/></clipPath>
<clipPath id="away"><rect x="260" y="10" width="30" height="30"/></clipPath>
<clipPath id="nested" clip-path="url(#half)"><path d="M62 47h54v18h-54zM80 65h54v36h-54z"/></clipPath>"##;
    let sheet = |filter: &str| {
        format!(
            r#"<rect width="200" height="200" fill="url(#p)" opacity="0.7" filter="url(#{filter})"/><rect width="200" height="200" fill="url(#p)"/>"#
        )
    };
    let clipped =
        |clip: &str, filter: &str| format!(r#"<g clip-path="url(#{clip})">{}</g>"#, sheet(filter));
    // The last number is the largest change allowed.
    let cases = [
        ("clip-blur", clipped("c", "glow"), 1),
        ("clip-blur-small", clipped("dot", "glow"), 1),
        ("clip-blur-over-the-sheet", clipped("edge", "glow"), 1),
        ("clip-blur-off-the-region", clipped("away", "glow"), 0),
        ("clip-blur-nested-clip", clipped("nested", "glow"), 1),
        ("clip-blur-box", clipped("c", "wide"), 1),
        ("clip-blur-one-axis", clipped("c", "flat"), 1),
        (
            "clip-blur-skewed",
            format!(
                r#"<g transform="skewX(18) rotate(60) scale(.8 -1)">{}</g>"#,
                clipped("c", "wide")
            ),
            1,
        ),
        // Outside the condition.
        ("two-primitives", clipped("c", "two"), 0),
        ("blur-of-the-alpha", clipped("c", "alpha"), 0),
        ("another-filter", clipped("c", "noise"), 0),
        ("blur-without-a-clip", sheet("wide"), 0),
        (
            "blur-with-a-mask",
            r#"<g clip-path="url(#c)"><rect width="200" height="200" fill="url(#p)" filter="url(#wide)" mask="url(#m)"/></g>"#.to_owned(),
            0,
        ),
        (
            "blur-with-a-clip",
            r#"<g clip-path="url(#c)"><rect width="200" height="200" fill="url(#p)" filter="url(#wide)" clip-path="url(#half)"/></g>"#.to_owned(),
            0,
        ),
        (
            "clip-and-mask",
            format!(
                r#"<g clip-path="url(#c)" mask="url(#m)">{}</g>"#,
                sheet("wide")
            ),
            0,
        ),
        (
            "clip-and-filter",
            format!(
                r#"<g clip-path="url(#c)" filter="url(#noise)">{}</g>"#,
                sheet("wide")
            ),
            0,
        ),
        (
            "blur-of-a-group",
            r#"<g clip-path="url(#c)"><g filter="url(#wide)"><g opacity="0.5"><rect width="200" height="200" fill="url(#p)"/></g></g></g>"#.to_owned(),
            0,
        ),
    ];
    std::thread::scope(|scope| {
        for (name, content, levels) in &cases {
            scope.spawn(move || {
                let svg = format!(
                    r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><defs>{DEFS}</defs><rect width="200" height="200" fill="#246"/>{content}</svg>"##
                );
                for side in [67, 200, 431, 1200] {
                    compare(name, &svg, side, *levels);
                }
            });
        }
    });
}

/// The clipped blur in a turned group: a white mask on the clipped group keeps the
/// blur's layer whole, and changes nothing else.
#[test]
fn blurs_cut_inside_a_turned_clip_match_the_whole_layer() {
    for side in [67, 200, 431, 1200] {
        let [cut, whole] = ["", r#" mask="url(#all)""#].map(|mask| {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><defs><pattern id="p" patternUnits="userSpaceOnUse" width="3" height="8"><rect y="2.8" width="3" height="1.2" fill="#fff" fill-opacity="0.42"/><rect y="6.8" width="3" height="1.2" fill="#fff" fill-opacity="0.26"/></pattern><filter id="glow" x="-2%" y="-2%" width="104%" height="104%" color-interpolation-filters="sRGB"><feGaussianBlur stdDeviation="0.65"/></filter><mask id="all" maskUnits="userSpaceOnUse" x="-400" y="-400" width="1000" height="1000"><rect x="-400" y="-400" width="1000" height="1000" fill="#fff"/></mask><clipPath id="c"><path d="M62 47h54v18h-54zM80 65h54v36h-54z"/></clipPath></defs><rect width="200" height="200" fill="#246"/><g transform="rotate(-23 100 100)"><g clip-path="url(#c)"{mask}><rect width="200" height="200" fill="url(#p)" opacity="0.7" filter="url(#glow)"/><rect width="200" height="200" fill="url(#p)"/></g></g></svg>"##
            );
            rasterize(
                &svg,
                RasterOptions {
                    target_width: Some(side),
                    target_height: Some(side),
                },
            )
            .expect("turned clip raster")
            .pixels
        });
        let largest = cut
            .iter()
            .zip(&whole)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        println!("turned clip, {side} px: {largest} at most");
        assert!(largest <= 1, "{side} px: {largest}");
    }
}

/// Displacement as the specification reads it (upstream #1157, in resvg 0.50.0):
/// the scale moves a pixel once, and the map is read with non-premultiplied
/// colours, as Chrome and Skia read it. A map of red 255 and scale 8 moves the
/// square 4 px to the left (resvg 0.48.1 moved it 32 px), also when the map is
/// half transparent (0.48.1 read its premultiplied red, about 128, and hardly
/// moved it). The media of Saijiki v3 rely on this amount.
#[test]
fn displacement_moves_as_the_specification_reads_it() {
    for opacity in ["1", "0.5"] {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200"><rect width="200" height="200" fill="white"/><filter id="d" filterUnits="userSpaceOnUse" x="0" y="0" width="200" height="200" color-interpolation-filters="sRGB"><feFlood flood-color="rgb(255,128,128)" flood-opacity="{opacity}" result="map"/><feDisplacementMap in="SourceGraphic" in2="map" scale="8" xChannelSelector="R" yChannelSelector="G"/></filter><rect x="80" y="80" width="40" height="40" fill="black" filter="url(#d)"/></svg>"#
        );
        let raster = rasterize(
            &svg,
            RasterOptions {
                target_width: Some(200),
                target_height: Some(200),
            },
        )
        .expect("raster");
        let row = 100 * raster.stride as usize;
        let black = (0..raster.width as usize)
            .filter(|x| raster.pixels[row + x * 4] < 64)
            .collect::<Vec<_>>();
        assert_eq!(
            (black.first().copied(), black.last().copied()),
            (Some(76), Some(115)),
            "map opacity {opacity}"
        );
    }
}

/// No channel of any pixel may differ from upstream's by more than `levels`.
fn compare(name: &str, svg: &str, side: u32, levels: u8) {
    compare_with(name, svg, svg, side, levels);
}

/// The same for `svg` drawn here and `upstream` drawn by the published resvg.
fn compare_with(name: &str, svg: &str, upstream: &str, side: u32, levels: u8) {
    let started = Instant::now();
    let tree = usvg::Tree::from_str(upstream, &usvg::Options::default()).expect("upstream parse");
    let intrinsic = tree.size();
    let scale = (f64::from(side) / f64::from(intrinsic.width()))
        .min(f64::from(side) / f64::from(intrinsic.height()));
    let width = (f64::from(intrinsic.width()) * scale).round().max(1.0) as u32;
    let height = (f64::from(intrinsic.height()) * scale).round().max(1.0) as u32;
    let mut expected = tiny_skia::Pixmap::new(width, height).expect("upstream pixels");
    resvg_upstream::render(
        &tree,
        tiny_skia::Transform::from_scale(scale as f32, scale as f32),
        &mut expected.as_mut(),
    );
    let upstream_ms = started.elapsed().as_secs_f64() * 1000.0;

    let started = Instant::now();
    let actual = rasterize(
        svg,
        RasterOptions {
            target_width: Some(side),
            target_height: Some(side),
        },
    )
    .expect("optimized raster");
    let optimized_ms = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!((actual.width, actual.height), (width, height), "{name}");
    assert_eq!(actual.stride, width * 4, "{name}");
    assert_eq!(actual.pixels.len(), expected.data().len(), "{name}");
    let changed_pixels = actual
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.data().as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    let largest_change = actual
        .pixels
        .iter()
        .zip(expected.data())
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0);
    let digest: String = Sha256::digest(&actual.pixels)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    println!(
        "{name}: {width}x{height} upstream_ms={upstream_ms:.3} optimized_ms={optimized_ms:.3} changed_pixels={changed_pixels} largest_change={largest_change} sha256={digest}"
    );
    assert!(
        largest_change <= levels,
        "{name}: output changed from resvg 0.50.0 by {largest_change} in {changed_pixels} pixels"
    );
}
