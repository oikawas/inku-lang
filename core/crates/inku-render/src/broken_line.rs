//! Broken lines of the hand tools (render engine 114).
//!
//! A dotted, dashed or dash-dot stroke of a hand tool is its solid stroke cut
//! across: everything the tool laid along the line (its band, its streaks and
//! ridges, its rim, its grain) is kept inside the dashes and removed between
//! them. The stroke is performed first, as the solid one is, so its place, its
//! sway and its random draws are those of the solid line. The dashes follow
//! the length of the performed centreline, and they are cut as geometry: no
//! mask or clip is added, so every profile and every reader draws the same.
//!
//! The technical pen and the rotring dash their own line (`marks::style_dash`),
//! and the computer keeps its cells.

use kurbo::StrokeOpts;

use inku_score::math::DetFloat;

use crate::compat_clip::{ClipLimits, Style, clip_convex, flatten, shape_path};
use crate::stroke::StrokeSample;
use crate::svg::{Element, Node, format_number};
use crate::types::{Instruction, LineStyle, Point, Primitive, Weight};

/// Whether the mark's stroke is cut into dashes: a broken style of a hand
/// tool. A point is a dot already.
pub(crate) fn cuts(instruction: &Instruction) -> bool {
    instruction.style != LineStyle::Solid
        && instruction.primitive != Primitive::Point
        && instruction.weight != Weight::Computer
        && !instruction.weight.is_geometric_pen()
}

/// The lengths of the dashes and the gaps in turn, for a stroke of `width`
/// (in units of a 1,000-unit short side). A dot is about as long as the line
/// is wide and a dash some times that. A thin line keeps the least lengths, so
/// that a gap is still about four pixels on a picture of 300.
pub(crate) fn lengths(style: LineStyle, width: f64) -> Vec<f64> {
    let dot = (4.0 + 0.7 * width).max(width);
    let dot_gap = (12.0 + 0.5 * width).max(1.4 * width);
    let dash = (26.0 + width).max(3.5 * width);
    let dash_gap = (16.0 + 0.6 * width).max(1.6 * width);
    match style {
        LineStyle::Solid => Vec::new(),
        LineStyle::Dotted => vec![dot, dot_gap],
        LineStyle::Dashed => vec![dash, dash_gap],
        LineStyle::DashDot => vec![dash, dot_gap, dot, dot_gap],
    }
}

/// How much shorter than its own lengths a pattern may be drawn to fit a short
/// line. A line too short for one gap at this size stays whole.
const SMALLEST_FIT: f64 = 0.4;

/// The dashes along a stroke of `total` length, as their starts and ends. An
/// open stroke begins and ends with a dash and a closed one carries whole
/// periods, so the pattern is stretched or shrunk to fit. `None` where the
/// stroke is too short to break.
fn intervals(pattern: &[f64], total: f64, closed: bool) -> Option<Vec<(f64, f64)>> {
    let period = pattern.iter().sum::<f64>();
    if pattern.len() < 2 || !period.is_finite() || period <= 0.0 || !total.is_finite() {
        return None;
    }
    let tail = if closed { 0.0 } else { pattern[0] };
    let periods = ((total - tail) / period).round().max(1.0);
    let fit = total / (periods * period + tail);
    if fit < SMALLEST_FIT {
        return None;
    }
    let mut dashes = Vec::new();
    let mut at = 0.0;
    for _ in 0..periods as usize {
        for pair in pattern.chunks(2) {
            dashes.push((at, at + pair[0] * fit));
            at += (pair[0] + pair[1]) * fit;
        }
    }
    if !closed {
        dashes.push((at, total));
    }
    Some(dashes)
}

/// How far from the centreline a tool lays its paint, in widths of the stroke:
/// the band with its swells, and the pits an etched line leaves beside it.
const fn paint_reach(weight: Weight) -> f64 {
    match weight {
        Weight::Etching => 2.6,
        _ => 0.8,
    }
}

/// The turn past which one dash is cut by more than one convex piece.
const PIECE_TURN: f64 = 100.0;

/// The convex pieces that hold the dashes of one stroke.
pub(crate) struct Dashes {
    pieces: Vec<Vec<Point>>,
    tolerance: f64,
}

/// A centreline measured by its length.
struct Course<'a> {
    samples: &'a [StrokeSample],
    /// The length up to each sample, and the whole length after the last.
    lengths: Vec<f64>,
    closed: bool,
}

impl<'a> Course<'a> {
    fn new(samples: &'a [StrokeSample], closed: bool) -> Self {
        let mut lengths = Vec::with_capacity(samples.len() + 1);
        let mut total = 0.0;
        for index in 0..samples.len() {
            lengths.push(total);
            if index + 1 < samples.len() || closed {
                let (a, b) = (
                    samples[index].point,
                    samples[(index + 1) % samples.len()].point,
                );
                total += (b.x - a.x).dhypot(b.y - a.y);
            }
        }
        lengths.push(total);
        Self {
            samples,
            lengths,
            closed,
        }
    }

    fn total(&self) -> f64 {
        self.lengths[self.lengths.len() - 1]
    }

    /// The sample at or before the length `at`, and how far the place is
    /// towards the next.
    fn place(&self, at: f64) -> (usize, f64) {
        let last = if self.closed {
            self.samples.len() - 1
        } else {
            self.samples.len() - 2
        };
        let index = self.lengths[..=last]
            .partition_point(|length| *length <= at)
            .saturating_sub(1);
        let span = self.lengths[index + 1] - self.lengths[index];
        let share = if span > 0.0 {
            ((at - self.lengths[index]) / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (index, share)
    }

    fn at(&self, at: f64) -> Point {
        let at = if self.closed {
            at.rem_euclid(self.total())
        } else {
            at
        };
        let (index, share) = self.place(at);
        let (a, b) = (
            self.samples[index].point,
            self.samples[(index + 1) % self.samples.len()].point,
        );
        Point::new(a.x + (b.x - a.x) * share, a.y + (b.y - a.y) * share)
    }

    /// The direction of travel about `at`, taken over `reach` on both sides so
    /// that a tremor does not turn a cut.
    fn direction(&self, at: f64, reach: f64) -> Point {
        let (from, to) = if self.closed {
            (at - reach, at + reach)
        } else {
            ((at - reach).max(0.0), (at + reach).min(self.total()))
        };
        let (a, b) = (self.at(from), self.at(to));
        let length = (b.x - a.x).dhypot(b.y - a.y);
        if length > 1.0e-9 {
            Point::new((b.x - a.x) / length, (b.y - a.y) / length)
        } else {
            Point::new(1.0, 0.0)
        }
    }
}

/// The convex hull of `points`, wound with a positive area.
fn hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    let half = |points: &mut dyn Iterator<Item = Point>| {
        let mut chain: Vec<Point> = Vec::new();
        for p in points {
            while let [.., a, b] = chain[..]
                && (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) <= 0.0
            {
                chain.pop();
            }
            chain.push(p);
        }
        chain.pop();
        chain
    };
    let mut hull = half(&mut points.iter().copied());
    hull.extend(half(&mut points.iter().rev().copied()));
    hull
}

impl Dashes {
    /// The dashes of a performed stroke of `width`, or none where it is too
    /// short to break. `intended` is the centreline the hand followed, one
    /// point for each sample. `unit` is the canvas's short side.
    pub(crate) fn along(
        instruction: &Instruction,
        samples: &[StrokeSample],
        intended: &[Point],
        width: f64,
        unit: f64,
        closed: bool,
    ) -> Option<Self> {
        if samples.len() < 2 || unit <= 0.0 {
            return None;
        }
        let scale = unit / 1000.0;
        let pattern = lengths(instruction.style, width / scale)
            .into_iter()
            .map(|length| length * scale)
            .collect::<Vec<_>>();
        let course = Course::new(samples, closed);
        let total = course.total();
        let dashes = intervals(&pattern, total, closed)?;
        let smoothing = (0.5 * width).max(2.0 * scale);
        let mut pieces = Vec::new();
        for (index, &(from, to)) in dashes.iter().enumerate() {
            let mut stops = vec![from];
            stops.extend(
                course.lengths[..samples.len()]
                    .iter()
                    .copied()
                    .filter(|length| *length > from && *length < to),
            );
            stops.push(to);
            let widest = stops
                .iter()
                .map(|stop| samples[course.place(*stop).0].width)
                .fold(width, f64::max);
            let reach = paint_reach(instruction.weight) * widest + 1.5 * scale;
            let sides = |at: f64, ahead: f64| {
                let (p, d) = (course.at(at), course.direction(at, smoothing));
                let p = Point::new(p.x + d.x * ahead, p.y + d.y * ahead);
                [
                    Point::new(p.x - d.y * reach, p.y + d.x * reach),
                    Point::new(p.x + d.y * reach, p.y - d.x * reach),
                ]
            };
            // The stroke's own ends are not cut.
            let mut points = sides(from, if index == 0 && !closed { -reach } else { 0.0 }).to_vec();
            let mut start = course.direction(from, smoothing);
            for (place, &stop) in stops.iter().enumerate().skip(1) {
                let last = place + 1 == stops.len();
                let open_end = last && !closed && index + 1 == dashes.len();
                points.extend(sides(stop, 0.0));
                if open_end {
                    points.extend(sides(stop, reach));
                }
                let direction = course.direction(stop, smoothing);
                let turned = start.x * direction.x + start.y * direction.y;
                if !last && turned < PIECE_TURN.to_radians().dcos() {
                    pieces.push(hull(std::mem::replace(
                        &mut points,
                        sides(stop, 0.0).to_vec(),
                    )));
                    start = direction;
                }
            }
            pieces.push(hull(points));
        }
        pieces.retain(|piece| piece.len() >= 3);
        #[cfg(feature = "geometry-export")]
        if !closed {
            spans::record(&course, intended, &dashes);
        }
        #[cfg(not(feature = "geometry-export"))]
        let _ = intended;
        Some(Self {
            pieces,
            tolerance: unit * 0.000_05,
        })
    }

    /// The stroke drawn as `element`, kept inside the dashes only.
    pub(crate) fn cut(&self, element: Element) -> Element {
        self.visit(element, &Style::default())
    }

    fn visit(&self, element: Element, inherited: &Style) -> Element {
        if element.name() == "defs" {
            let children = element
                .children()
                .iter()
                .map(|node| match node {
                    Node::Element(child) if child.name() == "clipPath" => {
                        Node::Element(self.within(child.clone(), &Style::default()))
                    }
                    node => node.clone(),
                })
                .collect();
            return element.with_children(children);
        }
        // Paint held to the stroke by one of its own clips: the clip is cut.
        if element
            .attribute("clip-path")
            .is_some_and(|clip| clip != "none")
        {
            return element;
        }
        let Ok(style) = inherited.inherit(&element) else {
            debug_assert!(false, "a stroke's own paint has readable attributes");
            return element;
        };
        if element.name() == "g" {
            return self.within(element, &style);
        }
        self.shape(element, &style)
    }

    fn within(&self, element: Element, style: &Style) -> Element {
        let children = element
            .children()
            .iter()
            .filter_map(|node| match node {
                Node::Element(child) => {
                    let child = self.visit(child.clone(), style);
                    let gone = child.name() == "path" && child.attribute("d") == Some("");
                    (!gone).then_some(Node::Element(child))
                }
                Node::Text(_) => Some(node.clone()),
            })
            .collect();
        element.with_children(children)
    }

    /// One painted shape. A small round grain stands or falls whole, by its
    /// centre; anything else is cut at the ends of the dashes. A shape left
    /// with nothing comes back as a path without data.
    fn shape(&self, element: Element, style: &Style) -> Element {
        let mut limits = ClipLimits {
            max_nodes: usize::MAX,
            max_path_elements: usize::MAX,
            max_flattened_points: usize::MAX,
            max_work: usize::MAX,
            max_output_vertices: usize::MAX,
        };
        if element.name() == "circle" {
            let centre = |name| element.attribute(name).and_then(|v| v.parse::<f64>().ok());
            if let (Some(x), Some(y)) = (centre("cx"), centre("cy"))
                && self.holds(Point::new(x, y))
            {
                return element;
            }
            return Element::new("path").attr("d", "");
        }
        let stroked = style.stroke != "none" && style.pen.width > 0.0;
        debug_assert!(
            !(stroked && style.fill != "none"),
            "a stroke's parts are filled or stroked, not both"
        );
        let Ok(mut path) = shape_path(&element, self.tolerance) else {
            debug_assert!(false, "a stroke's parts are plain shapes");
            return element;
        };
        if stroked {
            path = kurbo::stroke(
                path.iter(),
                &style.pen,
                &StrokeOpts::default(),
                self.tolerance,
            );
        }
        let Ok(mut contours) = flatten(&path, self.tolerance, &mut limits) else {
            return element;
        };
        if style.evenodd && !stroked {
            wind_as_rings(&mut contours);
        }
        let mut kept = Vec::new();
        for piece in &self.pieces {
            let near = box_of(piece);
            let meeting = contours
                .iter()
                .filter(|contour| {
                    let own = box_of(contour);
                    own[0] <= near[2] && near[0] <= own[2] && own[1] <= near[3] && near[1] <= own[3]
                })
                .cloned()
                .collect::<Vec<_>>();
            let Ok(cut) = clip_convex(piece, &meeting, &mut limits) else {
                return element;
            };
            kept.extend(cut);
        }
        let d = kept
            .iter()
            .map(|contour| crate::svg::closed_polyline_path(contour))
            .collect::<Vec<_>>()
            .join(" ");
        let (paint, opacity) = if stroked {
            (&style.stroke, &style.stroke_opacity)
        } else {
            (&style.fill, &style.fill_opacity)
        };
        let mut result = Element::new("path").attr("d", d);
        for (name, value) in element.attributes() {
            if !matches!(
                name.as_str(),
                "d" | "points" | "x" | "y" | "x1" | "y1" | "x2" | "y2" | "width" | "height"
            ) && !name.starts_with("stroke")
                && !name.starts_with("fill")
            {
                result.set_attr(name, value);
            }
        }
        result
            .attr("fill", paint)
            .attr(
                "fill-opacity",
                opacity
                    .parse::<f64>()
                    .map_or_else(|_| opacity.clone(), format_number),
            )
            .attr("fill-rule", "nonzero")
            .attr("stroke", "none")
    }

    fn holds(&self, point: Point) -> bool {
        self.pieces.iter().any(|piece| {
            (0..piece.len()).all(|index| {
                let (a, b) = (piece[index], piece[(index + 1) % piece.len()]);
                (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x) >= 0.0
            })
        })
    }
}

fn box_of(points: &[Point]) -> [f64; 4] {
    points.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)],
    )
}

pub(crate) fn signed_area(points: &[Point]) -> f64 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum()
}

/// Wind the two banks of a closed stroke against each other, so that the ring
/// between them is filled by the nonzero rule as it was by the even-odd one.
/// Pieces that overlap at a corner then do not cancel each other.
fn wind_as_rings(contours: &mut [Vec<Point>]) {
    let areas = contours.iter().map(|c| signed_area(c)).collect::<Vec<_>>();
    let Some(outer) = (0..areas.len()).max_by(|a, b| areas[*a].abs().total_cmp(&areas[*b].abs()))
    else {
        return;
    };
    for (index, contour) in contours.iter_mut().enumerate() {
        if (areas[index] > 0.0) != (index == outer) {
            contour.reverse();
        }
    }
}

/// Where the dashes of an open stroke lie along the path the hand was asked to
/// follow: the 3D reader builds its tube from that path.
#[cfg(feature = "geometry-export")]
pub(crate) mod spans {
    use std::cell::RefCell;

    use super::{Course, DetFloat, Point};

    thread_local! {
        /// The dashes of the first open stroke drawn since [`recorded`] began.
        static SPANS: RefCell<Option<Vec<[f64; 2]>>> = const { RefCell::new(None) };
    }

    /// Draw one mark, and the shares of its path's length (0 to 1) its dashes
    /// begin and end at. Empty when its stroke was not cut.
    pub(crate) fn recorded<T>(draw: impl FnOnce() -> T) -> (T, Vec<[f64; 2]>) {
        SPANS.with(|spans| *spans.borrow_mut() = Some(Vec::new()));
        let drawn = draw();
        let spans = SPANS.with(|spans| spans.borrow_mut().take());
        (drawn, spans.unwrap_or_default())
    }

    pub(super) fn record(course: &Course<'_>, intended: &[Point], dashes: &[(f64, f64)]) {
        if intended.len() != course.samples.len() {
            return;
        }
        SPANS.with(|spans| {
            let mut spans = spans.borrow_mut();
            let Some(spans) = spans.as_mut().filter(|spans| spans.is_empty()) else {
                return;
            };
            let mut lengths = vec![0.0];
            for pair in intended.windows(2) {
                let step = (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y);
                lengths.push(lengths[lengths.len() - 1] + step);
            }
            let total = lengths[lengths.len() - 1];
            if total <= 0.0 {
                return;
            }
            // The performed place of a cut, read back along the path beside it.
            let share = |at: f64| {
                let (index, t) = course.place(at);
                let (a, b) = (intended[index], intended[index + 1]);
                let step = lengths[index + 1] - lengths[index];
                let place = Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                let drawn = course.at(at);
                let ahead = if step > 0.0 {
                    ((drawn.x - place.x) * (b.x - a.x) + (drawn.y - place.y) * (b.y - a.y)) / step
                } else {
                    0.0
                };
                ((lengths[index] + step * t + ahead) / total).clamp(0.0, 1.0)
            };
            let mut reached = 0.0;
            for &(from, to) in dashes {
                let (from, to) = (share(from).max(reached), share(to));
                if to > from {
                    spans.push([from, to]);
                    reached = to;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::marks::{MarkContext, render_instruction};
    use crate::types::{CanvasSize, SvgProfile};

    #[test]
    fn a_gap_is_seen_at_every_width_and_a_dot_is_a_dot() {
        for width in [0.5, 2.0, 3.5, 8.0, 27.0, 60.0] {
            let [dot, dot_gap] = lengths(LineStyle::Dotted, width)[..] else {
                panic!("a dot and a gap");
            };
            let [dash, dash_gap] = lengths(LineStyle::Dashed, width)[..] else {
                panic!("a dash and a gap");
            };
            assert!(dot_gap >= 12.0 && dash_gap >= 16.0);
            assert!(dot_gap >= 1.4 * width && dash_gap >= 1.6 * width);
            assert!(dot >= width && dot <= width + 4.0);
            assert!(dash >= 3.0 * dot, "{width}");
        }
    }

    #[test]
    fn the_pattern_fits_the_stroke() {
        let pattern = [30.0, 20.0];
        let open = intervals(&pattern, 800.0, false).unwrap();
        assert_eq!(open[0].0, 0.0);
        assert_eq!(open[open.len() - 1].1, 800.0);
        let closed = intervals(&pattern, 800.0, true).unwrap();
        assert_eq!(closed.len(), 16);
        assert!((closed[15].1 - 780.0).abs() < 1.0e-9);
        assert_eq!(intervals(&pattern, 40.0, false).map(|d| d.len()), Some(2));
        assert_eq!(intervals(&pattern, 30.0, false), None);
    }

    /// Whether the nonzero fill of `rings` covers `at`.
    fn covers(rings: &[Vec<Point>], at: Point) -> bool {
        let mut winding = 0;
        for ring in rings {
            for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if (a.y <= at.y) != (b.y <= at.y)
                    && a.x + (b.x - a.x) * (at.y - a.y) / (b.y - a.y) > at.x
                {
                    winding += if b.y > a.y { 1 } else { -1 };
                }
            }
        }
        winding != 0
    }

    /// The painted outlines of a mark, but its definitions and what they clip:
    /// each shape's rings.
    fn shapes(element: &Element, out: &mut Vec<Vec<Vec<Point>>>) {
        if element.attribute("clip-path").is_some() {
            return;
        }
        for node in element.children() {
            if let Node::Element(child) = node
                && child.name() != "defs"
            {
                shapes(child, out);
            }
        }
        let own = Style::default().inherit(element).unwrap();
        if element.name() != "path" {
            return;
        }
        let mut path = shape_path(element, 0.05).unwrap();
        if own.stroke != "none" {
            path = kurbo::stroke(path.iter(), &own.pen, &StrokeOpts::default(), 0.05);
        }
        let mut limits = ClipLimits {
            max_nodes: usize::MAX,
            max_path_elements: usize::MAX,
            max_flattened_points: usize::MAX,
            max_work: usize::MAX,
            max_output_vertices: usize::MAX,
        };
        let mut rings = flatten(&path, 0.05, &mut limits).unwrap();
        if own.evenodd {
            wind_as_rings(&mut rings);
        }
        out.push(rings);
    }

    /// With one seed, a broken stroke is the solid one where a dash is, and
    /// open between: nothing of the material stays in a gap, and nothing moves.
    #[test]
    fn a_broken_stroke_is_the_solid_stroke_inside_its_dashes() {
        let colors = BTreeMap::new();
        let context = MarkContext {
            canvas: CanvasSize::new(1000.0, 1000.0),
            clip_canvas: None,
            color_map: &colors,
            work_assignment: &colors,
            render_seed: Some(7),
            instruction_seed_override: Some(1234),
            instruction_index: 0,
            mark_index: 0,
            wild: false,
            use_filters: false,
            profile: SvgProfile::Display,
            support: crate::support::DEFAULT_SUPPORT,
            geometry_transform: crate::affine::AffineTransform::identity(),
            oil_fill_pass_limit: crate::fills::MAX_OIL_FILL_PASSES,
            effects: crate::effects::MarkEffects::default(),
        };
        for weight in [
            "pencil",
            "pen",
            "gouache",
            "watercolor",
            "oil_paint",
            "oil_pastel",
            "painting_knife",
            "etching",
        ] {
            for place in [
                r#""primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"thinness":"thick""#,
                r#""primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"surface":{"texture":"sweep"}"#,
                r#""primitive":"arc","center":[0.5,0.5],"radius":0.3,"angle_start":10,"angle_end":200"#,
                r#""primitive":"square","position":[0.2,0.2],"size":[0.6,0.6]"#,
            ] {
                let draw = |style: &str| {
                    let instruction = serde_json::from_str::<Instruction>(&format!(
                        r#"{{{place},"weight":"{weight}","style":"{style}","surface_intensity":"dense"}}"#
                    ))
                    .unwrap();
                    let mut found = Vec::new();
                    shapes(
                        &render_instruction(&instruction, context).unwrap(),
                        &mut found,
                    );
                    found
                };
                let (solid, broken) = (draw("solid"), draw("dashed"));
                let painted =
                    |shapes: &[Vec<Vec<Point>>], at| shapes.iter().any(|rings| covers(rings, at));
                let (mut of_solid, mut of_broken) = (0, 0);
                for x in 0..42 {
                    for y in 0..500 {
                        let at = Point::new(f64::from(x) * 23.3 + 0.37, f64::from(y) * 2.0 + 0.61);
                        let (whole, cut) = (painted(&solid, at), painted(&broken, at));
                        assert!(whole || !cut, "{weight} {place}: paint added at {at:?}");
                        of_solid += u32::from(whole);
                        of_broken += u32::from(cut);
                    }
                }
                let share = f64::from(of_broken) / f64::from(of_solid);
                assert!((0.45..0.8).contains(&share), "{weight} {place}: {share}");
            }
        }
    }
}
