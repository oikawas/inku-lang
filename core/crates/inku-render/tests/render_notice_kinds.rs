//! The warnings a host shows as a note beside the drawing are one list for every host.
use inku_render::types::{RENDER_NOTICE_KINDS, RenderWarning};
use serde_json::{Value, json};

fn kind(warning: &RenderWarning) -> String {
    serde_json::to_value(warning).unwrap()["kind"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn notice_kinds_match_the_shared_fixture_and_the_warnings() {
    let fixture: Vec<String> = serde_json::from_str(include_str!(
        "../../../../fixtures/render-notice-kinds.json"
    ))
    .expect("fixture is a list of kinds");
    assert_eq!(fixture, RENDER_NOTICE_KINDS);

    let warnings = [
        RenderWarning::InvalidColor { name: "x".into() },
        RenderWarning::NewerScoreVersion {
            name: "0.28.0".into(),
            ignored_fields: vec![],
            omitted_instructions: vec![],
            reason: None,
        },
        RenderWarning::UnsupportedScoreVersion {
            name: "x".into(),
            ignored_fields: vec![],
        },
        RenderWarning::ScoreVersionMismatch {
            name: "0.1.0".into(),
            reason: "anchors requires Score version 0.6.0".into(),
        },
        RenderWarning::ProcessReserveUnused {
            instruction_index: 0,
        },
    ];
    let notices: Vec<String> = warnings
        .iter()
        .filter(|warning| warning.is_notice())
        .map(kind)
        .collect();
    assert_eq!(notices, fixture);
}

#[test]
fn the_version_warnings_keep_their_wire_form() {
    let newer = RenderWarning::NewerScoreVersion {
        name: "0.28.0".into(),
        ignored_fields: vec!["fill_clusters".into()],
        omitted_instructions: vec![2, 5],
        reason: Some("unknown variant `hologram`".into()),
    };
    assert_eq!(
        serde_json::to_value(&newer).unwrap(),
        json!({
            "kind": "newer_score_version", "name": "0.28.0",
            "ignored_fields": ["fill_clusters"], "omitted_instructions": [2, 5],
            "reason": "unknown variant `hologram`"
        })
    );
    let bare: RenderWarning =
        serde_json::from_value(json!({"kind": "unsupported_score_version", "name": "0.9.5"}))
            .unwrap();
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        json!({"kind": "unsupported_score_version", "name": "0.9.5"})
    );
    let mismatch: Value = serde_json::to_value(RenderWarning::ScoreVersionMismatch {
        name: "0.1.0".into(),
        reason: "anchors requires Score version 0.6.0".into(),
    })
    .unwrap();
    assert_eq!(mismatch["kind"], "score_version_mismatch");
}

#[test]
fn a_typed_render_of_a_newer_score_warns_without_the_saved_reader() {
    use inku_render::render::render;
    use inku_render::types::{RenderOptions, RenderRequest, SvgProfile};
    let drawn = |version: &str| {
        let score = serde_json::from_value(
            json!({"version": version, "instructions": [{"primitive": "circle", "center": [0.5, 0.5], "radius": 0.2}]}),
        )
        .unwrap();
        render(RenderRequest {
            score,
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: inku_render::types::CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display,
                render_seed: None,
                composition_seed: None,
                wild: false,
                error_policy: Default::default(),
            },
        })
        .unwrap()
    };
    let newer = drawn("0.28.0");
    let latest = drawn("0.26.0");
    assert_eq!(newer.svg, latest.svg);
    assert!(latest.metadata.render_warnings.is_empty());
    assert_eq!(
        serde_json::to_value(&newer.metadata.render_warnings).unwrap(),
        json!([{"kind": "newer_score_version", "name": "0.28.0"}])
    );
    // Too long to be a number: the name is cut, not the warning dropped.
    let long = "9".repeat(80) + ".0.0";
    let odd = drawn(&long);
    assert_eq!(odd.metadata.render_warnings.len(), 1);
    let warning = serde_json::to_value(&odd.metadata.render_warnings[0]).unwrap();
    assert_eq!(warning["kind"], "unsupported_score_version");
    assert_eq!(warning["name"].as_str().unwrap().chars().count(), 32);
}
