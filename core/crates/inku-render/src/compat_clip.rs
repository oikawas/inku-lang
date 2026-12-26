//! Geometry clipping of the renderer's own Compat element tree.
//!
//! This is not an arbitrary SVG importer. Unsupported painted nodes/effects fail
//! explicitly. Curves and physical stroke silhouettes use portable kurbo math;
//! compound fills retain their winding rule. Existing fully-contained elements
//! are returned intact. All clipped pieces of one paint share one compound path.

use std::collections::BTreeMap;

use kurbo::{Affine, BezPath, Cap, Join, PathEl, Shape, Stroke};

use crate::fill_geometry::{PreparedRegion, RegionError};
use crate::svg::{Element, Node, format_number};
use crate::types::Point;

/// Limits apply cumulatively across a whole call. Callers own shipment budgets.
#[derive(Clone, Copy, Debug)]
pub struct ClipLimits {
    pub max_nodes: usize,
    pub max_path_elements: usize,
    pub max_flattened_points: usize,
    pub max_work: usize,
    pub max_output_vertices: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct ClipOptions<'a> {
    /// Error tolerance in final canvas pixels, finite and strictly positive.
    pub tolerance: f64,
    /// Unique within the document, for paint-server clones of clipped elements.
    pub id_prefix: &'a str,
    pub limits: ClipLimits,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipError {
    Unsupported(String),
    Invalid(String),
    LimitExceeded(&'static str),
    Region(RegionError),
}

impl std::fmt::Display for ClipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(v) => write!(f, "unsupported Compat clip geometry: {v}"),
            Self::Invalid(v) => write!(f, "invalid Compat clip geometry: {v}"),
            Self::LimitExceeded(v) => write!(f, "Compat clip {v} limit exceeded"),
            Self::Region(v) => v.fmt(f),
        }
    }
}
impl std::error::Error for ClipError {}
impl From<RegionError> for ClipError {
    fn from(value: RegionError) -> Self {
        Self::Region(value)
    }
}

#[derive(Clone)]
pub(crate) struct Style {
    pub(crate) fill: String,
    pub(crate) stroke: String,
    pub(crate) fill_opacity: String,
    pub(crate) stroke_opacity: String,
    pub(crate) evenodd: bool,
    pub(crate) pen: Stroke,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            fill: "black".into(),
            stroke: "none".into(),
            fill_opacity: "1".into(),
            stroke_opacity: "1".into(),
            evenodd: false,
            pen: Stroke::new(1.0).with_join(Join::Miter).with_caps(Cap::Butt),
        }
    }
}
impl Style {
    pub(crate) fn inherit(&self, element: &Element) -> Result<Self, ClipError> {
        let mut result = self.clone();
        for (key, value) in element.attributes() {
            match key.as_str() {
                "fill" => result.fill = value.clone(),
                "stroke" => result.stroke = value.clone(),
                "fill-opacity" => {
                    number(value)?;
                    result.fill_opacity = value.clone();
                }
                "stroke-opacity" => {
                    number(value)?;
                    result.stroke_opacity = value.clone();
                }
                "fill-rule" => {
                    result.evenodd = match value.as_str() {
                        "evenodd" => true,
                        "nonzero" => false,
                        _ => return Err(unsupported(key)),
                    }
                }
                "stroke-width" => {
                    result.pen.width = number(value)?;
                    if result.pen.width < 0.0 {
                        return Err(invalid(key));
                    }
                }
                "stroke-miterlimit" => {
                    result.pen.miter_limit = number(value)?;
                    if result.pen.miter_limit < 1.0 {
                        return Err(invalid(key));
                    }
                }
                "stroke-linecap" => {
                    let cap = match value.as_str() {
                        "butt" => Cap::Butt,
                        "round" => Cap::Round,
                        "square" => Cap::Square,
                        _ => return Err(unsupported(key)),
                    };
                    result.pen.start_cap = cap;
                    result.pen.end_cap = cap;
                }
                "stroke-linejoin" => {
                    result.pen.join = match value.as_str() {
                        "miter" => Join::Miter,
                        "round" => Join::Round,
                        "bevel" => Join::Bevel,
                        _ => return Err(unsupported(key)),
                    }
                }
                "stroke-dashoffset" => result.pen.dash_offset = number(value)?,
                "stroke-dasharray" => {
                    let mut values = if value == "none" {
                        vec![]
                    } else {
                        numbers(value)?
                    };
                    if values.iter().any(|&v| v < 0.0) {
                        return Err(invalid(key));
                    }
                    if values.iter().all(|&v| v == 0.0) {
                        values.clear();
                    }
                    if values.len() % 2 != 0 {
                        values.extend(values.clone());
                    }
                    result.pen.dash_pattern = values.into_iter().collect();
                }
                _ => {}
            }
        }
        Ok(result)
    }
}

/// What a clip works against: a region whose inside is kept, or a set of
/// outlines whose inside is cut away (a scraped mark's bands, the reserves).
#[derive(Clone, Copy)]
enum Target<'a> {
    Keep(&'a PreparedRegion),
    Cut(&'a Cutter),
}

/// The outlines a mark's paint is cut away from: all wind the same way, so
/// their union is where the winding is not 0.
#[derive(Clone, Debug)]
pub(crate) struct Cutter {
    pieces: Vec<(Vec<Point>, [f64; 4])>,
}

impl Cutter {
    /// An outline that no one can fill (fewer than three points or one that is
    /// not finite) is left out; the others are wound the same way.
    pub(crate) fn new(outlines: impl IntoIterator<Item = Vec<Point>>) -> Self {
        let mut pieces = Vec::new();
        for mut points in outlines {
            if points.len() < 3 || points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
                continue;
            }
            let mut sum = 0.0;
            for index in 0..points.len() {
                let (a, b) = (points[index], points[(index + 1) % points.len()]);
                sum += a.x * b.y - b.x * a.y;
            }
            if sum < 0.0 {
                points.reverse();
            }
            let bounds = points.iter().fold(
                [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ],
                |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)],
            );
            pieces.push((points, bounds));
        }
        Self { pieces }
    }

    /// The outlines of both cutters: what either of them cuts away.
    pub(crate) fn joined(&self, other: &Self) -> Self {
        Self {
            pieces: self
                .pieces
                .iter()
                .chain(other.pieces.iter())
                .cloned()
                .collect(),
        }
    }

    /// The outlines whose boxes meet the box `[x0, y0, x1, y1]`.
    fn meeting(&self, bounds: [f64; 4]) -> Vec<&[Point]> {
        self.pieces
            .iter()
            .filter(|(_, b)| {
                b[0] <= bounds[2] && bounds[0] <= b[2] && b[1] <= bounds[3] && bounds[1] <= b[3]
            })
            .map(|(points, _)| points.as_slice())
            .collect()
    }
}

struct Context<'a> {
    target: Target<'a>,
    definitions: BTreeMap<String, &'a Element>,
    options: ClipOptions<'a>,
    remaining: ClipLimits,
    serial: usize,
    /// Cut each outline by the edges of a convex region in turn, instead of
    /// the trapezoids (see [`clip_element_refs`]).
    convex: bool,
}

/// The budgets the trapezoids of [`clip_compound`] spend from: its own work
/// and vertices, and the work the curves and dashes of later shapes need from
/// what it left.
const TRAPEZOID_BUDGETS: [&str; 5] = [
    "intersection work",
    "scan work",
    "output vertices",
    "curve work",
    "dash work",
];

/// Clip one performed mark/group before insertion into the Compat SVG tree.
/// Definitions are the existing document paint servers; no serialization occurs.
/// Display filters belong to an outer clip and must not pass through this API.
pub fn clip_element(
    element: &Element,
    region: &PreparedRegion,
    definitions: &[Element],
    options: ClipOptions<'_>,
) -> Result<Element, ClipError> {
    clip_element_refs(element, region, definitions.iter(), options)
}

pub(crate) fn clip_element_refs<'a>(
    element: &'a Element,
    region: &'a PreparedRegion,
    definitions: impl Iterator<Item = &'a Element>,
    options: ClipOptions<'a>,
) -> Result<Element, ClipError> {
    if !options.tolerance.is_finite() || options.tolerance <= 0.0 || options.id_prefix.is_empty() {
        return Err(invalid("clip options"));
    }
    let definitions = definitions.collect::<Vec<_>>();
    let run = |convex| {
        Context {
            target: Target::Keep(region),
            definitions: BTreeMap::new(),
            options,
            remaining: options.limits,
            serial: 0,
            convex,
        }
        .run(element, definitions.iter().copied())
    };
    // The trapezoids first, as they always were: what they clip within the
    // limits is written as before. Only a whole clip that ran out of a budget
    // the trapezoids spend is done again, from the full limits, by cutting
    // each outline, and only in a convex region, where a cut outline keeps
    // its winding and so the paint keeps its fill rule.
    match run(false) {
        Err(ClipError::LimitExceeded(name))
            if TRAPEZOID_BUDGETS.contains(&name) && convex_region(region.contour()) =>
        {
            run(true)
        }
        result => result,
    }
}

/// Cut the paint of an element away inside the outlines of a [`Cutter`],
/// keeping what lies outside them. `limits` is one budget that several calls
/// share; it is left at what the call did not use, also when the call fails.
/// `serial` numbers the paint servers the cut writes under `id_prefix`, so
/// several elements cut one after another under one prefix write each id once;
/// it is left at the next number, also when the call fails.
pub(crate) fn cut_element_refs<'a>(
    element: &'a Element,
    cutter: &'a Cutter,
    definitions: impl Iterator<Item = &'a Element>,
    options: ClipOptions<'a>,
    limits: &mut ClipLimits,
    serial: &mut usize,
) -> Result<Element, ClipError> {
    if !options.tolerance.is_finite() || options.tolerance <= 0.0 || options.id_prefix.is_empty() {
        return Err(invalid("clip options"));
    }
    let mut context = Context {
        target: Target::Cut(cutter),
        definitions: BTreeMap::new(),
        options,
        remaining: *limits,
        serial: *serial,
        convex: false,
    };
    let result = context.run(element, definitions);
    *limits = context.remaining;
    *serial = context.serial;
    result
}

fn collect_definitions<'a>(
    element: &'a Element,
    result: &mut BTreeMap<String, &'a Element>,
    work: &mut usize,
    depth: usize,
) -> Result<(), ClipError> {
    take(work, 1, "definition work")?;
    if depth > 128 {
        return Err(ClipError::LimitExceeded("tree depth"));
    }
    if matches!(
        element.name(),
        "linearGradient" | "radialGradient" | "pattern"
    ) && let Some(id) = element.attribute("id")
    {
        result.insert(id.to_owned(), element);
    }
    for node in element.children() {
        if let Node::Element(child) = node {
            collect_definitions(child, result, work, depth + 1)?;
        }
    }
    Ok(())
}

impl<'a> Context<'a> {
    fn run(
        &mut self,
        element: &'a Element,
        definitions: impl Iterator<Item = &'a Element>,
    ) -> Result<Element, ClipError> {
        for definition in definitions {
            collect_definitions(
                definition,
                &mut self.definitions,
                &mut self.remaining.max_work,
                0,
            )?;
        }
        collect_definitions(
            element,
            &mut self.definitions,
            &mut self.remaining.max_work,
            0,
        )?;
        self.visit(element, &Style::default(), Affine::IDENTITY, 0)
    }

    fn visit(
        &mut self,
        element: &Element,
        inherited: &Style,
        outer: Affine,
        depth: usize,
    ) -> Result<Element, ClipError> {
        take(&mut self.remaining.max_nodes, 1, "nodes")?;
        if depth > 128 {
            return Err(ClipError::LimitExceeded("tree depth"));
        }
        if element.name() == "defs" {
            return Ok(element.clone());
        }
        validate_attributes(element)?;
        let style = inherited.inherit(element)?;
        let transform = outer * transform(element.attribute("transform"))?;
        if !transform.as_coeffs().iter().all(|v| v.is_finite()) || transform.determinant() == 0.0 {
            return Err(invalid("singular or non-finite transform"));
        }
        if element.name() == "g" {
            let children = element
                .children()
                .iter()
                .map(|node| match node {
                    Node::Element(child) => self
                        .visit(child, &style, transform, depth + 1)
                        .map(Node::Element),
                    Node::Text(_) => Err(unsupported("painted text")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(element.clone().with_children(children));
        }
        if !element.children().is_empty() {
            return Err(unsupported("shape children"));
        }
        let path = shape_path(element, self.options.tolerance)?;
        take(
            &mut self.remaining.max_path_elements,
            path.elements().len(),
            "path elements",
        )?;
        if !path.elements().iter().all(PathEl::is_finite) {
            return Err(invalid("non-finite path"));
        }
        if path.elements().is_empty() {
            return Ok(element.clone());
        }
        let bounds = path.control_box();
        let painted_stroke = style.stroke != "none" && style.pen.width > 0.0;
        let expansion = if painted_stroke {
            style.pen.width * style.pen.miter_limit.max(1.0) / 2.0
        } else {
            0.0
        };
        let conservative = bounds.inflate(expansion, expansion);
        let corners = [
            (conservative.x0, conservative.y0),
            (conservative.x1, conservative.y0),
            (conservative.x1, conservative.y1),
            (conservative.x0, conservative.y1),
        ]
        .map(|p| to_point(transform * kurbo::Point::from(p)));
        let untouched = match self.target {
            Target::Keep(region) => inside_contour(region, &corners)?,
            Target::Cut(cutter) => cutter.meeting(corners_bounds(&corners)).is_empty(),
        };
        if untouched {
            return Ok(element.clone());
        }

        let [a, b, c, d, _, _] = transform.as_coeffs();
        let scale = (a.abs() + c.abs())
            .max(b.abs() + d.abs())
            .max(f64::MIN_POSITIVE);
        let local_tolerance = self.options.tolerance / scale;
        if !local_tolerance.is_finite() || local_tolerance <= 0.0 {
            return Err(invalid("transform tolerance"));
        }
        // Bound curve/dash expansion before invoking the library algorithms.
        let extent = bounds
            .width()
            .abs()
            .max(bounds.height().abs())
            .max(expansion);
        let estimate = path.elements().len() as f64 * (1.0 + (extent / local_tolerance).sqrt());
        if !estimate.is_finite() || estimate > self.remaining.max_work as f64 {
            return Err(ClipError::LimitExceeded("curve work"));
        }
        take(
            &mut self.remaining.max_work,
            estimate.ceil() as usize,
            "curve work",
        )?;
        if !style.pen.dash_pattern.is_empty() {
            let dash = style.pen.dash_pattern.iter().sum::<f64>();
            let estimate = path.elements().len() as f64 * extent * 8.0 / dash;
            if !estimate.is_finite() || estimate > self.remaining.max_work as f64 {
                return Err(ClipError::LimitExceeded("dash work"));
            }
            take(
                &mut self.remaining.max_work,
                estimate.ceil() as usize,
                "dash work",
            )?;
        }
        let mut paints = Vec::new();
        if style.fill != "none" {
            paints.push((
                path.clone(),
                style.fill.as_str(),
                style.fill_opacity.as_str(),
                style.evenodd,
            ));
        }
        if painted_stroke {
            let outline = kurbo::stroke(
                path.iter(),
                &style.pen,
                &kurbo::StrokeOpts::default(),
                local_tolerance,
            );
            take(
                &mut self.remaining.max_path_elements,
                outline.elements().len(),
                "stroke elements",
            )?;
            paints.push((
                outline,
                style.stroke.as_str(),
                style.stroke_opacity.as_str(),
                false,
            ));
        }
        let inverse = transform.inverse();
        let mut output = wrapper(element);
        let mut all_inside = true;
        for (mut painted, paint, alpha, evenodd) in paints {
            painted.apply_affine(transform);
            let contours = flatten(&painted, self.options.tolerance, &mut self.remaining)?;
            let mut paint_inside = match self.target {
                Target::Keep(region) => path_controls_inside(region, &painted)?,
                // Nothing of a cutter touches the paint's control box.
                Target::Cut(cutter) => {
                    let control = painted.control_box();
                    cutter
                        .meeting([control.x0, control.y0, control.x1, control.y1])
                        .is_empty()
                }
            };
            // SVG fills implicitly close open subpaths, including polylines.
            if paint_inside && let Target::Keep(region) = self.target {
                for contour in &contours {
                    if !inside_contour(region, contour)? {
                        paint_inside = false;
                        break;
                    }
                }
            }
            if paint_inside {
                // Preserve this paint's exact original path if another paint crosses.
                let mut exact = painted;
                exact.apply_affine(inverse);
                let paint = self.preserve_paint(paint, path.bounding_box(), &mut output)?;
                output.push(
                    Element::new("path")
                        .attr("d", self.path_data(&exact))
                        .attr("fill", paint)
                        .attr("fill-opacity", alpha)
                        .attr("fill-rule", if evenodd { "evenodd" } else { "nonzero" })
                        .attr("stroke", "none"),
                );
                continue;
            }
            all_inside = false;
            // Trapezoids are wound one way and never overlap: nonzero. Cut
            // outlines keep the paint's own rule.
            let (fragments, fragments_evenodd) = match self.target {
                Target::Keep(region) if self.convex => (
                    clip_convex(region.contour(), &contours, &mut self.remaining)?,
                    evenodd,
                ),
                Target::Keep(region) => (
                    clip_compound(
                        &[region.contour()],
                        true,
                        &contours,
                        evenodd,
                        &mut self.remaining,
                    )?,
                    false,
                ),
                Target::Cut(cutter) => {
                    let control = painted.control_box();
                    let meeting = cutter.meeting([control.x0, control.y0, control.x1, control.y1]);
                    (
                        clip_compound(&meeting, false, &contours, evenodd, &mut self.remaining)?,
                        false,
                    )
                }
            };
            if fragments.is_empty() {
                continue;
            }
            let mut clipped = BezPath::new();
            for fragment in fragments {
                clipped.move_to(inverse * kurbo::Point::new(fragment[0].x, fragment[0].y));
                for point in &fragment[1..] {
                    clipped.line_to(inverse * kurbo::Point::new(point.x, point.y));
                }
                clipped.close_path();
            }
            let paint = self.preserve_paint(paint, path.bounding_box(), &mut output)?;
            output.push(
                Element::new("path")
                    .attr("d", self.path_data(&clipped))
                    .attr("fill", paint)
                    .attr("fill-opacity", alpha)
                    .attr(
                        "fill-rule",
                        if fragments_evenodd {
                            "evenodd"
                        } else {
                            "nonzero"
                        },
                    )
                    .attr("stroke", "none"),
            );
        }
        if all_inside {
            Ok(element.clone())
        } else {
            Ok(output)
        }
    }

    /// The path data of a path: a cut writes the numbers as the rest of the
    /// renderer does (six decimals), while a clip to a region keeps writing
    /// them as it always has.
    fn path_data(&self, path: &BezPath) -> String {
        match self.target {
            Target::Keep(_) => path.to_svg(),
            Target::Cut(_) => rounded_path_data(path),
        }
    }

    fn preserve_paint(
        &mut self,
        paint: &str,
        bounds: kurbo::Rect,
        output: &mut Element,
    ) -> Result<String, ClipError> {
        let Some(id) = paint
            .strip_prefix("url(#")
            .and_then(|p| p.strip_suffix(')'))
        else {
            if paint.starts_with("url(") {
                return Err(unsupported("external paint server"));
            }
            return Ok(paint.to_owned());
        };
        let definition: &'a Element = self
            .definitions
            .get(id)
            .ok_or_else(|| invalid("missing paint server"))?;
        match definition.name() {
            "pattern" if definition.attribute("patternUnits") == Some("userSpaceOnUse") => {
                Ok(paint.to_owned())
            }
            "linearGradient" | "radialGradient" => {
                self.preserve_gradient(paint, definition, bounds, output)
            }
            _ => Err(unsupported("paint server coordinate mode")),
        }
    }

    /// A gradient in the units of the painted shape's box is copied into user
    /// space with the box of the whole original shape, so that every clipped
    /// fragment shows its part of the one gradient. Attributes the gradient
    /// does not set come from its template (`href`): the units, transform and
    /// spread from any gradient, the geometry only from one of its own kind.
    fn preserve_gradient(
        &mut self,
        paint: &str,
        definition: &'a Element,
        bounds: kurbo::Rect,
        output: &mut Element,
    ) -> Result<String, ClipError> {
        if self.gradient_attribute(definition, "gradientUnits", false)? == Some("userSpaceOnUse") {
            return Ok(paint.to_owned());
        }
        if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
            return Err(invalid("paint server bounds"));
        }
        let matrix =
            Affine::new([
                bounds.width(),
                0.0,
                0.0,
                bounds.height(),
                bounds.x0,
                bounds.y0,
            ]) * transform(self.gradient_attribute(definition, "gradientTransform", false)?)?;
        let spread = match definition.attribute("spreadMethod") {
            Some(_) => None,
            None => self.gradient_attribute(definition, "spreadMethod", false)?,
        };
        // (attribute, value when no gradient in the chain sets it): `None`
        // leaves it unwritten, so it keeps its default from the written ones
        // (the focus is the centre, the focal radius 0).
        let geometry: &[(&str, Option<&str>)] = if definition.name() == "linearGradient" {
            &[
                ("x1", Some("0")),
                ("y1", Some("0")),
                ("x2", Some("1")),
                ("y2", Some("0")),
            ]
        } else {
            &[
                ("cx", Some("50%")),
                ("cy", Some("50%")),
                ("r", Some("50%")),
                ("fx", None),
                ("fy", None),
                ("fr", None),
            ]
        };
        let mut values = Vec::with_capacity(geometry.len());
        for &(key, fallback) in geometry {
            let Some(value) = self.gradient_attribute(definition, key, true)?.or(fallback) else {
                continue;
            };
            let parsed = if let Some(value) = value.strip_suffix('%') {
                number(value)? / 100.0
            } else {
                number(value)?
            };
            if matches!(key, "r" | "fr") && parsed < 0.0 {
                return Err(invalid("gradient radius"));
            }
            values.push((key, parsed));
        }
        let mut definition = definition.clone();
        let id = format!("{}-paint-{}", self.options.id_prefix, self.serial);
        self.serial += 1;
        definition.set_attr("id", &id);
        definition.set_attr("gradientUnits", "userSpaceOnUse");
        definition.set_attr("gradientTransform", matrix_attribute(matrix));
        for (key, value) in values {
            definition.set_attr(key, format_number(value));
        }
        if let Some(spread) = spread {
            definition.set_attr("spreadMethod", spread);
        }
        let mut defs = Element::new("defs");
        defs.push(definition);
        output.push(defs);
        Ok(format!("url(#{id})"))
    }

    /// An attribute of a gradient, or of the first gradient in its chain of
    /// templates that sets it. `geometry` attributes come only from gradients
    /// of the same kind. A template that is not a known gradient ends the
    /// chain; a chain longer than the gradients known is a loop.
    fn gradient_attribute(
        &self,
        definition: &'a Element,
        key: &str,
        geometry: bool,
    ) -> Result<Option<&'a str>, ClipError> {
        let mut current = definition;
        for _ in 0..=self.definitions.len() {
            if let Some(value) = current.attribute(key) {
                return Ok(Some(value));
            }
            let Some(next) = current
                .attribute("href")
                .or_else(|| current.attribute("xlink:href"))
                .and_then(|reference| reference.strip_prefix('#'))
                .and_then(|id| self.definitions.get(id))
                .copied()
            else {
                return Ok(None);
            };
            if !matches!(next.name(), "linearGradient" | "radialGradient")
                || (geometry && next.name() != definition.name())
            {
                return Ok(None);
            }
            current = next;
        }
        Err(invalid("paint server template loop"))
    }
}

fn rounded_path_data(path: &BezPath) -> String {
    use crate::svg::write_number;
    let mut data = String::with_capacity(path.elements().len() * 24);
    let point = |data: &mut String, p: kurbo::Point| {
        write_number(data, p.x);
        data.push(' ');
        write_number(data, p.y);
    };
    for element in path.elements() {
        if !data.is_empty() {
            data.push(' ');
        }
        match *element {
            PathEl::MoveTo(p) => {
                data.push_str("M ");
                point(&mut data, p);
            }
            PathEl::LineTo(p) => {
                data.push_str("L ");
                point(&mut data, p);
            }
            PathEl::QuadTo(a, b) => {
                data.push_str("Q ");
                point(&mut data, a);
                data.push(' ');
                point(&mut data, b);
            }
            PathEl::CurveTo(a, b, c) => {
                data.push_str("C ");
                point(&mut data, a);
                data.push(' ');
                point(&mut data, b);
                data.push(' ');
                point(&mut data, c);
            }
            PathEl::ClosePath => data.push('Z'),
        }
    }
    data
}

fn wrapper(element: &Element) -> Element {
    let mut group = Element::new("g");
    for (key, value) in element.attributes() {
        if matches!(
            key.as_str(),
            "id" | "class" | "transform" | "opacity" | "color-interpolation" | "shape-rendering"
        ) || key.starts_with("data-")
        {
            group.set_attr(key, value);
        }
    }
    group
}
fn validate_attributes(element: &Element) -> Result<(), ClipError> {
    for (key, value) in element.attributes() {
        if key.starts_with("data-") {
            continue;
        }
        match key.as_str() {
            "id"
            | "class"
            | "transform"
            | "opacity"
            | "fill"
            | "fill-opacity"
            | "fill-rule"
            | "stroke"
            | "stroke-opacity"
            | "stroke-width"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-miterlimit"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "d"
            | "points"
            | "x"
            | "y"
            | "x1"
            | "y1"
            | "x2"
            | "y2"
            | "width"
            | "height"
            | "cx"
            | "cy"
            | "r"
            | "rx"
            | "ry"
            | "color-interpolation"
            | "shape-rendering" => {}
            "filter" | "mask" | "clip-path" if value == "none" => {}
            _ => return Err(unsupported(key)),
        }
    }
    Ok(())
}
pub(crate) fn shape_path(element: &Element, tolerance: f64) -> Result<BezPath, ClipError> {
    let value = |key, default: Option<f64>| -> Result<f64, ClipError> {
        element
            .attribute(key)
            .map(number)
            .unwrap_or_else(|| default.ok_or_else(|| invalid(key)))
    };
    let mut path = BezPath::new();
    match element.name() {
        "path" => {
            path = BezPath::from_svg(element.attribute("d").ok_or_else(|| invalid("path d"))?)
                .map_err(|_| invalid("path d"))?
        }
        "polygon" | "polyline" => {
            let coordinates = numbers(
                element
                    .attribute("points")
                    .ok_or_else(|| invalid("points"))?,
            )?;
            if coordinates.len() % 2 != 0 {
                return Err(invalid("points"));
            }
            for (i, point) in coordinates.as_chunks::<2>().0.iter().enumerate() {
                if i == 0 {
                    path.move_to((point[0], point[1]));
                } else {
                    path.line_to((point[0], point[1]));
                }
            }
            if !coordinates.is_empty() && element.name() == "polygon" {
                path.close_path();
            }
        }
        "line" => {
            path.move_to((value("x1", Some(0.))?, value("y1", Some(0.))?));
            path.line_to((value("x2", Some(0.))?, value("y2", Some(0.))?));
        }
        "rect" => {
            if value("rx", Some(0.))? != 0.0 || value("ry", Some(0.))? != 0.0 {
                return Err(unsupported("rounded rect"));
            }
            let (x, y, width, height) = (
                value("x", Some(0.))?,
                value("y", Some(0.))?,
                value("width", None)?,
                value("height", None)?,
            );
            if width < 0.0 || height < 0.0 {
                return Err(invalid("rect size"));
            }
            if width > 0.0 && height > 0.0 {
                path = kurbo::Rect::new(x, y, x + width, y + height).to_path(tolerance);
            }
        }
        "circle" | "ellipse" => {
            let (cx, cy) = (value("cx", Some(0.))?, value("cy", Some(0.))?);
            let (rx, ry) = if element.name() == "circle" {
                let r = value("r", None)?;
                (r, r)
            } else {
                (value("rx", None)?, value("ry", None)?)
            };
            if rx < 0.0 || ry < 0.0 {
                return Err(invalid("ellipse radius"));
            }
            if rx > 0.0 && ry > 0.0 {
                path = kurbo::Ellipse::new((cx, cy), (rx, ry), 0.0).to_path(tolerance);
            }
        }
        _ => return Err(unsupported(element.name())),
    }
    Ok(path)
}
fn transform(value: Option<&str>) -> Result<Affine, ClipError> {
    let Some(value) = value else {
        return Ok(Affine::IDENTITY);
    };
    let t: svgtypes::Transform = value.parse().map_err(|_| invalid("transform"))?;
    Ok(Affine::new([t.a, t.b, t.c, t.d, t.e, t.f]))
}
fn matrix_attribute(value: Affine) -> String {
    format!(
        "matrix({})",
        value
            .as_coeffs()
            .iter()
            .map(|v| format_number(*v))
            .collect::<Vec<_>>()
            .join(" ")
    )
}
fn number(value: &str) -> Result<f64, ClipError> {
    let number: f64 = value.parse().map_err(|_| invalid("number"))?;
    if !number.is_finite() {
        return Err(invalid("non-finite number"));
    }
    Ok(number)
}
fn numbers(value: &str) -> Result<Vec<f64>, ClipError> {
    svgtypes::NumberListParser::from(value)
        .map(|n| {
            n.map_err(|_| invalid("number list")).and_then(|v| {
                if v.is_finite() {
                    Ok(v)
                } else {
                    Err(invalid("non-finite number"))
                }
            })
        })
        .collect()
}
fn corners_bounds(corners: &[Point]) -> [f64; 4] {
    corners.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)],
    )
}
fn to_point(point: kurbo::Point) -> Point {
    Point::new(point.x, point.y)
}
fn invalid(value: &str) -> ClipError {
    ClipError::Invalid(value.to_owned())
}
fn unsupported(value: &str) -> ClipError {
    ClipError::Unsupported(value.to_owned())
}
fn take(remaining: &mut usize, count: usize, name: &'static str) -> Result<(), ClipError> {
    *remaining = remaining
        .checked_sub(count)
        .ok_or(ClipError::LimitExceeded(name))?;
    Ok(())
}
fn inside_contour(region: &PreparedRegion, contour: &[Point]) -> Result<bool, ClipError> {
    if contour.is_empty() {
        return Ok(true);
    }
    for i in 0..contour.len() {
        let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
        if region.clip_line(a, b)? != vec![[a, b]] {
            return Ok(false);
        }
    }
    Ok(true)
}
// A flattened curve alone cannot prove containment near the boundary. A Bezier
// lies inside its control hull; test every hull chord before preserving curves.
fn path_controls_inside(region: &PreparedRegion, path: &BezPath) -> Result<bool, ClipError> {
    let mut previous = Point::new(0.0, 0.0);
    let mut first = previous;
    for element in path.elements() {
        let controls = match *element {
            PathEl::MoveTo(p) => {
                previous = to_point(p);
                first = previous;
                vec![previous]
            }
            PathEl::LineTo(p) => vec![previous, to_point(p)],
            PathEl::QuadTo(a, b) => vec![previous, to_point(a), to_point(b)],
            PathEl::CurveTo(a, b, c) => vec![previous, to_point(a), to_point(b), to_point(c)],
            PathEl::ClosePath => vec![previous, first],
        };
        for (i, &a) in controls.iter().enumerate() {
            if !region.contains(a) {
                return Ok(false);
            }
            for &b in &controls[i + 1..] {
                if region.clip_line(a, b)? != vec![[a, b]] {
                    return Ok(false);
                }
            }
        }
        previous = *controls.last().expect("a path element has a control point");
    }
    Ok(true)
}
pub(crate) fn flatten(
    path: &BezPath,
    tolerance: f64,
    remaining: &mut ClipLimits,
) -> Result<Vec<Vec<Point>>, ClipError> {
    let mut contours = Vec::new();
    let mut current = Vec::new();
    let mut exceeded = false;
    kurbo::flatten(path.iter(), tolerance, |element| {
        if take(&mut remaining.max_flattened_points, 1, "flattened points").is_err() {
            exceeded = true;
            return;
        }
        match element {
            PathEl::MoveTo(point) => {
                if !current.is_empty() {
                    contours.push(std::mem::take(&mut current));
                }
                current.push(to_point(point));
            }
            PathEl::LineTo(point) => current.push(to_point(point)),
            PathEl::ClosePath => {
                if !current.is_empty() {
                    contours.push(std::mem::take(&mut current));
                }
            }
            _ => unreachable!("kurbo flatten produces lines"),
        }
    });
    if exceeded {
        return Err(ClipError::LimitExceeded("flattened points"));
    }
    if !current.is_empty() {
        contours.push(current);
    }
    for contour in &mut contours {
        contour.dedup();
        if contour.len() > 1 && contour.first() == contour.last() {
            contour.pop();
        }
    }
    contours.retain(|c| c.len() >= 3);
    if contours
        .iter()
        .flatten()
        .any(|p| !p.x.is_finite() || !p.y.is_finite())
    {
        return Err(invalid("flattened point"));
    }
    Ok(contours)
}

#[derive(Clone, Copy)]
struct Edge {
    a: Point,
    b: Point,
    target: bool,
}
impl Edge {
    fn x(self, y: f64) -> f64 {
        self.a.x + (self.b.x - self.a.x) * ((y - self.a.y) / (self.b.y - self.a.y))
    }
    fn winding(self) -> i32 {
        if self.b.y > self.a.y { 1 } else { -1 }
    }
}

/// Horizontal trapezoid decomposition handles compound holes and self-overlap.
/// Every vertex and edge intersection is a band boundary, so edge ordering is
/// constant inside a band. Target and source winding are evaluated together.
///
/// `targets` are the target outlines, all wound the same way. The fragments
/// are the paint inside them, or outside every one of them when `keep_inside`
/// is false.
fn clip_compound(
    targets: &[&[Point]],
    keep_inside: bool,
    contours: &[Vec<Point>],
    evenodd: bool,
    limits: &mut ClipLimits,
) -> Result<Vec<Vec<Point>>, ClipError> {
    let mut edges = Vec::new();
    let mut levels = Vec::new();
    for (contour, target) in contours
        .iter()
        .map(|c| (c.as_slice(), false))
        .chain(targets.iter().map(|c| (*c, true)))
    {
        for i in 0..contour.len() {
            let (a, b) = (contour[i], contour[(i + 1) % contour.len()]);
            levels.push(a.y);
            if a.y != b.y {
                edges.push(Edge { a, b, target });
            }
        }
    }
    let pairs = edges
        .len()
        .checked_mul(edges.len().saturating_sub(1))
        .ok_or(ClipError::LimitExceeded("intersection work"))?
        / 2;
    if !keep_inside {
        // A cut that its own estimate cannot afford is refused before any of
        // its work is done: the pairs, and a scan of every edge for each band
        // between the heights of the vertices (the bands can only be more).
        let mut heights = levels.clone();
        heights.sort_by(f64::total_cmp);
        heights.dedup();
        let scans = edges.len().saturating_mul(heights.len().saturating_sub(1));
        if pairs.saturating_add(scans) > limits.max_work {
            return Err(ClipError::LimitExceeded("intersection work"));
        }
    }
    take(&mut limits.max_work, pairs, "intersection work")?;
    for (i, first) in edges.iter().enumerate() {
        for second in &edges[i + 1..] {
            let (dx, dy) = (first.b.x - first.a.x, first.b.y - first.a.y);
            let (ex, ey) = (second.b.x - second.a.x, second.b.y - second.a.y);
            let den = dx * ey - dy * ex;
            if !den.is_finite() {
                return Err(invalid("intersection range"));
            }
            if den == 0.0 {
                continue;
            }
            let (x, y) = (second.a.x - first.a.x, second.a.y - first.a.y);
            let t = (x * ey - y * ex) / den;
            let u = (x * dy - y * dx) / den;
            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                levels.push(first.a.y + t * dy);
            }
        }
    }
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    let mut output = Vec::new();
    for band in levels.windows(2) {
        take(&mut limits.max_work, edges.len(), "scan work")?;
        let y = band[0] + (band[1] - band[0]) / 2.0;
        if y == band[0] || y == band[1] {
            continue;
        }
        let mut active = edges
            .iter()
            .copied()
            .filter(|e| y > e.a.y.min(e.b.y) && y < e.a.y.max(e.b.y))
            .collect::<Vec<_>>();
        active.sort_by(|a, b| a.x(y).total_cmp(&b.x(y)));
        let (mut source, mut target) = (0_i32, 0_i32);
        for pair in active.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.target {
                target += left.winding();
            } else {
                source += left.winding();
            }
            let painted = if evenodd {
                source % 2 != 0
            } else {
                source != 0
            };
            if painted && (target != 0) == keep_inside && left.x(y) < right.x(y) {
                take(&mut limits.max_output_vertices, 4, "output vertices")?;
                output.push(vec![
                    Point::new(left.x(band[0]), band[0]),
                    Point::new(right.x(band[0]), band[0]),
                    Point::new(right.x(band[1]), band[1]),
                    Point::new(left.x(band[1]), band[1]),
                ]);
            }
        }
    }
    Ok(output)
}

/// Whether a region's contour is convex. A prepared region is simple and
/// wound with a positive area, so it is convex when no corner turns the other
/// way (straight corners are allowed).
fn convex_region(contour: &[Point]) -> bool {
    let count = contour.len();
    count >= 3
        && (0..count).all(|i| {
            let (a, b, c) = (
                contour[i],
                contour[(i + 1) % count],
                contour[(i + 2) % count],
            );
            (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x) >= 0.0
        })
}

/// Cut each outline of a paint by every edge of a convex region in turn
/// (Sutherland-Hodgman) and keep the outlines. Each point inside the region
/// is wound by a cut outline as by the outline, so the paint keeps its fill
/// rule and its holes; along the region's edges a cut outline may run back
/// over itself, which covers nothing. `region` is a prepared region's
/// contour: convex and wound with a positive area, so its inside is on the
/// left of each edge. Only adds, subtracts, multiplies and divides: the same
/// bits on every host. An outline left with fewer than three distinct points,
/// or with all of them on one line, paints nothing and is dropped.
pub(crate) fn clip_convex(
    region: &[Point],
    contours: &[Vec<Point>],
    limits: &mut ClipLimits,
) -> Result<Vec<Vec<Point>>, ClipError> {
    let mut output = Vec::new();
    for contour in contours {
        let mut points = contour.clone();
        for index in 0..region.len() {
            if points.is_empty() {
                break;
            }
            let (a, b) = (region[index], region[(index + 1) % region.len()]);
            take(&mut limits.max_work, points.len(), "convex clip work")?;
            let side = |p: Point| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
            let mut kept = Vec::with_capacity(points.len() + 2);
            for (i, &current) in points.iter().enumerate() {
                let previous = points[(i + points.len() - 1) % points.len()];
                let (before, after) = (side(previous), side(current));
                // Strictly on both sides: a point on the edge is kept as it is.
                if (before < 0.0 && after > 0.0) || (before > 0.0 && after < 0.0) {
                    let t = before / (before - after);
                    kept.push(Point::new(
                        previous.x + (current.x - previous.x) * t,
                        previous.y + (current.y - previous.y) * t,
                    ));
                }
                if after >= 0.0 {
                    kept.push(current);
                }
            }
            points = kept;
        }
        points.dedup();
        while points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() < 3 || collinear(&points) {
            continue;
        }
        if points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            return Err(invalid("convex clip point"));
        }
        take(
            &mut limits.max_output_vertices,
            points.len(),
            "output vertices",
        )?;
        output.push(points);
    }
    Ok(output)
}

/// Whether every point lies on the line through the first point and the next
/// point apart from it.
fn collinear(points: &[Point]) -> bool {
    let a = points[0];
    let Some(&b) = points.iter().find(|&&p| p != a) else {
        return true;
    };
    points
        .iter()
        .all(|p| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) == 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }
    fn region() -> PreparedRegion {
        PreparedRegion::new(&[p(0., 0.), p(10., 0.), p(10., 10.), p(0., 10.)]).unwrap()
    }
    fn options() -> ClipOptions<'static> {
        ClipOptions {
            tolerance: 0.001,
            id_prefix: "clip-test",
            limits: ClipLimits {
                max_nodes: 1000,
                max_path_elements: 100_000,
                max_flattened_points: 100_000,
                max_work: 10_000_000,
                max_output_vertices: 100_000,
            },
        }
    }
    fn paths(element: &Element, outer: Affine, result: &mut Vec<BezPath>) {
        let transform = outer * transform(element.attribute("transform")).unwrap();
        if element.name() == "path" {
            let mut path = BezPath::from_svg(element.attribute("d").unwrap()).unwrap();
            path.apply_affine(transform);
            result.push(path);
        }
        if element.name() != "defs" {
            for node in element.children() {
                if let Node::Element(child) = node {
                    paths(child, transform, result);
                }
            }
        }
    }
    fn output_paths(element: &Element) -> Vec<BezPath> {
        let mut result = vec![];
        paths(element, Affine::IDENTITY, &mut result);
        result
    }
    #[test]
    fn crossing_compound_hole_keeps_evenodd_and_nonzero_semantics() {
        for (rule, inside_winding) in [
            ("evenodd", "M2 2L8 2L8 8L2 8Z"),
            ("nonzero", "M2 2L2 8L8 8L8 2Z"),
        ] {
            let element = Element::new("path")
                .attr("d", format!("M-2 -2L12 -2L12 12L-2 12Z {inside_winding}"))
                .attr("fill", "#123456")
                .attr("fill-rule", rule)
                .attr("fill-opacity", "0.4");
            let clipped = clip_element(&element, &region(), &[], options()).unwrap();
            let paths = output_paths(&clipped);
            assert_eq!(paths.len(), 1);
            assert!((paths[0].area().abs() - 64.0).abs() < 1e-8);
            assert_eq!(paths[0].winding(kurbo::Point::new(5., 5.)), 0);
            assert_ne!(paths[0].winding(kurbo::Point::new(1., 1.)), 0);
        }
        let self_cross = Element::new("path")
            .attr("d", "M-2 -2L12 12L-2 12L12 -2Z")
            .attr("fill", "red");
        let clipped = clip_element(&self_cross, &region(), &[], options()).unwrap();
        assert!((output_paths(&clipped)[0].area().abs() - 50.0).abs() < 1e-8);
        let concave = PreparedRegion::new(&[
            p(0., 0.),
            p(4., 0.),
            p(4., 1.),
            p(1., 1.),
            p(1., 4.),
            p(0., 4.),
        ])
        .unwrap();
        let cover = Element::new("rect")
            .attr("x", "-1")
            .attr("y", "-1")
            .attr("width", "6")
            .attr("height", "6");
        let clipped = output_paths(&clip_element(&cover, &concave, &[], options()).unwrap());
        assert!((clipped[0].area().abs() - 7.0).abs() < 1e-8);
        assert_eq!(clipped[0].winding(kurbo::Point::new(2., 2.)), 0);
        let open = Element::new("path").attr("d", "M3.5 0.5L0.5 0.5L0.5 3.5");
        let clipped = output_paths(&clip_element(&open, &concave, &[], options()).unwrap());
        assert!((clipped[0].area().abs() - 2.5).abs() < 1e-8);
    }
    #[test]
    fn stroke_caps_dashes_and_curves_clip_the_painted_silhouette() {
        let line = Element::new("path")
            .attr("d", "M-2 5 L12 5")
            .attr("fill", "none")
            .attr("stroke", "red")
            .attr("stroke-width", "2")
            .attr("stroke-linecap", "round");
        let clipped = clip_element(&line, &region(), &[], options()).unwrap();
        let paths = output_paths(&clipped);
        assert!((paths[0].area().abs() - 20.0).abs() < 0.01);
        let dashed = line.clone().attr("stroke-dasharray", "2 2");
        let dashed = output_paths(&clip_element(&dashed, &region(), &[], options()).unwrap());
        assert!(dashed[0].area().abs() < 20.0);
        let curve = Element::new("path")
            .attr("d", "M-2 3 Q5 -3 12 3 C15 5 8 12 5 8 A3 3 0 0 1 -2 3Z")
            .attr("fill", "blue");
        let curves = output_paths(&clip_element(&curve, &region(), &[], options()).unwrap());
        assert!(!curves.is_empty());
        for path in curves {
            let points = flatten(&path, 0.001, &mut options().limits).unwrap();
            assert!(points.iter().flatten().all(|&p| region().contains(p)));
        }
    }
    #[test]
    fn inside_tree_is_unchanged_and_transformed_paint_keeps_original_gradient_box() {
        let mut inside = Element::new("g")
            .attr("opacity", "0.6")
            .attr("transform", "translate(1 1)");
        inside.push(
            Element::new("circle")
                .attr("cx", "3")
                .attr("cy", "3")
                .attr("r", "1")
                .attr("fill", "red"),
        );
        assert_eq!(
            clip_element(&inside, &region(), &[], options()).unwrap(),
            inside
        );
        let gradient = Element::new("linearGradient")
            .attr("id", "field")
            .attr("x2", "0.2")
            .attr("y2", "1");
        let mut group = Element::new("g")
            .attr("transform", "translate(1 1)")
            .attr("opacity", "0.7");
        group.push(
            Element::new("rect")
                .attr("x", "-2")
                .attr("y", "-2")
                .attr("width", "10")
                .attr("height", "10")
                .attr("transform", "scale(2)")
                .attr("fill", "url(#field)"),
        );
        let clipped = clip_element(&group, &region(), &[gradient], options()).unwrap();
        let paths = output_paths(&clipped);
        assert!((paths[0].area().abs() - 100.0).abs() < 1e-8);
        let mut definitions = BTreeMap::new();
        collect_definitions(&clipped, &mut definitions, &mut 1000, 0).unwrap();
        let gradient = definitions.get("clip-test-paint-0").unwrap();
        assert_eq!(gradient.attribute("gradientUnits"), Some("userSpaceOnUse"));
        assert_eq!(
            gradient.attribute("gradientTransform"),
            Some("matrix(10 0 0 10 -2 -2)")
        );
        assert_eq!(clipped.attribute("opacity"), Some("0.7"));
    }
    /// The paths of an output with the fill rule each one is painted with.
    fn rule_paths(element: &Element, outer: Affine, result: &mut Vec<(BezPath, bool)>) {
        let transform = outer * transform(element.attribute("transform")).unwrap();
        if element.name() == "path" {
            let mut path = BezPath::from_svg(element.attribute("d").unwrap()).unwrap();
            path.apply_affine(transform);
            result.push((path, element.attribute("fill-rule") == Some("evenodd")));
        }
        if element.name() != "defs" {
            for node in element.children() {
                if let Node::Element(child) = node {
                    rule_paths(child, transform, result);
                }
            }
        }
    }
    fn painted_at(paths: &[(BezPath, bool)], x: f64, y: f64) -> bool {
        paths.iter().any(|(path, evenodd)| {
            let winding = path.winding(kurbo::Point::new(x, y));
            if *evenodd {
                winding % 2 != 0
            } else {
                winding != 0
            }
        })
    }
    fn clipped_gradient(clipped: &Element) -> Element {
        let mut definitions = BTreeMap::new();
        collect_definitions(clipped, &mut definitions, &mut 1000, 0).unwrap();
        (*definitions.get("clip-test-paint-0").unwrap()).clone()
    }
    #[test]
    fn radial_gradient_of_a_clipped_shape_keeps_the_box_of_the_whole_shape() {
        // The aquatint face: a radial gradient in the units of the shape's box.
        let gradient = Element::new("radialGradient")
            .attr("id", "aquatint")
            .attr("cx", "25%")
            .attr("cy", "25%")
            .attr("r", "61.5%")
            .attr("spreadMethod", "reflect")
            .attr("gradientTransform", "rotate(10)");
        let mut group = Element::new("g").attr("transform", "translate(1 1)");
        group.push(
            Element::new("rect")
                .attr("x", "-2")
                .attr("y", "-2")
                .attr("width", "10")
                .attr("height", "20")
                .attr("transform", "scale(2 1)")
                .attr("fill", "url(#aquatint)"),
        );
        let clipped = clip_element(&group, &region(), &[gradient], options()).unwrap();
        let paths = output_paths(&clipped);
        assert_eq!(paths.len(), 1);
        assert!((paths[0].area().abs() - 100.0).abs() < 1e-8);
        let copy = clipped_gradient(&clipped);
        assert_eq!(copy.name(), "radialGradient");
        assert_eq!(copy.attribute("gradientUnits"), Some("userSpaceOnUse"));
        // The box of the whole rect (-2, -2, 10 by 20), not of the fragment.
        let expected =
            Affine::new([10., 0., 0., 20., -2., -2.]) * Affine::rotate(10f64.to_radians());
        assert_eq!(
            copy.attribute("gradientTransform"),
            Some(matrix_attribute(expected).as_str())
        );
        assert_eq!(copy.attribute("cx"), Some("0.25"));
        assert_eq!(copy.attribute("cy"), Some("0.25"));
        assert_eq!(copy.attribute("r"), Some("0.615"));
        assert_eq!(copy.attribute("fx"), None);
        assert_eq!(copy.attribute("spreadMethod"), Some("reflect"));

        // The focus and its radius are written in the same units.
        let focused = Element::new("radialGradient")
            .attr("id", "aquatint")
            .attr("fx", "10%")
            .attr("fy", "0.2")
            .attr("fr", "5%");
        let clipped = clip_element(&group, &region(), &[focused], options()).unwrap();
        let copy = clipped_gradient(&clipped);
        assert_eq!(copy.attribute("cx"), Some("0.5"));
        assert_eq!(copy.attribute("r"), Some("0.5"));
        assert_eq!(copy.attribute("fx"), Some("0.1"));
        assert_eq!(copy.attribute("fy"), Some("0.2"));
        assert_eq!(copy.attribute("fr"), Some("0.05"));
        assert_eq!(
            copy.attribute("gradientTransform"),
            Some("matrix(10 0 0 20 -2 -2)")
        );
    }
    #[test]
    fn radial_gradient_attributes_follow_its_template() {
        let mut template = Element::new("radialGradient")
            .attr("id", "template")
            .attr("cx", "10%")
            .attr("fx", "30%")
            .attr("spreadMethod", "repeat")
            .attr("gradientTransform", "scale(2)");
        template.push(Element::new("stop").attr("offset", "0"));
        let linear = Element::new("linearGradient")
            .attr("id", "line")
            .attr("x1", "0.9")
            .attr("href", "#template");
        let derived = Element::new("radialGradient")
            .attr("id", "derived")
            .attr("r", "30%")
            .attr("href", "#template");
        let shape = |paint: &str| {
            Element::new("rect")
                .attr("x", "-2")
                .attr("y", "-2")
                .attr("width", "10")
                .attr("height", "10")
                .attr("fill", paint)
        };
        let definitions = [template, linear, derived];
        let clipped =
            clip_element(&shape("url(#derived)"), &region(), &definitions, options()).unwrap();
        let copy = clipped_gradient(&clipped);
        assert_eq!(copy.attribute("href"), Some("#template"));
        assert_eq!(copy.attribute("cx"), Some("0.1"));
        assert_eq!(copy.attribute("cy"), Some("0.5"));
        assert_eq!(copy.attribute("r"), Some("0.3"));
        assert_eq!(copy.attribute("fx"), Some("0.3"));
        assert_eq!(copy.attribute("fy"), None);
        assert_eq!(copy.attribute("spreadMethod"), Some("repeat"));
        assert_eq!(
            copy.attribute("gradientTransform"),
            Some("matrix(20 0 0 20 -2 -2)")
        );
        // A linear gradient takes the units, transform and spread of a radial
        // template, but none of its geometry.
        let clipped =
            clip_element(&shape("url(#line)"), &region(), &definitions, options()).unwrap();
        let copy = clipped_gradient(&clipped);
        assert_eq!(copy.name(), "linearGradient");
        assert_eq!(copy.attribute("x1"), Some("0.9"));
        assert_eq!(copy.attribute("x2"), Some("1"));
        assert_eq!(copy.attribute("cx"), None);
        assert_eq!(copy.attribute("spreadMethod"), Some("repeat"));
        // A template in user space leaves the paint as it is.
        let user = Element::new("radialGradient")
            .attr("id", "user")
            .attr("gradientUnits", "userSpaceOnUse");
        let follows = Element::new("radialGradient")
            .attr("id", "follows")
            .attr("xlink:href", "#user");
        let clipped = clip_element(
            &shape("url(#follows)"),
            &region(),
            &[user, follows],
            options(),
        )
        .unwrap();
        assert_eq!(clipped.children().len(), 1);
        let Node::Element(path) = &clipped.children()[0] else {
            panic!("a path")
        };
        assert_eq!(path.attribute("fill"), Some("url(#follows)"));
        // A loop of templates is refused, not followed for ever.
        let a = Element::new("radialGradient")
            .attr("id", "a")
            .attr("href", "#b");
        let b = Element::new("radialGradient")
            .attr("id", "b")
            .attr("href", "#a");
        assert!(matches!(
            clip_element(&shape("url(#a)"), &region(), &[a, b], options()),
            Err(ClipError::Invalid(_))
        ));
        // A negative radius is not a gradient.
        let negative = Element::new("radialGradient")
            .attr("id", "negative")
            .attr("r", "-1");
        assert!(matches!(
            clip_element(&shape("url(#negative)"), &region(), &[negative], options()),
            Err(ClipError::Invalid(_))
        ));
    }

    /// A paint of many small outlines across the region's right edge, with an
    /// outer square that has a hole: enough edges that the trapezoids of the
    /// whole paint cost more than `max_work` below.
    fn many_outlines(evenodd: bool) -> Element {
        let hole = if evenodd {
            "M3 3L7 3L7 6L3 6Z"
        } else {
            "M3 3L3 6L7 6L7 3Z"
        };
        let mut d = format!("M-2 -2L12 -2L12 7L-2 7Z {hole}");
        for i in 0..120 {
            let y = 7.2 + f64::from(i) * 0.02;
            d.push_str(&format!(" M9 {y}L11 {}L9 {}Z", y + 0.008, y + 0.016));
        }
        let mut element = Element::new("path").attr("d", d).attr("fill", "#123456");
        if evenodd {
            element.set_attr("fill-rule", "evenodd");
        }
        element
    }
    fn tight() -> ClipOptions<'static> {
        let mut options = options();
        options.tolerance = 0.1;
        options.limits.max_work = 40_000;
        options
    }
    #[test]
    fn an_exhausted_clip_in_a_convex_region_cuts_each_outline_instead() {
        for evenodd in [true, false] {
            let element = many_outlines(evenodd);
            // With room enough, the trapezoids are written as before.
            let roomy = clip_element(&element, &region(), &[], options()).unwrap();
            let mut trapezoids = vec![];
            rule_paths(&roomy, Affine::IDENTITY, &mut trapezoids);
            assert_eq!(trapezoids.len(), 1);
            assert!(!trapezoids[0].1);
            let covered = trapezoids[0].0.area().abs();
            assert!((covered - (70.0 - 12.0 + 120.0 * 0.012)).abs() < 1e-6);
            assert!(matches!(
                clip_element(&element, &region(), &[], {
                    let mut once = tight();
                    once.limits.max_output_vertices = 0;
                    once
                }),
                Err(ClipError::LimitExceeded(_))
            ));

            let clipped = clip_element(&element, &region(), &[], tight()).unwrap();
            let mut paths = vec![];
            rule_paths(&clipped, Affine::IDENTITY, &mut paths);
            assert_eq!(paths.len(), 1);
            // The paint keeps its own rule and covers what the trapezoids did.
            assert_eq!(paths[0].1, evenodd);
            assert!(painted_at(&paths, 1.0, 1.0));
            assert!(!painted_at(&paths, 5.0, 4.5), "the hole stays open");
            assert!(painted_at(&paths, 9.5, 7.2 + 0.008));
            assert!(!painted_at(&paths, 9.5, 7.2 + 0.018));
            for (x, y) in [
                (0.5, 0.5),
                (5.0, 4.5),
                (9.9, 9.0 + 0.008),
                (9.5, 7.2 + 0.008),
            ] {
                assert_eq!(painted_at(&paths, x, y), painted_at(&trapezoids, x, y));
            }
            // Signed: an evenodd hole is wound as the square, so it counts twice.
            let signed = paths[0].0.area().abs();
            let hole = if evenodd { 2.0 * 12.0 } else { 0.0 };
            assert!((signed - covered - hole).abs() < 1e-6);
            for element in paths[0].0.elements() {
                if let PathEl::MoveTo(p) | PathEl::LineTo(p) = *element {
                    assert!((0.0..=10.0).contains(&p.x) && (0.0..=10.0).contains(&p.y));
                }
            }
        }
    }
    #[test]
    fn an_exhausted_clip_outside_a_convex_region_stays_a_diagnostic() {
        let concave = PreparedRegion::new(&[
            p(0., 0.),
            p(10., 0.),
            p(10., 10.),
            p(5., 10.),
            p(5., 5.),
            p(0., 5.),
        ])
        .unwrap();
        assert!(matches!(
            clip_element(&many_outlines(true), &concave, &[], tight()),
            Err(ClipError::LimitExceeded(_))
        ));
        // A budget the trapezoids do not spend is not tried again.
        let mut few = options();
        few.limits.max_path_elements = 10;
        assert!(matches!(
            clip_element(&many_outlines(true), &region(), &[], few),
            Err(ClipError::LimitExceeded("path elements"))
        ));
        // The cut outlines have their own budget.
        let mut none = tight();
        none.limits.max_output_vertices = 40;
        assert!(matches!(
            clip_element(&many_outlines(true), &region(), &[], none),
            Err(ClipError::LimitExceeded(_))
        ));
    }
    #[test]
    fn convex_regions_and_cut_outlines() {
        let square = region();
        assert!(convex_region(square.contour()));
        let straight =
            PreparedRegion::new(&[p(0., 0.), p(5., 0.), p(10., 0.), p(10., 10.), p(0., 10.)])
                .unwrap();
        assert!(convex_region(straight.contour()));
        let notched =
            PreparedRegion::new(&[p(0., 0.), p(10., 0.), p(5., 2.), p(10., 10.), p(0., 10.)])
                .unwrap();
        assert!(!convex_region(notched.contour()));
        // Given wound the other way, a prepared region is still convex.
        let reversed =
            PreparedRegion::new(&[p(0., 10.), p(10., 10.), p(10., 0.), p(0., 0.)]).unwrap();
        assert!(convex_region(reversed.contour()));

        let mut limits = options().limits;
        let cut = |contours: &[Vec<Point>], limits: &mut ClipLimits| {
            clip_convex(square.contour(), contours, limits).unwrap()
        };
        // Outside, or only touching an edge from outside: nothing is painted.
        let outside = vec![p(11., 1.), p(12., 1.), p(12., 2.)];
        let touching = vec![p(10., 1.), p(12., 1.), p(12., 3.), p(10., 3.)];
        let point = vec![p(10., 10.), p(11., 10.), p(11., 11.)];
        assert!(cut(&[outside, touching, point], &mut limits).is_empty());
        // Inside: unchanged. Across: cut at the edge, wound as it was.
        let inside = vec![p(1., 1.), p(2., 1.), p(2., 2.)];
        assert_eq!(
            cut(std::slice::from_ref(&inside), &mut limits),
            vec![inside]
        );
        for clockwise in [false, true] {
            let mut across = vec![p(8., 2.), p(12., 2.), p(12., 4.), p(8., 4.)];
            if clockwise {
                across.reverse();
            }
            let pieces = cut(&[across.clone()], &mut limits);
            assert_eq!(pieces.len(), 1);
            let area = |c: &[Point]| {
                (0..c.len())
                    .map(|i| {
                        let (a, b) = (c[i], c[(i + 1) % c.len()]);
                        a.x * b.y - b.x * a.y
                    })
                    .sum::<f64>()
                    / 2.0
            };
            assert_eq!(area(&pieces[0]), area(&across) / 2.0);
            assert!(pieces[0].iter().all(|q| q.x <= 10.0));
        }
        // A corner outside two edges at once is cut by both.
        let corner = vec![p(8., 8.), p(12., 8.), p(12., 12.), p(8., 12.)];
        let pieces = cut(&[corner], &mut limits);
        assert_eq!(pieces[0].len(), 4);
        // The work and the vertices are taken from the limits.
        let before = options().limits;
        assert!(limits.max_work < before.max_work);
        assert!(limits.max_output_vertices < before.max_output_vertices);
        let mut spent = before;
        spent.max_output_vertices = 3;
        assert_eq!(
            clip_convex(
                square.contour(),
                &[vec![p(8., 2.), p(12., 2.), p(12., 4.), p(8., 4.)]],
                &mut spent
            ),
            Err(ClipError::LimitExceeded("output vertices"))
        );
    }
    #[test]
    fn unsupported_geometry_and_exhausted_work_are_diagnostics() {
        let bad = Element::new("use").attr("href", "#missing");
        assert!(matches!(
            clip_element(&bad, &region(), &[], options()),
            Err(ClipError::Unsupported(_))
        ));
        let shape = Element::new("circle")
            .attr("cx", "0")
            .attr("cy", "0")
            .attr("r", "4");
        assert!(matches!(
            clip_element(
                &shape.clone().attr("filter", "url(#noise)"),
                &region(),
                &[],
                options()
            ),
            Err(ClipError::Unsupported(_))
        ));
        let mut limited = options();
        limited.limits.max_work = 0;
        assert!(matches!(
            clip_element(&shape, &region(), &[], limited),
            Err(ClipError::LimitExceeded(_))
        ));
        assert!(matches!(
            clip_element(
                &shape.attr("transform", "scale(0)"),
                &region(),
                &[],
                options()
            ),
            Err(ClipError::Invalid(_))
        ));
    }
}
