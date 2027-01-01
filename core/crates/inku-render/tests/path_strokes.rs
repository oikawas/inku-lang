use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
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
            let (sin, cos) = (t * std::f64::consts::TAU * 3.0).sin_cos();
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
