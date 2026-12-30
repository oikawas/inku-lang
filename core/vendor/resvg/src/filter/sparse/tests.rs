// SPDX-License-Identifier: Apache-2.0 OR MIT

use super::*;

fn scene(w: u32, h: u32, scale: f32, blur: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">
        <filter id="f" x="0" y="0" width="{w}" height="{h}" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB">
          <feTurbulence type="fractalNoise" baseFrequency=".14 .09" seed="11" numOctaves="3" result="n"/>
          <feDisplacementMap in="SourceGraphic" in2="n" scale="{scale}" xChannelSelector="R" yChannelSelector="B" result="d"/>
          {blur}
        </filter>
        <rect width="{w}" height="{h}" filter="url(#f)"/>
    </svg>"#
    )
}

fn parse(svg: &str) -> usvg::Tree {
    usvg::Tree::from_str(svg, &usvg::Options::default()).unwrap()
}

#[test]
fn sparse_matches_full_for_rotated_clipped_and_empty_sources() {
    for (w, h) in [(317, 193), (193, 317)] {
        let region = IntRect::from_xywh(0, 0, w, h).unwrap();
        let ts = usvg::Transform::identity();
        for (scale, blur) in [
            (13.0, ""),
            (-21.5, r#"<feGaussianBlur in="d" stdDeviation="1.95 .67"/>"#),
            (-5.5, r#"<feGaussianBlur in="d" stdDeviation=".33"/>"#),
        ] {
            let tree = parse(&scene(w, h, scale, blur));
            let filter = &tree.filters()[0];
            for (angle, start) in [(0.0, None), (33.0, Some(0.0)), (-27.0, Some(-80.0))] {
                let mut src = tiny_skia::Pixmap::new(w, h).unwrap();
                if let Some(x) = start {
                    let mut line = tiny_skia::PathBuilder::new();
                    line.move_to(x, 47.5);
                    line.line_to(w as f32 + 32.0, 47.5);
                    let mut paint = tiny_skia::Paint::default();
                    paint.set_color_rgba8(189, 43, 131, 233);
                    src.stroke_path(
                        &line.finish().unwrap(),
                        &paint,
                        &tiny_skia::Stroke::default(),
                        tiny_skia::Transform::from_rotate_at(angle, 35.0, 47.5),
                        None,
                    );
                    assert!(src.data().iter().any(|b| *b != 0));
                }
                let expected = apply_primitives(filter, ts, region, &src).unwrap();
                let actual = apply(filter, ts, region, &src).expect("must exercise sparse path");
                let diffs = expected
                    .as_ref()
                    .data()
                    .iter()
                    .zip(actual.as_ref().data())
                    .filter(|(a, b)| a != b)
                    .count();
                assert_eq!(diffs, 0, "{w}x{h} scale={scale} angle={angle} {blur}");
            }
        }
    }
}

#[test]
fn other_filters_stay_on_the_general_path() {
    let svg = scene(
        120,
        90,
        4.0,
        r#"<feGaussianBlur in="d" stdDeviation=".5"/>"#,
    );
    let src = tiny_skia::Pixmap::new(120, 90).unwrap();
    let region = IntRect::from_xywh(0, 0, 120, 90).unwrap();
    for other in [
        svg.replace("sRGB", "linearRGB"),
        svg.replace("seed=", r#"stitchTiles="stitch" seed="#),
        svg.replace("seed=", r#"width="90" seed="#),
        svg.replace(".5\"", "2\""),
        svg.replace("SourceGraphic", "SourceAlpha"),
        svg.replace("in=\"d\"", "in=\"n\""),
        svg.replace("scale=\"4\"", "scale=\"4096\""),
    ] {
        let tree = parse(&other);
        assert!(
            apply(
                &tree.filters()[0],
                usvg::Transform::identity(),
                region,
                &src
            )
            .is_none(),
            "{other}"
        );
    }
}

#[test]
fn oversized_coordinate_tables_fall_back() {
    // Three octaves at this width exceed the 200,000-entry limit.
    let (w, h) = (70_000, 1);
    let tree = parse(&scene(w, h, 8.0, ""));
    let src = tiny_skia::Pixmap::new(w, h).unwrap();
    let region = IntRect::from_xywh(0, 0, w, h).unwrap();
    assert!(
        apply(
            &tree.filters()[0],
            usvg::Transform::identity(),
            region,
            &src
        )
        .is_none()
    );
}
