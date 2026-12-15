use std::collections::BTreeMap;

use inku_ddl::ScoreErrorPolicy;
use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};

#[test]
fn saved_v4_touching_reaches_render_and_stop_continue() {
    for (current, conflict) in [("line", false), ("vertical line", true)] {
        let source = format!(
            "place one red horizontal line at center. place one blue {current} at center touching the previous line. place one green circle at center."
        );
        let score = replay::saved(&source);
        let request = |policy| RenderRequest {
            score: score.clone(),
            options: RenderOptions {
                resolved_color_map: BTreeMap::new(),
                catalog_id: None,
                canvas: CanvasSize::new(1200.0, 700.0),
                canvas_aspect_id: "wide".to_owned(),
                svg_profile: SvgProfile::Editable,
                render_seed: Some(23),
                composition_seed: Some(23),
                wild: false,
                error_policy: policy,
            },
        };
        // An unsatisfiable touch removes only its relation edge under either
        // policy; every line and the circle are still drawn.
        let stopped = render(request(ScoreErrorPolicy::Stop)).unwrap();
        assert_eq!(
            format!("{:?}", stopped.metadata.execution).contains("TouchingDirectionConflict"),
            conflict
        );
        let output = render(request(ScoreErrorPolicy::OmitAndContinue)).unwrap();
        assert_eq!(stopped.svg, output.svg);
        assert!(output.svg.contains("instruction_000_line_red"));
        assert!(output.svg.contains("instruction_001_line_blue"));
        assert!(output.svg.contains("instruction_002_circle_green"));
        assert_eq!(output.metadata.execution.is_some(), conflict);
    }
}

#[test]
fn saved_v4_score_reaches_checked_connected_render() {
    let source = concat!(
        "place one red line at center. ",
        "place one blue arc at center connected to the previous shape."
    );
    let score = replay::saved(source);
    let output = render(RenderRequest {
        score: score.clone(),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1200.0, 700.0),
            canvas_aspect_id: "wide".to_owned(),
            svg_profile: SvgProfile::Editable,
            render_seed: Some(23),
            composition_seed: Some(23),
            wild: false,
            error_policy: ScoreErrorPolicy::Stop,
        },
    })
    .expect("Connected compiler Score renders");

    assert!(output.svg.contains("instruction_000_line_red"));
    assert!(output.svg.contains("instruction_001_arc_blue"));
    assert!(output.metadata.execution.is_none());
}

#[path = "fixtures/replay.rs"]
mod replay;
