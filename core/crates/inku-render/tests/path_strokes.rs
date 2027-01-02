use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
use inku_score::math::DetFloat;
use serde_json::json;

fn draw(mark: serde_json::Value, profile: SvgProfile) -> String {
    let score = serde_json::from_value(json!({"version":"0.28.0","instructions":[mark]})).unwrap();
    render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: [("red".to_owned(), "#cc0000".to_owned())].into(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: profile,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .map(|output| output.svg)
    .unwrap()
}
#[test]
fn a_loop_is_a_face_in_display_and_compat_only_when_painted() {
    for profile in [SvgProfile::Display, SvgProfile::Compat] {
        let mut mark = json!({"primitive":"line","from":[0.2,0.2],"to":[0.8,0.8],"path":[[0.2,0.2],[0.8,0.2],[0.8,0.8],[0.2,0.8],[0.2,0.2]],"weight":"technical_pen","color":"red"});
        let bare = draw(mark.clone(), profile);
        mark["filled"] = json!(true);
        let face = draw(mark, profile);
        assert_ne!(bare, face);
        assert!(face.contains("fill=\"#cc0000\""));
        assert!(!face.contains("stroke-face"));
    }
}
#[test]
fn materials_and_widths() {
    for weight in inku_score::Weight::ALL {
        for width in [0.01, 0.03, 0.08, 0.25] {
            let mark = json!({"primitive":"line","from":[0.15,0.65],"to":[0.85,0.35],"path":[[0.15,0.65],[0.32,0.32],[0.68,0.68],[0.85,0.35]],"stroke_width":[width,width],"weight":weight,"color":"red"});
            for profile in [SvgProfile::Display, SvgProfile::Compat] {
                let svg = draw(mark.clone(), profile);
                assert!(
                    svg.contains("stroke-face") && svg.contains("<path") && !svg.contains("NaN"),
                    "{weight:?} {width} {profile:?}"
                );
            }
        }
    }
}

#[test]
fn a_crossing_and_a_hole_are_one_face() {
    for path in [
        json!([[0.2, 0.2], [0.8, 0.8], [0.2, 0.8], [0.8, 0.2]]),
        json!([[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8], [0.2, 0.2]]),
    ] {
        for weight in ["pen", "watercolor", "oil_paint"] {
            let mark = json!({"primitive":"line","from":[0.2,0.2],"to":[0.8,0.8],"path":path,"stroke_width":[0.05,0.08],"weight":weight,"color":"red"});
            let svg = draw(mark, SvgProfile::Display);
            assert!(svg.contains("clip-path=\"url(#stroke-face-"), "{weight}");
            assert!(!svg.contains("NaN"));
        }
    }
}

#[test]
fn spiral_is_smaller_than_a_row_of_370_discs() {
    let path: Vec<_> = (0..=32)
        .map(|i| {
            let t = f64::from(i) / 32.0;
            let (sin, cos) = (t * std::f64::consts::TAU * 3.0).dsin_cos();
            let radius = 0.05 + t * 0.38;
            [0.5 + radius * cos, 0.5 + radius * sin]
        })
        .collect();
    let mark = json!({"primitive":"line","from":path[0],"to":path[32],"path":path,"stroke_width":[0.03,0.03],"weight":"pen","color":"red"});
    let svg = draw(mark, SvgProfile::Display);
    assert!(svg.contains("stroke-face"));
    eprintln!("spiral {} bytes", svg.len());
    assert!(svg.len() < 60_000);
}

#[test]
fn turns_from_120_degrees_keep_the_corner() {
    use inku_score::Point;
    for angle in [119.0_f64, 120., 121.] {
        let (sin, cos) = angle.to_radians().dsin_cos();
        let path = inku_score::polyline::smooth(&[
            Point::new(0., 0.),
            Point::new(1., 0.),
            Point::new(1. + cos, sin),
        ]);
        let bend = path[..48].iter().any(|p| p.y.abs() > 1e-9);
        assert_eq!(bend, angle < 120., "{angle}");
    }
}

/// The outline's left, top, right and bottom, in pixels.
fn face_bounds(svg: &str) -> [f64; 4] {
    let face = &svg[svg.find("class=\"stroke-face\"").unwrap()..];
    let d = face.split(" d=\"").nth(1).unwrap();
    let numbers: Vec<f64> = d[..d.find('"').unwrap()]
        .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .filter_map(|n| n.parse().ok())
        .collect();
    numbers.as_chunks::<2>().0.iter().fold(
        [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        |[l, t, r, b], p| [l.min(p[0]), t.min(p[1]), r.max(p[0]), b.max(p[1])],
    )
}

#[test]
fn a_line_with_a_width_takes_its_rotation() {
    for weight in ["technical_pen", "pen"] {
        let turned = json!({"primitive":"line","from":[0.3,0.5],"to":[0.7,0.5],"rotation":90.0,"stroke_width":[0.05,0.05],"weight":weight,"color":"red"});
        let upright = json!({"primitive":"line","from":[0.5,0.3],"to":[0.5,0.7],"stroke_width":[0.05,0.05],"weight":weight,"color":"red"});
        let [turned, upright] =
            [turned, upright].map(|mark| face_bounds(&draw(mark, SvgProfile::Compat)));
        for (a, b) in turned.iter().zip(upright) {
            assert!((a - b).abs() < 3.0, "{weight}: {turned:?} {upright:?}");
        }
    }
}

#[test]
fn a_ring_is_a_face_of_even_width_and_a_thin_round_is_not() {
    let thin = json!({"primitive":"circle","center":[0.5,0.5],"radius":0.3,"weight":"technical_pen","color":"red"});
    assert!(!draw(thin.clone(), SvgProfile::Display).contains("stroke-face"));
    let mut mark = thin;
    mark["outline_width"] = json!(0.08);
    let svg = draw(mark.clone(), SvgProfile::Compat);
    let face = &svg[svg.find("stroke-face").unwrap()..];
    let path = &face[face.find(" d=\"").unwrap() + 4..];
    // Each point is on the outer or the inner edge, and both edges are there.
    let numbers: Vec<f64> = path[..path.find('"').unwrap()]
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|n| n.parse().ok())
        .collect();
    let radii: Vec<f64> = numbers
        .chunks(2)
        .map(|p| (p[0] - 500.0).dhypot(p[1] - 500.0))
        .collect();
    assert!(
        radii
            .iter()
            .all(|r| (r - 340.0).abs() < 1.5 || (r - 260.0).abs() < 1.5)
    );
    assert!(radii.iter().any(|r| *r > 300.0) && radii.iter().any(|r| *r < 300.0));
    // Wider than the round: a disc, with no hole.
    mark["outline_width"] = json!(0.7);
    let disc = draw(mark, SvgProfile::Compat);
    let face = &disc[disc.find("stroke-face").unwrap()..];
    let path = &face[face.find(" d=\"").unwrap() + 4..];
    assert_eq!(path[..path.find('"').unwrap()].matches('M').count(), 1);
}
