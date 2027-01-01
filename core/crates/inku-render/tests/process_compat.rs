//! The making processes in the Compat export (相の筆 P4b): a reserve (塗り残し)
//! cuts the paint of the marks it meets away, and a scraped mark (削り跡) is cut
//! by coarse bands, each in three tiers; a restated mark is drawn in its takes.
//! Compat writes no mask and no filter.

use inku_render::compat_clip::ClipLimits;
use inku_render::render::{CompatFillClipPolicy, render, render_with_resources};
use inku_render::types::{
    CanvasSize, CutKeptReason, RenderOptions, RenderRequest, RenderWarning, Score, SvgProfile,
};
use inku_score::{HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand};
use kurbo::{BezPath, Shape};
use serde_json::{Value, json};

fn request(score: &Value) -> RenderRequest {
    RenderRequest {
        score: serde_json::from_value::<Score>(score.clone()).unwrap(),
        options: RenderOptions {
            resolved_color_map: Default::default(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0, 1000.0),
            canvas_aspect_id: "square".to_owned(),
            svg_profile: SvgProfile::Compat,
            render_seed: Some(7),
            composition_seed: Some(7),
            wild: false,
            error_policy: Default::default(),
        },
    }
}

fn compat(score: &Value) -> inku_render::types::RenderOutput {
    render(request(score)).unwrap()
}

fn limits(max_work: usize) -> CompatFillClipPolicy {
    CompatFillClipPolicy {
        tolerance_pixels: 0.1,
        limits: ClipLimits {
            max_nodes: 50_000,
            max_path_elements: 200_000,
            max_flattened_points: 200_000,
            max_work,
            max_output_vertices: 200_000,
        },
    }
}

fn limited(score: &Value, max_work: usize) -> inku_render::types::RenderOutput {
    let maximum = ResourceDemand {
        logical_objects: 4096,
        primitive_marks: 400,
        object_templates: 64,
        maximum_per_template_primitive_marks: 240,
        maximum_resolved_count: 2000,
        template_nodes: 128,
        anchor_instances: 4096,
        transform_instances: 4096,
        placement_instances: 64,
        fill_instances: 64,
    };
    let hard = HardResourcePolicy {
        identity: "process-compat-test.v1".into(),
        budget: ResourceBudget { maximum },
    };
    render_with_resources(
        request(score),
        &hard,
        OperationalResourceBudget(ResourceBudget { maximum }),
        limits(max_work),
    )
    .unwrap()
}

fn score(instructions: Vec<Value>) -> Value {
    json!({"version": "0.25.0", "instructions": instructions})
}

fn with(mut instruction: Value, process: &str) -> Value {
    instruction["process"] = json!(process);
    instruction
}

fn square() -> Value {
    json!({"primitive": "square", "position": [0.05, 0.05], "size": [0.2, 0.2],
           "filled": true, "color": "red", "weight": "gouache"})
}

fn circle() -> Value {
    json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.1,
           "filled": true, "color": "blue", "weight": "gouache"})
}

/// A reserve over the middle of the circle.
fn reserve() -> Value {
    with(
        json!({"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.1, 0.06]}),
        "reserved",
    )
}

/// A heavy mark: a wide gouache face with a brush texture, as B2 of the
/// prototype works.
fn heavy() -> Value {
    json!({"primitive": "square", "position": [0.2, 0.3], "size": [0.6, 0.4],
           "filled": false, "color": "gray", "weight": "gouache",
           "surface": {"bleed": 0.0, "density": 0.35, "direction": "none", "opacity": 0.28,
                       "scale": 0.35, "seed": null, "spacing_gradient": "none",
                       "texture": "brushmarks", "tone_steps": 3}})
}

fn group<'a>(svg: &'a str, id: &str) -> &'a str {
    let start = svg
        .find(&format!("<g id=\"{id}"))
        .unwrap_or_else(|| panic!("{id}"));
    let rest = &svg[start + 5..];
    let end = rest
        .find("<g id=\"instruction_")
        .map_or(svg.len(), |at| start + 5 + at);
    &svg[start..end]
}

/// Every path of a text, as a filled path (a nonzero winding).
fn paths(text: &str) -> Vec<BezPath> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("<path ") {
        rest = &rest[at..];
        let end = rest.find('>').unwrap();
        let tag = &rest[..end];
        if let Some(d) = tag.split(" d=\"").nth(1) {
            let d = d.split('"').next().unwrap();
            if let Ok(path) = BezPath::from_svg(d) {
                found.push(path);
            }
        }
        rest = &rest[end..];
    }
    found
}

fn covered(paths: &[BezPath], x: f64, y: f64) -> bool {
    paths
        .iter()
        .any(|path| path.winding(kurbo::Point::new(x, y)) != 0)
}

#[test]
fn compat_writes_no_mask_no_filter_and_no_group_for_a_reserve() {
    let works = score(vec![
        square(),
        circle(),
        reserve(),
        with(
            json!({"primitive": "circle", "center": [0.2, 0.8], "radius": 0.05, "filled": true}),
            "restated",
        ),
        with(
            json!({"primitive": "square", "position": [0.6, 0.6], "size": [0.2, 0.2],
                   "filled": true, "weight": "gouache"}),
            "scraped",
        ),
    ]);
    let out = compat(&works);
    for forbidden in [
        "<mask",
        "mask=",
        "<filter",
        "filter=",
        "<clipPath",
        "clip-path=",
    ] {
        assert!(!out.svg.contains(forbidden), "{forbidden}");
    }
    assert!(
        !out.svg.contains("id=\"instruction_002"),
        "a reserve draws no group"
    );
    assert!(out.svg.contains("id=\"instruction_003"));
    // A restated mark is drawn three times, each with ids of its own.
    assert_eq!(out.svg.matches("opacity=\"0.42\"").count(), 3);
    assert!(out.metadata.texture_degraded);
}

#[test]
fn a_work_without_a_word_or_with_a_reserve_that_meets_nothing_is_what_it_was() {
    let plain = score(vec![square(), circle()]);
    let far = score(vec![
        square(),
        circle(),
        with(
            json!({"primitive": "ellipse", "center": [0.92, 0.92], "size": [0.04, 0.04]}),
            "reserved",
        ),
    ]);
    assert_eq!(compat(&plain).svg, compat(&far).svg);
}

#[test]
fn a_reserve_cuts_the_paint_inside_its_shape_and_nothing_outside_it() {
    let with_reserve = compat(&score(vec![square(), circle(), reserve()])).svg;
    let without = compat(&score(vec![square(), circle()])).svg;
    let cut = paths(group(&with_reserve, "instruction_001"));
    // Compare the cut against the same linear approximation that Compat
    // clips. An uncut circle now keeps its cubic segments in the SVG.
    let whole: Vec<_> = paths(group(&without, "instruction_001"))
        .iter()
        .map(|path| {
            let mut flat = BezPath::new();
            kurbo::flatten(path.iter(), 0.1, |element| flat.push(element));
            flat
        })
        .collect();
    let mut kept = 0;
    for ix in 0..60 {
        for iy in 0..60 {
            let (x, y) = (400.0 + f64::from(ix) * 3.34, 400.0 + f64::from(iy) * 3.34);
            let inside = ((x - 500.0) / 50.0).powi(2) + ((y - 500.0) / 30.0).powi(2);
            if inside < 0.9 {
                assert!(!covered(&cut, x, y), "paint left in the reserve at {x},{y}");
            } else if inside > 1.1 {
                assert_eq!(covered(&cut, x, y), covered(&whole, x, y), "{x},{y}");
                kept += usize::from(covered(&cut, x, y));
            }
        }
    }
    assert!(kept > 100, "the rest of the circle stays: {kept}");
    // The square is not met: its group is as it was.
    assert_eq!(
        group(&with_reserve, "instruction_000"),
        group(&without, "instruction_000")
    );
}

fn kept_warnings(out: &inku_render::types::RenderOutput) -> Vec<&RenderWarning> {
    out.metadata
        .render_warnings
        .iter()
        .filter(|w| matches!(w, RenderWarning::ProcessReserveKept { .. }))
        .collect()
}

/// Nothing of a work is left out by the reserves' cut.
fn nothing_omitted(out: &inku_render::types::RenderOutput) {
    if let Some(execution) = &out.metadata.execution {
        assert!(
            execution.diagnostics.iter().all(|d| !matches!(
                d.reason,
                inku_score::ScoreExecutionReason::FillClipLimitExceeded
                    | inku_score::ScoreExecutionReason::FillClipUnsupported
            )),
            "{:?}",
            execution.diagnostics
        );
    }
}

/// A plain blue circle (no medium) under the reserve.
fn plain_circle() -> Value {
    json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.1,
           "filled": true, "color": "blue"})
}

#[test]
fn a_reserve_cut_that_runs_out_cuts_the_plain_shape_and_says_nothing() {
    // 5,000 of work cannot cut the circle as drawn, and can cut its outline.
    let works = score(vec![plain_circle(), reserve()]);
    let out = limited(&works, 5_000);
    assert!(
        kept_warnings(&out).is_empty(),
        "{:?}",
        out.metadata.render_warnings
    );
    nothing_omitted(&out);
    // The plain shape lost the grain; with room to cut, nothing is lost.
    assert!(out.metadata.texture_degraded);
    assert!(!limited(&works, 10_000_000).metadata.texture_degraded);
    let cut = paths(group(&out.svg, "instruction_000"));
    let mut kept = 0;
    for ix in 0..60 {
        for iy in 0..60 {
            let (x, y) = (400.0 + f64::from(ix) * 3.34, 400.0 + f64::from(iy) * 3.34);
            let reserved = ((x - 500.0) / 50.0).powi(2) + ((y - 500.0) / 30.0).powi(2);
            let radius = ((x - 500.0).powi(2) + (y - 500.0).powi(2)).sqrt();
            if reserved < 0.9 {
                assert!(!covered(&cut, x, y), "paint left in the reserve at {x},{y}");
            } else if reserved > 1.1 && radius < 95.0 {
                assert!(covered(&cut, x, y), "the circle lost paint at {x},{y}");
                kept += 1;
            } else if radius > 105.0 {
                assert!(!covered(&cut, x, y), "paint outside the circle at {x},{y}");
            }
        }
    }
    assert!(kept > 1000, "the rest of the circle stays: {kept}");
}

#[test]
fn a_reserve_that_no_tier_can_afford_draws_the_marks_whole_and_says_once() {
    // Three circles along a band of reserve, too little work for any of them.
    let row = |words: bool| {
        let mut circles = plain_circle();
        circles["arrangement"] = json!({"count": 3, "layout": "horizontal", "margin": 0.1});
        let mut instructions = vec![circles, square()];
        if words {
            instructions.push(with(
                json!({"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.9, 0.04]}),
                "reserved",
            ));
        }
        limited(&score(instructions), 50)
    };
    let (kept, whole) = (row(true), row(false));
    assert_eq!(
        kept_warnings(&kept),
        vec![&RenderWarning::ProcessReserveKept {
            instruction_index: 0,
            reason: CutKeptReason::Work
        }],
    );
    nothing_omitted(&kept);
    assert!(!kept.metadata.texture_degraded);
    // Every circle is drawn as it is without the reserve, and the square,
    // which the reserve does not meet, is untouched.
    assert_eq!(
        group(&kept.svg, "instruction_000"),
        group(&whole.svg, "instruction_000")
    );
    assert_eq!(
        group(&kept.svg, "instruction_001"),
        group(&whole.svg, "instruction_001")
    );
}

#[test]
fn a_reserve_kept_warning_names_its_kind_and_reason() {
    let warning = RenderWarning::ProcessReserveKept {
        instruction_index: 4,
        reason: CutKeptReason::Bytes,
    };
    assert_eq!(
        serde_json::to_value(&warning).unwrap(),
        json!({"kind": "process_reserve_kept", "instruction_index": 4, "reason": "bytes"})
    );
}

fn scraped_square() -> Value {
    with(
        json!({"primitive": "square", "position": [0.1, 0.1], "size": [0.5, 0.4],
               "filled": true, "color": "red", "weight": "gouache"}),
        "scraped",
    )
}

#[test]
fn a_scraping_takes_paint_off_bands_and_adds_none() {
    let scraped = compat(&score(vec![scraped_square()])).svg;
    let mut bare = scraped_square();
    bare.as_object_mut().unwrap().remove("process");
    let whole_svg = compat(&score(vec![bare])).svg;
    let cut = paths(group(&scraped, "instruction_000"));
    let whole = paths(group(&whole_svg, "instruction_000"));
    let (mut taken, mut kept) = (0, 0);
    for ix in 0..80 {
        for iy in 0..64 {
            let (x, y) = (95.0 + f64::from(ix) * 6.4, 95.0 + f64::from(iy) * 6.4);
            let (now, before) = (covered(&cut, x, y), covered(&whole, x, y));
            assert!(!now || before, "paint added at {x},{y}");
            taken += usize::from(before && !now);
            kept += usize::from(before && now);
        }
    }
    assert!(taken > 100, "the bands take paint: {taken}");
    assert!(
        kept > taken / 4,
        "ridges and ends keep paint: {kept} against {taken}"
    );
    // The cut is worked out the same every time.
    assert_eq!(scraped, compat(&score(vec![scraped_square()])).svg);
}

#[test]
fn a_mark_too_heavy_to_cut_as_drawn_is_cut_as_its_plain_outline() {
    let scraped = compat(&score(vec![with(heavy(), "scraped")]));
    let whole = compat(&score(vec![heavy()]));
    assert!(
        scraped
            .metadata
            .render_warnings
            .iter()
            .all(|w| !matches!(w, RenderWarning::ProcessScrapeKept { .. })),
        "{:?}",
        scraped.metadata.render_warnings
    );
    assert!(scraped.metadata.texture_degraded);
    // One path instead of the texture's many; nothing outside the mark's box.
    assert!(
        scraped.svg.len() * 3 < whole.svg.len(),
        "{} {}",
        scraped.svg.len(),
        whole.svg.len()
    );
    for path in paths(&scraped.svg) {
        let b = path.bounding_box();
        if b.width() < 900.0 {
            assert!(
                b.x0 >= 195.0 && b.x1 <= 805.0 && b.y0 >= 295.0 && b.y1 <= 705.0,
                "{b:?}"
            );
        }
    }
}

#[test]
fn a_mark_that_no_tier_can_afford_is_drawn_whole_and_said_once() {
    let tiny = limited(&score(vec![scraped_square(), circle()]), 20);
    let whole = limited(
        &score(vec![
            {
                let mut bare = scraped_square();
                bare.as_object_mut().unwrap().remove("process");
                bare
            },
            circle(),
        ]),
        20,
    );
    let kept = tiny
        .metadata
        .render_warnings
        .iter()
        .filter(|w| {
            matches!(
                w,
                RenderWarning::ProcessScrapeKept {
                    instruction_index: 0,
                    reason: CutKeptReason::Work
                }
            )
        })
        .count();
    assert_eq!(kept, 1, "{:?}", tiny.metadata.render_warnings);
    assert!(tiny.metadata.texture_degraded);
    // Drawn whole: the instruction's group is the group without the word, and
    // the instruction beside it is untouched.
    assert_eq!(
        group(&tiny.svg, "instruction_000"),
        group(&whole.svg, "instruction_000")
    );
    assert_eq!(
        group(&tiny.svg, "instruction_001"),
        group(&whole.svg, "instruction_001")
    );
}

#[test]
fn a_scraped_mark_under_a_reserve_cuts_its_plain_shape_by_both() {
    // With 50,000 of work, neither the scraping nor the reserves can cut the
    // mark as drawn: the scraping cuts its plain shape, and the reserves cut
    // the plain shape again with the scraping's bands, so the bands stay.
    let reserve = with(
        json!({"primitive": "ellipse", "center": [0.35, 0.3], "size": [0.12, 0.08]}),
        "reserved",
    );
    let out = limited(&score(vec![scraped_square(), reserve]), 50_000);
    assert!(
        out.metadata.render_warnings.iter().all(|w| !matches!(
            w,
            RenderWarning::ProcessScrapeKept { .. } | RenderWarning::ProcessReserveKept { .. }
        )),
        "{:?}",
        out.metadata.render_warnings
    );
    nothing_omitted(&out);
    assert!(out.metadata.texture_degraded);
    let cut = paths(group(&out.svg, "instruction_000"));
    let (mut taken, mut kept) = (0, 0);
    for ix in 0..80 {
        for iy in 0..64 {
            let (x, y) = (95.0 + f64::from(ix) * 6.4, 95.0 + f64::from(iy) * 6.4);
            let reserved = ((x - 350.0) / 60.0).powi(2) + ((y - 300.0) / 40.0).powi(2);
            let inside = (105.0..595.0).contains(&x) && (105.0..495.0).contains(&y);
            let outside = !(95.0..=605.0).contains(&x) || !(95.0..=505.0).contains(&y);
            if reserved < 0.9 {
                assert!(!covered(&cut, x, y), "paint left in the reserve at {x},{y}");
            } else if outside {
                assert!(!covered(&cut, x, y), "paint outside the mark at {x},{y}");
            } else if inside && reserved > 1.1 {
                let now = covered(&cut, x, y);
                taken += usize::from(!now);
                kept += usize::from(now);
            }
        }
    }
    assert!(taken > 100, "the bands still take paint: {taken}");
    assert!(
        kept > taken / 4,
        "ridges keep paint: {kept} against {taken}"
    );
}
