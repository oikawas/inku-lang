use inku_display::display_svg;
use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, Score, SvgProfile};
use inku_svg_raster::{RasterOptions, rasterize};
use serde_json::{Value, json};

fn svg(score: &Value, profile: SvgProfile) -> String {
    render(RenderRequest {
        score: serde_json::from_value::<Score>(score.clone()).unwrap(),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: profile,
            render_seed: Some(7),
            composition_seed: Some(7),
            wild: false,
            error_policy: Default::default(),
        },
    })
    .unwrap()
    .svg
}

fn pixels(svg: &str) -> Vec<u8> {
    let output = rasterize(
        svg,
        RasterOptions {
            target_width: Some(1000),
            target_height: Some(1000),
        },
    )
    .unwrap();
    assert_eq!((output.width, output.height), (1000, 1000));
    output.pixels
}

fn at(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * 1000 + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn one(mark: Value) -> String {
    let result = svg(
        &json!({"version":"0.29.0","instructions":[mark]}),
        SvgProfile::Display,
    );
    display_svg(&result).unwrap();
    result
}

#[test]
fn the_dark_end_turns_with_the_triangle_and_the_short_stroke_runs_out() {
    let triangle = one(
        json!({"primitive":"triangle","position":[0.1,0.1],"size":[0.8,0.8],"weight":"computer","color":"black","filled":true,"rotation":180.0,"fade_within":"top_to_bottom"}),
    );
    let p = pixels(&triangle);
    // Compare with the same CRT lattice, whose full density varies by cell.
    let plain = pixels(&one(
        json!({"primitive":"triangle","position":[0.1,0.1],"size":[0.8,0.8],"weight":"computer","color":"black","filled":true,"rotation":180.0}),
    ));
    assert!(at(&plain, 500, 840)[0] < 175 && at(&plain, 500, 140)[0] < 175);
    assert!(
        at(&p, 500, 840)[0].abs_diff(at(&plain, 500, 840)[0]) <= 4 && at(&p, 500, 140)[0] > 230
    );
    let line = one(
        json!({"primitive":"line","from":[0.45,0.5],"to":[0.55,0.5],"weight":"technical_pen","color":"black","fade_within":"left_to_right"}),
    );
    let p = pixels(&line);
    assert!(at(&p, 453, 500)[0] < 110 && at(&p, 549, 500)[0] > 230);
}

#[test]
fn a_thin_line_has_room_to_wander_and_a_band_fades_in_a_circle() {
    for weight in ["pen", "chalk", "gouache"] {
        let picture = one(
            json!({"primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"weight":weight,"fade_within":"left_to_right"}),
        );
        let tree = roxmltree::Document::parse(&picture).unwrap();
        let mask = tree
            .descendants()
            .find(|n| {
                n.has_tag_name("mask")
                    && n.attribute("id")
                        .unwrap_or_default()
                        .starts_with("fade-linear-")
            })
            .unwrap();
        for node in mask
            .descendants()
            .filter(|n| matches!(n.tag_name().name(), "mask" | "rect" | "filter"))
        {
            assert!(node.attribute("height").unwrap().parse::<f64>().unwrap() > 40.);
        }
    }
    let band = one(
        json!({"primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"stroke_width":[0.08,0.08],"weight":"technical_pen","fade_within":"outward"}),
    );
    let p = pixels(&band);
    assert!(at(&p, 500, 530)[0] < 100);
    assert!(band.contains("radialGradient") && band.contains("fade-linear-"));
}

#[test]
fn baked_lines_use_the_whole_turned_run() {
    for mut mark in [
        json!({"primitive":"free_line"}),
        json!({"primitive":"line","path":[[0.2,0.5],[0.5,0.15],[0.8,0.5]]}),
        json!({"primitive":"line","path":[[0.2,0.5],[0.5,0.15],[0.8,0.5]],"stroke_width":[0.08,0.08]}),
    ] {
        for (k,v) in json!({"from":[0.2,0.5],"to":[0.8,0.5],"weight":"pen","rotation":90.0,"fade_within":"left_to_right"}).as_object().unwrap(){mark[k]=v.clone();}
        let svg = one(mark.clone());
        let tree = roxmltree::Document::parse(&svg).unwrap();
        let mask = tree
            .descendants()
            .find(|n| {
                n.attribute("id")
                    .is_some_and(|id| id.starts_with("fade-linear-"))
            })
            .unwrap();
        assert!(mask.descendants().any(|n| {
            n.attribute("transform")
                .is_some_and(|s| s.starts_with("matrix("))
        }));
        if mark.get("path").is_some() {
            assert!(mask.attribute("width").unwrap().parse::<f64>().unwrap() > 340.);
        }
    }
}

#[test]
fn single_mask_for_textures_and_unfilled_media() {
    for filled in [true, false] {
        let picture = one(
            json!({"primitive":"circle","center":[0.5,0.5],"radius":0.33,"weight":"oil_pastel","filled":filled,"surface":{"texture":"sweep"},"fade_within":"outward"}),
        );
        assert_eq!(picture.matches("mask=\"url(#fade-round-").count(), 1);
        assert!(!picture.contains("op-fade"));
    }
    for weight in [
        "oil_pastel",
        "painting_knife",
        "chalk",
        "gouache",
        "watercolor",
    ] {
        let picture = one(
            json!({"primitive":"ellipse","center":[0.5,0.5],"size":[0.7,0.3],"weight":weight,"fade_within":"outward","filled":false}),
        );
        assert!(picture.contains("fade-round-"));
    }
}

#[test]
fn a_missing_fade_preserves_the_score_and_drawing_and_compat_omits_the_ramp() {
    let mut old = json!({"version":"0.28.0","instructions":[{"primitive":"square","position":[0.1,0.1],"size":[0.8,0.8],"weight":"pen","filled":true}]});
    let read = |v: &Value| serde_json::from_value::<Score>(v.clone()).unwrap();
    let plain = read(&old);
    assert!(
        !serde_json::to_string(&plain)
            .unwrap()
            .contains("fade_within")
    );
    let picture = svg(&old, SvgProfile::Display);
    let compat = svg(&old, SvgProfile::Compat);
    old["version"] = json!("0.29.0");
    assert_eq!(picture, svg(&old, SvgProfile::Display));
    old["instructions"][0]["fade_within"] = json!("right_to_left");
    let faded = read(&old);
    let seed = |s: &Score| inku_render::determinism::instruction_seed(&s.instructions[0], Some(7));
    assert_eq!(seed(&plain), seed(&faded));
    assert_eq!(compat, svg(&old, SvgProfile::Compat));
    assert!(
        inku_render::render::build_render_metadata(&faded, SvgProfile::Compat).texture_degraded
    );
    let after = svg(&old, SvgProfile::Display);
    let paths = |s: &str| {
        roxmltree::Document::parse(s)
            .unwrap()
            .descendants()
            .filter_map(|n| n.attribute("d").map(str::to_owned))
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(&picture), paths(&after));
}
