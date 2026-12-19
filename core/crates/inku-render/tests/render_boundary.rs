use std::collections::BTreeMap;

use inku_render::render::{build_render_metadata, render};
use inku_render::svg::{Document, Element, format_number};
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile};

fn score(json: &str) -> Score {
    serde_json::from_str(json).unwrap()
}

#[test]
fn i183_color_cycle_svg_is_unchanged_by_machine_color_note() {
    let score = score(
        r#"{"version":"0.1.0","instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.05,"color":"black","color_hint":"white foreground made visible","arrangement":{"count":3,"layout":"horizontal","color_cycle":["blue","red"]}}]}"#,
    );
    let options = RenderOptions {
        resolved_color_map: BTreeMap::new(),
        catalog_id: None,
        canvas: CanvasSize::new(1000.0, 1000.0),
        canvas_aspect_id: "square".to_owned(),
        svg_profile: SvgProfile::Display,
        render_seed: Some(31),
        composition_seed: Some(17),
        wild: false,
        error_policy: Default::default(),
    };
    let with_note = render(RenderRequest {
        score: score.clone(),
        options: options.clone(),
    })
    .unwrap();
    let mut without_note = score;
    without_note.instructions[0].color_hint = None;
    let without_note = render(RenderRequest {
        score: without_note,
        options,
    })
    .unwrap();
    assert_eq!(with_note.svg, without_note.svg);
    assert!(with_note.svg.contains("#2c3e91") && with_note.svg.contains("#a2342a"));
}

#[test]
fn canonical_python_score_accepts_explicit_null_fields() {
    let input = score(
        r#"{"version":"0.1.0","canvas":{"aspect":"square","ground":null},
        "background":"white","presence":null,"instructions":[{
        "primitive":"arc","note":null,"from":null,"to":null,
        "center":[0.5,0.5],"radius":0.27,"sides":null,"position":null,
        "size":null,"angle_start":15.0,"angle_end":285.0,"rotation":null,
        "filled":false,"style":"solid","weight":"brush_thick",
        "mode":"additive","carve_depth":null,"color":"black",
        "color_hint":null,"variation":null,"arrangement":null,"at":null,
        "relation":null,"thinness":null,"surface":null}]}"#,
    );

    assert_eq!(input.instructions.len(), 1);
}

#[test]
fn canonical_python_render_request_accepts_the_reference_shape() {
    let request: RenderRequest = serde_json::from_str(
        r##"{"score":{"version":"0.1.0","canvas":{"aspect":"square","ground":null},
        "background":"white","presence":null,"instructions":[{
        "primitive":"arc","note":null,"from":null,"to":null,
        "center":[0.5,0.5],"radius":0.27,"sides":null,"position":null,
        "size":null,"angle_start":15.0,"angle_end":285.0,"rotation":null,
        "filled":false,"style":"solid","weight":"brush_thick",
        "mode":"additive","carve_depth":null,"color":"black",
        "color_hint":null,"variation":null,"arrangement":null,"at":null,
        "relation":null,"thinness":null,"surface":null}]},"options":{
        "resolved_color_map":{"white":"#ffffff","black":"#111111",
        "blue":"#2c3e91","red":"#a2342a","green":"#2f6b3a",
        "gray":"#888888"},"catalog_id":null,"canvas":{"width":1000.0,
        "height":1000.0},"canvas_aspect_id":"square",
        "svg_profile":"editable","render_seed":12345,
        "composition_seed":null,"wild":false}}"##,
    )
    .unwrap();

    assert_eq!(request.score.instructions.len(), 1);
}

#[test]
fn canonical_python_canvas_ground_accepts_the_full_explicit_shape() {
    let ground: inku_render::types::CanvasGroundSpec = serde_json::from_str(
        r#"{"material":"canvas","tone":"off_white","grain":"medium",
        "density":0.45,"opacity":0.16,"seed":13579}"#,
    )
    .unwrap();
    let input = score(
        r#"{"canvas":{"aspect":"square","ground":{"material":"canvas",
        "tone":"off_white","grain":"medium","density":0.45,
        "opacity":0.16,"seed":13579}},"instructions":[]}"#,
    );

    assert_eq!(ground.density, 0.45);
    assert!(matches!(input.canvas, inku_render::types::Canvas::Spec(_)));
}

#[test]
fn render_boundary_is_one_owned_request_and_output_shape() {
    let request = RenderRequest {
        score: score(r#"{"instructions":[]}"#),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: None,
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    assert_eq!(request.options.render_seed, None);
}

#[test]
fn texture_metadata_matches_the_visible_surface_policy() {
    let input = score(
        r#"{"canvas":{"aspect":"square","ground":{"material":"paper"}},
        "instructions":[
          {"primitive":"circle","center":[0.5,0.5],"radius":0.1,
           "surface":{"texture":"grain","density":0.4,"opacity":0.3}},
          {"primitive":"line","from":[0.1,0.1],"to":[0.9,0.9],
           "surface":{"texture":"grain"}}
        ]}"#,
    );
    let metadata = build_render_metadata(&input, SvgProfile::Compat);
    assert_eq!(
        metadata.render_engine_version,
        inku_render::RENDER_ENGINE_VERSION
    );
    assert!(metadata.texture_degraded);
    assert!(metadata.render_canvas_ground.is_some());
    assert_eq!(metadata.render_surface_textures.len(), 1);
    assert_eq!(metadata.render_surface_textures[0].instruction_index, 0);
}

#[test]
fn svg_tree_escapes_values_and_serializes_once() {
    let mut document = Document::new(CanvasSize::new(1000.0, 500.0));
    let mut group = Element::new("g").attr("id", "a&b\"c");
    group.push(Element::new("path").attr("d", "M 0 0 L 1 1"));
    group.push_text("<safe>");
    document.push(group);
    let svg = document.serialize();
    assert!(svg.contains("viewBox=\"0 0 1000 500\""));
    assert!(svg.contains("id=\"a&amp;b&quot;c\""));
    assert!(svg.contains("&lt;safe&gt;"));
    assert_eq!(svg.matches("<svg").count(), 1);
    assert_eq!(format_number(-0.0), "0");
}

#[test]
fn engine_renders_every_primitive_through_one_request() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[
              {"primitive":"line","from":[0.1,0.1],"to":[0.9,0.1],"weight":"pencil"},
              {"primitive":"circle","center":[0.2,0.3],"radius":0.06,"weight":"rotring"},
              {"primitive":"ellipse","center":[0.5,0.3],"size":[0.2,0.1],"weight":"pen"},
              {"primitive":"square","position":[0.7,0.2],"size":[0.12,0.12],"weight":"rotring"},
              {"primitive":"triangle","position":[0.1,0.55],"size":[0.15,0.15],"weight":"pen"},
              {"primitive":"polygon","center":[0.4,0.65],"radius":0.08,"sides":6,"weight":"rotring"},
              {"primitive":"arc","center":[0.65,0.65],"radius":0.1,"angle_start":20,"angle_end":150,"weight":"pen"},
              {"primitive":"cloudform","center":[0.85,0.7],"size":[0.18,0.12],"weight":"rotring"}
            ]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed: Some(431),
            composition_seed: Some(17),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let first = render(request.clone()).unwrap();
    let second = render(request).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        first.metadata.render_engine_version,
        inku_render::RENDER_ENGINE_VERSION
    );
    assert!(first.svg.starts_with("<svg"));
    assert!(first.svg.ends_with("</svg>"));
    assert!(first.svg.contains("stroke-engine-v1"));
    assert!(first.svg.contains("contour-stroke-v1"));
    assert!(first.svg.contains("cloudform contour-v1"));
    assert!(!first.svg.contains("NaN"));
    assert!(!first.svg.contains("<filter"));
    assert!(!first.svg.contains("<clipPath"));
}

#[test]
fn filled_crescent_uses_the_saijiki_contour_and_physical_bbox() {
    let request = RenderRequest {
        score: score(
            r#"{"version":"0.2.0","instructions":[{
                "primitive":"arc","arc_form":"crescent","center":[0.5,0.5],
                "size":[0.2,0.257256],"rotation":30,"filled":true,"weight":"rotring",
                "color":"black"
            }]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Editable,
            render_seed: Some(17),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).expect("crescent must render");
    assert!(output.svg.contains("C "));
    assert!(output.svg.contains("rotate(30 500 500)"));
    assert!(output.svg.contains("fill=\"#111111\""));
    assert!(!output.svg.contains(" NaN"));
}

#[test]
fn wide_canvas_square_rotation_uses_the_physical_center() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"square","position":[0.45,0.4],
            "size":[0.2,0.2],"rotation":30,"weight":"rotring"}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1_000.0, 500.0),
            canvas_aspect_id: "wide".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed: Some(431),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).unwrap();
    assert!(output.svg.contains("rotate(30 500 250)"));
}

#[test]
fn render_request_has_a_stable_json_wire_shape() {
    let request = RenderRequest {
        score: score(r#"{"instructions":[]}"#),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 500.0),
            canvas_aspect_id: "landscape".to_owned(),
            svg_profile: SvgProfile::Editable,
            render_seed: None,
            composition_seed: Some(-7),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let wire = serde_json::to_string(&request).unwrap();
    let decoded: RenderRequest = serde_json::from_str(&wire).unwrap();
    assert_eq!(decoded, request);
    let output = render(decoded).unwrap();
    assert!(output.svg.contains("id=\"inku_artboard\""));
    assert!(output.svg.contains("id=\"inku_metadata\""));
}

#[test]
fn connected_failures_render_sources_and_report_original_indices_for_both_policies() {
    let connected_score = score(
        r#"{"instructions":[
        {"primitive":"line","from":[0.1,0.2],"to":[0.4,0.2],"color":"red"},
        {"primitive":"line","from":[0.5,0.2],"to":[0.8,0.2],"color":"blue",
         "relation":{"type":"connected","target_instruction_index":0,"position_authority":"numeric_fixed"}},
        {"primitive":"point","center":[0.7,0.5],"radius":0.006,"color":"green",
         "relation":{"type":"connected","target_instruction_index":1,"position_authority":"named_movable"}},
        {"primitive":"point","center":[0.8,0.8],"radius":0.006,"color":"black"}
        ]}"#,
    );
    let options = RenderOptions {
        resolved_color_map: BTreeMap::new(),
        catalog_id: None,
        canvas: CanvasSize::new(1000.0, 1000.0),
        canvas_aspect_id: "square".to_owned(),
        svg_profile: SvgProfile::Editable,
        render_seed: Some(31),
        composition_seed: None,
        wild: false,
        error_policy: Default::default(),
    };

    let mut stop_options = options.clone();
    stop_options.error_policy = inku_render::types::ScoreErrorPolicy::Stop;
    let stopped = render(RenderRequest {
        score: connected_score.clone(),
        options: stop_options,
    })
    .expect("legacy Stop also recovers relation failures");

    let mut continued_options = options;
    continued_options.error_policy = inku_render::types::ScoreErrorPolicy::OmitAndContinue;
    let continued = render(RenderRequest {
        score: connected_score,
        options: continued_options,
    })
    .expect("independent instructions render with omission metadata");
    assert!(continued.svg.contains("instruction_000_line_red"));
    assert!(continued.svg.contains("instruction_003_point_black"));
    assert!(continued.svg.contains("instruction_001_line_blue"));
    assert!(continued.svg.contains("instruction_002_point_green"));
    assert_eq!(stopped.svg, continued.svg);
    let execution = continued.metadata.execution.expect("typed omissions");
    assert_eq!(execution.rendered_instruction_indices, [0, 1, 2, 3]);
    assert_eq!(execution.diagnostics.len(), 1);
    assert_eq!(
        execution.diagnostics[0].disposition,
        inku_render::types::ScoreExecutionDisposition::RelationOmitted
    );
}

#[test]
fn connected_elsewhere_keeps_composite_svg_ids_on_expanded_drawing_ordinals() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[
            {"primitive":"square","position":[0.35,0.4],"size":[0.2,0.2],"weight":"pencil",
             "arrangement":{"count":2,"group_size":2,"layout":"radial","center":[0.5,0.5],
                            "radius":0.25,"color_cycle":["blue","red"]}},
            {"primitive":"circle","center":[0.45,0.5],"radius":0.03,"weight":"pencil"},
            {"primitive":"line","from":[0.1,0.8],"to":[0.3,0.8]},
            {"primitive":"line","from":[0.6,0.8],"to":[0.8,0.8],
             "relation":{"type":"connected","target_instruction_index":2,
                         "position_authority":"numeric_fixed"}},
            {"primitive":"point","center":[0.8,0.2],"radius":0.006}
            ]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1_000.0, 500.0),
            canvas_aspect_id: "wide".to_owned(),
            svg_profile: SvgProfile::Editable,
            render_seed: Some(41),
            composition_seed: Some(17),
            wild: false,
            error_policy: inku_render::types::ScoreErrorPolicy::OmitAndContinue,
        },
    };

    let output = render(request).expect("composite and independent Connected pair render");
    for id in [
        "instruction_000_square_blue",
        "instruction_001_circle_blue",
        "instruction_002_square_red",
        "instruction_003_circle_red",
        "instruction_004_line_black",
        "instruction_006_point_black",
        "mark_000_000_square",
        "mark_001_000_circle",
        "mark_002_000_square",
        "mark_003_000_circle",
        "mark_004_000_line",
        "mark_006_000_point",
    ] {
        assert_eq!(
            output.svg.matches(&format!("id=\"{id}\"")).count(),
            1,
            "missing or duplicate SVG id {id}"
        );
    }
    assert!(output.svg.contains("instruction_005_line_black"));
    assert!(output.svg.contains("mark_005_000_line"));
    let execution = output.metadata.execution.expect("typed Connected omission");
    assert_eq!(
        execution.rendered_instruction_indices,
        [0, 1, 0, 1, 2, 3, 4]
    );
}

#[test]
fn abstract_presence_is_emitted_in_its_owned_layer() {
    let request = RenderRequest {
        score: score(
            r#"{"presence":{"kind":"group_like","intensity":"high",
            "symmetry":"radial","gaze_pressure":"medium","contour_density":"medium"},
            "instructions":[]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Editable,
            render_seed: Some(431),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).unwrap();
    let presence_layer = output.svg.find("id=\"layer_20_presence\"").unwrap();
    let presence = output.svg.find("id=\"presence_layer\"").unwrap();
    assert!(presence > presence_layer);
    assert!(output.svg[presence..].contains("<circle"));
    assert!(!output.svg.contains("NaN"));
}

#[test]
fn engine_renders_every_surface_without_profile_only_geometry() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[
              {"primitive":"circle","center":[0.15,0.18],"radius":0.08,"weight":"pencil","surface":{"texture":"stipple","density":0.4}},
              {"primitive":"ellipse","center":[0.40,0.18],"size":[0.16,0.11],"weight":"rotring","surface":{"texture":"paper_grain"}},
              {"primitive":"square","position":[0.60,0.10],"size":[0.16,0.16],"weight":"pen","surface":{"texture":"wash"}},
              {"primitive":"triangle","position":[0.08,0.40],"size":[0.18,0.16],"weight":"rotring","surface":{"texture":"hatch","direction":"vertical"}},
              {"primitive":"polygon","center":[0.40,0.49],"radius":0.10,"sides":6,"weight":"pencil","surface":{"texture":"crosshatch","spacing_gradient":"coarse_to_dense"}},
              {"primitive":"cloudform","center":[0.68,0.49],"size":[0.18,0.14],"weight":"pen","surface":{"texture":"aquatint","tone_steps":4}},
              {"primitive":"circle","center":[0.20,0.76],"radius":0.09,"weight":"pen","surface":{"texture":"bleed","bleed":0.5}},
              {"primitive":"square","position":[0.42,0.68],"size":[0.17,0.17],"weight":"pencil","surface":{"texture":"grain"}}
            ]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed: Some(431),
            composition_seed: Some(17),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let first = render(request.clone()).unwrap();
    let second = render(request).unwrap();
    assert_eq!(first, second);
    for texture in [
        "stipple",
        "paper_grain",
        "wash",
        "hatch",
        "crosshatch",
        "aquatint",
        "bleed",
        "grain",
    ] {
        assert!(
            first.svg.contains(&format!("_{texture}\"")),
            "missing surface {texture}"
        );
    }
    // Compat lays 粒 as a flat tone of its cover (render engine 104: the grain is
    // a noise filter elsewhere).
    assert!(first.svg.contains("surface-grain-noise-v1"));
    assert_eq!(first.metadata.render_surface_textures.len(), 8);
    assert!(!first.svg.contains("<filter"));
    assert!(!first.svg.contains("<clipPath"));
    assert!(!first.svg.contains("NaN"));
    assert!(!first.svg.contains("inf"));
}

#[test]
fn engine_preserves_every_ground_between_background_and_content() {
    for material in [
        "paper",
        "washi",
        "ink_wash",
        "charcoal_ground",
        "canvas",
        "drawing_paper",
        "mezzotint",
    ] {
        for profile in [
            SvgProfile::Display,
            SvgProfile::Editable,
            SvgProfile::Compat,
        ] {
            let request = RenderRequest {
                score: score(&format!(
                    r#"{{"canvas":{{"aspect":"square","ground":{{"material":"{material}","tone":"warm","grain":"medium"}}}},"instructions":[]}}"#
                )),
                options: RenderOptions {
                    resolved_color_map: BTreeMap::new(),
                    catalog_id: None,
                    canvas: CanvasSize::new(1000.0, 1000.0),
                    canvas_aspect_id: "square".to_owned(),
                    svg_profile: profile,
                    render_seed: Some(431),
                    composition_seed: None,
                    wild: false,
                    error_policy: Default::default(),
                },
            };
            let output = render(request).unwrap();
            let background = output.svg.find("id=\"background\"").unwrap();
            let ground = output.svg.find("id=\"layer_01_canvas_ground\"").unwrap();
            let content = output.svg.find("id=\"layer_10_content\"").unwrap();
            assert!(
                background < ground && ground < content,
                "ground order: {material}"
            );
            assert!(
                output.svg.contains("<pattern"),
                "ground pattern: {material}"
            );
            if profile == SvgProfile::Display {
                assert!(output.svg.contains("<filter"));
                assert!(output.svg.contains("url(#performance_touch_431)"));
            } else {
                assert!(!output.svg.contains("<filter"));
            }
            assert!(!output.svg.contains("<clipPath"));
            assert_eq!(
                serde_json::to_string(
                    &output
                        .metadata
                        .render_canvas_ground
                        .as_ref()
                        .unwrap()
                        .material
                )
                .unwrap(),
                format!("\"{material}\"")
            );
        }
    }
}

#[test]
fn print_tools_add_plate_tone_after_marks_only_with_a_render_seed() {
    let make_request = |render_seed| RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"line","from":[0.1,0.2],"to":[0.9,0.8],"weight":"drypoint"}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed,
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let seeded = render(make_request(Some(431))).unwrap();
    let mark = seeded.svg.find("stroke-engine-v1").unwrap();
    let plate = seeded.svg.find("id=\"layer_15_plate_tone\"").unwrap();
    assert!(mark < plate);
    assert!(!seeded.svg.contains("<filter"));
    assert!(
        !render(make_request(None))
            .unwrap()
            .svg
            .contains("layer_15_plate_tone")
    );
}

#[test]
fn hand_fills_are_tool_fields_while_machine_fills_remain_regions() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[
              {"primitive":"circle","center":[0.3,0.5],"radius":0.18,"weight":"pencil","filled":true},
              {"primitive":"square","position":[0.58,0.32],"size":[0.30,0.30],"weight":"rotring","filled":true},
              {"primitive":"triangle","position":[0.10,0.10],"size":[0.16,0.16],"weight":"brush_thick","surface":{"texture":"solid"}}
            ]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed: Some(431),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).unwrap();
    // Hand tools fill with their tool field; the machine tool keeps a region.
    assert!(output.svg.contains("class=\"tool-fill-compat-v1\""));
    assert!(output.svg.contains("class=\"solid-fill-v1\""));
    assert!(output.svg.contains("<polygon"));
    assert!(!output.svg.contains("<clipPath"));
    assert!(!output.svg.contains("NaN"));
}

#[test]
fn display_owns_material_filters_but_compat_remains_filter_free() {
    let make_request = |profile| RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"line","from":[0.1,0.2],"to":[0.9,0.8],"weight":"pencil"}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(431),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let display = render(make_request(SvgProfile::Display)).unwrap();
    assert!(display.svg.contains("id=\"texture-pencil\""));
    assert!(display.svg.contains("filter=\"url(#texture-pencil)\""));
    assert!(display.svg.contains("id=\"performance_touch_431\""));
    // A region from this thin line's bounding box would cut displaced pixels.
    assert!(display.svg.contains(
        "filterUnits=\"userSpaceOnUse\" x=\"-20\" y=\"-20\" width=\"1040\" height=\"1040\""
    ));
    let compat = render(make_request(SvgProfile::Compat)).unwrap();
    assert!(!compat.svg.contains("<filter"));
    assert!(!compat.svg.contains("filter=\""));
}

#[test]
fn display_grain_tile_is_reusable_and_not_filtered_per_dab() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.2,"weight":"pencil","surface":{"texture":"grain"}}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(431),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).unwrap();
    // The grain is one noise filter on the face (render engine 104): no point
    // is its own element, so none carries a filter of its own.
    assert_eq!(output.svg.matches("<filter id=\"surface_noise_").count(), 1);
    assert!(!output.svg.contains("<pattern id=\"surface_grain_"));
    assert!(output.svg.contains("surface-grain-noise-v1"));
}

#[test]
fn solid_fill_profile_boundary_keeps_base_and_scopes_mottle() {
    let make_request = |profile| RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.25,"weight":"pen","filled":true,"surface":{"texture":"solid"}}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(2718),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    for profile in [SvgProfile::Display, SvgProfile::Editable] {
        let output = render(make_request(profile)).unwrap();
        // The tool-specific solid fill replaced the shared mottle overlay.
        assert!(output.svg.contains("class=\"solid-base-fill-v1\""));
        assert!(!output.svg.contains("solid-mottle-overlay-v1"));
    }
    let compat = render(make_request(SvgProfile::Compat)).unwrap();
    assert!(compat.svg.contains("class=\"solid-base-fill-v1\""));
    assert!(!compat.svg.contains("solid-mottle-overlay-v1"));
    assert!(!compat.svg.contains("<filter"));
}

#[test]
fn computer_solid_remains_a_periodic_fill_field() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.25,"weight":"computer","filled":true,"surface":{"texture":"solid"}}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Editable,
            render_seed: Some(2718),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).unwrap();
    assert!(output.svg.contains("class=\"computer-crt-fill-v1\""));
    assert!(!output.svg.contains("solid-mottle-overlay-v1"));
}

#[test]
fn tiny_hand_fill_is_one_dab_instead_of_scanlines() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.005,"weight":"pen","filled":true}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Editable,
            render_seed: Some(12345),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).unwrap();
    // A tiny hand fill is one closed region, never a run of scanlines.
    assert!(output.svg.contains("class=\"solid-base-fill-v1\""));
    assert!(!output.svg.contains("fill-stroke-v1 strokes-"));
}

#[test]
fn compat_grain_omits_the_nonportable_pattern_class() {
    let request = RenderRequest {
        score: score(
            r#"{"instructions":[{"primitive":"square","position":[0.3,0.3],"size":[0.4,0.4],"weight":"pen","filled":true,"surface":{"texture":"grain"}}]}"#,
        ),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed: Some(73),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let output = render(request).unwrap();
    // Compat lays 粒 as one flat tone of its cover (render engine 104).
    assert!(output.svg.contains("class=\"surface-grain-noise-v1\""));
    assert!(!output.svg.contains("class=\"surface-grain-pattern-v1\""));
    assert!(!output.svg.contains("<filter"));
}

fn request_for(score_json: &str) -> RenderRequest {
    RenderRequest {
        score: score(score_json),
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(7),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    }
}

#[test]
fn values_outside_the_schema_ranges_are_refused_before_drawing() {
    // A ground density of 1,000 used to draw 30 MB of paper grain.
    let error = render(request_for(
        r#"{"version":"0.12.0","canvas":{"aspect":"square",
        "ground":{"material":"paper","grain":"fine","density":1000}},
        "instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.3}]}"#,
    ))
    .unwrap_err();
    assert!(matches!(
        error,
        inku_render::render::RenderError::InvalidScore(_)
    ));
}

#[test]
fn plain_render_refuses_a_count_no_host_allows() {
    // This count kept render computing positions for more than 20 minutes.
    let error = render(request_for(
        r#"{"version":"0.9.0","instructions":[{"primitive":"point",
        "center":[0.5,0.5],"radius":0.01,
        "arrangement":{"count":4294967295,"layout":"scatter"}}]}"#,
    ))
    .unwrap_err();
    assert!(matches!(
        error,
        inku_render::render::RenderError::ResourceAuthority(_)
    ));
}

#[test]
fn a_mark_spanning_many_canvases_is_refused_before_drawing() {
    // A wash cloudform 4,096 canvases tall drew a 302 MB SVG in nine seconds.
    let error = render(request_for(
        r#"{"version":"0.9.0","instructions":[{"primitive":"circle",
        "center":[0.5,0.5],"radius":10,"surface":{"texture":"wash"}}]}"#,
    ))
    .unwrap_err();
    assert!(matches!(
        error,
        inku_render::render::RenderError::MarkTooLarge {
            instruction_index: 0
        }
    ));
}

#[test]
fn shallow_arc_extent_uses_swept_stroke_and_still_rejects_large_arcs() {
    let shallow = request_for(
        r#"{"version":"0.9.0","instructions":[{"primitive":"arc","center":[0.5,5.5725],"radius":5.0725,"angle_start":84.9104,"angle_end":95.0896}]}"#,
    );
    assert!(render(shallow.clone()).is_ok());
    let huge = request_for(
        r#"{"version":"0.9.0","instructions":[{"primitive":"arc","center":[0.5,0.5],"radius":10,"angle_start":0,"angle_end":180}]}"#,
    );
    assert!(matches!(
        render(huge.clone()),
        Err(inku_render::render::RenderError::MarkTooLarge {
            instruction_index: 0
        })
    ));
    #[cfg(feature = "geometry-export")]
    {
        let budget = inku_score::ResourceBudget {
            maximum: inku_score::ResourceDemand {
                logical_objects: 16,
                primitive_marks: 16,
                object_templates: 16,
                maximum_per_template_primitive_marks: 16,
                maximum_resolved_count: 16,
                template_nodes: 16,
                anchor_instances: 16,
                transform_instances: 16,
                placement_instances: 16,
                fill_instances: 16,
            },
        };
        let hard = inku_score::HardResourcePolicy {
            identity: "arc-extent-test.v1".into(),
            budget,
        };
        let export = |request| {
            inku_render::geometry_export::export_geometry(
                request,
                &hard,
                inku_score::OperationalResourceBudget(budget),
                16,
            )
        };
        assert!(export(&shallow).is_ok());
        assert_eq!(export(&huge).unwrap_err(), "mark_extent_exceeded");
    }
}

#[test]
fn a_mark_missing_its_geometry_is_refused_by_name() {
    // Drawing reads each primitive's fields once; the first one missing, in
    // the order drawing reads them, names the refusal instead of a panic.
    let error = render(request_for(
        r#"{"version":"0.9.0","instructions":[{"primitive":"arc",
        "center":[0.5,0.5]}]}"#,
    ))
    .unwrap_err();
    assert_eq!(error.to_string(), "Arc requires 'radius'");
}

#[test]
fn a_non_finite_value_is_refused_with_its_instruction() {
    // A rotring line is drawn as a plain `<line>`, so an end 1e308 canvas
    // widths away prints as `inf` in pixels. (Hand strokes drop such points.)
    let error = render(request_for(
        r#"{"version":"0.9.0","instructions":[{"primitive":"circle",
        "center":[0.5,0.5],"radius":0.1},{"primitive":"line","weight":"rotring",
        "from":[1e308,0.5],"to":[0.5,0.5]}]}"#,
    ))
    .unwrap_err();
    assert_eq!(
        error,
        inku_render::render::RenderError::NonFiniteSvg {
            instruction_index: Some(1)
        }
    );
}

#[test]
fn a_host_color_that_is_not_hex_falls_back_and_is_reported() {
    // Color values go into SVG attributes as they are.
    let mut request = request_for(
        r#"{"version":"0.9.0","instructions":[{"primitive":"circle",
        "center":[0.5,0.5],"radius":0.1,"color":"black","filled":true}]}"#,
    );
    request.options.resolved_color_map =
        BTreeMap::from([("black".to_owned(), "url(https://example.test/x)".to_owned())]);
    let output = render(request).unwrap();
    assert!(!output.svg.contains("url(https"));
    assert!(output.svg.contains("#111111"));
    assert_eq!(
        output.metadata.render_warnings,
        [inku_render::types::RenderWarning::InvalidColor {
            name: "black".to_owned()
        }]
    );
}

#[test]
fn explicit_authority_limits_a_legacy_edition_score() {
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            primitive_marks: 400,
            object_templates: 64,
            ..inku_score::ResourceDemand::default()
        },
    };
    let hard = inku_score::HardResourcePolicy {
        identity: "test".to_owned(),
        budget,
    };
    let clip = inku_render::render::CompatFillClipPolicy {
        tolerance_pixels: 0.1,
        limits: inku_render::compat_clip::ClipLimits {
            max_nodes: 1000,
            max_path_elements: 1000,
            max_flattened_points: 1000,
            max_work: 1000,
            max_output_vertices: 1000,
        },
    };
    let render = |count: u32| {
        inku_render::render::render_with_resources(
            request_for(&format!(
                r#"{{"version":"0.12.0","instructions":[{{"primitive":"circle",
                "center":[0.5,0.5],"radius":0.01,
                "arrangement":{{"count":{count},"layout":"scatter"}}}}]}}"#
            )),
            &hard,
            inku_score::OperationalResourceBudget(budget),
            clip,
        )
    };
    assert!(render(400).is_ok());
    // A legacy Score used to bypass the budget: 100,000 marks took 50 s.
    let error = render(100_000).unwrap_err();
    assert!(matches!(
        error,
        inku_render::render::RenderError::ResourceAuthority(inku_score::SavedScoreResourceError {
            reason: inku_score::SavedScoreResourceFailure::BudgetExceeded(_),
            ..
        })
    ));
}

#[test]
fn a_retry_after_a_fill_clip_refusal_reports_the_same_input_digest() {
    // A compact Score with a clipped fill group. In Compat, a clip limit of one
    // node refuses the fill and the render runs again without it (one retry);
    // the digest of the input Score, computed once and kept for the retry, is
    // the one of an unrefused render and of the Score itself.
    let saved = br##"{"background":"white","canvas":"square","fill_groups":[{"boundary":"clip_to_target","end":1,"logical_count":3,"members":[{"end":1,"start":0,"symbolic":{"count_origin":{"kind":"explicit"},"first_instance_ordinal":0,"instance_count":3,"kind":"primitive","member_ordinal":0,"owner":{"instruction_index":2,"kind":"source_instruction"}}}],"ordinal_scheme":"source_member_then_instance_v1","owner":{"kind":"instruction","source_instruction_index":2},"recipe":"uniform_in_region","start":0,"target":{"geometry":{"anchor":{"kind":"numeric","point":[0.5,0.5]},"dimensions":{"kind":"circle","radius":0.25},"kind":"shape","primitive":"circle"},"owner":{"kind":"inline_shape","source":{"clause_index":1,"region_index":1},"source_instruction_index":1},"reference_area":0.196349540849375}}],"instructions":[{"angle_end":null,"angle_start":null,"arrangement":{"center":null,"cluster_count":null,"color_cycle":[],"cols":null,"count":1,"density":"none","fade":"none","group_size":1,"jitter":0.0,"layout":"horizontal","margin":0.0,"path":"none","preserve_space":false,"radius":null,"resolved":{"anchor":{"kind":"enclosing_group"},"count_origin":{"kind":"template_single"},"domain":[1.0,1.0],"first_instance_ordinal":0,"ordinal_scheme":"source_member_then_instance_v1","owner":{"instruction_index":2,"kind":"source_instruction"},"recipe":{"kind":"place"}},"rhythm_spacing":"none","rows":null},"at":{"region":[0.5,0.5,0.5,0.5]},"carve_depth":null,"center":null,"color":"red","color_hint":null,"filled":true,"from":null,"mode":"additive","note":null,"position":null,"primitive":"point","radius":0.006,"relation":null,"rotation":null,"sides":null,"size":null,"style":"solid","surface":null,"thinness":null,"to":null,"variation":null,"weight":"pen"},{"angle_end":null,"angle_start":null,"arrangement":{"center":null,"cluster_count":null,"color_cycle":[],"cols":null,"count":1,"density":"none","fade":"none","group_size":1,"jitter":0.0,"layout":"horizontal","margin":0.0,"path":"none","preserve_space":false,"radius":null,"resolved":{"anchor":{"kind":"named","region":[0.3888888888888889,0.3888888888888889,0.6111111111111112,0.6111111111111112]},"count_origin":{"kind":"explicit"},"domain":[1.0,1.0],"first_instance_ordinal":0,"ordinal_scheme":"source_member_then_instance_v1","owner":{"instruction_index":3,"kind":"source_instruction"},"recipe":{"kind":"place"}},"rhythm_spacing":"none","rows":null},"at":{"region":[0.3888888888888889,0.3888888888888889,0.6111111111111112,0.6111111111111112]},"carve_depth":null,"center":null,"color":"blue","color_hint":null,"filled":false,"from":[0.38,0.5],"mode":"additive","note":null,"position":null,"primitive":"line","radius":null,"relation":{"gap":"medium","position_authority":"named_movable","target_instruction_index":0,"type":"connected"},"rotation":null,"sides":null,"size":null,"style":"solid","surface":null,"thinness":null,"to":[0.62,0.5],"variation":null,"weight":"pen"}],"presence":null,"resource_policy":{"accounting_id":"inku.resource-accounting.v1","hard_policy":{"budget":{"maximum":{"anchor_instances":400,"fill_instances":400,"logical_objects":400,"maximum_per_template_primitive_marks":240,"maximum_resolved_count":2000,"object_templates":64,"placement_instances":400,"primitive_marks":400,"template_nodes":512,"transform_instances":400}},"identity":"delivery-fixture.v1"},"operational_budget":{"maximum":{"anchor_instances":400,"fill_instances":400,"logical_objects":400,"maximum_per_template_primitive_marks":240,"maximum_resolved_count":2000,"object_templates":64,"placement_instances":400,"primitive_marks":400,"template_nodes":512,"transform_instances":400}}},"version":"0.10.0"}"##;
    let restored = inku_score::read_saved_score_json(saved).unwrap();
    let expected = inku_score::canonical_score_digest(&restored).unwrap();
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 400,
            primitive_marks: 400,
            object_templates: 64,
            maximum_per_template_primitive_marks: 240,
            maximum_resolved_count: 2000,
            template_nodes: 512,
            anchor_instances: 400,
            transform_instances: 400,
            placement_instances: 400,
            fill_instances: 400,
        },
    };
    let hard = inku_score::HardResourcePolicy {
        identity: "delivery-fixture.v1".to_owned(),
        budget,
    };
    let clip = inku_render::render::CompatFillClipPolicy {
        tolerance_pixels: 0.1,
        limits: inku_render::compat_clip::ClipLimits {
            max_nodes: 50_000,
            max_path_elements: 200_000,
            max_flattened_points: 200_000,
            max_work: 10_000_000,
            max_output_vertices: 200_000,
        },
    };
    let mut refusing = clip;
    refusing.limits.max_nodes = 1;
    let render_with = |clip| {
        inku_render::render::render_with_resources(
            RenderRequest {
                score: restored.clone(),
                options: RenderOptions {
                    resolved_color_map: BTreeMap::new(),
                    catalog_id: None,
                    canvas: CanvasSize::new(256.0, 256.0),
                    canvas_aspect_id: "square".to_owned(),
                    svg_profile: SvgProfile::Compat,
                    render_seed: Some(666010),
                    composition_seed: Some(17),
                    wild: false,
                    error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
                },
            },
            &hard,
            inku_score::OperationalResourceBudget(budget),
            clip,
        )
        .unwrap()
    };
    let plain = render_with(clip);
    let retried = render_with(refusing);
    let plain_execution = plain.metadata.execution.as_ref().unwrap();
    let retried_execution = retried.metadata.execution.as_ref().unwrap();
    // The refusal happened: the first instruction was omitted by the retry.
    assert_eq!(plain_execution.rendered_instruction_indices, vec![0, 1]);
    assert_eq!(retried_execution.rendered_instruction_indices, vec![1]);
    assert_eq!(plain_execution.input_score_digest, expected);
    assert_eq!(retried_execution.input_score_digest, expected);
}

/// A Score that never passed the edition gate (version 0.1.0 with Anchors)
/// reaches the checked performance. When a diagnostic is produced, the digest
/// of the input Score is needed, and canonicalization refuses the edition.
/// That must be a refusal of the Score, not a panic at the binding boundary.
#[test]
fn ungated_score_with_anchor_diagnostics_is_refused_not_panicked() {
    let input = score(
        r#"{"version":"0.1.0","instructions":[
      {"primitive":"point","center":[0.1,0.1],"radius":0.01},
      {"primitive":"line","from":[0.6,0.6],"to":[0.7,0.6],
       "relation":{"type":"along","target_anchor_index":0}}
    ],"anchors":[{"position":[0.2,0.2]}]}"#,
    );
    let outcome = std::panic::catch_unwind(|| {
        render(RenderRequest {
            score: input,
            options: RenderOptions {
                resolved_color_map: BTreeMap::new(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".to_owned(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(31),
                composition_seed: Some(17),
                wild: false,
                error_policy: Default::default(),
            },
        })
    });
    let result = outcome.expect("render must not panic on a Score the edition gate would refuse");
    assert!(
        matches!(
            result,
            Err(inku_render::render::RenderError::InvalidScore(_))
        ),
        "expected InvalidScore, got {result:?}"
    );
}
