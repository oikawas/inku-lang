use std::collections::{BTreeMap, BTreeSet};

use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SurfaceIntensity, SvgProfile};

fn values<'a>(svg: &'a str, attribute: &str) -> Vec<&'a str> {
    svg.split(&format!(" {attribute}=\""))
        .skip(1)
        .map(|tail| tail.split('"').next().unwrap())
        .collect()
}

#[test]
fn representative_mask_crt_shapes_and_compat_preserve_geometry_and_local_definitions() {
    let mut request = RenderRequest {
        score: serde_json::from_str(r#"{"instructions":[
          {"primitive":"circle","center":[0.25,0.25],"radius":0.16,"weight":"pen","color":"blue","filled":true},
          {"primitive":"arc","arc_form":"crescent","center":[0.7,0.25],"size":[0.35,0.3],"weight":"drypoint","color":"blue","surface":{"texture":"solid"}},
          {"primitive":"ellipse","center":[0.5,0.7],"size":[0.65,0.3],"weight":"computer","color":"blue","surface":{"texture":"solid"}}
        ]}"#).unwrap(),
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None, canvas: CanvasSize::new(1200.0, 1000.0), canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display, render_seed: Some(431), composition_seed: None,
            wild: false, error_policy: Default::default(),
        },
    };
    let normal = render(request.clone()).unwrap().svg;
    for instruction in &mut request.score.instructions {
        instruction.surface_intensity = SurfaceIntensity::Dense;
    }
    let dense = render(request.clone()).unwrap().svg;
    assert_eq!(values(&normal, "d"), values(&dense, "d"));
    assert!(normal.contains("mask-type:alpha"));
    assert!(normal.contains("computer-crt-fill-v1"));
    assert!(normal.contains("fill-opacity=\"0.42\""));
    assert!(normal.contains("fill-opacity=\"0.26\""));
    assert!(normal.contains("fill=\"#2468ac\""));
    assert!(!normal.contains("solid-mottle"));
    assert!(!normal.contains("fill-stroke-v1"));
    assert!(normal.matches("<path").count() < 20);
    assert!(normal.len() < 90_000);
    let identifiers = values(&normal, "id");
    assert_eq!(
        identifiers.len(),
        identifiers.iter().collect::<BTreeSet<_>>().len()
    );
    assert_ne!(normal, dense);
    request.options.render_seed = Some(432);
    assert_ne!(
        values(&dense, "d"),
        values(&render(request.clone()).unwrap().svg, "d")
    );
    request.options.svg_profile = SvgProfile::Compat;
    let compat_dense = render(request.clone()).unwrap().svg;
    for instruction in &mut request.score.instructions {
        instruction.surface_intensity = SurfaceIntensity::Faint;
    }
    let compat_faint = render(request).unwrap().svg;
    assert!(!compat_dense.contains("<filter"));
    assert!(!compat_dense.contains("<mask"));
    assert!(!compat_dense.contains("<clipPath"));
    assert!(!compat_dense.contains("clip-path="));
    assert!(compat_dense.contains("tool-fill-compat-v1"));
    assert!(compat_dense.contains("computer-crt-fill-v1"));
    assert!(compat_dense.contains("<pattern"));
    assert!(!compat_dense.contains("tool-fill-2-0-grille"));
    assert!(compat_dense.contains("tool-fill-2-0-scanlines"));
    assert!(compat_faint.contains("opacity=\"0.35\""));
    assert_eq!(values(&compat_dense, "d"), values(&compat_faint, "d"));
    assert_ne!(compat_dense, compat_faint);
}

#[test]
fn brush_fills_share_one_band_tile_and_rotate_it_per_mark() {
    let request = RenderRequest {
        score: serde_json::from_str(r#"{"instructions":[
          {"primitive":"circle","center":[0.3,0.3],"radius":0.12,"weight":"brush_thin","color":"blue","filled":true},
          {"primitive":"square","position":[0.6,0.2],"size":[0.2,0.2],"weight":"brush_thin","color":"blue","filled":true},
          {"primitive":"circle","center":[0.5,0.7],"radius":0.15,"weight":"brush_thick","color":"blue","filled":true}
        ]}"#).unwrap(),
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None, canvas: CanvasSize::new(1000.0, 1000.0), canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display, render_seed: Some(431), composition_seed: None,
            wild: false, error_policy: Default::default(),
        },
    };
    let svg = render(request.clone()).unwrap().svg;
    // One tile per brush, however many marks use it; no per-mark grain filter.
    assert_eq!(svg.matches("id=\"brush-tile-brush_thin\"").count(), 1);
    assert_eq!(svg.matches("id=\"brush-tile-brush_thick\"").count(), 1);
    assert!(!svg.contains("feTurbulence type=\"fractalNoise\" baseFrequency=\"0.11 0.002\""));
    // Each fill refers to the tile twice: its bands, and the darker bands
    // turned 35° with a mask of their own (render engine 88).
    assert_eq!(svg.matches("href=\"#brush-tile-brush_thin\"").count(), 4);
    assert_eq!(svg.matches("href=\"#brush-tile-brush_thick\"").count(), 2);
    let rotations: BTreeSet<_> = values(&svg, "patternTransform").into_iter().collect();
    assert_eq!(rotations.len(), 6);
    assert_eq!(svg.matches("class=\"brush-dark-bands-v1\"").count(), 3);
    for mark in ["tool-fill-0-0", "tool-fill-1-0", "tool-fill-2-0"] {
        assert!(svg.contains(&format!("mask=\"url(#{mark}-dark-mask)\"")));
    }
    // A dark colour darkens to 0.72; white only to 0.94, so it keeps reading white.
    assert!(svg.contains("fill=\"#1a4b7c\""));
    let mut white = request.clone();
    white.options.resolved_color_map = BTreeMap::from([("blue".to_owned(), "#ffffff".to_owned())]);
    assert_eq!(
        render(white)
            .unwrap()
            .svg
            .matches("fill=\"#f0f0f0\"")
            .count(),
        3
    );
    assert_eq!(svg, render(request.clone()).unwrap().svg);
    let mut compat = request;
    compat.options.svg_profile = SvgProfile::Compat;
    let compat = render(compat).unwrap().svg;
    assert!(!compat.contains("brush-tile-"));
    assert!(!compat.contains("brush-dark-bands-v1"));
}

/// The text of the element that opens at `start`, through its matching end.
fn element_at(svg: &str, start: usize) -> &str {
    let mut depth = 0usize;
    let mut index = start;
    loop {
        let open = index + svg[index..].find('<').unwrap();
        let close = open + svg[open..].find('>').unwrap();
        let tag = &svg[open..=close];
        if tag.starts_with("</") {
            depth -= 1;
        } else if !tag.ends_with("/>") {
            depth += 1;
        }
        index = close + 1;
        if depth == 0 {
            return &svg[start..index];
        }
    }
}

#[test]
fn computer_fill_cells_share_the_contours_lattice_and_rotation_and_ignore_seed() {
    let mut request = RenderRequest {
        score: serde_json::from_str(r#"{"instructions":[{"primitive":"square","position":[0.3,0.3],"size":[0.4,0.4],"weight":"computer","color":"blue","filled":true,"rotation":30}]}"#).unwrap(),
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None, canvas: CanvasSize::new(1000.0, 1000.0), canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display, render_seed: Some(1), composition_seed: None,
            wild: false, error_policy: Default::default(),
        },
    };
    let svg = render(request.clone()).unwrap().svg;
    let start = svg.find("<g class=\"computer-crt-fill-v1\"").unwrap();
    let fill = element_at(&svg, start);
    assert!(svg[..start].contains("rotate(30"));
    assert!(svg[start + fill.len()..].contains("raster-bleed"));
    for tag in fill
        .split("<path ")
        .skip(1)
        .filter(|s| s.contains("computer-lattice-"))
    {
        let d = tag.split("d=\"").nth(1).unwrap().split('"').next().unwrap();
        for run in d.split('M').skip(1) {
            let (x, tail) = run.split_once(' ').unwrap();
            let y = tail.split('h').next().unwrap();
            for coord in [x, y] {
                let index = (coord.parse::<f64>().unwrap() + 9.0) / 18.0;
                assert!((index - index.round()).abs() < 1e-8, "off grid: {coord}");
            }
        }
    }
    request.options.render_seed = Some(999);
    let other = render(request).unwrap().svg;
    let other_start = other.find("<g class=\"computer-crt-fill-v1\"").unwrap();
    assert_eq!(fill, element_at(&other, other_start));
}

#[test]
fn a_tiny_computer_point_keeps_one_fill_cell() {
    let request = RenderRequest {
        score: serde_json::from_str(r#"{"instructions":[{"primitive":"point","center":[0.8,0.8],"radius":0.006,"weight":"computer","color":"blue","filled":true}]}"#).unwrap(),
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None, canvas: CanvasSize::new(1000.0, 1000.0), canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display, render_seed: Some(1), composition_seed: None,
            wild: false, error_policy: Default::default(),
        },
    };
    let svg = render(request).unwrap().svg;
    let start = svg.find("<g class=\"computer-crt-fill-v1\"").unwrap();
    let fill = element_at(&svg, start);
    let field = fill
        .split("class=\"computer-lattice-field-v1\"")
        .nth(1)
        .unwrap()
        .split("/>")
        .next()
        .unwrap();
    let path = field
        .split("d=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert_eq!(path, "M783 783h18v18h-18z");
}

#[test]
fn a_faint_fill_keeps_its_density_on_the_face_and_draws_its_edge_after_it() {
    // Render engine 83: a faint flat fill is see-through behind a clear edge.
    let mut request = RenderRequest {
        score: serde_json::from_str(r#"{"instructions":[
          {"primitive":"circle","center":[0.2,0.3],"radius":0.12,"weight":"rotring","color":"blue","filled":true},
          {"primitive":"circle","center":[0.5,0.3],"radius":0.12,"weight":"pen","color":"blue","filled":true},
          {"primitive":"circle","center":[0.8,0.3],"radius":0.12,"weight":"brush_thin","color":"blue","filled":true}
        ]}"#).unwrap(),
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None, canvas: CanvasSize::new(1000.0, 1000.0), canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display, render_seed: Some(431), composition_seed: None,
            wild: false, error_policy: Default::default(),
        },
    };
    let normal = render(request.clone()).unwrap().svg;
    for instruction in &mut request.score.instructions {
        instruction.surface_intensity = SurfaceIntensity::Faint;
    }
    let faint = render(request).unwrap().svg;
    // The rotring's face holds its opacity, the pen's its grain filter and the
    // thin brush's its mask; each edge is the tool's faint line opacity.
    for (normal_face, faint_face, edge, opacity) in [
        (
            r#"<g opacity="0.9">"#,
            r#"<g opacity="0.3">"#,
            "<circle ",
            r#"stroke-opacity="0.5225""#,
        ),
        (
            r#"<g filter="url(#tool-fill-1-0)">"#,
            r#"<g filter="url(#tool-fill-1-0)">"#,
            r#"<g class="contour-stroke-v1"#,
            r#"fill-opacity="0.55""#,
        ),
        (
            r#"<g mask="url(#tool-fill-2-0-mask)">"#,
            r#"<g mask="url(#tool-fill-2-0-mask)">"#,
            r#"<g class="contour-stroke-v1"#,
            r#"fill-opacity="0.495""#,
        ),
    ] {
        let start = faint.find(faint_face).unwrap();
        let face = element_at(&faint, start);
        assert!(
            !face.contains(edge),
            "{faint_face}: the edge is outside the face"
        );
        let after = start + face.len();
        assert!(
            faint[after..].starts_with(edge),
            "{faint_face}: the edge follows the face"
        );
        assert!(
            element_at(&faint, after).contains(opacity),
            "{faint_face}: {opacity}"
        );
        // A fill at its usual intensity keeps the edge inside its face.
        let face = element_at(&normal, normal.find(normal_face).unwrap());
        assert!(
            face.contains(edge),
            "{normal_face}: the edge is inside the face"
        );
    }
}

/// A line with its own width is painted as a flat face, whatever `filled` says.
#[cfg(feature = "geometry-export")]
#[test]
fn a_brush_picture_of_wide_lines_alone_writes_its_tile_flat_and_in_3d() {
    use inku_render::geometry_export::export_geometry;

    let score: inku_score::Score = serde_json::from_value(serde_json::json!({
        "version":"0.27.0",
        "instructions":[{"primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],
            "stroke_width":[0.05,0.05],"weight":"gouache","color":"blue"}]
    }))
    .unwrap();
    let request = RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(431),
            composition_seed: Some(431),
            wild: false,
            error_policy: Default::default(),
        },
    };
    let tile = "id=\"brush-tile-brush_thin\"";
    let flat = render(request.clone()).unwrap().svg;
    assert!(flat.contains("href=\"#brush-tile-brush_thin\""));
    assert_eq!(flat.matches(tile).count(), 1);
    let budget: inku_score::ResourceBudget = serde_json::from_value(serde_json::json!({
        "maximum": {"logical_objects": 16, "primitive_marks": 16, "object_templates": 16,
            "maximum_per_template_primitive_marks": 16, "maximum_resolved_count": 16,
            "template_nodes": 16, "anchor_instances": 16, "transform_instances": 16,
            "placement_instances": 16, "fill_instances": 16}
    }))
    .unwrap();
    let hard = inku_score::HardResourcePolicy {
        identity: "wide-line-test".into(),
        budget,
    };
    let scene = export_geometry(
        &request,
        &hard,
        inku_score::OperationalResourceBudget(budget),
        16,
    )
    .unwrap();
    let mark = &scene.marks[0].appearance.as_ref().unwrap().svg;
    assert_eq!(mark.matches(tile).count(), 1);
}
