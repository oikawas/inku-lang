use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
use inku_score::math::DetFloat;
use serde_json::json;

fn picture(
    weight: &str,
    texture: &str,
    size: [f64; 2],
    turn: f64,
    group: f64,
    paper: [f64; 2],
) -> String {
    let [w, h] = paper;
    let unit = w.min(h);
    let mut mark = json!({"primitive":"square","position":[(1.-size[0]*unit/w)/2.,(1.-size[1]*unit/h)/2.],"size":size,"filled":true,"weight":weight,"color":"blue"});
    if texture != "flat" {
        mark["surface"] = json!({"texture":texture});
    }
    if turn != 0. {
        mark["rotation"] = json!(turn);
    }
    let mut score = json!({"version":"0.25.0","instructions":[mark]});
    if group != 0. {
        score["transform_groups"] = json!([{"start":0,"end":1,"rotation_degrees":group}]);
    }
    render(RenderRequest {
        score: serde_json::from_value(score).unwrap(),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(w, h),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(431),
            composition_seed: Some(431),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg
}

#[test]
fn small_square_keeps_the_original_svg() {
    // Render 127 winds the two banks of the filled square in opposite directions.
    // Oil paint's streak direction is unchanged, but it now mixes its own tones.
    for (w, t, expected) in [
        ("gouache", "flat", 16868430646458049238),
        ("brush_thick", "flat", 17045406225315202654),
        ("brush_thin", "flat", 3963417602209410829),
        ("oil_paint", "flat", 157924997126234063),
        ("pen", "brushmarks", 4324068375039202340),
        ("pen", "sweep", 10768049500962200780),
    ] {
        let svg = picture(w, t, [0.2_f64.sqrt(); 2], 0., 0., [1000.; 2]);
        let hash = svg.bytes().fold(14695981039346656037_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(1099511628211)
        });
        assert_eq!(hash, expected, "{w} {t}");
    }
}

// Read the rendered tile or the longest painted pass, independently of the
// direction picker. The two banks meet halfway through each pass's path.
fn direction(svg: &str, weight: &str) -> f64 {
    if weight == "gouache" {
        let mut angles = svg.split("patternTransform=\"").skip(1).map(|s| {
            s.split_once("rotate(")
                .unwrap()
                .1
                .split(')')
                .next()
                .unwrap()
                .parse::<f64>()
                .unwrap()
        });
        let light = angles.next().unwrap();
        assert!((angles.next().unwrap() - light - 6.).abs() < 1e-5);
        return light;
    }
    let class = if weight == "pen" {
        "surface-stroke-v1"
    } else {
        "oil-paint-body-v1"
    };
    svg.split("<path ")
        .skip(1)
        .map(|s| s.split('>').next().unwrap())
        .filter(|tag| tag.contains(class))
        .map(|tag| {
            let path = tag.split_once("d=\"").unwrap().1.split('"').next().unwrap();
            let coords: Vec<f64> = path
                .split_whitespace()
                .filter_map(|s| s.parse().ok())
                .collect();
            let mid = coords.len() / 2;
            let dx = coords[mid] - coords[0];
            let dy = coords[mid + 1] - coords[1];
            (dx.dhypot(dy), dy.datan2(dx).to_degrees())
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
        .1
}

fn check(angle: f64, expected: f64) {
    assert!(
        ((angle - expected + 90.).rem_euclid(180.) - 90.).abs() <= 15.,
        "{angle} vs {expected}"
    );
}

#[test]
fn long_faces_follow_their_axis_on_paper() {
    for (weight, texture) in [("pen", "brushmarks"), ("gouache", "flat")] {
        for (size, turn, group, expected) in [
            ([0.8, 0.2], 0., 0., 0.),
            ([0.2, 0.8], 0., 0., 90.),
            ([0.8, 0.2], 45., 0., 45.),
            ([0.8, 0.2], 0., 45., 45.),
        ] {
            let draw = || picture(weight, texture, size, turn, group, [1000.; 2]);
            let svg = draw();
            assert!(svg == draw());
            check(direction(&svg, weight) + turn, expected);
        }
    }
}

#[test]
fn broad_squares_follow_the_paper_horizontal() {
    for paper in [[1000., 1000.], [1000., 1600.], [1600., 1000.]] {
        for (weight, texture) in [("pen", "sweep"), ("gouache", "flat"), ("oil_paint", "flat")] {
            check(
                direction(&picture(weight, texture, [1.; 2], 0., 0., paper), weight),
                0.,
            );
        }
    }
}
