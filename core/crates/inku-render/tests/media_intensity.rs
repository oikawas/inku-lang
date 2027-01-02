mod typed_score;

use std::collections::BTreeMap;

use inku_render::render::render;
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SurfaceIntensity, SvgProfile};
use inku_score::math::DetFloat;

fn request(weight: &str, filled: bool) -> RenderRequest {
    let shape = if filled {
        format!(
            r#"{{"primitive":"circle","center":[0.5,0.5],"radius":0.25,"weight":"{weight}","color":"blue","filled":true}}"#
        )
    } else {
        format!(
            r#"{{"primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"weight":"{weight}","color":"blue"}}"#
        )
    };
    RenderRequest {
        score: serde_json::from_str(&format!(r#"{{"instructions":[{shape}]}}"#)).unwrap(),
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Display,
            render_seed: Some(431),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    }
}

#[test]
fn textured_media_leave_only_the_face_except_on_thin_marks() {
    let draw = |weight: &str, shape: &str, w: f64, h: f64, texture: &str, profile| {
        let mut req = request(weight, true);
        req.options.svg_profile = profile;
        req.score.instructions[0] = serde_json::from_value(serde_json::json!({
            "weight":weight,"color":"blue","primitive":shape,"position":[0.4,0.4],
            "center":[0.5,0.5],"size":[w,h],"surface_intensity":"faint",
            "surface":{"texture":texture}
        }))
        .unwrap();
        render(req).unwrap().svg
    };
    for profile in [SvgProfile::Display, SvgProfile::Compat] {
        for w in ["watercolor", "oil_pastel", "painting_knife", "etching"] {
            let square = |texture| draw(w, "square", 0.4, 0.4, texture, profile);
            assert!(square("sweep").contains("media-edge-in-face"), "{w}");
            assert!(!square("none").contains("media-edge-in-face"));
        }
        assert!(
            draw("gouache", "square", 0.4, 0.4, "sweep", profile).contains("contour-stroke-v1")
        );
        for (w, shape, width, height, hidden) in [
            ("watercolor", "ellipse", 0.154, 0.023, true),
            ("watercolor", "square", 0.023, 0.276, false),
            ("oil_pastel", "ellipse", 0.004, 0.004, false),
        ] {
            assert_eq!(
                draw(w, shape, width, height, "sweep", profile).contains("media-edge-in-face"),
                hidden,
                "{shape} {width}"
            );
        }
    }
}

#[test]
fn only_rows_of_at_most_twelve_copies_cut_later_edges() {
    use serde_json::json;
    let row = |owner, count| {
        let arrangement = typed_score::arrangement(
            owner,
            count,
            json!({"kind":"numeric","point":[0.5,0.5]}),
            json!({"kind":"horizontal_line","cell_width":0.01}),
        );
        json!({"primitive":"circle","radius":0.025,"center":[0.5,0.5],
            "weight":"gouache","filled":true,"color":"blue","arrangement":arrangement})
    };
    for count in [12, 13, 90] {
        let mut req = request("gouache", true);
        req.score = serde_json::from_value(json!({
            "version":"0.27.0","resource_policy":typed_score::unlimited("test"),
            "instructions":[row(0,count),row(1,90)]
        }))
        .unwrap();
        let svg = render_typed(req);
        assert_eq!(svg.contains("mask=\"url(#edge-"), count == 12, "{count}");
    }
}

#[test]
fn oil_ridges_and_dense_bands_follow_the_edge() {
    for shape in ["ellipse", "square"] {
        let mut req = request("oil_paint", false);
        req.score.instructions[0] = serde_json::from_value(serde_json::json!({
            "weight":"oil_paint","primitive":shape,"center":[0.588,0.571],"position":[0.5,0.5],
            "size":[0.18,0.04],"color":"blue","surface_intensity":"dense"
        }))
        .unwrap();
        let svg = render(req).unwrap().svg;
        let (body, accents) = svg.split_once("dense-stroke-accents").unwrap();
        let mut ridges = 0;
        let check = |tag: &str| {
            let d = tag.split_once("d=\"").unwrap().1.split('"').next().unwrap();
            assert_eq!(d.contains(" C "), shape == "ellipse", "{shape}: {d}");
            if shape == "ellipse" {
                assert_eq!(d.matches(" L ").count(), 1);
            }
        };
        for tag in body
            .split("<path ")
            .skip(1)
            .map(|s| s.split('>').next().unwrap())
            .filter(|s| s.contains("oil-paint-ridge-"))
        {
            check(tag);
            ridges += 1;
        }
        assert!(ridges > 0);
        let bands = accents.split_once("</g>").unwrap().0;
        assert_eq!(bands.matches("<path ").count(), 2);
        for tag in bands.split("<path ").skip(1) {
            check(tag);
        }
    }
}

#[test]
fn narrow_ellipse_keeps_its_inner_bank() {
    let mut req = request("gouache", false);
    req.score.instructions[0] = serde_json::from_value(serde_json::json!({
        "primitive":"ellipse","center":[0.5,0.5],"size":[0.01,0.3],"weight":"gouache",
        "color":"blue","thinness":"extra_thick"
    }))
    .unwrap();
    let svg = render(req).unwrap().svg;
    let edge = svg
        .split_once("contour-stroke-v1")
        .unwrap()
        .1
        .split_once(" d=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let banks = edge
        .split("M ")
        .skip(1)
        .map(|p| p.split_whitespace().next().unwrap().parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(banks.len(), 2);
    assert!(banks.iter().all(|x| *x > 500.), "{banks:?}");
    assert!((banks[0] - banks[1]).abs() <= 5., "{banks:?}");
}

#[test]
fn visible_round_segments_curve_the_banks_face_and_clip() {
    let draw = |primitive, radius, profile| {
        let mut req = request("gouache", true);
        req.options.svg_profile = profile;
        req.score.instructions[0] = serde_json::from_value(serde_json::json!({
            "weight":"gouache","primitive":primitive,"center":[0.5,0.5],
            "radius":radius,"color":"blue","filled":true,"surface":{"texture":"sweep"}
        }))
        .unwrap();
        render(req).unwrap().svg
    };
    for profile in [SvgProfile::Display, SvgProfile::Compat] {
        let disk = draw("circle", 0.08, profile);
        let edge = disk
            .split_once("contour-stroke-v1")
            .unwrap()
            .1
            .split_once(" d=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        assert_eq!(edge.matches(" C ").count(), 2 * 25);
        let face = disk
            .split(" d=\"")
            .find(|p| p.starts_with("M 580 500 C "))
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        assert_eq!(face.matches(" C ").count(), 25);
        if profile != SvgProfile::Compat {
            assert!(disk.split_once("<mask ").unwrap().1.contains(face));
        }
        for (shape, r) in [("circle", 0.015), ("polygon", 0.08)] {
            let svg = draw(shape, r, profile);
            let bank = svg
                .split_once("contour-stroke-v1")
                .unwrap()
                .1
                .split_once(" d=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap();
            assert!(bank.contains(" L ") && !bank.contains(" C "));
        }
    }
}

#[test]
fn narrow_dense_strokes_have_accents() {
    for weight in ["oil_paint", "oil_pastel", "pen"] {
        let mut req = request(weight, false);
        req.score.instructions[0].surface_intensity = SurfaceIntensity::Dense;
        let svg = render(req).unwrap().svg;
        assert!(svg.contains("dense-stroke-accents"), "{weight}");
    }
}

#[test]
fn dense_pastel_lays_each_track_once_in_one_of_two_tones() {
    let mut req = request("oil_pastel", true);
    // Use the blue from the bounded OKLCH test, where a darker
    // pigment survives conversion back to 8-bit sRGB.
    let pigment = "#2c3e91";
    req.options
        .resolved_color_map
        .insert("blue".into(), pigment.into());
    let lightness = oklch(pigment).0;
    req.score.instructions[0] = serde_json::from_value(serde_json::json!({
        "primitive":"square", "position":[0.0,0.0], "size":[1.0,1.0],
        "weight":"oil_pastel", "color":"blue", "filled":true
    }))
    .unwrap();
    req.score.instructions[0].surface_intensity = SurfaceIntensity::Dense;
    let limit = req.options.canvas.unit() * 0.03 * 1.3;
    let svg = render(req).unwrap().svg;
    let strokes = svg
        .split_once("filter=\"url(#op-strokes")
        .unwrap()
        .1
        .split_once("</g>")
        .unwrap()
        .0;
    let mut tracks = std::collections::BTreeSet::new();
    let mut dark = 0;
    for path in strokes.split("<path ").skip(1) {
        let tag = path.split_once('>').unwrap().0;
        let attr = |key: &str| tag.split_once(key).unwrap().1.split('"').next().unwrap();
        assert!(tracks.insert(attr("d=\"")), "duplicate track: {tag}");
        let width: f64 = attr("stroke-width=\"").parse().unwrap();
        assert!(width > 0.0 && width <= limit, "{width}");
        let shaded = tag.contains("pastel-dense-pigment-layer");
        let drop = lightness - oklch(attr("stroke=\"")).0;
        if shaded {
            assert!(drop > 0.0, "{tag}");
        } else {
            assert!(drop.abs() < 0.055, "{tag}");
        }
        dark += usize::from(shaded);
    }
    assert!(dark > 0 && dark < tracks.len());
}

#[test]
fn fills_distinguish_intensities_and_normal_preserves_base_svg() {
    for weight in ["watercolor", "oil_pastel", "painting_knife", "etching"] {
        let mut req = request(weight, true);
        let normal = render(req.clone()).unwrap().svg;
        let mut score = serde_json::to_value(&req.score).unwrap();
        score["instructions"][0]["surface_intensity"] = "normal".into();
        req.score = serde_json::from_value(score).unwrap();
        assert_eq!(render(req.clone()).unwrap().svg, normal, "{weight}");
        req.score.instructions[0].surface_intensity = SurfaceIntensity::Faint;
        let faint = render(req.clone()).unwrap().svg;
        req.score.instructions[0].surface_intensity = SurfaceIntensity::Dense;
        let dense = render(req).unwrap().svg;
        assert_ne!(faint, normal, "{weight}");
        assert_ne!(dense, normal, "{weight}");
        assert_ne!(faint, dense, "{weight}");
    }
}

#[test]
fn stroke_intensity_changes_its_medium() {
    for weight in ["oil_pastel", "painting_knife", "pen", "oil_paint"] {
        let mut req = request(weight, false);
        let normal = render(req.clone()).unwrap().svg;
        req.score.instructions[0].surface_intensity = SurfaceIntensity::Faint;
        let faint = render(req.clone()).unwrap().svg;
        req.score.instructions[0].surface_intensity = SurfaceIntensity::Dense;
        let dense = render(req).unwrap().svg;
        assert_ne!(normal, faint, "{weight}");
        assert_ne!(normal, dense, "{weight}");
        assert_ne!(faint, dense, "{weight}");
    }
}

// Read the actual 8-bit SVG pigments, so gamut handling and rounding are checked too.
fn oklch(color: &str) -> (f64, f64, f64) {
    let channel = |at| {
        let v = f64::from(u8::from_str_radix(&color[at..at + 2], 16).unwrap()) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).dpowf(2.4)
        }
    };
    let (r, g, b) = (channel(1), channel(3), channel(5));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).dcbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).dcbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).dcbrt();
    let lightness = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    (lightness, a.dhypot(b), b.datan2(a).to_degrees())
}

#[test]
fn dense_fill_layers_keep_pigment_in_bounded_oklch() {
    for (ground, name, color) in [("paper", "blue", "#2c3e91"), ("washi", "red", "#a2342a")] {
        for (weight, class) in [
            ("oil_pastel", "pastel-dense-pigment-layer"),
            ("painting_knife", "knife-dense-pigment-ridge"),
        ] {
            let mut req = request(weight, true);
            req.score = serde_json::from_value(serde_json::json!({
                "canvas": {"ground": {"material": ground}},
                "instructions": [{"primitive":"circle", "center":[0.5,0.5], "radius":0.36,
                    "weight":weight, "color":name, "filled":true, "surface_intensity":"dense"}]
            }))
            .unwrap();
            req.options.resolved_color_map = BTreeMap::from([(name.to_owned(), color.to_owned())]);
            let svg = render(req).unwrap().svg;
            let mut count = 0;
            let mut darker = false;
            let mut lighter = false;
            for path in svg
                .split("<path ")
                .filter(|part| part.split('>').next().unwrap().contains(class))
            {
                let tag = path.split('>').next().unwrap();
                let pigment = tag
                    .split(" stroke=\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap();
                // Seed 431 shifts 18 of the 49 planes towards a shade of the
                // original pigment. Check both ridges against the pigment
                // entering the relief step, with the same bounds as before.
                let mixed = [
                    (1, "#1b2777", "#861a14"),
                    (4, "#1b2776", "#861914"),
                    (6, "#1d2979", "#881c16"),
                    (8, "#4156ab", "#bd4f42"),
                    (11, "#455bb1", "#c45447"),
                    (17, "#455bb0", "#c35346"),
                    (18, "#1f2c7c", "#8c201a"),
                    (19, "#4156ab", "#bd4e42"),
                    (21, "#4359ae", "#c15144"),
                    (23, "#1f2c7b", "#8b1f19"),
                    (27, "#1b2777", "#861a14"),
                    (31, "#465cb2", "#c55548"),
                    (32, "#1e2b7b", "#8a1f18"),
                    (35, "#4257ad", "#bf5043"),
                    (40, "#1f2d7c", "#8c211a"),
                    (43, "#1f2c7c", "#8c201a"),
                    (47, "#1b2777", "#861a14"),
                    (48, "#1c2878", "#871b15"),
                ];
                let base = if weight == "painting_knife" {
                    mixed
                        .iter()
                        .find(|v| v.0 == count / 2)
                        .map_or(
                            color,
                            |&(_, blue, red)| if name == "blue" { blue } else { red },
                        )
                } else {
                    color
                };
                let (base_l, base_c, base_h) = oklch(base);
                let (l, c, h) = oklch(pigment);
                let hue_delta = ((h - base_h + 180.0).rem_euclid(360.0) - 180.0).abs();
                assert!(
                    hue_delta <= 2.0,
                    "{ground} {weight}: {pigment} hue {hue_delta}"
                );
                assert!(
                    c + 0.000_002 >= base_c,
                    "{ground} {weight}: {pigment} chroma {c} < {base_c}"
                );
                assert!(
                    l >= base_l - (base_l * 0.20).min(0.10) - 0.000_002
                        && l <= base_l + 0.06 + 0.000_002,
                    "{ground} {weight}: {pigment} lightness {l} from {base_l}"
                );
                assert!(
                    (0.15..=0.95).contains(&l),
                    "{ground} {weight}: {pigment} lightness {l}"
                );
                darker |= l < base_l - 0.005;
                lighter |= l > base_l + 0.005;
                count += 1;
            }
            assert!(
                count > 0 && darker,
                "{ground} {weight}: missing dense pigment"
            );
            if weight == "painting_knife" {
                assert_eq!(count, 98);
                assert!(lighter, "{ground}: missing light ridge");
            }
        }
    }
}

/// Read the wash's own filter, skipping the displacement of the page as a whole.
fn wash_scales(svg: &str) -> Vec<f64> {
    svg.split("<filter id=\"")
        .skip(1)
        .filter(|filter| filter.split('"').next().unwrap().contains("wc-wobble"))
        .map(|filter| {
            let (body, _) = filter.split_once("</filter>").unwrap();
            let (_, map) = body.split_once("<feDisplacementMap ").unwrap();
            map.split_once("scale=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect()
}

fn wash(x: f64, w: f64, h: f64) -> serde_json::Value {
    serde_json::json!({"primitive":"square", "position":[x,0.1],
        "size":[w,h], "weight":"watercolor", "color":"blue", "filled":true})
}

fn edge_picture(marks: Vec<serde_json::Value>) -> String {
    let mut req = request("watercolor", true);
    req.score =
        serde_json::from_value(serde_json::json!({"version":"0.25.0","instructions":marks}))
            .unwrap();
    render(req).unwrap().svg
}

fn small_triangle(width: f64, height: f64) -> serde_json::Value {
    serde_json::json!({"primitive":"triangle","position":[0.4,0.4],"size":[width,height],"filled":true,"weight":"gouache","color":"blue","variation":{"quality":"perlin","frequency":"medium","amplitude":"fine","dimensions":["position_x","position_y"]}})
}
#[test]
fn repeated_thin_and_boundary_shapes_keep_full_sway() {
    let mut row = small_triangle(0.02, 0.02);
    row["arrangement"] = serde_json::json!({"count":3,"layout":"horizontal"});
    for (mut mark, count) in [
        (small_triangle(0.03, 0.03), 1),
        (small_triangle(0.08, 0.02), 1),
        (row, 3),
    ] {
        // A sine wave crosses the straight side twice per cycle. Medium has
        // six cycles; a small face would get at most three on this side.
        mark["variation"]["quality"] = "wave".into();
        let dx = -500. * mark["size"][0].as_f64().unwrap();
        let dy = 1000. * mark["size"][1].as_f64().unwrap();
        let svg = edge_picture(vec![mark]);
        let parts: Vec<_> = svg.split("class=\"solid-base-fill-v1\"").collect();
        assert_eq!(parts.len() - 1, count);
        for part in &parts[..count] {
            let d = part
                .rsplit_once(" d=\"")
                .unwrap()
                .1
                .split('"')
                .next()
                .unwrap();
            let points = path_points(d);
            let (x, y) = points[0];
            // Project onto the first edge, stopping at the lower left corner.
            let offsets: Vec<_> = points
                .iter()
                .map(|(px, py)| (px - x, py - y))
                .take_while(|(u, v)| u * dx + v * dy < dx * dx + dy * dy)
                .map(|(u, v)| u * dy - v * dx)
                .filter(|v| v.abs() > 1e-3)
                .collect();
            let crossings = offsets.windows(2).filter(|v| v[0] * v[1] < 0.).count();
            assert!(crossings > 6, "only {crossings} crossings");
        }
    }
}

#[test]
fn small_triangle_keeps_its_sides_and_tip() {
    let svg = edge_picture(vec![small_triangle(0.02, 0.02)]);
    let d = svg
        .split_once("class=\"solid-base-fill-v1\"")
        .unwrap()
        .0
        .rsplit_once(" d=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    let pts = path_points(d);
    assert_eq!(pts[0], (410., 400.));
    assert!(pts[1].0 < 410. && pts.last().unwrap().0 > 410.);
    for (x, y) in pts {
        let side = ((x - 410.).abs() * 2. - (y - 400.)).abs() / 5_f64.sqrt();
        assert!(side.min((420. - y).abs()) <= 3., "{x},{y}");
    }
}

#[test]
fn unmatched_washes_keep_their_displacement() {
    let top = wash(0.1, 0.5, 0.5);
    let mut wider = wash(0.1, 0.515, 0.5);
    wider["weight"] = "gouache".into();
    for (marks, expected) in [
        (vec![top.clone()], vec![45.]),
        (vec![top.clone(), top.clone()], vec![45., 45.]),
        (vec![wider, top], vec![45.]),
    ] {
        assert_eq!(wash_scales(&edge_picture(marks)), expected);
    }
}

fn path_points(d: &str) -> Vec<(f64, f64)> {
    d.split_whitespace()
        .collect::<Vec<_>>()
        .split(|s| matches!(*s, "M" | "L" | "C" | "Z"))
        .filter(|v| v.len() >= 2)
        .map(|v| {
            (
                v[v.len() - 2].parse().unwrap(),
                v[v.len() - 1].parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn wash_follows_the_swayed_underpainting() {
    use serde_json::json;
    for shape in [
        "ellipse",
        "circle",
        "square",
        "triangle",
        "polygon",
        "cloudform",
    ] {
        let mut top = json!({"primitive":shape,"color":"blue","weight":"watercolor","filled":true});
        if matches!(shape, "square" | "triangle") {
            top["position"] = json!([0.3, 0.3]);
        } else {
            top["center"] = json!([0.5, 0.5]);
        }
        if matches!(shape, "circle" | "polygon") {
            top["radius"] = json!(0.2);
        } else {
            top["size"] = json!([0.4, 0.3]);
        }
        if shape == "polygon" {
            top["sides"] = json!(5);
        }
        let mut lower = top.clone();
        lower["weight"] = "gouache".into();
        lower["variation"] = json!({"amplitude":"fine","frequency":"medium","quality":"perlin","dimensions":["position_x","position_y"]});
        let svg = edge_picture(vec![lower.clone(), top.clone()]);
        let base = svg
            .split_once("class=\"solid-base-fill-v1\"")
            .unwrap()
            .0
            .rsplit_once(" d=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let clip = svg
            .split_once("<clipPath id=\"wc-clip")
            .unwrap()
            .1
            .split_once(" d=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        let a = path_points(base);
        let b = path_points(clip);
        assert_eq!(a.len(), b.len(), "{shape}");
        assert!(a.len() > 3);
        let scale = wash_scales(&svg)[0];
        assert!(scale > 1. && scale < 12., "{shape} {scale}");
        for ((x, y), (u, v)) in a.iter().zip(b) {
            let distance = (x - u).dhypot(y - v);
            assert!(
                distance > scale * 0.2 && distance < 6.,
                "{shape} {distance}"
            );
        }
        if shape == "circle" {
            top["filled"] = json!(false);
            let line = edge_picture(vec![lower.clone(), top.clone()]);
            lower["variation"]["quality"] = "wave".into();
            let other = edge_picture(vec![lower, top]);
            assert_ne!(
                line.split_once("media-watercolor").unwrap().1,
                other.split_once("media-watercolor").unwrap().1
            );
        }
    }
}

#[test]
fn watercolor_edges_change_from_quadratic_to_linear_at_one_hundred_pixels() {
    for (width, scales) in [
        (1000., [2.25, 9., 18., 36., 72.]),
        (1618., [2.25, 9., 18., 36., 72.]),
        (562., [0.710649, 2.842596, 10.116, 20.232, 40.464]),
        (200., [0.09, 0.36, 1.44, 5.76, 14.4]),
    ] {
        for (size, expected) in [0.05, 0.1, 0.2, 0.4, 0.8].into_iter().zip(scales) {
            let mut req = request("watercolor", true);
            req.options.canvas = CanvasSize::new(width, 1000.);
            req.score.instructions[0] = serde_json::from_value(wash(0.1, size, size)).unwrap();
            assert_eq!(
                wash_scales(&render(req).unwrap().svg),
                [expected],
                "width {width}, size {size}"
            );
        }
    }
    let mut strip = request("watercolor", true);
    strip.score.instructions[0] = serde_json::from_value(wash(0.1, 0.8, 0.1)).unwrap();
    assert_eq!(wash_scales(&render(strip).unwrap().svg), [9.]);
}

#[test]
fn a_mirrored_wash_keeps_the_same_edge_displacement() {
    use serde_json::json;

    let mut req = request("watercolor", true);
    let placed = |owner, x, width| {
        let mut mark = wash(0.1, width, 0.4);
        mark["arrangement"] = typed_score::arrangement(
            owner,
            1,
            json!({"kind":"numeric","point":[x,0.5]}),
            json!({"kind":"horizontal_line","cell_width":0.4}),
        );
        mark
    };
    // The follower starts narrower. Only a performed mirror gives it
    // the original's 300-pixel breadth and hence the same displacement.
    req.score = serde_json::from_value(json!({
        "version":"0.27.0",
        "resource_policy": typed_score::unlimited("test"),
        "instructions":[placed(0,0.25,0.3),placed(1,0.75,0.2)],
        "mirror_relations":[{
            "target":{"kind":"instruction","instruction_index":0},
            "follower":{"kind":"instruction","instruction_index":1},
            "follower_facts":{"dimensions_fixed":false}
        }]
    }))
    .unwrap();
    assert_eq!(wash_scales(&render_typed(req)), [27., 27.]);
}

fn render_typed(req: RenderRequest) -> String {
    use inku_render::compat_clip::ClipLimits;
    use inku_render::render::{CompatFillClipPolicy, render_with_resources};
    let policy = req.score.resource_policy.clone().unwrap();
    let clip = CompatFillClipPolicy {
        tolerance_pixels: 0.1,
        limits: ClipLimits {
            max_nodes: 50_000,
            max_path_elements: 200_000,
            max_flattened_points: 200_000,
            max_work: 10_000_000,
            max_output_vertices: 200_000,
        },
    };
    render_with_resources(req, &policy.hard_policy, policy.operational_budget, clip)
        .unwrap()
        .svg
}

#[test]
fn a_large_circle_curves_its_face_and_banks_up_to_120_points() {
    let draw = |radius: f64| {
        let mut req = request("gouache", true);
        req.score.instructions[0] = serde_json::from_value(serde_json::json!({
            "weight":"gouache","primitive":"circle","center":[0.5,0.5],
            "radius":radius,"color":"blue","filled":true,"surface":{"texture":"sweep"}
        }))
        .unwrap();
        render(req).unwrap().svg
    };
    let bank = |svg: &str| {
        svg.split_once("contour-stroke-v1")
            .unwrap()
            .1
            .split_once(" d=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap()
            .to_owned()
    };
    // The face starts at the circle's rightmost point.
    let face = |svg: &str, start: &str| {
        svg.split(" d=\"")
            .find(|p| p.starts_with(start))
            .expect("a face")
            .split('"')
            .next()
            .unwrap()
            .to_owned()
    };
    // About 92 points: corners would show.
    let svg = draw(0.3);
    let edge = bank(&svg);
    assert!(
        edge.contains(" C ") && edge.matches(" L ").count() <= 2,
        "{edge}"
    );
    assert!(!face(&svg, "M 800 500 C ").contains(" L "));
    // More than 120 points: straight, as before this rule.
    let svg = draw(0.45);
    assert!(face(&svg, "M 950 500 L ").matches(" L ").count() > 120);
    assert!(!face(&svg, "M 950 500 L ").contains(" C "));
    assert!(!bank(&svg).contains(" C "));
}
