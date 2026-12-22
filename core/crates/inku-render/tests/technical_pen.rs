use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
use serde_json::json;

fn draw(version: &str, weight: &str, profile: SvgProfile) -> Result<String, String> {
    let score = serde_json::from_value(json!({
        "version": version,
        "instructions": [{"primitive": "line", "from": [0.1, 0.2], "to": [0.8, 0.7],
                          "weight": weight, "style": "dashed", "color": "red"}]
    }))
    .map_err(|error| format!("{error}"))?;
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
    .map_err(|error| format!("{error}"))
}

#[test]
fn technical_pen_requires_its_edition_and_keeps_a_precise_dashed_line() {
    let old: inku_score::Score = serde_json::from_value(json!({
        "version": "0.26.0", "instructions": [{"primitive": "line", "weight": "technical_pen"}]
    }))
    .unwrap();
    assert!(old.validate_schema_edition().is_err());
    let template: inku_score::Score = serde_json::from_value(json!({
        "version": "0.26.0", "instructions": [{"primitive": "square"}],
        "object_templates": [{"instruction_index": 0, "aspect": [1, 1], "body": {
            "version": "0.27.0", "instructions": [{"primitive": "line", "weight": "technical_pen"}]
        }}]
    }))
    .unwrap();
    assert!(template.validate_schema_edition().is_err());
    for profile in [
        SvgProfile::Display,
        SvgProfile::Live,
        SvgProfile::Editable,
        SvgProfile::Compat,
    ] {
        let svg = draw("0.27.0", "technical_pen", profile).unwrap();
        assert!(svg.contains("stroke-linecap=\"butt\""), "{profile:?}");
        assert!(svg.contains("stroke-dasharray=\"12,8\""), "{profile:?}");
        assert!(svg.contains("#cc0000"), "{profile:?}");
        assert!(!svg.contains("performance_touch_"), "{profile:?}");
        assert!(!svg.contains("texture-pen"), "{profile:?}");
    }
}

#[test]
fn a_filled_technical_pen_point_is_a_circle_without_an_outline() {
    let score = serde_json::from_value(json!({"version":"0.27.0", "instructions":[{
        "primitive":"point", "center":[0.5,0.5], "radius":0.006,
        "weight":"technical_pen", "color":"black", "filled":true, "surface":{"texture":"solid"}
    }]}))
    .unwrap();
    let svg = render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: [("black".to_owned(), "#111111".to_owned())].into(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    assert!(svg.contains("r=\"6\""));
    assert!(svg.contains("stroke=\"none\""));
    assert!(svg.contains("fill=\"#111111\""));
    assert!(!svg.contains("solid-base-fill-v1"));
}

#[test]
fn a_faint_flat_circle_keeps_exact_geometry_and_separate_opacities() {
    let score = serde_json::from_value(json!({"version":"0.27.0", "instructions":[{
        "primitive":"circle", "center":[0.5,0.5], "radius":0.1,
        "weight":"technical_pen", "color":"black", "filled":true, "surface_intensity":"faint"
    }]}))
    .unwrap();
    let svg = render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: [("black".to_owned(), "#111111".to_owned())].into(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    assert!(svg.contains("stroke-opacity=\"0.55\""));
    assert!(svg.contains("fill-opacity=\"0.3\""));
    assert!(!svg.contains("solid-base-fill-v1"));
}

#[test]
fn display_filters_each_contiguous_run_of_other_tools_as_one_group() {
    let line = |weight: &str, y: f64| {
        json!({
            "primitive":"line", "from":[0.1,y], "to":[0.9,y], "weight":weight
        })
    };
    let score = serde_json::from_value(json!({"version":"0.27.0", "instructions":[
        line("watercolor",0.1),line("watercolor",0.2),line("technical_pen",0.3),
        line("watercolor",0.4),line("watercolor",0.5)
    ]}))
    .unwrap();
    let svg = render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: [("black".to_owned(), "#111111".to_owned())].into(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    assert_eq!(svg.matches("filter=\"url(#performance_touch_").count(), 2);
}

#[test]
fn technical_hatching_is_geometric_and_independent_of_render_seed() {
    for texture in ["hatch", "crosshatch"] {
        let score = json!({"version":"0.27.0", "instructions":[{
            "primitive":"circle", "center":[0.5,0.5], "radius":0.2,
            "weight":"technical_pen", "color":"black", "filled":true, "surface":{"texture":texture}
        }]});
        let draw = |seed| {
            render(RenderRequest {
                score: serde_json::from_value(score.clone()).unwrap(),
                options: RenderOptions {
                    resolved_color_map: [("black".to_owned(), "#111111".to_owned())].into(),
                    catalog_id: None,
                    canvas: CanvasSize::new(1000.0, 1000.0),
                    canvas_aspect_id: "square".into(),
                    svg_profile: SvgProfile::Display,
                    render_seed: Some(seed),
                    composition_seed: None,
                    wild: false,
                    error_policy: Default::default(),
                },
            })
            .unwrap()
            .svg
        };
        let a = draw(7);
        let b = draw(8191);
        let layer = |svg: &str| svg[svg.find("id=\"layer_10_content\"").unwrap()..].to_owned();
        assert_eq!(layer(&a), layer(&b), "{texture}");
        assert!(a.contains("surface-stroke-v1 hatch-spacing-"), "{texture}");
        assert!(!a.contains("stroke-linecap=\"round\""), "{texture}");
        for line in a
            .split("<line ")
            .filter(|line| line.contains("surface-stroke-v1 hatch-spacing-"))
        {
            let tag = line.split('>').next().unwrap();
            assert!(tag.contains("stroke=\"#111111\""), "{texture}: {tag}");
            assert!(tag.contains("stroke-opacity=\"1\""), "{texture}: {tag}");
        }
    }
}

#[test]
fn live_keeps_the_displacement_on_an_unrelated_object_template() {
    let score = serde_json::from_value(json!({
        "version":"0.27.0",
        "instructions":[
            {"primitive":"square","position":[0.0,0.0],"size":[1.0,1.0],"weight":"pen","color":"blue"},
            {"primitive":"line","from":[0.2,0.2],"to":[0.8,0.2],"weight":"technical_pen"}
        ],
        "object_templates":[{"instruction_index":0,"aspect":[1,1],"body":{
            "version":"0.25.0","instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.2,"weight":"watercolor"}]
        }}]
    })).unwrap();
    let svg = render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Live,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    let group = svg
        .split("id=\"instruction_000_square_blue\"")
        .nth(1)
        .expect("template group");
    let tag = group.split('>').next().unwrap();
    assert!(tag.contains("filter=\"url(#performance_touch_"), "{tag}");
}

#[test]
fn display_displaces_a_reserve_mask_together_with_its_watercolor() {
    let score = serde_json::from_value(json!({"version":"0.27.0", "instructions":[
        {"primitive":"circle","center":[0.3,0.5],"radius":0.19,"weight":"watercolor","filled":true},
        {"primitive":"line","from":[0.5,0.1],"to":[0.5,0.9],"weight":"technical_pen"},
        {"primitive":"circle","center":[0.7,0.5],"radius":0.19,"weight":"watercolor","filled":true},
        {"primitive":"circle","center":[0.3,0.5],"radius":0.07,"weight":"pen","process":"reserved"}
    ]}))
    .unwrap();
    let svg = render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    assert!(
        svg.contains("<g filter=\"url(#performance_touch_7)\"><g mask=\"url(#process-reserve)\">")
    );
}

#[test]
fn technical_pen_widths_and_a_faint_dotted_line_keep_their_values() {
    for (thinness, width) in [
        (None, "2"),
        (Some("extra_fine"), "0.7"),
        (Some("fine"), "1.2"),
        (Some("thick"), "3.5"),
        (Some("extra_thick"), "6"),
    ] {
        let score = serde_json::from_value(json!({"version":"0.27.0", "instructions":[{
            "primitive":"line", "from":[0.1,0.2], "to":[0.8,0.7], "weight":"technical_pen",
            "thinness":thinness, "style":"dotted", "surface_intensity":"faint"
        }]}))
        .unwrap();
        let svg = render(RenderRequest {
            score,
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(7),
                composition_seed: None,
                wild: false,
                error_policy: Default::default(),
            },
        })
        .unwrap()
        .svg;
        let tag = svg
            .split("<line ")
            .nth(1)
            .unwrap()
            .split('>')
            .next()
            .unwrap();
        assert!(tag.contains(&format!("stroke-width=\"{width}\"")), "{tag}");
        assert!(tag.contains("stroke-dasharray=\"2,6\""), "{tag}");
        assert!(tag.contains("stroke-opacity=\"0.55\""), "{tag}");
    }
}

#[test]
fn technical_pen_keeps_an_explicit_wave_as_a_polyline() {
    let score = serde_json::from_value(json!({"version":"0.27.0", "instructions":[{
        "primitive":"line", "from":[0.1,0.2], "to":[0.8,0.7], "weight":"technical_pen",
        "variation":{"quality":"wave", "dimensions":["position_y"]}
    }]}))
    .unwrap();
    let svg = render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".into(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg;
    assert!(svg.contains("<polyline "));
    assert!(!svg.contains("performance_touch_"));
}
