//! Closed-shape surface textures rendered from portable geometry and stroke data.

use std::collections::BTreeSet;

use inku_score::math::DetFloat;
use sha2::{Digest, Sha256};

use crate::determinism::{hash_to_unit, hash01, seed_salt_index_digest};
use crate::flat_brush::{FlatBandRequest, FlatHold, flat_band, flat_band_element, lays_flat_face};
use crate::geometry::{centerline_normals, points_center, stroke_sample_count};
use crate::mark_geometry::MarkGeometry;
use crate::mark_paths::{contour_stroke_path, grid_step, rotate, uses_hand_stroke};
use crate::marks::{
    MarkContext, intensity_factor, mark_style, mark_width, reaches_canvas, sweep_band_width,
};
use crate::materials::{texture_filter_id, with_texture_filter};
use crate::palette::resolve_color;
use crate::stroke::{ContourStrokeRequest, StrokeTerminal, synthesize_contour};
use crate::surface_geometry::{
    line_spans, scanline_segments, scatter, shape_bbox, surface_contour,
};
use crate::svg::{Element, Node, format_number};
use crate::types::{
    ArcForm, Arrangement, AtRegion, CarveDepth, Color, InkSpread, Instruction, InstructionMode,
    LineStyle, Point, Primitive, Relation, Seed, SurfaceDirection, SurfaceIntensity,
    SurfaceSpacingGradient, SurfaceSpec, SurfaceTexture, SvgProfile, Thinness, Variation, Weight,
};
use serde::Serialize;

/// Stipple and aquatint marks follow a shape's area up to eight times the
/// reference area, at most 400 (render engine 88; 90 and 1.8 before).
const SURFACE_MARK_MAX: usize = 400;
const SURFACE_AREA_FACTOR_MAX: f64 = 8.0;
/// The thin wash under a named texture of a closed shape without a fill
/// (render engine 88): normal, dense, faint.
const SURFACE_BASE_WASH: [f64; 3] = [0.12, 0.18, 0.072];
const HATCH_SPAN_SEED_STRIDE: i64 = 1_048_576;
const SURFACE_DAB_SAMPLES: usize = 5;
const SURFACE_WASH_LAYERS: usize = 2;
const SURFACE_WASH_WIDTH_BASE: f64 = 0.88;
const SURFACE_WASH_WIDTH_SPAN: f64 = 0.60;
const SURFACE_WASH_OPACITY: f64 = 0.22;
/// One sweep of 刷き: the wash sweeps without their own paleness, at the value the
/// author chose on the comparison sheet (2026-09-29). 薄い (faint, ×0.55) makes
/// it 0.275, a little darker than the wash's 0.22. Each band of 刷毛目 carries it
/// on its own (render engine 91).
const SURFACE_SWEEP_OPACITY: f64 = 0.5;
/// The bands of one pass of 刷き are laid wet into each other, as one film
/// (render engine 90): overlapping bands no longer build up. The film carries
/// 1.2 of one band's opacity, which keeps a face's mean tone (calibrated on the
/// author's batch of Build 1309).
const SURFACE_SWEEP_PASS_FACTOR: f64 = 1.2;
const SURFACE_BLEED_RINGS: usize = 3;
/// A surface's default density and scale (the Score's `SurfaceSpec`). The
/// fineness words (DDL 24) move a named texture away from them, and the units'
/// own formulas read these (render engine 89).
const SURFACE_DEFAULT_DENSITY: f64 = 0.35;
const SURFACE_DEFAULT_SCALE: f64 = 0.35;

/// The share of the tool's opacity a 粒 face deposits (render engine 104).
const GRAIN_DEPOSIT: f64 = 0.6;
/// The finest noise period a face draws, in mm at a 30 cm sheet (render engine 104).
const NOISE_PERIOD_MIN_MM: f64 = 0.33;
const AQUATINT_DARKEN_FRACTION: f64 = -0.30;
const AQUATINT_DARKEN_LIMIT: f64 = 0.15;
const AQUATINT_LIGHT_OPACITY: f64 = 0.18;
const AQUATINT_DARK_OPACITY: f64 = 0.97;
const AQUATINT_RADIUS_BASE: f64 = 0.95;
const AQUATINT_RADIUS_DENSITY: f64 = 0.55;
const AQUATINT_STOPS_PER_STEP: usize = 4;
const AQUATINT_MIN_LIGHTNESS: f64 = 0.15;
const AQUATINT_LIFT_LIGHTNESS: f64 = 0.16;

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceRender {
    pub group: Element,
    pub definitions: Vec<Element>,
}

#[derive(Clone, Copy)]
struct DabSpec<'a> {
    radius: f64,
    color: &'a str,
    opacity: f64,
    seed: Seed,
    index: i64,
    class_name: &'a str,
    use_filters: bool,
}

fn owns_surface(primitive: Primitive) -> bool {
    matches!(
        primitive,
        Primitive::Circle
            | Primitive::Ellipse
            | Primitive::Square
            | Primitive::Triangle
            | Primitive::Polygon
            | Primitive::Cloudform
    )
}

fn surface_seed(instruction: &Instruction, context: MarkContext<'_>, grain: bool) -> Seed {
    let surface = instruction
        .surface
        .as_ref()
        .expect("surface checked by caller");
    if let Some(seed) = surface.seed {
        return seed;
    }
    let key = surface_seed_key(instruction, surface, context, grain);
    let digest = Sha256::digest(&key);
    i128::from(u64::from_le_bytes(
        digest[..8].try_into().expect("eight digest bytes"),
    ))
}

/// The bytes a surface seed hashes: the payload of the instruction with the
/// fields that do not turn the surface held at their defaults, then the mark's
/// place. Only the overridden fields are owned; the rest are borrowed.
fn surface_seed_key(
    instruction: &Instruction,
    surface: &SurfaceSpec,
    context: MarkContext<'_>,
    grain: bool,
) -> Vec<u8> {
    let mut stable_surface = surface.clone();
    if grain {
        stable_surface.density = 0.5;
        stable_surface.scale = 0.5;
        stable_surface.opacity = 0.5;
    } else if is_named_texture(surface.texture) {
        // The fineness words (DDL 24) change how a face is laid, not which
        // face it is: their fields seed as the defaults, so a word does not
        // turn the face's strokes around (render engine 89). Saved wash, bleed
        // and paper grain seed from their own fields, as they did.
        stable_surface.density = SURFACE_DEFAULT_DENSITY;
        stable_surface.scale = SURFACE_DEFAULT_SCALE;
    }
    // Nor does the underlayer word (下塗り) turn them.
    let filled = if is_named_texture(surface.texture) {
        false
    } else {
        instruction.filled
    };
    // 刷毛目 lays the bands 刷き lays, each on its own (render engine 91): it
    // seeds as 刷き, so writing one for the other turns no band.
    if surface.texture == SurfaceTexture::Brushmarks {
        stable_surface.texture = SurfaceTexture::Sweep;
    }
    let mut key = surface_seed_payload(instruction, filled, &stable_surface);
    key.extend_from_slice(
        format!(
            ":surface:{}:{}:{}",
            context.instruction_index,
            context.mark_index,
            seed_debug_text(context.render_seed)
        )
        .as_bytes(),
    );
    key
}

/// The bytes a surface seeds from, frozen as the Instruction serialized them
/// at render engine 100 (I-733 RND-9): the same field names, order and
/// omissions. Every field is named, so a field added to Instruction stops the
/// build here until it is decided whether it turns the surface.
fn surface_seed_payload(
    stable: &Instruction,
    stable_filled: bool,
    stable_surface: &SurfaceSpec,
) -> Vec<u8> {
    let Instruction {
        path: _,
        stroke_width: _,
        outline_width: _,
        fade_within: _,
        primitive,
        note,
        from_,
        to,
        center,
        radius,
        sides,
        position,
        size,
        angle_start,
        angle_end,
        rotation,
        arc_form,
        filled: _,
        style,
        weight,
        mode_,
        carve_depth,
        color,
        color_hint,
        variation,
        ink_spread,
        arrangement,
        at,
        relation,
        surface_intensity,
        thinness,
        surface: _,
        process: _,
    } = stable;
    serde_json::to_vec(&SurfaceSeedPayload {
        primitive,
        note,
        from_,
        to,
        center,
        radius,
        sides,
        position,
        size,
        angle_start,
        angle_end,
        rotation,
        arc_form,
        filled: stable_filled,
        style,
        weight,
        mode_,
        carve_depth,
        color,
        color_hint,
        variation,
        ink_spread,
        arrangement,
        at,
        relation,
        surface_intensity,
        thinness,
        surface: Some(stable_surface),
    })
    .expect("surface seed payload is serializable")
}

/// `{:?}` of an `Option<Seed>` as the seeds were made with it.
fn seed_debug_text(seed: Option<Seed>) -> String {
    match seed {
        Some(seed) => format!("Some({seed})"),
        None => "None".to_owned(),
    }
}

#[derive(Serialize)]
struct SurfaceSeedPayload<'a> {
    primitive: &'a Primitive,
    note: &'a Option<String>,
    #[serde(rename = "from")]
    from_: &'a Option<Point>,
    to: &'a Option<Point>,
    center: &'a Option<Point>,
    radius: &'a Option<f64>,
    sides: &'a Option<u8>,
    position: &'a Option<Point>,
    size: &'a Option<Point>,
    angle_start: &'a Option<f64>,
    angle_end: &'a Option<f64>,
    rotation: &'a Option<f64>,
    #[serde(skip_serializing_if = "option_ref_is_none")]
    arc_form: &'a Option<ArcForm>,
    filled: bool,
    style: &'a LineStyle,
    weight: &'a Weight,
    #[serde(rename = "mode")]
    mode_: &'a InstructionMode,
    carve_depth: &'a Option<CarveDepth>,
    color: &'a Color,
    color_hint: &'a Option<String>,
    variation: &'a Option<Variation>,
    #[serde(skip_serializing_if = "option_ref_is_none")]
    ink_spread: &'a Option<InkSpread>,
    arrangement: &'a Option<Arrangement>,
    at: &'a Option<AtRegion>,
    relation: &'a Option<Relation>,
    #[serde(skip_serializing_if = "intensity_ref_is_normal")]
    surface_intensity: &'a SurfaceIntensity,
    thinness: &'a Option<Thinness>,
    surface: Option<&'a SurfaceSpec>,
}

fn option_ref_is_none<T>(value: &&Option<T>) -> bool {
    value.is_none()
}

fn intensity_ref_is_normal(intensity: &&SurfaceIntensity) -> bool {
    **intensity == SurfaceIntensity::Normal
}

fn salted_seed(seed: Seed, label: &str, index: i64) -> Seed {
    let digest = seed_salt_index_digest(seed, label, i128::from(index));
    i128::from(u64::from_le_bytes(
        digest[..8].try_into().expect("eight digest bytes"),
    ))
}

fn closed_path(points: &[Point]) -> String {
    crate::svg::closed_polyline_path(points)
}

/// How far a pass of 刷き bleeds at its edges, per 1,000 units of the short
/// side (render engine 90): the tool's displacement and this blur.
fn sweep_bleed(weight: Weight) -> f64 {
    match crate::marks::drawn_as(weight) {
        Weight::BrushThick => 3.0,
        Weight::BrushThin => 1.5,
        _ => 2.0,
    }
}

fn sweep_bleed_filter_id(context: MarkContext<'_>) -> String {
    format!(
        "surface_soft_{:03}_{:03}",
        context.instruction_index, context.mark_index
    )
}

/// The filter of a pass of 刷き: the tool's displacement and a wider blur,
/// computed in sRGB as the tool's texture filter is (render engine 92).
fn sweep_bleed_filter(instruction: &Instruction, context: MarkContext<'_>) -> Element {
    let mut filter = Element::new("filter")
        .attr("id", sweep_bleed_filter_id(context))
        .attr("x", "-20%")
        .attr("y", "-20%")
        .attr("width", "140%")
        .attr("height", "140%")
        .attr("color-interpolation-filters", "sRGB");
    if let Some(base) = crate::materials::texture_filter(instruction.weight, context.canvas) {
        for child in base.children() {
            if let Node::Element(element) = child
                && matches!(element.name(), "feTurbulence" | "feDisplacementMap")
            {
                filter.push(element.clone());
            }
        }
    }
    filter.push(Element::new("feGaussianBlur").attr(
        "stdDeviation",
        format_number(sweep_bleed(instruction.weight) * context.canvas.unit() / 1000.0),
    ));
    filter
}

fn surface_color(instruction: &Instruction, context: MarkContext<'_>) -> String {
    resolve_color(
        instruction.color,
        instruction.color_hint.as_deref(),
        context.color_map,
        context.work_assignment,
    )
}

/// A texture the DDL can write (刷き・刷毛目・粒・点描・平行線・交差線・アクアチント).
/// Saved wash, bleed and paper grain keep their own path under a fill.
pub(crate) fn is_named_texture(texture: SurfaceTexture) -> bool {
    matches!(
        texture,
        SurfaceTexture::Sweep
            | SurfaceTexture::Brushmarks
            | SurfaceTexture::Grain
            | SurfaceTexture::Stipple
            | SurfaceTexture::Hatch
            | SurfaceTexture::Crosshatch
            | SurfaceTexture::Aquatint
    )
}

/// A named texture over the tool's paint: a filled closed shape's texture
/// (下塗り, DDL 24; render engine 89).
fn underpainted(instruction: &Instruction) -> bool {
    instruction.filled
        && instruction
            .surface
            .as_ref()
            .is_some_and(|surface| is_named_texture(surface.texture))
}

/// The colour a texture is laid in. Over an underpainting it turns against
/// the fill, so that it shows on it (render engine 89): 45% toward white over
/// a colour of relative luminance under 0.45, ×0.62 darker over a lighter one.
fn texture_color(instruction: &Instruction, context: MarkContext<'_>) -> String {
    let color = surface_color(instruction, context);
    if instruction.weight == Weight::TechnicalPen || !underpainted(instruction) {
        return color;
    }
    match relative_luminance(&color) {
        Some(luminance) if luminance < 0.45 => toward_white(&color, 0.45),
        Some(_) => crate::accepted_fills::darker(&color, 0.62),
        None => color,
    }
}

/// A texture over an underpainting is laid twice as strong (render engine 89).
fn underpaint_boost(instruction: &Instruction) -> f64 {
    if underpainted(instruction) { 2.0 } else { 1.0 }
}

fn hex_rgb(color: &str) -> Option<[u8; 3]> {
    let hex = color.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let channel = |index: usize| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).ok();
    Some([channel(0)?, channel(1)?, channel(2)?])
}

fn relative_luminance(color: &str) -> Option<f64> {
    let linear = |channel: u8| {
        let value = f64::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).dpowf(2.4)
        }
    };
    let [r, g, b] = hex_rgb(color)?;
    Some(0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b))
}

fn toward_white(color: &str, share: f64) -> String {
    let Some(channels) = hex_rgb(color) else {
        return color.to_owned();
    };
    let lift = |channel: u8| {
        (f64::from(channel) + (255.0 - f64::from(channel)) * share)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        lift(channels[0]),
        lift(channels[1]),
        lift(channels[2])
    )
}

/// How many texture units the density lays against the default density's
/// (render engine 89): 1 at 0.35, 4 at 0.85 (密な) and 0.25 at 0.05 (疎な),
/// exponential between.
fn texture_count_ratio(density: f64) -> f64 {
    let delta = density - SURFACE_DEFAULT_DENSITY;
    if delta >= 0.0 {
        4_f64.dpowf(delta / 0.5)
    } else {
        4_f64.dpowf(delta / 0.30)
    }
}

/// One texture unit's size against the default scale's (render engine 89): 1
/// at 0.35, 0.5 at 0.05 (細かい) and 2 at 0.90 (粗い), exponential between. The
/// units cover the same area, so their count goes by the inverse square.
fn texture_size_factor(scale: f64) -> f64 {
    let delta = scale - SURFACE_DEFAULT_SCALE;
    if delta >= 0.0 {
        2_f64.dpowf(delta / 0.55)
    } else {
        2_f64.dpowf(delta / 0.30)
    }
}

fn dab(
    instruction: &Instruction,
    context: MarkContext<'_>,
    point: Point,
    spec: DabSpec<'_>,
) -> Element {
    if !uses_hand_stroke(instruction.weight) {
        return Element::new("circle")
            .attr("cx", format_number(point.x))
            .attr("cy", format_number(point.y))
            .attr("r", format_number(spec.radius))
            .attr("fill", spec.color)
            .attr("fill-opacity", format_number(spec.opacity))
            .attr("stroke", "none")
            .attr("class", spec.class_name);
    }
    let angle = hash01(spec.index, spec.seed, "surface-dab-angle") * std::f64::consts::PI;
    let length = spec.radius * (1.9 + hash01(spec.index, spec.seed, "surface-dab-length") * 1.6);
    let axis = Point::new(angle.dcos() * length / 2.0, angle.dsin() * length / 2.0);
    let centerline = (0..SURFACE_DAB_SAMPLES)
        .map(|sample| {
            let t = sample as f64 / (SURFACE_DAB_SAMPLES - 1) as f64;
            Point::new(
                point.x - axis.x + 2.0 * axis.x * t,
                point.y - axis.y + 2.0 * axis.y * t,
            )
        })
        .collect::<Vec<_>>();
    stroke_element(
        instruction,
        context,
        &centerline,
        mark_width(instruction, context.canvas).max(spec.radius * 1.3),
        spec.color,
        spec.opacity,
        salted_seed(spec.seed, "surface-stroke", spec.index),
        false,
        spec.class_name,
        spec.use_filters,
    )
}

#[allow(clippy::too_many_arguments)]
fn stroke_element(
    instruction: &Instruction,
    context: MarkContext<'_>,
    centerline: &[Point],
    width: f64,
    color: &str,
    opacity: f64,
    seed: Seed,
    closed: bool,
    class_name: &str,
    use_filters: bool,
) -> Element {
    let stroke = synthesize_contour(ContourStrokeRequest {
        centerline,
        base_width: width,
        weight: instruction.weight,
        seed,
        closed,
        anchors: &BTreeSet::new(),
        grid_step: grid_step(instruction.weight, context.canvas),
        wild: context.wild,
        support: context.support,
        terminal: StrokeTerminal::Taper,
    });
    with_texture_filter(
        Element::new("path")
            .attr("d", contour_stroke_path(&stroke))
            .attr("fill", color)
            .attr("fill-opacity", format_number(opacity))
            .attr("fill-rule", if closed { "evenodd" } else { "nonzero" })
            .attr("stroke", "none")
            .attr("class", class_name),
        instruction.weight,
        use_filters,
    )
}

#[allow(clippy::too_many_arguments)]
fn sweep(
    instruction: &Instruction,
    context: MarkContext<'_>,
    start: Point,
    end: Point,
    width: f64,
    color: &str,
    opacity: f64,
    seed: Seed,
    index: i64,
    class_name: &str,
) -> Option<Element> {
    let length = (end.x - start.x).dhypot(end.y - start.y);
    if length <= 0.0 {
        return None;
    }
    if !uses_hand_stroke(instruction.weight) {
        return Some(
            Element::new("line")
                .attr("x1", format_number(start.x))
                .attr("y1", format_number(start.y))
                .attr("x2", format_number(end.x))
                .attr("y2", format_number(end.y))
                .attr("stroke", color)
                .attr("stroke-width", format_number(width))
                .attr("stroke-opacity", format_number(opacity))
                .attr(
                    "stroke-linecap",
                    if instruction.weight == Weight::TechnicalPen {
                        "butt"
                    } else {
                        "round"
                    },
                )
                .attr("class", class_name),
        );
    }
    let count = stroke_sample_count(length, context.canvas).max(2);
    let centerline = (0..count)
        .map(|sample| {
            let t = sample as f64 / (count - 1) as f64;
            Point::new(
                start.x + (end.x - start.x) * t,
                start.y + (end.y - start.y) * t,
            )
        })
        .collect::<Vec<_>>();
    if lays_flat_face(instruction) {
        // The flat brush passes straight across: its tip stays square to the pass.
        let stroke_seed = salted_seed(seed, "surface-stroke", index);
        let stroke = synthesize_contour(ContourStrokeRequest {
            centerline: &centerline,
            base_width: width,
            weight: instruction.weight,
            seed: stroke_seed,
            closed: false,
            anchors: &BTreeSet::new(),
            grid_step: grid_step(instruction.weight, context.canvas),
            wild: context.wild,
            support: context.support,
            terminal: StrokeTerminal::Taper,
        });
        let points = stroke
            .samples
            .iter()
            .map(|sample| sample.point)
            .collect::<Vec<_>>();
        let energies = stroke
            .samples
            .iter()
            .map(|sample| sample.energy)
            .collect::<Vec<_>>();
        if let Some(band) = flat_band(FlatBandRequest {
            centerline: &points,
            energies: &energies,
            hold: FlatHold::Fixed,
            base_width: width,
            weight: instruction.weight,
            seed: stroke_seed,
            support: context.support,
            scale: context.canvas.unit() / 1000.0,
            brush_size: sweep_band_width(instruction, context.canvas),
            fine_streaks: false,
        }) {
            return Some(with_texture_filter(
                flat_band_element(&band, color, &format!("{class_name} flat-brush-v1"))
                    .attr("opacity", format_number(opacity)),
                instruction.weight,
                context.use_filters,
            ));
        }
    }
    Some(stroke_element(
        instruction,
        context,
        &centerline,
        width,
        color,
        opacity,
        salted_seed(seed, "surface-stroke", index),
        false,
        class_name,
        context.use_filters,
    ))
}

/// One band of a pass of 刷き, opaque and without a filter of its own, as its
/// body and its streaks: the pass carries the opacity and the filter (render
/// engine 90).
#[allow(clippy::too_many_arguments)]
fn sweep_parts(
    instruction: &Instruction,
    context: MarkContext<'_>,
    start: Point,
    end: Point,
    width: f64,
    color: &str,
    seed: Seed,
    index: i64,
    class_name: &str,
) -> Option<(Vec<Node>, Vec<Node>)> {
    let length = (end.x - start.x).dhypot(end.y - start.y);
    if length <= 0.0 {
        return None;
    }
    if !uses_hand_stroke(instruction.weight) {
        let line = Element::new("line")
            .attr("x1", format_number(start.x))
            .attr("y1", format_number(start.y))
            .attr("x2", format_number(end.x))
            .attr("y2", format_number(end.y))
            .attr("stroke", color)
            .attr("stroke-width", format_number(width))
            .attr("stroke-linecap", "round")
            .attr("class", class_name);
        return Some((vec![line.into()], Vec::new()));
    }
    let count = stroke_sample_count(length, context.canvas).max(2);
    let centerline = (0..count)
        .map(|sample| {
            let t = sample as f64 / (count - 1) as f64;
            Point::new(
                start.x + (end.x - start.x) * t,
                start.y + (end.y - start.y) * t,
            )
        })
        .collect::<Vec<_>>();
    if lays_flat_face(instruction) {
        // The flat brush passes straight across: its tip stays square to the pass.
        let stroke_seed = salted_seed(seed, "surface-stroke", index);
        let stroke = synthesize_contour(ContourStrokeRequest {
            centerline: &centerline,
            base_width: width,
            weight: instruction.weight,
            seed: stroke_seed,
            closed: false,
            anchors: &BTreeSet::new(),
            grid_step: grid_step(instruction.weight, context.canvas),
            wild: context.wild,
            support: context.support,
            terminal: StrokeTerminal::Taper,
        });
        let points = stroke
            .samples
            .iter()
            .map(|sample| sample.point)
            .collect::<Vec<_>>();
        let energies = stroke
            .samples
            .iter()
            .map(|sample| sample.energy)
            .collect::<Vec<_>>();
        if let Some(band) = flat_band(FlatBandRequest {
            centerline: &points,
            energies: &energies,
            hold: FlatHold::Fixed,
            base_width: width,
            weight: instruction.weight,
            seed: stroke_seed,
            support: context.support,
            scale: context.canvas.unit() / 1000.0,
            brush_size: sweep_band_width(instruction, context.canvas),
            fine_streaks: false,
        }) {
            let element = flat_band_element(&band, color, &format!("{class_name} flat-brush-v1"));
            let mut children = element.children().to_vec();
            if children.is_empty() {
                return None;
            }
            let body = children.remove(0);
            return Some((vec![body], children));
        }
    }
    let body = stroke_element(
        instruction,
        context,
        &centerline,
        width,
        color,
        1.0,
        salted_seed(seed, "surface-stroke", index),
        false,
        class_name,
        false,
    );
    Some((vec![body.into()], Vec::new()))
}

/// The faces drawn from noise (render engine 104). Prints and drawings were
/// measured at a sheet 30 cm across the canvas's short side (2026-11-17, the
/// Met's open-access mezzotints and chalk drawings): their texture is 0.1 to
/// 0.3 mm fine, far below a point per element, so the faces are laid by an SVG
/// noise filter, cut to a cover, inside the contour. 点描 lays its own dots
/// (directly or in tiles): at the noise's period it could not be told from the
/// mezzotint (the author's sheet 08, 2026-11-17).
#[derive(Clone, Copy)]
enum NoiseKind {
    /// 粒: the tool's strokes caught by the paper's tooth, along one direction.
    Grain,
    /// The fine rocked ground of a mezzotint (the face 「アクアチント」 draws).
    Rocker,
}

/// Millimetres per canvas unit at a 30 cm short side.
fn mm(context: MarkContext<'_>) -> f64 {
    context.canvas.unit() / 300.0
}

/// The standard normal quantile at `1 - cover`, read off a table: the noise is
/// near-normal around 0.5 (measured in resvg, 2026-11-17).
fn cover_quantile(cover: f64) -> f64 {
    const TABLE: [(f64, f64); 13] = [
        (0.05, 1.645),
        (0.10, 1.2816),
        (0.15, 1.0364),
        (0.20, 0.8416),
        (0.25, 0.6745),
        (0.30, 0.5244),
        (0.35, 0.3853),
        (0.40, 0.2533),
        (0.45, 0.1257),
        (0.50, 0.0),
        (0.55, -0.1257),
        (0.60, -0.2533),
        (0.70, -0.5244),
    ];
    let cover = cover.clamp(TABLE[0].0, TABLE[TABLE.len() - 1].0);
    for pair in TABLE.windows(2) {
        let ((c0, z0), (c1, z1)) = (pair[0], pair[1]);
        if cover <= c1 {
            return z0 + (z1 - z0) * (cover - c0) / (c1 - c0);
        }
    }
    TABLE[TABLE.len() - 1].1
}

struct NoiseSpec {
    /// Periods along the face's x and y, in mm.
    period: (f64, f64),
    octaves: u32,
    /// The paper's tooth mixed in (period in mm), for 粒.
    tooth: Option<f64>,
    cover: f64,
    /// The width of the cut in noise value: small is a crisp edge.
    edge: f64,
    /// A blur before the cut (mm), rounding the noise's peaks into round dots.
    smooth: f64,
}

fn noise_spec(kind: NoiseKind, scale: f64, density: f64) -> NoiseSpec {
    let size = texture_size_factor(scale.max(0.04));
    let packing = texture_count_ratio(density.max(0.02)).dpowf(0.5);
    match kind {
        // A soft grey deposit along the strokes, broken by the paper's tooth.
        NoiseKind::Grain => NoiseSpec {
            period: (0.35 * size, 1.5 * size),
            octaves: 2,
            tooth: Some(0.4 * size),
            cover: (0.35 * packing).clamp(0.08, 0.7),
            edge: 0.25,
            smooth: 0.0,
        },
        // The ink the tone keeps: the rest is paper showing as light specks.
        NoiseKind::Rocker => NoiseSpec {
            period: (0.45 * size, 0.6 * size),
            octaves: 3,
            tooth: None,
            cover: (0.92 * packing.dpowf(0.1)).clamp(0.75, 0.97),
            edge: 0.2,
            smooth: 0.0,
        },
    }
}

/// The noise a named texture's face is cut with, as numbers: a profile without
/// filters lays the face as a flat tone of its cover, which does not tell how
/// strong the paint is where it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceNoise {
    /// The share of the face the paint keeps, which the flat tone carries.
    pub cover: f64,
    /// The spread of the noise about one half.
    pub spread: f64,
    /// The linear cut: `slope * noise + intercept`, within 0 and 1.
    pub slope: f64,
    pub intercept: f64,
}

/// The noise a surface's face is cut with, if its texture is one.
#[must_use]
pub fn surface_noise(surface: &inku_score::SurfaceSpec) -> Option<SurfaceNoise> {
    let kind = match surface.texture {
        SurfaceTexture::Grain => NoiseKind::Grain,
        SurfaceTexture::Aquatint => NoiseKind::Rocker,
        _ => return None,
    };
    Some(noise_cut(&noise_spec(kind, surface.scale, surface.density)))
}

/// Keep the editable face's estimated distribution and the display filter
/// on the same linear cut, before rounding its coefficients for SVG.
fn noise_cut(spec: &NoiseSpec) -> SurfaceNoise {
    let spread = if spec.tooth.is_some() { 0.083 } else { 0.118 };
    let cut = 0.5 + spread * cover_quantile(spec.cover);
    let slope = 1.0 / spec.edge;
    SurfaceNoise {
        cover: spec.cover,
        spread,
        slope,
        intercept: -slope * (cut - spec.edge / 2.0),
    }
}

/// The filter that keeps the face's colour only where the noise rises above
/// the cut. Its id names its content, so the faces of one instruction share it.
fn noise_filter(spec: &NoiseSpec, context: MarkContext<'_>, seed: i64) -> Element {
    let unit = mm(context);
    let noise = noise_cut(spec);
    // A renderer computes the noise at the canvas's own unit (0.33 mm at a 30 cm
    // sheet), so a finer period draws no texture at all: the fine words keep
    // the finest the canvas shows.
    let period = |mm_long: f64| mm_long.max(NOISE_PERIOD_MIN_MM) * unit;
    let frequency = format!(
        "{} {}",
        format_number(1.0 / period(spec.period.0)),
        format_number(1.0 / period(spec.period.1))
    );
    let payload = format!(
        "{frequency}|{}|{:?}|{:.4}|{:.4}|{:.4}|{seed}",
        spec.octaves, spec.tooth, spec.cover, spec.edge, spec.smooth
    );
    let digest = Sha256::digest(payload.as_bytes());
    let id = format!(
        "surface_noise_{}",
        digest[..6]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    let mut filter = Element::new("filter")
        .attr("id", id)
        .attr("x", "-5%")
        .attr("y", "-5%")
        .attr("width", "110%")
        .attr("height", "110%")
        .attr("color-interpolation-filters", "sRGB");
    filter.push(
        Element::new("feTurbulence")
            .attr("type", "fractalNoise")
            .attr("baseFrequency", frequency)
            .attr("numOctaves", spec.octaves.to_string())
            .attr("seed", seed.to_string())
            .attr("result", "noise"),
    );
    if let Some(tooth) = spec.tooth {
        filter.push(
            Element::new("feTurbulence")
                .attr("type", "fractalNoise")
                .attr("baseFrequency", format_number(1.0 / (tooth * unit)))
                .attr("numOctaves", "1")
                .attr("seed", (seed + 1).to_string())
                .attr("result", "tooth"),
        );
        filter.push(
            Element::new("feComposite")
                .attr("in", "noise")
                .attr("in2", "tooth")
                .attr("operator", "arithmetic")
                .attr("k1", "0")
                .attr("k2", "0.6")
                .attr("k3", "0.4")
                .attr("k4", "0")
                .attr("result", "noise"),
        );
    }
    if spec.smooth > 0.0 {
        filter.push(
            Element::new("feGaussianBlur")
                .attr("in", "noise")
                .attr("stdDeviation", format_number(spec.smooth * unit))
                .attr("result", "noise"),
        );
    }
    filter.push(
        Element::new("feColorMatrix")
            .attr("in", "noise")
            .attr("type", "matrix")
            .attr("values", "0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0 0 0")
            .attr("result", "level"),
    );
    let mut transfer = Element::new("feComponentTransfer")
        .attr("in", "level")
        .attr("result", "cut");
    transfer.push(
        Element::new("feFuncA")
            .attr("type", "linear")
            .attr("slope", format_number(noise.slope))
            .attr("intercept", format_number(noise.intercept)),
    );
    filter.push(transfer);
    filter.push(
        Element::new("feComposite")
            .attr("in", "SourceGraphic")
            .attr("in2", "cut")
            .attr("operator", "in"),
    );
    filter
}

/// 点描's dots (render engine 104, remade after the author's sheet 08,
/// 2026-11-17): round dots of one size, each one countable, 0.8 mm across at a
/// 30 cm sheet (×0.5 fine, ×2 coarse). A stipple engraving builds its tone by
/// how many dots it lays, so the face is not even: the light comes from the
/// upper left, as on the mezzotint, and the dots lie sparse there and close
/// toward the lower right.
const STIPPLE_DOT_RADIUS_MM: f64 = 0.4;
/// The face's mean cover at the default density (packing moves it by its
/// square root, as on the noise faces).
const STIPPLE_COVER: f64 = 0.22;
/// The cover at a position `t` (0 upper left, 1 lower right) is the mean times
/// `STIPPLE_TONE_LIGHT + STIPPLE_TONE_SPAN * t`, whose mean over `t` is one.
const STIPPLE_TONE_LIGHT: f64 = 0.35;
const STIPPLE_TONE_SPAN: f64 = 1.3;
/// The dots sit on a grid shaken by this share of a cell, so they neither
/// clump nor read as a grid.
const STIPPLE_JITTER: f64 = 0.7;
/// A face laying its own dots (Compat, and a face under a quarter of the tile)
/// lays at most this many; a larger face draws larger dots at the same cover.
/// A dot is a tenth-long move with a round cap, about 11 bytes. 12,000 made
/// a large face's dots visibly coarser (the author's sheet 10, 2026-11-17).
const STIPPLE_DOT_LIMIT: f64 = 24_000.0;

/// The side of 点描's tile, in mm at a 30 cm sheet, at the default size: the
/// tile scales with the dots, so it holds about the same count (about 2,600
/// at the default density).
const STIPPLE_TILE_MM: f64 = 60.0;
/// The tone's steps: the tile's dots are ranked and split into this many
/// layers, each laid from where its dots begin to show.
const STIPPLE_LAYERS: usize = 8;

/// The dots of one 点描 tile as stroked moves in tenths of a unit, starting at
/// the tile's corner. A dot near an edge is written again past the opposite
/// edge, so the tiles meet without a seam.
fn stipple_tile_path(dots: &[Point], side: f64, radius: f64) -> String {
    let mut d = String::new();
    let mut last: Option<(i64, i64)> = None;
    for dot in dots {
        for oy in [-side, 0.0, side] {
            for ox in [-side, 0.0, side] {
                let (x, y) = (dot.x + ox, dot.y + oy);
                if x < -radius || y < -radius || x > side + radius || y > side + radius {
                    continue;
                }
                let x = (x * 10.0).round() as i64;
                let y = (y * 10.0).round() as i64;
                let (dx, dy) = match last {
                    None => {
                        d.push('M');
                        (x, y)
                    }
                    Some((last_x, last_y)) => {
                        d.push('m');
                        (x - last_x, y - last_y)
                    }
                };
                write_tenths(&mut d, dx);
                d.push(' ');
                write_tenths(&mut d, dy);
                d.push_str("h.1");
                last = Some((x + 1, y));
            }
        }
    }
    d
}

/// The part of `contour` on the lower-right side of the line where the tone
/// position (0 upper left, 1 lower right, across the bounds) reaches `start`.
fn tone_part(contour: &[Point], bounds: (f64, f64, f64, f64), start: f64) -> Vec<Point> {
    let (min_x, min_y, width, height) = bounds;
    let side = |p: Point| ((p.x - min_x) / width + (p.y - min_y) / height) / 2.0 - start;
    let mut part = Vec::new();
    for (index, &point) in contour.iter().enumerate() {
        let next = contour[(index + 1) % contour.len()];
        let (a, b) = (side(point), side(next));
        if a >= 0.0 {
            part.push(point);
        }
        if (a >= 0.0) != (b >= 0.0) {
            let share = a / (a - b);
            part.push(Point::new(
                point.x + (next.x - point.x) * share,
                point.y + (next.y - point.y) * share,
            ));
        }
    }
    part
}

/// 点描 on Display and Editable (render engine 104, for the size, 2026-11-17):
/// the dots of sheet 09 laid from one tile that every face of the same colour,
/// fineness and density shares, from the canvas's origin. The tile's dots are
/// ranked into `STIPPLE_LAYERS` patterns; a layer is laid over the part of the
/// face past the tone position its dots begin at, so the tone steps where the
/// direct dots slope. A face smaller than the tile returns `None` and lays
/// its own dots ([`stipple_face`]), which are then fewer.
fn stipple_tiled_faces(
    instruction: &Instruction,
    context: MarkContext<'_>,
    contour: &[Point],
    color: &str,
    opacity: f64,
) -> Option<(Vec<Element>, Vec<Element>)> {
    let Some(surface) = instruction.surface.as_ref() else {
        return Some((Vec::new(), Vec::new()));
    };
    let size = texture_size_factor(surface.scale.max(0.04));
    let packing = texture_count_ratio(surface.density.max(0.02)).dpowf(0.5);
    let mean = (STIPPLE_COVER * packing).clamp(0.05, 0.5);
    let peak = mean * (STIPPLE_TONE_LIGHT + STIPPLE_TONE_SPAN);
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for point in contour {
        min_x = min_x.min(point.x);
        min_y = min_y.min(point.y);
        max_x = max_x.max(point.x);
        max_y = max_y.max(point.y);
    }
    let (width, height) = (max_x - min_x, max_y - min_y);
    if !(width > 0.0 && height > 0.0) {
        return Some((Vec::new(), Vec::new()));
    }
    let radius = STIPPLE_DOT_RADIUS_MM * size * mm(context);
    let side = STIPPLE_TILE_MM * size * mm(context);
    let cells = ((side / (radius * (std::f64::consts::PI / peak).sqrt())).round() as i64).max(1);
    let cell = side / cells as f64;
    // A face that would lay fewer than a quarter of the tile's dots lays them
    // itself. A larger one shares the tile: the other faces of the work in its
    // colour (an arrangement's copies reach here as faces of their own) pay
    // nothing more for it.
    let direct = width * height * mean / (std::f64::consts::PI * radius * radius);
    if direct < (cells * cells) as f64 / 4.0 {
        return None;
    }
    let digest = Sha256::digest(
        format!(
            "surface-stipple-tile:{:.6}:{:.6}:{}",
            size,
            packing,
            seed_debug_text(context.render_seed)
        )
        .as_bytes(),
    );
    let seed = Seed::from(i64::from_le_bytes(
        digest[..8].try_into().expect("eight bytes"),
    ));
    let mut layers = vec![Vec::new(); STIPPLE_LAYERS];
    for row in 0..cells {
        for column in 0..cells {
            let index = row * cells + column;
            let rank = hash01(index, seed, "stipple-keep");
            let layer = ((rank * STIPPLE_LAYERS as f64) as usize).min(STIPPLE_LAYERS - 1);
            layers[layer].push(Point::new(
                cell * (column as f64
                    + 0.5
                    + STIPPLE_JITTER * (hash01(index, seed, "stipple-x") - 0.5)),
                cell * (row as f64
                    + 0.5
                    + STIPPLE_JITTER * (hash01(index, seed, "stipple-y") - 0.5)),
            ));
        }
    }
    let (mut layer_faces, mut tiles) = (Vec::new(), Vec::new());
    let bounds = [
        Point::new(min_x, min_y),
        Point::new(max_x, min_y),
        Point::new(max_x, max_y),
        Point::new(min_x, max_y),
    ];
    for (layer, dots) in layers.iter().enumerate() {
        // A dot of rank r shows where the cover's share of the peak passes r.
        let rank = (layer as f64 + 0.5) / STIPPLE_LAYERS as f64;
        let start = ((rank * (STIPPLE_TONE_LIGHT + STIPPLE_TONE_SPAN) - STIPPLE_TONE_LIGHT)
            / STIPPLE_TONE_SPAN)
            .max(0.0);
        if dots.is_empty() || start >= 1.0 {
            continue;
        }
        // The layer covers the bounds past its start; the clip keeps it inside
        // the contour.
        let part = tone_part(&bounds, (min_x, min_y, width, height), start);
        if part.len() < 3 {
            continue;
        }
        // The tile holds the dots and their colour only: a face's opacity (a
        // fade along an arrangement varies it per mark) stays on the face.
        let d = stipple_tile_path(dots, side, radius);
        let payload = format!(
            "{d}|{color}|{}|{}",
            format_number(2.0 * radius),
            format_number(side)
        );
        let id = format!(
            "surface_stipple_{}",
            Sha256::digest(payload.as_bytes())[..6]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        let mut tile = Element::new("pattern")
            .attr("id", &id)
            .attr("patternUnits", "userSpaceOnUse")
            .attr("x", "0")
            .attr("y", "0")
            .attr("width", format_number(side))
            .attr("height", format_number(side));
        tile.push(
            Element::new("path")
                .attr("d", d)
                .attr("fill", "none")
                .attr("stroke", color)
                .attr("stroke-width", format_number(2.0 * radius))
                .attr("stroke-linecap", "round"),
        );
        tiles.push(tile);
        layer_faces.push(
            Element::new("path")
                .attr("d", closed_path(&part))
                .attr("fill", format!("url(#{id})"))
                .attr("fill-opacity", format_number(opacity))
                .attr("stroke", "none")
                .attr("class", "surface-stipple-dots-v1"),
        );
    }
    if layer_faces.is_empty() {
        return Some((Vec::new(), tiles));
    }
    // The contour is written once, as the clip of the layers' plain parts.
    let outline = crate::edges::face_path(instruction, context, contour);
    let clip_id = format!(
        "surface_stipple_clip_{}",
        Sha256::digest(outline.as_bytes())[..6]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    );
    let mut clip = Element::new("clipPath").attr("id", &clip_id);
    clip.push(Element::new("path").attr("d", outline));
    tiles.push(clip);
    let mut group = Element::new("g").attr("clip-path", format!("url(#{clip_id})"));
    for face in layer_faces {
        group.push(face);
    }
    Some((vec![group], tiles))
}

/// One 点描 face: its dots as one stroked path in `color` at `opacity`, each a
/// round cap (Compat too, since it needs no filter). One stroke paints its
/// overlaps once, so two touching dots do not darken.
fn stipple_face(
    instruction: &Instruction,
    context: MarkContext<'_>,
    contour: &[Point],
    color: &str,
    opacity: f64,
    seed: Seed,
) -> Option<Element> {
    let surface = instruction.surface.as_ref()?;
    let size = texture_size_factor(surface.scale.max(0.04));
    let packing = texture_count_ratio(surface.density.max(0.02)).dpowf(0.5);
    let mean = (STIPPLE_COVER * packing).clamp(0.05, 0.5);
    let peak = mean * (STIPPLE_TONE_LIGHT + STIPPLE_TONE_SPAN);
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for point in contour {
        min_x = min_x.min(point.x);
        min_y = min_y.min(point.y);
        max_x = max_x.max(point.x);
        max_y = max_y.max(point.y);
    }
    let (width, height) = (max_x - min_x, max_y - min_y);
    if !(width > 0.0 && height > 0.0) {
        return None;
    }
    let mut radius = STIPPLE_DOT_RADIUS_MM * size * mm(context);
    let dots = width * height * mean / (std::f64::consts::PI * radius * radius);
    if dots > STIPPLE_DOT_LIMIT {
        radius *= (dots / STIPPLE_DOT_LIMIT).sqrt();
    }
    // A full cell holds one dot at the peak cover.
    let cell = radius * (std::f64::consts::PI / peak).sqrt();
    let columns = (width / cell).ceil() as i64 + 1;
    let rows = (height / cell).ceil() as i64 + 1;
    let mut d = String::new();
    let mut last: Option<(i64, i64)> = None;
    for row in 0..rows {
        for column in 0..columns {
            let index = row * columns + column;
            let point = Point::new(
                min_x
                    + cell
                        * (column as f64
                            + STIPPLE_JITTER * (hash01(index, seed, "stipple-x") - 0.5)),
                min_y
                    + cell
                        * (row as f64 + STIPPLE_JITTER * (hash01(index, seed, "stipple-y") - 0.5)),
            );
            if !crate::surface_geometry::contains(point, contour, instruction.is_outline_face()) {
                continue;
            }
            let t =
                (((point.x - min_x) / width + (point.y - min_y) / height) / 2.0).clamp(0.0, 1.0);
            let cover = mean * (STIPPLE_TONE_LIGHT + STIPPLE_TONE_SPAN * t);
            if hash01(index, seed, "stipple-keep") >= cover / peak {
                continue;
            }
            // In tenths of a unit (0.03 mm at a 30 cm sheet), each dot moved to
            // from the last one.
            let x = (point.x * 10.0).round() as i64;
            let y = (point.y * 10.0).round() as i64;
            let (dx, dy) = match last {
                None => {
                    d.push('M');
                    (x, y)
                }
                Some((last_x, last_y)) => {
                    d.push('m');
                    (x - last_x, y - last_y)
                }
            };
            write_tenths(&mut d, dx);
            d.push(' ');
            write_tenths(&mut d, dy);
            d.push_str("h.1");
            last = Some((x + 1, y));
        }
    }
    last?;
    Some(
        Element::new("path")
            .attr("d", d)
            .attr("fill", "none")
            .attr("stroke", color)
            .attr("stroke-opacity", format_number(opacity))
            .attr("stroke-width", format_number(2.0 * radius))
            .attr("stroke-linecap", "round")
            .attr("class", "surface-stipple-dots-v1"),
    )
}

/// A whole count of tenths as a short decimal (`-1.5`, `.7`, `12`).
fn write_tenths(output: &mut String, value: i64) {
    if value < 0 {
        output.push('-');
    }
    let magnitude = value.unsigned_abs();
    let (whole, tenth) = (magnitude / 10, magnitude % 10);
    if whole > 0 || tenth == 0 {
        output.push_str(&whole.to_string());
    }
    if tenth > 0 {
        output.push('.');
        output.push_str(&tenth.to_string());
    }
}

/// One noise face: the contour filled with `color` at `opacity`, kept where the
/// noise rises. 粒 turns its noise along the strokes' direction; the face
/// stays in place. Compat (no filter) lays the cover as a flat tone instead.
fn noise_face(
    instruction: &Instruction,
    context: MarkContext<'_>,
    contour: &[Point],
    kind: NoiseKind,
    color: &str,
    opacity: f64,
    class_name: &str,
) -> (Element, Option<Element>) {
    let surface = instruction
        .surface
        .as_ref()
        .expect("surface checked by caller");
    let spec = noise_spec(kind, surface.scale, surface.density);
    if context.profile == SvgProfile::Compat || !context.use_filters {
        return (
            Element::new("path")
                .attr("d", crate::edges::face_path(instruction, context, contour))
                .attr("fill", color)
                .attr("fill-opacity", format_number(opacity * spec.cover))
                .attr("stroke", "none")
                .attr("class", class_name),
            None,
        );
    }
    // The noise seeds from what every face of the instruction shares, so its
    // copies draw from one filter; each face's own seed is unchanged.
    let digest = Sha256::digest(
        format!(
            "surface-noise:{}:{:?}:{}:{}",
            context.instruction_index,
            instruction.weight,
            surface.texture.as_str(),
            seed_debug_text(context.render_seed)
        )
        .as_bytes(),
    );
    let seed = i64::from(u16::from_le_bytes([digest[0], digest[1]]));
    let filter = noise_filter(&spec, context, seed);
    let id = filter.attribute("id").expect("filter id").to_owned();
    let angle = match kind {
        NoiseKind::Grain => 20.0 + 50.0 * f64::from(digest[2]) / 255.0,
        // The tone's light comes from the upper left; turning the face would turn it.
        NoiseKind::Rocker => 0.0,
    };
    let center = points_center(contour);
    let (sin, cos) = ((-angle).to_radians().dsin(), (-angle).to_radians().dcos());
    let turned = contour
        .iter()
        .map(|point| {
            let (dx, dy) = (point.x - center.x, point.y - center.y);
            Point::new(
                center.x + dx * cos - dy * sin,
                center.y + dx * sin + dy * cos,
            )
        })
        .collect::<Vec<_>>();
    let face = Element::new("path")
        .attr(
            "d",
            crate::edges::path(&turned, crate::edges::curved(instruction, context, contour)),
        )
        .attr("fill", color)
        .attr("fill-opacity", format_number(opacity))
        .attr("stroke", "none")
        .attr("filter", format!("url(#{id})"))
        .attr("class", class_name);
    let mut group = Element::new("g").attr(
        "transform",
        format!(
            "rotate({} {} {})",
            format_number(angle),
            format_number(center.x),
            format_number(center.y)
        ),
    );
    group.push(face);
    (group, Some(filter))
}

/// Add a face's definitions to the document's, leaving out any whose id the
/// document already carries: the grain tiles of one instruction's faces are
/// one set, named by their content (render engine 104).
pub(crate) fn extend_definitions(target: &mut Vec<Element>, definitions: Vec<Element>) {
    for definition in definitions {
        let known = definition.attribute("id").is_some_and(|id| {
            target
                .iter()
                .any(|existing| existing.attribute("id") == Some(id))
        });
        if !known {
            target.push(definition);
        }
    }
}

/// A colored mezzotint holds one pigment, letting the paper show in the light.
fn aquatint_pigment(color: &str) -> String {
    let Some(rgb) = hex_rgb(color) else {
        return color.to_owned();
    };
    if rgb == [0, 0, 0] || rgb == [17, 17, 17] {
        return color.to_owned();
    }
    let [lightness, a, b] = inku_score::oklab_from_srgb(rgb.map(|v| f64::from(v) / 255.0));
    if lightness < AQUATINT_MIN_LIGHTNESS {
        let lifted =
            crate::materials::adjust_pigment(color, |_, c, h| (AQUATINT_LIFT_LIGHTNESS, c, h));
        let center = hex_rgb(&lifted).expect("pigment is hexadecimal");
        let chroma = a.dhypot(b);
        let mut best = None;
        for dr in -4_i16..=4 {
            for dg in -4_i16..=4 {
                for db in -4_i16..=4 {
                    let candidate: [u8; 3] = std::array::from_fn(|i| {
                        (i16::from(center[i]) + [dr, dg, db][i]).clamp(0, 255) as u8
                    });
                    let [l, ca, cb] =
                        inku_score::oklab_from_srgb(candidate.map(|v| f64::from(v) / 255.0));
                    let candidate_chroma = ca.dhypot(cb);
                    if l < AQUATINT_MIN_LIGHTNESS
                        || (chroma > 1e-5
                            && ca * a + cb * b
                                < candidate_chroma * chroma * 2_f64.to_radians().dcos())
                    {
                        continue;
                    }
                    let error = (l - AQUATINT_LIFT_LIGHTNESS).abs() + (ca - a).dhypot(cb - b);
                    if best.as_ref().is_none_or(|(old, _)| error < *old) {
                        best = Some((error, candidate));
                    }
                }
            }
        }
        let selected = best.map_or(center, |(_, rgb)| rgb);
        return format!("#{:02x}{:02x}{:02x}", selected[0], selected[1], selected[2]);
    }
    let fraction = AQUATINT_DARKEN_FRACTION.max(AQUATINT_MIN_LIGHTNESS / lightness - 1.0);
    crate::materials::layered_pigment(color, fraction, AQUATINT_DARKEN_LIMIT)
}

/// Lay a smooth light from the upper left, then faint ink-texture over it.
fn aquatint_surface(
    instruction: &Instruction,
    context: MarkContext<'_>,
    contour: &[Point],
    group: &mut Element,
    definitions: &mut Vec<Element>,
) {
    let surface = instruction
        .surface
        .as_ref()
        .expect("surface checked by caller");
    let pigment = aquatint_pigment(&texture_color(instruction, context));
    let id = format!(
        "surface_aquatint_{:03}_{:03}",
        context.instruction_index, context.mark_index
    );
    let radius =
        (AQUATINT_RADIUS_BASE - AQUATINT_RADIUS_DENSITY * surface.density).clamp(0.35, 0.94);
    let count = usize::from(surface.tone_steps.clamp(1, 16)) * AQUATINT_STOPS_PER_STEP;
    let strength = intensity_factor(instruction.surface_intensity);
    let mut gradient = Element::new("radialGradient")
        .attr("id", &id)
        .attr("cx", "25%")
        .attr("cy", "25%")
        .attr("r", format!("{}%", format_number(radius * 100.0)));
    for i in 0..=count {
        let t = i as f64 / count as f64;
        let smooth = t * t * (3.0 - 2.0 * t);
        let opacity = ((AQUATINT_LIGHT_OPACITY
            + (AQUATINT_DARK_OPACITY - AQUATINT_LIGHT_OPACITY) * smooth)
            * strength)
            .clamp(0.0, 1.0);
        gradient.push(
            Element::new("stop")
                .attr("offset", format_number(t))
                .attr("stop-color", &pigment)
                .attr("stop-opacity", format_number(opacity)),
        );
    }
    definitions.push(gradient);
    // The tone itself holds the rocked ground: where the burr held no ink the
    // paper shows through as fine light specks, so the deep tone sparkles and
    // the lights are grained (the measured mezzotints, 2026-11-17). No white is
    // laid; the specks are the paper.
    let (tone, filter) = noise_face(
        instruction,
        context,
        contour,
        NoiseKind::Rocker,
        &format!("url(#{id})"),
        1.0,
        "surface-aquatint-tone-v2",
    );
    definitions.extend(filter);
    group.push(tone);
}

fn line_angle(direction: SurfaceDirection) -> f64 {
    match direction {
        SurfaceDirection::Horizontal => 0.0,
        SurfaceDirection::Vertical => std::f64::consts::FRAC_PI_2,
        SurfaceDirection::DiagonalRising => -std::f64::consts::FRAC_PI_4,
        SurfaceDirection::DiagonalFalling | SurfaceDirection::None => std::f64::consts::FRAC_PI_4,
    }
}

fn render_vectors(
    group: &mut Element,
    instruction: &Instruction,
    geometry: MarkGeometry,
    context: MarkContext<'_>,
    contour: &[Point],
    seed: Seed,
) {
    let surface = instruction
        .surface
        .as_ref()
        .expect("surface checked by caller");
    let Some((x, y, width, height)) = shape_bbox(geometry, instruction, context) else {
        return;
    };
    let color = texture_color(instruction, context);
    let opacity = if instruction.weight == Weight::TechnicalPen
        && matches!(
            surface.texture,
            SurfaceTexture::Hatch | SurfaceTexture::Crosshatch
        ) {
        intensity_factor(instruction.surface_intensity).min(1.0)
    } else {
        (surface.opacity
            * intensity_factor(instruction.surface_intensity)
            * underpaint_boost(instruction))
        .min(0.75)
    };
    // A named texture's units follow their formulas at the default density
    // and scale, and its own density multiplies them and its scale sizes one
    // at the same cover (render engine 89). Saved wash and paper grain, which
    // no DDL word writes, read their own fields in the formulas, as they did.
    let (density, scale, count_ratio, size) = if is_named_texture(surface.texture) {
        (
            SURFACE_DEFAULT_DENSITY,
            SURFACE_DEFAULT_SCALE,
            texture_count_ratio(surface.density.max(0.02)),
            texture_size_factor(surface.scale.max(0.04)),
        )
    } else {
        (surface.density.max(0.02), surface.scale.max(0.04), 1.0, 1.0)
    };
    let cover = 1.0 / (size * size);
    let area_factor = ((width * height) / (context.canvas.unit().powi(2) * 0.18))
        .clamp(0.2, SURFACE_AREA_FACTOR_MAX);
    match surface.texture {
        SurfaceTexture::PaperGrain => {
            let count = ((SURFACE_MARK_MAX as f64 * cover * count_ratio) as usize)
                .min(((22.0 + density * 120.0) * area_factor * cover * count_ratio) as usize);
            let radius = (context.canvas.unit() * (0.002 + scale * 0.004)).max(0.45) * size;
            for (index, point) in scatter(instruction.is_outline_face(), contour, count, seed)
                .into_iter()
                .enumerate()
            {
                // A dab is at most 1.65 `radius` round, and its stroke runs at
                // most 1.75 of that from its point.
                if !reaches_canvas(instruction, context, point, point, radius * 3.0) {
                    continue;
                }
                group.push(dab(
                    instruction,
                    context,
                    point,
                    DabSpec {
                        radius: radius * (0.55 + hash01(index as i64, seed, "surface-r") * 1.1),
                        color: &color,
                        opacity: opacity * (0.45 + hash01(index as i64, seed, "surface-o") * 0.55),
                        seed,
                        index: index as i64,
                        class_name: "surface-stroke-v1",
                        use_filters: context.use_filters,
                    },
                ));
            }
        }
        SurfaceTexture::Wash | SurfaceTexture::Sweep | SurfaceTexture::Brushmarks => {
            let (sweep_opacity, class_name) = match surface.texture {
                SurfaceTexture::Wash => {
                    (SURFACE_WASH_OPACITY, "surface-stroke-v1 surface-wash-sweep")
                }
                SurfaceTexture::Brushmarks => (
                    SURFACE_SWEEP_OPACITY,
                    "surface-stroke-v1 surface-brushmarks",
                ),
                _ => (SURFACE_SWEEP_OPACITY, "surface-stroke-v1 surface-sweep"),
            };
            // The bands lie closer as the density rises (never under 6 px) and
            // wider apart as the scale does, but a band stays one unit wide
            // however close the density lays them (render engine 89).
            let band_spacing = (context.canvas.unit() * (0.052 - density * 0.024)).max(10.0) * size;
            let spacing = (band_spacing / count_ratio).max(6.0);
            let base_angle = crate::brush_dir::angle(instruction, context, contour, seed)
                .unwrap_or_else(|| hash01(0, seed, "fill-angle") * std::f64::consts::PI);
            // The bands of one pass of 刷き are laid wet into each other: opaque
            // inside the pass, with the opacity and the filter once on it
            // (render engine 90). A saved wash keeps a band per sweep, and so
            // does 刷毛目, whose overlapping bands build up (render engine 91).
            let merge = surface.texture == SurfaceTexture::Sweep;
            let mut stroke_index = 0_i64;
            for layer in 0..SURFACE_WASH_LAYERS {
                let layer_seed = seed + layer as i128 * 7919;
                let angle = base_angle
                    + (hash01(layer as i64, seed, "wash-angle") - 0.5) * 16_f64.to_radians();
                let mut bodies = Vec::new();
                let mut streaks = Vec::new();
                for (_, start, end) in scanline_segments(
                    instruction.is_outline_face(),
                    contour,
                    angle,
                    spacing,
                    layer_seed,
                ) {
                    let sweep_width = mark_width(instruction, context.canvas).max(
                        band_spacing
                            * (SURFACE_WASH_WIDTH_BASE
                                + hash01(stroke_index, seed, "wash-width")
                                    * SURFACE_WASH_WIDTH_SPAN),
                    );
                    if reaches_canvas(instruction, context, start, end, sweep_width) {
                        if merge {
                            if let Some((body, streak)) = sweep_parts(
                                instruction,
                                context,
                                start,
                                end,
                                sweep_width,
                                &color,
                                seed,
                                stroke_index,
                                class_name,
                            ) {
                                bodies.extend(body);
                                streaks.extend(streak);
                            }
                        } else if let Some(element) = sweep(
                            instruction,
                            context,
                            start,
                            end,
                            sweep_width,
                            &color,
                            opacity * sweep_opacity,
                            seed,
                            stroke_index,
                            class_name,
                        ) {
                            group.push(element);
                        }
                    }
                    stroke_index += 1;
                }
                if merge && !bodies.is_empty() {
                    let mut pass = Element::new("g")
                        .attr("class", "surface-sweep-pass-v1")
                        .attr(
                            "opacity",
                            format_number(
                                (opacity * sweep_opacity * SURFACE_SWEEP_PASS_FACTOR).min(1.0),
                            ),
                        );
                    // A mechanical pen lays its passes as lines, which Skia gives no
                    // bounds for a filter; they stay unfiltered, as its sweeps were.
                    if context.use_filters && uses_hand_stroke(instruction.weight) {
                        pass.set_attr(
                            "filter",
                            format!("url(#{})", sweep_bleed_filter_id(context)),
                        );
                    }
                    bodies.extend(streaks);
                    group.push(pass.with_children(bodies));
                }
            }
        }
        SurfaceTexture::Hatch | SurfaceTexture::Crosshatch => {
            let base_angle = line_angle(surface.direction);
            // The lines lie closer as the density rises, and grow thicker and
            // wider apart as the scale does, never closer than 2.2 line widths
            // (render engine 89).
            let line_width = ((context.canvas.unit() * 0.0016).max(0.45) * size).max(0.45);
            let spacing = ((context.canvas.unit() * (0.010 + (1.0 - density) * 0.025)).max(5.0)
                * size
                / count_ratio)
                .max(line_width * 2.2);
            let center = Point::new(x + width / 2.0, y + height / 2.0);
            let count = ((width.dhypot(height) * 1.3 / spacing) as i64)
                .clamp(3, (80.0 * (count_ratio / size).max(1.0)) as i64);
            let mut angles = vec![base_angle];
            if surface.texture == SurfaceTexture::Crosshatch {
                let turn = if instruction.weight == Weight::TechnicalPen {
                    75.0
                } else {
                    60.0 + hash01(8, seed, "cross-angle") * 30.0
                };
                angles.push(base_angle + turn.to_radians());
            }
            for (layer, angle) in angles.into_iter().enumerate() {
                let direction = Point::new(angle.dcos(), angle.dsin());
                let normal = Point::new(-direction.y, direction.x);
                for row in -count / 2..=count / 2 {
                    let progress = (row as f64 + count as f64 / 2.0) / count.max(1) as f64;
                    let gradient = match surface.spacing_gradient {
                        SurfaceSpacingGradient::CoarseToDense => 1.35 - progress * 0.7,
                        SurfaceSpacingGradient::DenseToCoarse => 0.65 + progress * 0.7,
                        SurfaceSpacingGradient::None => 1.0,
                    };
                    let offset = row as f64 * spacing * gradient
                        + if instruction.weight == Weight::TechnicalPen {
                            0.0
                        } else {
                            hash_to_unit(row + layer as i64 * 401 + 500, seed) * spacing * 0.12
                        };
                    let row_point =
                        Point::new(center.x + normal.x * offset, center.y + normal.y * offset);
                    let stroke_index = row + layer as i64 * 4096;
                    for (span_index, (start_t, end_t)) in
                        line_spans(instruction.is_outline_face(), contour, row_point, direction)
                            .into_iter()
                            .enumerate()
                    {
                        let start = Point::new(
                            row_point.x + direction.x * start_t,
                            row_point.y + direction.y * start_t,
                        );
                        let end = Point::new(
                            row_point.x + direction.x * end_t,
                            row_point.y + direction.y * end_t,
                        );
                        if reaches_canvas(instruction, context, start, end, line_width)
                            && let Some(element) = sweep(
                                instruction,
                                context,
                                start,
                                end,
                                line_width,
                                &color,
                                opacity,
                                seed,
                                stroke_index + span_index as i64 * HATCH_SPAN_SEED_STRIDE,
                                &format!(
                                    "surface-stroke-v1 hatch-spacing-{:.3}",
                                    spacing * gradient
                                ),
                            )
                        {
                            group.push(element);
                        }
                    }
                }
            }
        }
        SurfaceTexture::Aquatint => {}
        SurfaceTexture::Bleed => {
            let blur = (context.canvas.unit() * (0.010 + surface.bleed * 0.030)).max(1.0);
            let normals = centerline_normals(contour, true);
            let center = points_center(contour);
            let outward = contour
                .iter()
                .zip(&normals)
                .map(|(point, normal)| {
                    (point.x - center.x) * normal.x + (point.y - center.y) * normal.y
                })
                .sum::<f64>();
            let sign = if outward >= 0.0 { 1.0 } else { -1.0 };
            for ring in 0..SURFACE_BLEED_RINGS {
                let level = ring as f64 / (SURFACE_BLEED_RINGS - 1) as f64;
                let pushed = contour
                    .iter()
                    .zip(&normals)
                    .enumerate()
                    .map(|(index, (point, normal))| {
                        let seep = sign
                            * blur
                            * level
                            * (0.55
                                + hash01((index + ring * 613) as i64, seed, "bleed-seep") * 0.9);
                        Point::new(point.x + normal.x * seep, point.y + normal.y * seep)
                    })
                    .collect::<Vec<_>>();
                let ring_opacity = (opacity * 0.55).min(0.30) * (1.0 - level * 0.55);
                let ring_width = (blur * (1.05 - level * 0.45)).max(1.2);
                if uses_hand_stroke(instruction.weight) {
                    group.push(stroke_element(
                        instruction,
                        context,
                        &pushed,
                        ring_width,
                        &color,
                        ring_opacity,
                        salted_seed(seed, "surface-stroke", 90_000 + ring as i64),
                        true,
                        &format!("surface-stroke-v1 bleed-ring-{}", ring + 1),
                        context.use_filters,
                    ));
                } else {
                    group.push(
                        Element::new("polygon")
                            .attr("points", crate::svg::points_list(&pushed))
                            .attr("fill", "none")
                            .attr("stroke", &color)
                            .attr("stroke-width", format_number(ring_width))
                            .attr("stroke-opacity", format_number(ring_opacity))
                            .attr("class", format!("bleed-ring-{}", ring + 1)),
                    );
                }
            }
        }
        SurfaceTexture::None
        | SurfaceTexture::Solid
        | SurfaceTexture::Grain
        | SurfaceTexture::Stipple => {}
    }
}

/// Render a closed-shape surface beside its owning mark of `geometry`.
#[must_use]
pub(crate) fn render_surface(
    instruction: &Instruction,
    geometry: MarkGeometry,
    context: MarkContext<'_>,
) -> Option<SurfaceRender> {
    let surface = instruction.surface.as_ref()?;
    if matches!(
        surface.texture,
        SurfaceTexture::None | SurfaceTexture::Solid
    ) || (!instruction.is_outline_face() && !owns_surface(instruction.primitive))
    {
        return None;
    }
    let contour = surface_contour(geometry, instruction, context)?;
    if contour.len() < 3 {
        return None;
    }
    let seed = surface_seed(
        instruction,
        context,
        surface.texture == SurfaceTexture::Grain,
    );
    let mut group = Element::new("g").attr(
        "id",
        format!(
            "surface_{:03}_{:03}_{}",
            context.instruction_index,
            context.mark_index,
            surface.texture.as_str()
        ),
    );
    // A named texture without a fill sits on a thin wash of its own colour,
    // so the shape reads as a face (render engine 88).
    if !instruction.filled {
        let wash = SURFACE_BASE_WASH[match instruction.surface_intensity {
            SurfaceIntensity::Normal => 0,
            SurfaceIntensity::Dense => 1,
            SurfaceIntensity::Faint => 2,
        }];
        group.push(
            Element::new("path")
                .attr("d", crate::edges::face_path(instruction, context, &contour))
                .attr("fill", surface_color(instruction, context))
                .attr("fill-opacity", format_number(wash))
                .attr("stroke", "none")
                .attr("class", "surface-base-wash-v1"),
        );
    }
    let mut definitions = Vec::new();
    if matches!(
        surface.texture,
        SurfaceTexture::Grain | SurfaceTexture::Stipple
    ) {
        let color = texture_color(instruction, context);
        // Chalk leaves a grey deposit, not the tool's full line; a stipple dot
        // is the full ink of the point.
        let deposit = if surface.texture == SurfaceTexture::Grain {
            GRAIN_DEPOSIT
        } else {
            1.0
        };
        let opacity = (mark_style(instruction, context).stroke_opacity
            * deposit
            * underpaint_boost(instruction))
        .min(1.0);
        if surface.texture == SurfaceTexture::Grain {
            let (face, filter) = noise_face(
                instruction,
                context,
                &contour,
                NoiseKind::Grain,
                &color,
                opacity,
                "surface-grain-noise-v1",
            );
            definitions.extend(filter);
            group.push(face);
        } else if let Some((faces, tiles)) = (context.profile != SvgProfile::Compat)
            .then(|| stipple_tiled_faces(instruction, context, &contour, &color, opacity))
            .flatten()
        {
            definitions.extend(tiles);
            for face in faces {
                group.push(face);
            }
        } else if let Some(face) =
            stipple_face(instruction, context, &contour, &color, opacity, seed)
        {
            group.push(face);
        }
    } else if surface.texture == SurfaceTexture::Aquatint {
        aquatint_surface(instruction, context, &contour, &mut group, &mut definitions);
    } else if matches!(
        surface.texture,
        SurfaceTexture::Sweep | SurfaceTexture::Brushmarks
    ) {
        // 刷き stays inside its contour, cut as roughly as the tool's own edge
        // (render engine 90; its bands crossed the outline), and so does 刷毛目
        // (render engine 91), whose bands bleed no further than the tool's.
        let sweep = surface.texture == SurfaceTexture::Sweep;
        if sweep && context.use_filters && uses_hand_stroke(instruction.weight) {
            definitions.push(sweep_bleed_filter(instruction, context));
        }
        let mut inside = Element::new("g").attr(
            "class",
            if sweep {
                "surface-sweep-inside-v1"
            } else {
                "surface-brushmarks-inside-v1"
            },
        );
        render_vectors(&mut inside, instruction, geometry, context, &contour, seed);
        if context.profile != SvgProfile::Compat {
            let mask_id = format!(
                "surface_mask_{:03}_{:03}",
                context.instruction_index, context.mark_index
            );
            let mut path = Element::new("path")
                .attr("d", crate::edges::face_path(instruction, context, &contour))
                .attr("fill", "white")
                .attr("stroke", "none");
            if context.use_filters
                && crate::marks::drawn_as(instruction.weight) != Weight::Drypoint
                && let Some(id) = texture_filter_id(instruction.weight)
            {
                path.set_attr("filter", format!("url(#{id})"));
            }
            // A fitted frame's region covers its paper (render engine 93).
            let paper = context.clip_canvas.unwrap_or(context.canvas).paper();
            let mut mask = Element::new("mask")
                .attr("id", &mask_id)
                .attr("maskUnits", "userSpaceOnUse")
                .attr("x", format_number(paper[0] - (paper[2] - paper[0])))
                .attr("y", format_number(paper[1] - (paper[3] - paper[1])))
                .attr("width", format_number((paper[2] - paper[0]) * 3.0))
                .attr("height", format_number((paper[3] - paper[1]) * 3.0));
            mask.push(path);
            definitions.push(mask);
            inside.set_attr("mask", format!("url(#{mask_id})"));
        }
        group.push(inside);
    } else {
        render_vectors(&mut group, instruction, geometry, context, &contour, seed);
    }
    Some(SurfaceRender {
        group: if context.geometry_transform.is_identity() {
            rotate(group, instruction, context.canvas)
        } else {
            group
        },
        definitions,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::support::DEFAULT_SUPPORT;
    use crate::surface_geometry::point_in_polygon;
    use crate::types::{CanvasSize, Score};

    fn context<'a>(colors: &'a BTreeMap<String, String>) -> MarkContext<'a> {
        MarkContext {
            canvas: CanvasSize::new(1000.0, 1000.0),
            clip_canvas: None,
            color_map: colors,
            work_assignment: colors,
            render_seed: Some(431),
            instruction_seed_override: None,
            instruction_index: 2,
            mark_index: 3,
            wild: false,
            use_filters: false,
            profile: crate::types::SvgProfile::Editable,
            support: DEFAULT_SUPPORT,
            geometry_transform: crate::affine::AffineTransform::identity(),
            oil_fill_pass_limit: crate::fills::MAX_OIL_FILL_PASSES,
            effects: crate::effects::MarkEffects::default(),
        }
    }

    #[test]
    fn a_surface_seeds_from_the_bytes_frozen_at_render_engine_100() {
        // I-733 RND-9: the payload and the seed of a mark with every optional
        // field the Instruction writes, so a drift in a field's form is found.
        let instruction: Instruction = serde_json::from_str(
            r#"{"primitive":"circle","note":"月","center":[0.25,0.5],"radius":0.125,
            "arc_form":"crescent","filled":true,"style":"dashed","weight":"pencil",
            "mode":"carve","carve_depth":"half","color":"red","color_hint":"朱",
            "ink_spread":"bleed","surface_intensity":"dense","thinness":"fine",
            "surface":{"texture":"hatch","density":0.75,"scale":0.25,"opacity":0.5,
            "bleed":0.125,"tone_steps":3}}"#,
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(surface_seed_payload(
                &instruction,
                instruction.filled,
                instruction.surface.as_ref().unwrap()
            ))
            .unwrap(),
            concat!(
                r#"{"primitive":"circle","note":"月","from":null,"to":null,"#,
                r#""center":[0.25,0.5],"radius":0.125,"sides":null,"position":null,"#,
                r#""size":null,"angle_start":null,"angle_end":null,"rotation":null,"#,
                r#""arc_form":"crescent","filled":true,"style":"dashed","weight":"pencil","#,
                r#""mode":"carve","carve_depth":"half","color":"red","color_hint":"朱","#,
                r#""variation":null,"ink_spread":"bleed","arrangement":null,"at":null,"#,
                r#""relation":null,"surface_intensity":"dense","thinness":"fine","#,
                r#""surface":{"texture":"hatch","density":0.75,"scale":0.25,"opacity":0.5,"#,
                r#""bleed":0.125,"direction":"none","spacing_gradient":"none","tone_steps":3,"#,
                r#""seed":null}}"#
            )
        );
        let colors = BTreeMap::new();
        assert_eq!(
            surface_seed(&instruction, context(&colors), false),
            3_805_096_259_888_174_028
        );
        assert_eq!(seed_debug_text(Some(-7)), "Some(-7)");
        assert_eq!(seed_debug_text(None), "None");
    }

    #[test]
    fn each_surface_seed_branch_keeps_the_bytes_and_seed_made_before_borrowing() {
        // Constants taken from surface_seed before its payload borrowed the
        // Instruction (I-733 RND-25): grain, a named texture, 刷毛目 and a
        // filled named texture each override different fields.
        let head = concat!(
            r#"{"primitive":"circle","note":"月","from":null,"to":null,"#,
            r#""center":[0.25,0.5],"radius":0.125,"sides":null,"position":null,"#,
            r#""size":null,"angle_start":null,"angle_end":null,"rotation":null,"#,
            r#""filled":false,"style":"solid","weight":"pencil","mode":"additive","#,
            r#""carve_depth":null,"color":"red","color_hint":null,"variation":null,"#,
            r#""arrangement":null,"at":null,"relation":null,"thinness":null,"#,
            r#""surface":{"texture":""#
        );
        let tail = concat!(
            r#""bleed":0.125,"direction":"none","spacing_gradient":"none","#,
            r#""tone_steps":3,"seed":null}}:surface:2:3:Some(431)"#
        );
        let colors = BTreeMap::new();
        for (texture, filled, grain, surface_fields, seed) in [
            (
                "grain",
                false,
                true,
                r#"grain","density":0.5,"scale":0.5,"opacity":0.5,"#,
                10_302_274_228_743_635_256_i128,
            ),
            (
                "hatch",
                false,
                false,
                r#"hatch","density":0.35,"scale":0.35,"opacity":0.4,"#,
                7_260_603_248_843_657_795,
            ),
            (
                "brushmarks",
                false,
                false,
                r#"sweep","density":0.35,"scale":0.35,"opacity":0.4,"#,
                8_343_625_788_775_252_216,
            ),
            (
                "stipple",
                true,
                false,
                r#"stipple","density":0.35,"scale":0.35,"opacity":0.4,"#,
                6_350_628_126_619_202_359,
            ),
        ] {
            let instruction: Instruction = serde_json::from_value(serde_json::json!({
                "primitive":"circle","note":"月","center":[0.25,0.5],"radius":0.125,
                "filled":filled,"weight":"pencil","color":"red",
                "surface":{"texture":texture,"density":0.75,"scale":0.25,"opacity":0.4,"bleed":0.125,"tone_steps":3}
            })).unwrap();
            let key = surface_seed_key(
                &instruction,
                instruction.surface.as_ref().unwrap(),
                context(&colors),
                grain,
            );
            let text = String::from_utf8(key).unwrap();
            assert_eq!(text, format!("{head}{surface_fields}{tail}"), "{texture}");
            assert_eq!(
                surface_seed(&instruction, context(&colors), grain),
                seed,
                "{texture}"
            );
        }
    }

    #[test]
    fn point_surfaces_and_their_fineness_and_underpainting_differ() {
        let colors = BTreeMap::new();
        let draw = |texture: &str, scale: f64, density: f64, filled: bool| {
            let instruction: Instruction = serde_json::from_value(serde_json::json!({
                "primitive":"circle", "center":[0.5,0.5], "radius":0.2,
                "weight":"pen", "filled":filled,
                "surface":{"texture":texture, "scale":scale, "density":density}
            }))
            .unwrap();
            // 粒 and the mezzotint are noise filters on Display (render engine 104).
            let display = MarkContext {
                profile: SvgProfile::Display,
                use_filters: true,
                ..context(&colors)
            };
            let rendered = render_surface(
                &instruction,
                MarkGeometry::of(&instruction).unwrap(),
                display,
            )
            .unwrap();
            let mut svg = crate::svg::Document::new(context(&colors).canvas);
            for definition in rendered.definitions {
                svg.push_definition(definition);
            }
            svg.push(rendered.group);
            svg.serialize()
        };
        let textures = ["stipple", "grain", "aquatint"];
        let defaults: Vec<_> = textures
            .iter()
            .map(|t| draw(t, 0.35, 0.35, false))
            .collect();
        assert_ne!(defaults[0], defaults[1]);
        assert_ne!(defaults[0], defaults[2]);
        assert_ne!(defaults[1], defaults[2]);
        for (texture, default) in textures.iter().zip(defaults) {
            for (scale, density, filled) in [
                (0.05, 0.35, false),
                (0.90, 0.35, false),
                (0.35, 0.85, false),
                (0.35, 0.05, false),
                (0.35, 0.35, true),
            ] {
                assert_ne!(
                    default,
                    draw(texture, scale, density, filled),
                    "{texture} {scale} {density} {filled}"
                );
            }
        }
    }

    #[test]
    fn aquatint_dark_pigment_preserves_hue_and_avoids_black_mixing() {
        for color in [
            "#2c3e91", "#a2342a", "#2f6b3a", "#010000", "#020104", "#000010",
        ] {
            let lab = |c: &str| {
                inku_score::oklab_from_srgb(hex_rgb(c).unwrap().map(|v| f64::from(v) / 255.0))
            };
            let original = lab(color);
            let dark = aquatint_pigment(color);
            let result = lab(&dark);
            let hue = |x: [f64; 3]| x[2].datan2(x[1]).to_degrees();
            let delta = (hue(original) - hue(result)).abs().rem_euclid(360.0);
            assert!(delta.min(360.0 - delta) <= 2.0, "{color} {dark}");
            assert!(
                result[0] >= 0.15 && (original[0] < 0.15 || result[0] <= original[0]),
                "{color} {dark}"
            );
        }
        assert_eq!(aquatint_pigment("#000000"), "#000000");
    }

    #[test]
    fn scatter_stays_inside_a_concave_contour() {
        let contour = vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(5.0, 4.0),
            Point::new(0.0, 10.0),
        ];
        let points = scatter(false, &contour, 40, 17);
        assert!(!points.is_empty());
        assert!(
            points
                .into_iter()
                .all(|point| point_in_polygon(point, &contour))
        );
    }

    fn drawn_lines(element: &Element, out: &mut Vec<(String, String, Option<f64>)>) {
        for child in element.children() {
            if let crate::svg::Node::Element(child) = child {
                if child.name() == "line" {
                    out.push((
                        child.attribute("class").unwrap().to_owned(),
                        child.attribute("stroke-width").unwrap().to_owned(),
                        child
                            .attribute("stroke-opacity")
                            .map(|value| value.parse().unwrap()),
                    ));
                }
                drawn_lines(child, out);
            }
        }
    }

    fn with_class<'e>(element: &'e Element, class: &str, out: &mut Vec<&'e Element>) {
        for child in element.children() {
            if let crate::svg::Node::Element(child) = child {
                if child
                    .attribute("class")
                    .is_some_and(|value| value.split(' ').any(|name| name == class))
                {
                    out.push(child);
                }
                with_class(child, class, out);
            }
        }
    }

    #[test]
    fn sweep_lays_each_pass_as_one_film_inside_its_contour() {
        let colors = BTreeMap::new();
        let drawn = |texture: &str, intensity: &str, profile: SvgProfile| {
            let score: Score = serde_json::from_str(&format!(
                r#"{{"version":"0.17.0","instructions":[{{"primitive":"square","position":[0.3,0.3],"size":[0.4,0.4],"weight":"rotring","surface_intensity":"{intensity}","surface":{{"texture":"{texture}","seed":7}}}}]}}"#
            ))
            .unwrap();
            let instruction = &score.instructions[0];
            let geometry = MarkGeometry::of(instruction).unwrap();
            render_surface(
                instruction,
                geometry,
                MarkContext {
                    profile,
                    ..context(&colors)
                },
            )
            .unwrap()
        };
        // A saved wash keeps a band per sweep, at its own paleness.
        let wash = drawn("wash", "normal", SvgProfile::Editable);
        let mut wash_lines = Vec::new();
        drawn_lines(&wash.group, &mut wash_lines);
        assert!(wash_lines.len() > 10);
        assert!(wash_lines.iter().all(|(class, _, opacity)| {
            class == "surface-stroke-v1 surface-wash-sweep" && opacity.is_some()
        }));
        assert!(wash.definitions.is_empty());
        // 刷き lays the same bands, opaque inside one film per pass; the film
        // carries 0.28 × 0.5 × 1.2 of the tool, and 薄い (×0.55) makes it paler.
        for (intensity, factor) in [("normal", 1.0), ("faint", 0.55)] {
            let sweep = drawn("sweep", intensity, SvgProfile::Editable);
            let mut passes = Vec::new();
            with_class(&sweep.group, "surface-sweep-pass-v1", &mut passes);
            assert_eq!(passes.len(), SURFACE_WASH_LAYERS);
            let mut sweep_lines = Vec::new();
            for pass in &passes {
                let opacity: f64 = pass.attribute("opacity").unwrap().parse().unwrap();
                assert!((opacity - 0.28 * 0.5 * 1.2 * factor).abs() < 1e-6);
                drawn_lines(pass, &mut sweep_lines);
            }
            assert_eq!(sweep_lines.len(), wash_lines.len());
            for ((_, wash_width, _), (class, width, opacity)) in wash_lines.iter().zip(&sweep_lines)
            {
                assert_eq!(class, "surface-stroke-v1 surface-sweep");
                assert_eq!(wash_width, width);
                assert_eq!(*opacity, None);
            }
            // The passes stay inside the face: a mask of its own contour.
            let mut inside = Vec::new();
            with_class(&sweep.group, "surface-sweep-inside-v1", &mut inside);
            assert_eq!(inside.len(), 1);
            assert_eq!(
                inside[0].attribute("mask"),
                Some("url(#surface_mask_002_003)")
            );
            let mut washes = Vec::new();
            with_class(&sweep.group, "surface-base-wash-v1", &mut washes);
            let contour = washes[0].attribute("d").unwrap();
            let mask = sweep
                .definitions
                .iter()
                .find(|definition| definition.attribute("id") == Some("surface_mask_002_003"))
                .unwrap();
            let Some(crate::svg::Node::Element(path)) = mask.children().first() else {
                panic!("the mask holds the contour");
            };
            assert_eq!(path.attribute("d"), Some(contour));
        }
        // Compat lays the same passes without a mask.
        let compat = drawn("sweep", "normal", SvgProfile::Compat);
        assert!(compat.definitions.is_empty());
        let mut passes = Vec::new();
        with_class(&compat.group, "surface-sweep-pass-v1", &mut passes);
        assert_eq!(passes.len(), SURFACE_WASH_LAYERS);
        assert!(!format!("{:?}", compat.group).contains("mask"));
    }

    /// Every drawn line as its ends and width.
    fn line_places(element: &Element, out: &mut Vec<[String; 5]>) {
        for child in element.children() {
            if let crate::svg::Node::Element(child) = child {
                if child.name() == "line" {
                    out.push(
                        ["x1", "y1", "x2", "y2", "stroke-width"]
                            .map(|name| child.attribute(name).unwrap().to_owned()),
                    );
                }
                line_places(child, out);
            }
        }
    }

    #[test]
    fn brushmarks_lays_the_bands_of_a_sweep_each_on_its_own() {
        let colors = BTreeMap::new();
        let drawn = |texture: &str, weight: &str, profile: SvgProfile, use_filters: bool| {
            let score: Score = serde_json::from_str(&format!(
                r#"{{"version":"0.22.0","instructions":[{{"primitive":"square","position":[0.3,0.3],"size":[0.4,0.4],"weight":"{weight}","surface":{{"texture":"{texture}"}}}}]}}"#
            ))
            .unwrap();
            let instruction = &score.instructions[0];
            let geometry = MarkGeometry::of(instruction).unwrap();
            render_surface(
                instruction,
                geometry,
                MarkContext {
                    profile,
                    use_filters,
                    ..context(&colors)
                },
            )
            .unwrap()
        };
        // Each band carries the sweep's 0.28 × 0.5 of the tool on its own, so
        // overlapping bands build up; no film is laid over a pass.
        let brushmarks = drawn("brushmarks", "rotring", SvgProfile::Editable, false);
        assert_eq!(
            brushmarks.group.attribute("id"),
            Some("surface_002_003_brushmarks")
        );
        let mut films = Vec::new();
        with_class(&brushmarks.group, "surface-sweep-pass-v1", &mut films);
        assert!(films.is_empty());
        let mut lines = Vec::new();
        drawn_lines(&brushmarks.group, &mut lines);
        assert!(lines.len() > 10);
        assert!(lines.iter().all(|(class, _, opacity)| {
            class == "surface-stroke-v1 surface-brushmarks"
                && opacity.is_some_and(|opacity| (opacity - 0.28 * 0.5).abs() < 1e-6)
        }));
        // Seeded as the sweep, it lays the same bands in the same places.
        let sweep = drawn("sweep", "rotring", SvgProfile::Editable, false);
        let (mut ours, mut theirs) = (Vec::new(), Vec::new());
        line_places(&brushmarks.group, &mut ours);
        line_places(&sweep.group, &mut theirs);
        assert_eq!(ours, theirs);
        // It stays inside the face by the sweep's contour mask.
        let mut inside = Vec::new();
        with_class(
            &brushmarks.group,
            "surface-brushmarks-inside-v1",
            &mut inside,
        );
        assert_eq!(inside.len(), 1);
        assert_eq!(
            inside[0].attribute("mask"),
            Some("url(#surface_mask_002_003)")
        );
        // The thick brush lays them as flat bands, each with its opacity, and
        // defines no film blur of its own.
        let brush = drawn("brushmarks", "brush_thick", SvgProfile::Display, true);
        let mut flat = Vec::new();
        with_class(&brush.group, "flat-brush-v1", &mut flat);
        assert!(!flat.is_empty());
        assert!(flat.iter().all(|band| band.attribute("opacity").is_some()));
        let soft = |rendered: &SurfaceRender| {
            rendered.definitions.iter().any(|definition| {
                definition
                    .attribute("id")
                    .is_some_and(|id| id.starts_with("surface_soft_"))
            })
        };
        assert!(!soft(&brush));
        assert!(soft(&drawn(
            "sweep",
            "brush_thick",
            SvgProfile::Display,
            true
        )));
    }

    #[test]
    fn stipple_tiles_share_ranked_layers_across_faces() {
        let colors = BTreeMap::new();
        let score: Score = serde_json::from_str(
            r#"{"instructions":[{"primitive":"circle","center":[0.3,0.5],"radius":0.2,"surface":{"texture":"stipple"}},{"primitive":"circle","center":[0.75,0.5],"radius":0.15,"surface":{"texture":"stipple"}}]}"#,
        )
        .unwrap();
        let display = MarkContext {
            profile: SvgProfile::Display,
            use_filters: true,
            ..context(&colors)
        };
        let mut ids = Vec::new();
        for instruction in &score.instructions {
            let rendered =
                render_surface(instruction, MarkGeometry::of(instruction).unwrap(), display)
                    .unwrap();
            let (tiles, clips): (Vec<_>, Vec<_>) = rendered
                .definitions
                .iter()
                .partition(|definition| definition.name() == "pattern");
            assert_eq!(tiles.len(), STIPPLE_LAYERS);
            assert_eq!(clips.len(), 1);
            assert_eq!(clips[0].name(), "clipPath");
            for tile in &tiles {
                let text = format!("{tile:?}");
                assert!(text.contains("\"round\""));
                // A face's opacity stays on the face.
                assert!(!text.contains("opacity"));
            }
            let mut faces = Vec::new();
            with_class(&rendered.group, "surface-stipple-dots-v1", &mut faces);
            assert_eq!(faces.len(), STIPPLE_LAYERS);
            assert!(
                faces
                    .iter()
                    .all(|face| face.attribute("fill-opacity").is_some())
            );
            ids.push(
                tiles
                    .iter()
                    .map(|tile| tile.attribute("id").unwrap().to_owned())
                    .collect::<Vec<_>>(),
            );
        }
        // The same colour, fineness and density lay one tile on both faces.
        assert_eq!(ids[0], ids[1]);
        let mut unique = ids[0].clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), ids[0].len());
    }

    #[test]
    fn compat_stipple_lays_round_dots_denser_toward_the_lower_right() {
        let colors = BTreeMap::new();
        let score: Score = serde_json::from_str(
            r#"{"instructions":[{"primitive":"circle","center":[0.5,0.5],"radius":0.2,"surface":{"texture":"stipple"}}]}"#,
        )
        .unwrap();
        let instruction = &score.instructions[0];
        let geometry = MarkGeometry::of(instruction).unwrap();
        let rendered = render_surface(
            instruction,
            geometry,
            MarkContext {
                profile: SvgProfile::Compat,
                use_filters: false,
                ..context(&colors)
            },
        )
        .unwrap();
        assert!(rendered.definitions.is_empty());
        let mut dots = Vec::new();
        with_class(&rendered.group, "surface-stipple-dots-v1", &mut dots);
        assert_eq!(dots.len(), 1);
        assert_eq!(dots[0].attribute("stroke-linecap"), Some("round"));
        let face = dots[0].attribute("d").unwrap().to_owned();
        // Walk the moves back to the dots' centres and count each half.
        let numbers = face
            .split(['M', 'm', 'h'])
            .filter(|part| !part.is_empty() && *part != ".1")
            .map(|part| {
                let mut pair = part.split(' ').map(|n| n.parse::<f64>().unwrap());
                (pair.next().unwrap(), pair.next().unwrap())
            })
            .collect::<Vec<_>>();
        let (mut x, mut y) = (0.0, 0.0);
        let (mut light, mut dark) = (0, 0);
        let center = context(&colors).canvas.width / 2.0;
        let middle = context(&colors).canvas.height / 2.0;
        for (index, (dx, dy)) in numbers.iter().enumerate() {
            if index == 0 {
                (x, y) = (*dx, *dy);
            } else {
                (x, y) = (x + 0.1 + dx, y + dy);
            }
            if (x - center) + (y - middle) < 0.0 {
                light += 1;
            } else {
                dark += 1;
            }
        }
        assert!(light > 100, "{light}");
        // A circle cuts the corners, where the tone runs furthest: its halves
        // differ by about 1.5.
        assert!(dark * 10 > light * 13, "{light} {dark}");
    }

    #[test]
    fn write_tenths_is_short_and_exact() {
        for (value, text) in [(0, "0"), (7, ".7"), (-15, "-1.5"), (120, "12"), (-1, "-.1")] {
            let mut output = String::new();
            write_tenths(&mut output, value);
            assert_eq!(output, text);
        }
    }

    #[test]
    fn point_faces_lay_one_noise_filter_and_compat_lays_a_flat_tone() {
        let colors = BTreeMap::new();
        for texture in ["grain", "aquatint"] {
            let score: Score = serde_json::from_str(&format!(
                r#"{{"instructions":[{{"primitive":"circle","center":[0.5,0.5],"radius":0.2,"surface":{{"texture":"{texture}"}}}}]}}"#
            ))
            .unwrap();
            let instruction = &score.instructions[0];
            let geometry = MarkGeometry::of(instruction).unwrap();
            let display = MarkContext {
                profile: SvgProfile::Display,
                use_filters: true,
                ..context(&colors)
            };
            let rendered = render_surface(instruction, geometry, display).unwrap();
            let filters = rendered
                .definitions
                .iter()
                .filter(|element| element.name() == "filter")
                .collect::<Vec<_>>();
            assert_eq!(filters.len(), 1, "{texture}");
            let filter = format!("{:?}", filters[0]);
            assert!(filter.contains("feTurbulence"), "{texture}");
            assert!(!filter.contains("tableValues"), "{texture}");
            let id = filters[0].attribute("id").unwrap();
            assert!(id.starts_with("surface_noise_"), "{texture}");
            let group = format!("{:?}", rendered.group);
            assert!(group.contains(&format!("url(#{id})")), "{texture}");
            // No point is written as its own element any more.
            assert!(!group.contains("\"use\""), "{texture}");
            assert!(!group.contains("clipPath"), "{texture}");

            let compat = MarkContext {
                profile: SvgProfile::Compat,
                use_filters: false,
                ..context(&colors)
            };
            let flat = render_surface(instruction, geometry, compat).unwrap();
            assert!(
                flat.definitions
                    .iter()
                    .all(|element| element.name() != "filter"),
                "{texture}"
            );
            assert!(!format!("{:?}", flat.group).contains("filter"), "{texture}");
        }
    }

    #[test]
    fn a_noise_filter_does_not_grow_with_the_face_and_is_shared_by_its_copies() {
        let colors = BTreeMap::new();
        let defs = |radius: f64, center: [f64; 2]| {
            let score: Score = serde_json::from_str(&format!(
                r#"{{"instructions":[{{"primitive":"circle","center":[{},{}],"radius":{radius},"surface":{{"texture":"grain"}}}}]}}"#,
                center[0], center[1]
            ))
            .unwrap();
            let instruction = &score.instructions[0];
            let geometry = MarkGeometry::of(instruction).unwrap();
            let display = MarkContext {
                profile: SvgProfile::Display,
                use_filters: true,
                ..context(&colors)
            };
            render_surface(instruction, geometry, display)
                .unwrap()
                .definitions
        };
        let small = defs(0.06, [0.5, 0.5]);
        assert!(small.iter().any(|element| element.name() == "filter"));
        let large = defs(0.45, [0.5, 0.5]);
        // The same filter, whatever the size of the face.
        assert_eq!(format!("{small:?}"), format!("{large:?}"));
        // A copy elsewhere names the same filter, so the document keeps one.
        let moved = defs(0.06, [0.2, 0.7]);
        let mut document = small.clone();
        extend_definitions(&mut document, moved);
        assert_eq!(document.len(), small.len());
    }

    #[test]
    fn the_cover_quantile_reads_the_normal_table() {
        assert!((cover_quantile(0.25) - 0.6745).abs() < 1e-9);
        assert!((cover_quantile(0.5)).abs() < 1e-9);
        assert!(cover_quantile(0.3) < cover_quantile(0.2));
        // Outside the table it holds the end values.
        assert!((cover_quantile(0.01) - 1.645).abs() < 1e-9);
        assert!((cover_quantile(0.99) + 0.5244).abs() < 1e-9);
    }
}
