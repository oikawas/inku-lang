use std::collections::{BTreeMap, BTreeSet};

use inku_render::render::render;
use inku_render::stroke::{
    ContourStrokeRequest, StrokeRequest, StrokeTerminal, latent_energy, synthesize_contour,
    synthesize_stroke,
};
use inku_render::support::DEFAULT_SUPPORT;
use inku_render::types::{
    CanvasSize, Point, RenderOptions, RenderRequest, SurfaceIntensity, SvgProfile, Weight,
};
use inku_score::math::DetFloat;

#[test]
fn oil_retains_loaded_ends_and_a_seeded_body_distinct_from_ink_brush() {
    let request = StrokeRequest {
        start: Point::new(0.0, 0.0),
        end: Point::new(200.0, 30.0),
        base_width: 12.0,
        weight: Weight::OilPaint,
        seed: 431,
        sample_count: 49,
        wild: false,
        grid_step: 0.0,
        support: DEFAULT_SUPPORT,
    };
    let oil = synthesize_stroke(request);
    assert_eq!(oil, synthesize_stroke(request));
    let brush = synthesize_stroke(StrokeRequest {
        weight: Weight::BrushThick,
        ..request
    });
    assert_ne!(oil.outline, brush.outline);
    assert!(oil.samples[0].width > brush.samples[0].width * 4.0);
    assert_eq!(oil.samples[0].point, request.start);
    assert_eq!(oil.samples.last().unwrap().point, request.end);
    assert!(oil.cuts.iter().all(|cut| !cut));
    assert_ne!(
        oil.outline,
        synthesize_stroke(StrokeRequest {
            seed: 432,
            ..request
        })
        .outline
    );
}

#[test]
fn oil_fill_passes_take_no_hand_events_and_oil_lines_keep_them() {
    // A fill lays its passes side by side, so a single-sample hand event
    // pinched a pass into an X or kicked it into a zigzag (render engine 78).
    let centerline = (0..49)
        .map(|index| Point::new(f64::from(index) * 10.0, 0.0))
        .collect::<Vec<_>>();
    let anchors = BTreeSet::new();
    let pass = |weight, seed, terminal| {
        synthesize_contour(ContourStrokeRequest {
            centerline: &centerline,
            base_width: 24.0,
            weight,
            seed,
            closed: false,
            anchors: &anchors,
            grid_step: 0.0,
            wild: false,
            support: DEFAULT_SUPPORT,
            terminal,
        })
    };
    let seeds = 0..200;
    // The same seeds give oil lines and another tool's fill passes their
    // events, so the oil fill passes are held against events that do occur.
    let oil_lines = seeds
        .clone()
        .filter(|seed| pass(Weight::OilPaint, *seed, StrokeTerminal::Taper).event_count > 0)
        .count();
    let brush_fills = seeds
        .clone()
        .filter(|seed| pass(Weight::BrushThick, *seed, StrokeTerminal::Loaded).event_count > 0)
        .count();
    assert!(
        oil_lines > 0 && brush_fills > 0,
        "{oil_lines} {brush_fills}"
    );
    for seed in seeds {
        let oil_fill = pass(Weight::OilPaint, seed, StrokeTerminal::Loaded);
        assert_eq!(oil_fill.event_count, 0, "seed {seed}");
        assert!(
            oil_fill.samples.iter().all(|sample| sample.event.is_none()),
            "seed {seed}"
        );
    }
}

#[test]
fn a_short_oil_fill_pass_draws_its_noise_against_the_brush_size() {
    // A short pass meets only part of the wave, so its marks no longer turn
    // into a jagged line once the fill widens them (render engine 79).
    let width = 24.0;
    let anchors = BTreeSet::new();
    for widths in [1.5, 4.0, 12.0] {
        let length = width * widths;
        let centerline = (0..17)
            .map(|index| Point::new(f64::from(index) * length / 16.0, 0.0))
            .collect::<Vec<_>>();
        let pass = |terminal| {
            synthesize_contour(ContourStrokeRequest {
                centerline: &centerline,
                base_width: width,
                weight: Weight::OilPaint,
                seed: 431,
                closed: false,
                anchors: &anchors,
                grid_step: 0.0,
                wild: false,
                support: DEFAULT_SUPPORT,
                terminal,
            })
        };
        // Eight pass widths are the span of the wave; a longer pass keeps it whole.
        let scale = (widths / 8.0_f64).min(1.0);
        for sample in pass(StrokeTerminal::Loaded).samples {
            let expected = latent_energy(sample.t * scale, 431);
            assert!(
                (sample.energy - expected).abs() < 1.0e-12,
                "{widths} {}",
                sample.t
            );
        }
        // An oil line keeps drawing the wave along its own length.
        for sample in pass(StrokeTerminal::Taper).samples {
            let expected = latent_energy(sample.t, 431);
            assert!(
                (sample.energy - expected).abs() < 1.0e-12,
                "{widths} {}",
                sample.t
            );
        }
    }
}

#[test]
fn oil_accepted_intensities_preserve_pigment_and_shape_without_compat_clipping() {
    let score = serde_json::from_str(
        r#"{"instructions":[
          {"primitive":"line","from":[0.1,0.1],"to":[0.9,0.1],"weight":"oil_paint","color":"blue"},
          {"primitive":"arc","center":[0.5,0.35],"radius":0.15,"angle_start":0,"angle_end":180,"weight":"oil_paint","color":"blue"},
          {"primitive":"circle","center":[0.3,0.7],"radius":0.18,"weight":"oil_paint","color":"blue","surface":{"texture":"solid"}},
          {"primitive":"polygon","center":[0.8,0.7],"radius":0.019,"sides":3,"rotation":23,"weight":"oil_paint","color":"blue","filled":true}
        ]}"#,
    ).unwrap();
    let request = RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: BTreeMap::from([("blue".to_owned(), "#2468ac".to_owned())]),
            catalog_id: None,
            canvas: CanvasSize::new(1200.0, 800.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed: Some(431),
            composition_seed: None,
            wild: false,
            error_policy: Default::default(),
        },
    };
    let mut results = Vec::new();
    // Bristle marks counted for normal, dense and faint.
    let mut marks = [0_usize; 3];
    for intensity in [
        SurfaceIntensity::Normal,
        SurfaceIntensity::Dense,
        SurfaceIntensity::Faint,
    ] {
        let mut current = request.clone();
        for instruction in current.score.instructions.iter_mut().skip(2) {
            instruction.surface_intensity = intensity;
        }
        let svg = render(current).unwrap().svg;
        let bases = elements(&svg, "path", "oil-paint-fill-body-v1");
        assert_eq!(bases.len(), 2);
        assert!(!svg.contains("<clipPath"));
        assert!(!svg.contains("clip-path="));
        assert!(!svg.contains("oil-intensity-width-field-v1"));
        for base in &bases {
            assert_eq!(attr(base, "fill"), "#2468ac");
        }
        let groups = svg
            .split("<g class=\"oil-paint-stroke-v1\"")
            .skip(1)
            .map(|tail| tail.split_once("</g>").unwrap().0)
            .collect::<Vec<_>>();
        assert!(groups.len() > 4);
        let mut outlines = 0;
        for (index, group) in groups.iter().enumerate() {
            let body = elements(group, "path", "oil-paint-body-v1")[0];
            // A closed outline has two banks, a fill pass or open stroke only one path.
            let outline = attr(body, "d").matches('M').count() == 2;
            outlines += usize::from(outline);
            assert_eq!(attr(body, "fill-rule"), "nonzero");
            let expected_opacity = if index >= 2 && intensity == SurfaceIntensity::Faint {
                0.54
            } else {
                1.0
            };
            // The selected pigment and its bristle marks share one deposited-paint opacity.
            assert!(
                (attr(group, "opacity").parse::<f64>().unwrap() - expected_opacity).abs() < 0.00001
            );
            let shadows = elements(group, "path", "oil-paint-ridge-shadow-v1");
            let lights = elements(group, "path", "oil-paint-ridge-light-v1");
            // A pass carries at most five seeded marks and one lit partner; an
            // outline at most two and the partner. Never the old four full pairs.
            assert!(shadows.len() + lights.len() <= if outline { 3 } else { 6 });
            let (body_lightness, body_chroma, body_hue) = oklch(attr(body, "fill"));
            for (ridges, darker) in [(shadows, true), (lights, false)] {
                for ridge in ridges {
                    let (lightness, chroma, hue) = oklch(attr(ridge, "fill"));
                    // A mark steps a little in lightness and keeps the pigment's
                    // colour: no greying towards black, no mixing with white.
                    let step = lightness - body_lightness;
                    assert!(if darker { step < 0.0 } else { step > 0.0 }, "{step}");
                    assert!(step.abs() <= 0.08, "{step}");
                    assert!(chroma >= body_chroma * 0.85, "{chroma} {body_chroma}");
                    let turn = (hue - body_hue + 540.0).rem_euclid(360.0) - 180.0;
                    assert!(turn.abs() <= 6.0, "{turn}");
                    marks[match intensity {
                        SurfaceIntensity::Normal => 0,
                        SurfaceIntensity::Dense => 1,
                        SurfaceIntensity::Faint => 2,
                    }] += 1;
                }
            }
        }
        assert_eq!(outlines, 2);
        assert!(!svg.contains("solid-mottle"));
        assert!(!svg.contains("<filter"));
        assert!(!svg.contains("NaN"));
        assert!(svg.matches("<path").count() < 1000);
        results.push(svg);
    }
    let [normal, dense, faint] = &results[..] else {
        unreachable!()
    };
    for class in ["oil-paint-fill-body-v1", "oil-paint-body-v1"] {
        assert_eq!(
            elements(normal, "path", class),
            elements(dense, "path", class)
        );
        assert_eq!(
            elements(normal, "path", class),
            elements(faint, "path", class)
        );
    }
    // A faint fill thins its body too, so the paper shows through the whole face.
    for (svg, expected) in [(normal, 1.0), (dense, 1.0), (faint, 0.55)] {
        let fills = elements(svg, "g", "oil-paint-fill-v1");
        assert_eq!(fills.len(), 2);
        for fill in fills {
            let opacity = attr(fill, "opacity").parse::<f64>().unwrap();
            assert!((opacity - expected).abs() < 0.00001, "{opacity}");
        }
    }
    assert_eq!(
        elements(normal, "g", "oil-intensity-width-field-v1"),
        elements(dense, "g", "oil-intensity-width-field-v1")
    );
    assert_eq!(tags(normal, "path"), tags(faint, "path"));
    // Dense lays one more mark on each pass, and some passes a lit partner.
    assert!(marks[0] > 0);
    assert_eq!(marks[2], marks[0], "{marks:?}");
    assert!(marks[1] > marks[0], "{marks:?}");
    assert!(tags(dense, "path").len() > tags(normal, "path").len());
}

fn tags<'a>(svg: &'a str, name: &str) -> Vec<&'a str> {
    svg.split(&format!("<{name} "))
        .skip(1)
        .map(|tail| tail.split_once('>').unwrap().0)
        .collect()
}

fn elements<'a>(svg: &'a str, name: &str, class: &str) -> Vec<&'a str> {
    tags(svg, name)
        .into_iter()
        .filter(|tag| tag.contains(&format!("class=\"{class}\"")))
        .collect()
}

fn attr<'a>(tag: &'a str, name: &str) -> &'a str {
    tag.split_once(&format!("{name}=\""))
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0
}

fn rgb(color: &str) -> [f64; 3] {
    [1, 3, 5].map(|start| f64::from(u8::from_str_radix(&color[start..start + 2], 16).unwrap()))
}

/// OKLCH lightness, chroma and hue (degrees) of a `#rrggbb` colour.
fn oklch(color: &str) -> (f64, f64, f64) {
    let [r, g, b] = rgb(color).map(|channel| {
        let channel = channel / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).dpowf(2.4)
        }
    });
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).dcbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).dcbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).dcbrt();
    let lightness = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    (
        lightness,
        a.dhypot(b),
        b.datan2(a).to_degrees().rem_euclid(360.0),
    )
}
