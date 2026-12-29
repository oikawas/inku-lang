//! The pure part, without Skia (CI runs it).
//!
//! C2: each compatibility rewrite does what it should on a small SVG.
//! C6: the current core, drawing the public DDL, writes nothing outside the support table.

use std::collections::BTreeMap;

use inku_ddl::{
    MacroDefinition, SAIJIKI_ASSET_ID, SAIJIKI_V3_ASSET_ID, migrate_document_from_saijiki_v3,
};
use inku_display::{DisplayError, Rewrites, display_svg};
use inku_pipeline::core_boundary::{
    ClipPolicy, CompilerOptions, compile_committed, render_delivery,
};
use inku_pipeline::machine::{PipelineRenderOptions, VisibleDocument};
use inku_render::render::render;
use inku_render::types::{
    CanvasSize, RenderOptions, RenderRequest, Score, SurfaceTexture, SvgProfile, Weight,
};
use serde_json::{Value, json};

fn compat(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/data/compat/{name}.svg",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("compat SVG")
}

#[test]
fn pattern_and_use_href_become_xlink_href() {
    for (name, count) in [
        ("pattern-href", 1),
        ("use-href", 3),
        ("alpha-mask-white", 1),
    ] {
        let display = display_svg(&compat(name)).unwrap();
        assert_eq!(display.rewrites.href, count, "{name}");
        assert!(!display.svg.contains(" href="), "{name}");
        assert_eq!(
            display.svg.matches(" xlink:href=\"#").count(),
            count,
            "{name}"
        );
        assert!(display.svg.starts_with(
            "<svg xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns=\"http://www.w3.org/2000/svg\""
        ));
    }
}

#[test]
fn an_ellipse_becomes_the_same_path() {
    let display = display_svg(&compat("ellipse-gradient")).unwrap();
    assert_eq!(
        display.rewrites,
        Rewrites {
            href: 0,
            ellipse: 1,
            seed: 0,
            mask: 0,
            merged: 0,
            clipped: 0,
        }
    );
    let path = display.svg.find("<path ").expect("a path");
    let tag = &display.svg[path..path + display.svg[path..].find("/>").unwrap()];
    assert!(tag.contains(" d=\"M 20 100 A 80 45 0 1 0 180 100 A 80 45 0 1 0 20 100 Z\""));
    assert!(tag.contains(" fill=\"url(#g)\""));
    assert!(!display.svg.contains("ellipse"));
}

#[test]
fn a_large_seed_becomes_the_integer_blink_reads() {
    let display = display_svg(&compat("seed")).unwrap();
    assert_eq!(
        display.rewrites,
        Rewrites {
            href: 0,
            ellipse: 0,
            seed: 1,
            mask: 0,
            merged: 0,
            clipped: 0,
        }
    );
    assert!(display.svg.contains(" seed=\"253038816\""));
}

/// The control: Skia reads every mask as luminance, so an alpha mask that draws grey
/// would come out fainter than in Chrome. Such a work goes to resvg.
#[test]
fn an_alpha_mask_that_is_not_white_is_left_to_resvg() {
    assert!(display_svg(&compat("alpha-mask-white")).is_ok());
    match display_svg(&compat("alpha-mask-gray")) {
        Err(DisplayError::Unsupported(unsupported)) => {
            assert_eq!(unsupported.code, "alpha_mask_content");
        }
        other => panic!("grey alpha mask accepted: {other:?}"),
    }
}

/// The two linear gradients the core writes (the ink-wash ground's bands and the
/// computer fill, with `color-interpolation="sRGB"`) are inside the table.
#[test]
fn the_core_s_linear_gradients_are_inside_the_table() {
    for name in ["linear-gradient-wash", "linear-gradient-field"] {
        assert!(display_svg(&compat(name)).is_ok(), "{name}");
    }
}

#[test]
fn computer_lattice_fill_is_inside_the_display_table() {
    display_svg(&compat("computer-lattice")).expect("computer lattice is supported");
}

#[test]
fn the_core_s_user_space_gradients_and_round_joins_are_inside_the_table() {
    for name in ["user-space-gradient", "round-join"] {
        assert!(display_svg(&compat(name)).is_ok(), "{name}");
    }
}

#[test]
fn what_the_table_does_not_hold_is_left_to_resvg() {
    let head = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">"#;
    for (body, code) in [
        ("<text>a</text>", "element"),
        (
            r#"<rect width="1" height="1" stroke-miterlimit="1"/>"#,
            "attribute",
        ),
        (r#"<rect width="1" height="1" style="fill:red"/>"#, "style"),
        (
            r##"<defs><pattern id="p" width="1" height="1"/></defs>"##,
            "pattern_units",
        ),
        (r##"<defs><symbol id="s"/></defs>"##, "element"),
        (
            r##"<defs><linearGradient id="g" color-interpolation="linearRGB"/></defs>"##,
            "attribute",
        ),
        (r##"<line x2="5" stroke="url(#g)"/>"##, "bounding_box"),
        (r##"<use href="#missing"/>"##, "reference"),
        (
            r#"<ellipse cx="5" cy="5" rx="50%" ry="2"/>"#,
            "ellipse_geometry",
        ),
        (
            r#"<filter id="f"><feTurbulence seed="1.5"/></filter>"#,
            "seed",
        ),
    ] {
        match display_svg(&format!("{head}{body}</svg>")) {
            Err(DisplayError::Unsupported(unsupported)) => {
                assert_eq!(unsupported.code, code, "{body}")
            }
            other => panic!("{body}: {other:?}"),
        }
    }
}

/// C6. The public DDL chosen in stage 1 makes the core write every compatibility case.
/// Drawn again by the current core, through the same compile and render boundary the
/// macOS app uses and with the inputs it built, none of it may fall outside the table.
#[test]
fn the_current_core_draws_the_public_ddl_inside_the_table() {
    let fixture: Value = serde_json::from_str(include_str!("data/public-requests.json"))
        .expect("the fixture is JSON");
    let shared = &fixture["shared"];
    let definitions: Vec<MacroDefinition> =
        serde_json::from_value(shared["definitions"].clone()).expect("macro definitions");
    let clip: ClipPolicy = serde_json::from_value(shared["clip"].clone()).expect("clip policy");
    let mut totals = Rewrites::default();
    let mut compared = 0;
    let mut written = BTreeMap::<&str, usize>::new();
    for work in fixture["works"].as_array().expect("works") {
        let id = work["id"].as_str().unwrap();
        let svg = draw(
            shared,
            &definitions,
            clip,
            work,
            work["ddl"].as_str().unwrap(),
        );
        // Render engine 105 (adf7aa410, 2026-12-04) writes the ink spread's
        // noise without `stitchTiles`, with the frequency 104's stitch gave;
        // saved SVGs of 104 and before still carry it (see
        // `a_saved_ink_spread_with_stitch_tiles_stays_inside_the_table`).
        if id == "p02" || id == "p03" {
            assert!(svg.contains("<feTurbulence"), "{id}: ink spread missing");
            assert!(
                !svg.contains("stitchTiles"),
                "{id}: the ink spread writes stitchTiles again"
            );
        }
        for (case, needle) in [
            ("pattern href", "<pattern "),
            ("use href", "<use href="),
            ("alpha mask", "mask-type:alpha"),
            ("ellipse", "<ellipse "),
        ] {
            if svg.contains(needle) {
                *written.entry(case).or_default() += 1;
            }
        }
        let display = display_svg(&svg).unwrap_or_else(|error| panic!("{id}: {error}"));
        totals.href += display.rewrites.href;
        totals.ellipse += display.rewrites.ellipse;
        totals.seed += display.rewrites.seed;
        compared += 1;
    }
    assert_eq!(compared, 17);
    // Saijiki v3 (2026-10-31) took the burin and the drypoint out of the DDL: the burin
    // dots of p00 and p01 became etching, which the media draw without the white alpha
    // mask, and no DDL writes the mask any more. Saved Scores keep both tools and replay
    // on the current core, so a saved Score's burin dot keeps the case reached.
    let dot = saved_burin_dot();
    assert!(
        dot.contains("mask-type:alpha"),
        "the saved burin dot writes no alpha mask"
    );
    *written.entry("alpha mask").or_default() += 1;
    // Render engine 104 laid 粒 from a noise filter, and its points were the
    // last `use` a public DDL wrote; the saved burin's engraved cuts still place
    // theirs by `use`, so the saved dot keeps the href case reached.
    assert!(
        dot.contains("<use href="),
        "the saved burin dot writes no use href"
    );
    *written.entry("use href").or_default() += 1;
    let display = display_svg(&dot).unwrap_or_else(|error| panic!("saved burin dot: {error}"));
    totals.href += display.rewrites.href;
    totals.ellipse += display.rewrites.ellipse;
    totals.seed += display.rewrites.seed;
    // The material still reaches every case the table and the rewrites are for.
    for case in ["pattern href", "use href", "alpha mask", "ellipse"] {
        assert!(
            written.get(case).is_some_and(|works| *works > 0),
            "no public work writes {case}: {written:?}"
        );
    }
    assert!(totals.href > 0 && totals.ellipse > 0, "{totals:?}");
    // Render engine 116 writes only seeds every renderer reads exactly, so the seed
    // rewrite is left for pictures saved before it (`compat/seed.svg`).
    assert_eq!(totals.seed, 0, "{totals:?}");
}

/// The ground under every material, drawn by the current core over `p00` (its first
/// sentence, 紙。, names the paper ground). A ground the core redraws must stay inside
/// the table: the canvas ground's dashed threads wrote `stroke-dashoffset`, outside it,
/// from 2026-10-15 until 2026-10-17 (I-723).
#[test]
fn the_current_core_draws_every_ground_inside_the_table() {
    let fixture: Value = serde_json::from_str(include_str!("data/public-requests.json"))
        .expect("the fixture is JSON");
    let shared = &fixture["shared"];
    let definitions: Vec<MacroDefinition> =
        serde_json::from_value(shared["definitions"].clone()).expect("macro definitions");
    let clip: ClipPolicy = serde_json::from_value(shared["clip"].clone()).expect("clip policy");
    let work = &fixture["works"][0];
    let source = work["ddl"].as_str().unwrap();
    assert!(
        source.starts_with("紙。"),
        "p00 names the paper ground first"
    );
    let mut compared = 0;
    let mut dash_offsets = 0;
    for ground in [
        "紙",
        "和紙",
        "薄墨地",
        "木炭地",
        "カンバス",
        "画用紙",
        "メゾチント",
    ] {
        let ddl = source.replacen("紙。", &format!("{ground}。"), 1);
        let svg = draw(shared, &definitions, clip, work, &ddl);
        dash_offsets += svg.matches("stroke-dashoffset=").count();
        display_svg(&svg).unwrap_or_else(|error| panic!("{ground}: {error}"));
        compared += 1;
    }
    assert_eq!(compared, 7);
    // The canvas ground still writes the case the table holds it for.
    assert!(dash_offsets > 0, "no ground writes stroke-dashoffset");
}

/// No public work writes `stitchTiles` since render engine 105, but SVGs saved
/// before it do, and the table (`check.rs`) still lets them through: an ink
/// spread drawn by render engine 104 (`tests/data/compat/ink-spread-engine-104.svg`)
/// is displayed.
#[test]
fn a_saved_ink_spread_with_stitch_tiles_stays_inside_the_table() {
    let svg = compat("ink-spread-engine-104");
    assert!(svg.contains("stitchTiles=\"stitch\""));
    display_svg(&svg).unwrap_or_else(|error| panic!("engine 104 ink spread: {error}"));
}

/// A dot of a saved Score's burin (a tool Saijiki v3 keeps for saved Scores only),
/// replayed by the current core as a display SVG.
fn saved_burin_dot() -> String {
    let score: Score = serde_json::from_str(
        r#"{"instructions":[{"primitive":"circle","center":[0.85,0.8],"radius":0.02,
            "filled":true,"weight":"burin","color":"black","surface":{"texture":"solid"}}]}"#,
    )
    .expect("a saved Score");
    render(RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: BTreeMap::new(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(1),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    })
    .expect("the saved Score replays")
    .svg
}

/// One public work's DDL `source` drawn through the compile and render boundary the
/// macOS app uses, with the inputs it built.
fn draw(
    shared: &Value,
    definitions: &[MacroDefinition],
    clip: ClipPolicy,
    work: &Value,
    source: &str,
) -> String {
    let id = work["id"].as_str().unwrap();
    let mut compiler = shared["compiler"].clone();
    compiler["host"] = work["host"].clone();
    let compiler: CompilerOptions = serde_json::from_value(compiler).expect("compiler options");
    let mut document: VisibleDocument = serde_json::from_value(serde_json::json!({
        "source": source,
        "language": work["language"],
        "macro_locks": shared["macro_locks"],
        "saijiki": shared["saijiki"],
    }))
    .expect("visible document");
    if document.saijiki == SAIJIKI_V3_ASSET_ID {
        document.saijiki = SAIJIKI_ASSET_ID.to_owned();
        let old_source = document.document().expect("document metadata");
        document.source = migrate_document_from_saijiki_v3(&old_source)
            .unwrap_or_else(|error| panic!("{id}: Saijiki migration: {error:?}"))
            .source;
    }
    let delivery = compile_committed(
        document.document().expect("current document"),
        definitions,
        &compiler,
    )
    .unwrap_or_else(|error| panic!("{id}: {error}"));
    let options: PipelineRenderOptions =
        serde_json::from_value(work["render_options"].clone()).expect("render options");
    render_delivery(&delivery, options.into(), &compiler, clip)
        .unwrap_or_else(|error| panic!("{id}: {error}"))
        .svg
}

/// Draws one Score with the current core, as a screen would receive it.
fn render_score(score: &Value, profile: SvgProfile) -> String {
    render(RenderRequest {
        score: serde_json::from_value::<Score>(score.clone()).expect("a Score"),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(2718),
            composition_seed: Some(2718),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .expect("the Score renders")
    .svg
}

/// A closed shape of `primitive` in `weight`, filled with `surface.texture = "solid"`.
fn solid_work(primitive: &str, weight: &str) -> Value {
    let shape = match primitive {
        "circle" => json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.3}),
        "square" => json!({"primitive": "square", "position": [0.2, 0.2], "size": [0.6, 0.6]}),
        "cloudform" => json!({"primitive": "cloudform", "center": [0.5, 0.5], "size": [0.6, 0.4]}),
        other => panic!("{other}"),
    };
    let mut instruction = shape;
    instruction["weight"] = json!(weight);
    instruction["filled"] = json!(true);
    instruction["color"] = json!("blue");
    instruction["surface"] = json!({"texture": "solid"});
    json!({"version": "0.25.0", "instructions": [instruction]})
}

const MEDIA: [&str; 4] = ["watercolor", "oil_pastel", "painting_knife", "etching"];
const CLOSED_PRIMITIVES: [&str; 3] = ["circle", "square", "cloudform"];
const SCREEN_PROFILES: [SvgProfile; 3] =
    [SvgProfile::Display, SvgProfile::Live, SvgProfile::Editable];

/// R-1 (2026-12-19). A solid face of the four media used to write a mottle filter
/// nothing referenced, and its `feFuncA@tableValues` is outside the table: Apple and
/// Android sent such works to resvg. Every screen profile stays inside the table.
#[test]
fn a_solid_face_of_every_medium_is_inside_the_table() {
    let mut outside = Vec::new();
    for weight in MEDIA {
        for primitive in CLOSED_PRIMITIVES {
            for profile in SCREEN_PROFILES {
                let svg = render_score(&solid_work(primitive, weight), profile);
                if let Err(error) = display_svg(&svg) {
                    outside.push(format!("{weight} {primitive} {profile:?}: {error}"));
                }
            }
        }
    }
    assert!(
        outside.is_empty(),
        "outside the table:\n{}",
        outside.join("\n")
    );
}

/// The `id`s inside `<defs>` that no attribute value of the document refers to
/// (`url(#id)`, `href="#id"`, `xlink:href="#id"`). A definition written under one
/// condition and referred to under another leaves such an id (R-1 was a filter
/// the closed shapes of the media wrote and never used).
fn unreferenced_definitions(svg: &str) -> Vec<String> {
    let document = roxmltree::Document::parse(svg).expect("the SVG is XML");
    let mut defined = Vec::new();
    for defs in document
        .descendants()
        .filter(|node| node.has_tag_name("defs"))
    {
        for node in defs.descendants().filter(|node| node.is_element()) {
            if let Some(id) = node.attribute("id") {
                defined.push(id.to_owned());
            }
        }
    }
    let values: Vec<&str> = document
        .descendants()
        .filter(|node| node.is_element())
        .flat_map(|node| node.attributes().map(|attribute| attribute.value()))
        .collect();
    defined
        .into_iter()
        .filter(|id| {
            let function = format!("url(#{id})");
            let reference = format!("#{id}");
            !values
                .iter()
                .any(|value| value.contains(&function) || *value == reference)
        })
        .collect()
}

#[test]
fn the_unreferenced_definition_check_sees_a_dangling_id() {
    let kept = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><filter id="a"/><clipPath id="b"/></defs><rect clip-path="url(#b)" filter="url(#a)"/></svg>"##;
    assert!(unreferenced_definitions(kept).is_empty());
    let dangling = r##"<svg xmlns="http://www.w3.org/2000/svg"><defs><filter id="a"/><clipPath id="b"/></defs><rect clip-path="url(#b)"/></svg>"##;
    assert_eq!(unreferenced_definitions(dangling), ["a"]);
}

/// R-4. Every Weight and `surface.texture`, `filled` and profile, drawn by the current
/// core with a fixed seed, with one mark of each primitive (the crescent too). The
/// combinations are cut pairwise: for each Weight two Scores, where the mark `p` of
/// Score `j` takes the texture `(p + 2 * weight + j) % 12` and is filled when
/// `(p + j)` is even. Every Weight meets every texture and both fills, and over the 17
/// Weights every primitive meets every texture. Display, Live and Editable are what a
/// screen receives, so each must stay inside the Skia table; and in every profile,
/// Compat too, no `<defs>` id may be left without a reference.
#[test]
fn every_weight_texture_and_fill_draws_inside_the_table_with_no_dangling_definition() {
    let shapes = [
        json!({"primitive": "circle", "center": [0.2, 0.2], "radius": 0.1}),
        json!({"primitive": "square", "position": [0.4, 0.1], "size": [0.2, 0.2]}),
        json!({"primitive": "cloudform", "center": [0.8, 0.2], "size": [0.2, 0.14]}),
        json!({"primitive": "ellipse", "center": [0.2, 0.5], "size": [0.2, 0.12]}),
        json!({"primitive": "triangle", "position": [0.4, 0.4], "size": [0.2, 0.2]}),
        json!({"primitive": "polygon", "center": [0.8, 0.5], "radius": 0.1, "sides": 5}),
        json!({"primitive": "point", "center": [0.2, 0.8], "radius": 0.04}),
        json!({"primitive": "line", "from": [0.35, 0.7], "to": [0.55, 0.9]}),
        json!({"primitive": "arc", "center": [0.7, 0.8], "radius": 0.1,
               "angle_start": 10, "angle_end": 190}),
        json!({"primitive": "arc", "arc_form": "crescent", "center": [0.9, 0.8],
               "size": [0.1, 0.16]}),
        json!({"primitive": "free_line", "from": [0.05, 0.95], "to": [0.45, 0.65]}),
    ];
    // Each list is the enum's own, so a value added later is drawn here too.
    assert_eq!(
        Weight::ALL.len(),
        18,
        "a Weight was added: check the cut below"
    );
    assert_eq!(SurfaceTexture::ALL.len(), 12, "a texture was added");
    let textures = SurfaceTexture::ALL;
    let mut failures = Vec::new();
    let mut drawn = 0;
    for (w, weight) in Weight::ALL.iter().enumerate() {
        for j in 0..2 {
            let instructions: Vec<Value> = shapes
                .iter()
                .enumerate()
                .map(|(p, shape)| {
                    let texture = textures[(p + 2 * w + j) % textures.len()];
                    let mut instruction = shape.clone();
                    instruction["weight"] = json!(weight.as_str());
                    instruction["filled"] = json!((p + j) % 2 == 0);
                    instruction["color"] = json!("blue");
                    if texture != SurfaceTexture::None {
                        instruction["surface"] = json!({"texture": texture.as_str()});
                    }
                    instruction
                })
                .collect();
            let score = json!({"version": if *weight == Weight::TechnicalPen { "0.27.0" } else { "0.25.0" }, "instructions": instructions});
            for profile in [
                SvgProfile::Display,
                SvgProfile::Live,
                SvgProfile::Editable,
                SvgProfile::Compat,
            ] {
                let svg = render_score(&score, profile);
                let case = format!("{} score {j} {profile:?}", weight.as_str());
                if profile != SvgProfile::Compat
                    && let Err(error) = display_svg(&svg)
                {
                    failures.push(format!("{case}: {error}"));
                }
                let dangling = unreferenced_definitions(&svg);
                if !dangling.is_empty() {
                    failures.push(format!("{case}: unreferenced definitions {dangling:?}"));
                }
                drawn += 1;
            }
        }
    }
    assert_eq!(drawn, 18 * 2 * 4);
    assert!(
        failures.is_empty(),
        "{} cases:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn technical_pen_shapes_and_fills_are_supported_by_the_display_reader() {
    let shapes = [
        json!({"primitive":"line", "from":[0.1,0.2], "to":[0.8,0.7]}),
        json!({"primitive":"arc", "center":[0.5,0.5], "radius":0.2, "angle_start":10, "angle_end":100}),
        json!({"primitive":"free_line", "from":[0.1,0.2], "to":[0.8,0.7]}),
        json!({"primitive":"point", "center":[0.5,0.5], "radius":0.02}),
        json!({"primitive":"circle", "center":[0.5,0.5], "radius":0.2}),
        json!({"primitive":"square", "position":[0.3,0.3], "size":[0.4,0.4]}),
        json!({"primitive":"cloudform", "center":[0.5,0.5], "size":[0.4,0.3]}),
        json!({"primitive":"arc", "center":[0.5,0.5], "radius":0.2, "angle_start":0, "angle_end":180}),
        json!({"primitive":"arc", "arc_form":"crescent", "center":[0.5,0.5], "size":[0.3,0.4]}),
    ];
    for (index, shape) in shapes.iter().enumerate() {
        for surface in ["none", "solid", "hatch", "crosshatch"] {
            let mut instruction = shape.clone();
            instruction["weight"] = json!("technical_pen");
            instruction["surface"] = json!({"texture":surface});
            let score = json!({"version":"0.27.0", "instructions":[instruction]});
            for profile in [SvgProfile::Display, SvgProfile::Live, SvgProfile::Editable] {
                let svg = render_score(&score, profile);
                display_svg(&svg).unwrap_or_else(|error| {
                    panic!("shape {index}, {surface}, {profile:?}: {error}")
                });
            }
        }
    }
}

/// Compat is not shown by a screen (it has no filter and no clip, and writes the
/// gradient attributes outside the table), so the table does not cover it. What it
/// keeps is the plain face under a solid fill of the four media: `solid-base-fill-v1`,
/// with no filter written.
#[test]
fn a_compat_solid_face_of_every_medium_keeps_its_plain_base_fill() {
    for weight in MEDIA {
        for primitive in CLOSED_PRIMITIVES {
            let svg = render_score(&solid_work(primitive, weight), SvgProfile::Compat);
            assert!(
                svg.contains("class=\"solid-base-fill-v1\""),
                "{weight} {primitive}: the base fill is gone"
            );
            assert!(!svg.contains("<filter"), "{weight} {primitive}");
            assert!(
                !svg.contains("solid-mottle"),
                "{weight} {primitive}: a mottle is written"
            );
        }
    }
}

/// The 4 media draw a solid face of their own on the screen profiles, and nothing
/// writes the mottle's filter or overlay (SPEC §13: the media sit inside the table).
#[test]
fn a_solid_face_of_every_medium_writes_no_mottle() {
    for weight in MEDIA {
        for primitive in CLOSED_PRIMITIVES {
            for profile in SCREEN_PROFILES {
                let svg = render_score(&solid_work(primitive, weight), profile);
                assert!(
                    !svg.contains("solid-mottle"),
                    "{weight} {primitive} {profile:?}"
                );
            }
        }
    }
}
