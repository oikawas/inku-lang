//! Colours available to a mark, in paint order. Layer visibility only affects
//! output. All copies and object bodies contribute in paper coordinates.
use crate::mark_geometry::MarkGeometry;
use crate::marks::MarkContext;
use crate::types::{Instruction, InstructionMode, Point, Weight};
use inku_score::math::DetFloat;
use std::cell::RefCell;

struct Shape {
    nonzero: bool,
    color: String,
    paths: Vec<Vec<Point>>,
    closed: bool,
    filled: bool,
    bbox: [f64; 4],
}

impl Shape {
    fn in_bounds(&self, p: Point) -> bool {
        let [x0, y0, x1, y1] = self.bbox;
        x0 <= p.x && p.x <= x1 && y0 <= p.y && p.y <= y1
    }

    fn contains(&self, p: Point) -> bool {
        if self.nonzero {
            return self.filled
                && self
                    .paths
                    .iter()
                    .any(|path| crate::surface_geometry::winding(p, path) != 0);
        }
        self.filled
            && self
                .paths
                .iter()
                .fold(false, |odd, path| odd ^ inside(p, path))
    }
}

#[derive(Default)]
struct History {
    shapes: Vec<Shape>,
    current: Option<usize>,
    replay: Option<usize>,
    margin: f64,
    choices: Vec<Choices>,
    washes: Option<crate::wash::Faces>,
    pending_path: bool,
    // SVG rotation still to apply to a knife plane's local points.
    turn: Option<(Point, f64, f64)>,
}

struct Choices {
    pigment: String,
    edge: Vec<String>,
    interior: Option<Vec<String>>,
}

// Like the mark IDs, mixing is shared by the material painters on one render
// thread. Restore the enclosing picture on return, even on an early error.
thread_local! {
    static HISTORY: RefCell<Option<History>> = const { RefCell::new(None) };
}

/// One drawing's paint history, and with it the sides of its faces
/// ([`crate::face_lines`]).
pub(crate) struct Scope(
    Option<History>,
    #[allow(dead_code)] crate::face_lines::Scope,
);

impl Scope {
    pub(crate) fn enter<'a>(
        unit: f64,
        mut instructions: impl Iterator<Item = &'a Instruction>,
    ) -> Self {
        let mut active = false;
        let water = instructions.any(|i| {
            active |= matches!(i.weight, Weight::PaintingKnife | Weight::OilPaint);
            i.weight == Weight::Watercolor
        });
        let history = (water || active).then(|| History {
            washes: water.then(Default::default),
            margin: 0.02 * unit,
            ..History::default()
        });
        Self(HISTORY.replace(history), crate::face_lines::Scope::enter())
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        HISTORY.set(self.0.take());
    }
}

#[cfg(feature = "geometry-export")]
pub(crate) fn checkpoint() -> usize {
    HISTORY.with_borrow(|h| h.as_ref().map_or(0, |h| h.shapes.len()))
}

// Painting a wider version of an object, or a deferred arc pair, must see
// exactly the marks that were below the first painting.
#[cfg(feature = "geometry-export")]
pub(crate) fn replay(start: Option<usize>) {
    HISTORY.with_borrow_mut(|h| {
        if let Some(h) = h {
            h.replay = start;
            h.current = None;
            h.choices.clear();
        }
    });
}

pub(crate) fn active() -> bool {
    HISTORY.with_borrow(|h| h.is_some())
}

/// The underpainting a watercolour follows, as drawn or as stated.
pub(crate) fn followed(i: &Instruction, stated: bool) -> Option<Vec<Point>> {
    if i.weight != Weight::Watercolor {
        return None;
    }
    HISTORY.with_borrow(|h| h.as_ref()?.washes.as_ref()?.contour(stated))
}

pub(crate) fn undercoat_width(points: &[Point]) -> Option<f64> {
    HISTORY.with_borrow(|h| h.as_ref()?.washes.as_ref()?.width(points))
}

pub(crate) fn mark(geometry: MarkGeometry, instruction: &Instruction, context: MarkContext<'_>) {
    if !active() {
        return;
    }
    HISTORY.with_borrow_mut(|h| {
        let Some(h) = h else { return };
        if let Some(washes) = &mut h.washes {
            washes.select(
                h.replay.unwrap_or(h.shapes.len()),
                geometry,
                instruction,
                context,
            );
        }
    });
    if !instruction.is_outline_face()
        && (instruction.stroke_width.is_some() || instruction.path.is_some())
        && matches!(
            geometry,
            MarkGeometry::Line { .. } | MarkGeometry::FreeLine { .. }
        )
        || instruction.ring_width().is_some()
    {
        // path_mark owns the obstacle-aware centerline and its union outline.
        HISTORY.with_borrow_mut(|h| {
            if let Some(h) = h {
                h.pending_path = true;
                h.current = None;
                h.choices.clear();
            }
        });
        return;
    }
    let place = |p: Point| {
        if context.geometry_transform.is_identity() {
            crate::marks::rotated_instruction_point(instruction, context, p)
        } else {
            crate::marks::geometry_point(instruction, context, p)
        }
    };
    let canvas = context.canvas;
    let pixels = |p: Point| crate::geometry::point_to_pixels(p, canvas);
    let (points, closed) = match geometry {
        MarkGeometry::Line { from, to } | MarkGeometry::FreeLine { from, to }
            if !instruction.is_outline_face() =>
        {
            (vec![place(pixels(from)), place(pixels(to))], false)
        }
        MarkGeometry::Arc(span) => {
            let center = pixels(span.center);
            let radius = span.radius * canvas.unit();
            let points = (0..=24)
                .map(|k| {
                    let degrees = span.start + (span.end - span.start) * f64::from(k) / 24.0;
                    let a = degrees.to_radians();
                    place(Point::new(
                        center.x + radius * a.dcos(),
                        center.y + radius * a.dsin(),
                    ))
                })
                .collect();
            (points, false)
        }
        _ => {
            let Some(mut points) =
                crate::surface_geometry::stated_contour(geometry, instruction, context)
            else {
                return record(instruction, context, Vec::new(), false);
            };
            if instruction.filled
                && instruction.weight != Weight::Watercolor
                && instruction.mode_ == InstructionMode::Additive
            {
                HISTORY.with_borrow_mut(|h| {
                    let Some(h) = h else { return };
                    if h.replay.is_none()
                        && let Some(washes) = &mut h.washes
                    {
                        // A later wash follows the face as drawn.
                        let drawn = crate::surface_geometry::surface_contour(
                            geometry,
                            instruction,
                            context,
                        )
                        .unwrap_or_else(|| points.clone());
                        washes.remember(
                            h.shapes.len(),
                            geometry,
                            instruction,
                            context,
                            [&drawn, &points],
                        );
                    }
                });
            }
            if context.geometry_transform.is_identity() {
                for p in &mut points {
                    *p = crate::marks::rotated_instruction_point(instruction, context, *p);
                }
            }
            let step = if instruction.is_outline_face() {
                1
            } else {
                points.len().div_ceil(48).max(1)
            };
            (points.into_iter().step_by(step).collect(), true)
        }
    };

    record(instruction, context, points, closed);
    if instruction.weight == Weight::PaintingKnife
        && context.geometry_transform.is_identity()
        && let Some(degrees) = instruction.rotation
    {
        let pivot = crate::geometry::point_to_pixels(
            crate::planning::instruction_anchor_on_canvas(instruction, Some(canvas)),
            canvas,
        );
        let a = degrees.to_radians();
        HISTORY.with_borrow_mut(|h| {
            if let Some(h) = h {
                h.turn = Some((pivot, a.dsin(), a.dcos()));
            }
        });
    }
}

pub(crate) fn record(
    instruction: &Instruction,
    context: MarkContext<'_>,
    points: Vec<Point>,
    closed: bool,
) {
    record_paths(
        instruction,
        context,
        vec![points],
        closed,
        closed && (instruction.filled || instruction.is_outline_face()),
    );
}

// A second take or a wider 3D paint of this same mark reuses the first record.
// Keep every vertex of the painted outline, including the fine bends between turns.
pub(crate) fn path<'a>(
    i: &Instruction,
    c: MarkContext<'_>,
    paths: impl Iterator<Item = &'a [Point]>,
    band: bool,
) {
    if !HISTORY.with_borrow_mut(|h| {
        h.as_mut()
            .is_some_and(|h| std::mem::take(&mut h.pending_path))
    }) {
        return;
    }
    // path_mark has already placed and rotated these points.
    let paths = paths.map(<[Point]>::to_vec).collect();
    record_paths(i, c, paths, band, band);
}

fn record_paths(
    instruction: &Instruction,
    context: MarkContext<'_>,
    mut paths: Vec<Vec<Point>>,
    closed: bool,
    filled: bool,
) {
    HISTORY.with_borrow_mut(|h| {
        let Some(h) = h else { return };
        h.current = None;
        h.choices.clear();
        h.turn = None;
        if instruction.mode_ != InstructionMode::Additive {
            return;
        }
        for path in &mut paths {
            path.retain(|p| p.x.is_finite() && p.y.is_finite());
        }
        paths.retain(|p| !p.is_empty());
        if paths.is_empty() {
            return;
        }
        let mut bbox = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in paths.iter().flatten() {
            bbox = [
                bbox[0].min(p.x),
                bbox[1].min(p.y),
                bbox[2].max(p.x),
                bbox[3].max(p.y),
            ];
        }

        if let Some(next) = &mut h.replay {
            h.current = (*next < h.shapes.len()).then_some(*next);
            *next += 1;
            return;
        }
        let color = crate::palette::resolve_color(
            instruction.color,
            instruction.color_hint.as_deref(),
            context.color_map,
            context.work_assignment,
        );
        h.current = Some(h.shapes.len());
        h.shapes.push(Shape {
            nonzero: instruction.is_outline_face(),
            paths,
            bbox,
            color,
            closed,
            filled,
        });
    });
}

fn inside(p: Point, ring: &[Point]) -> bool {
    let mut odd = false;
    let mut last = ring[ring.len() - 1];
    for &next in ring {
        if (next.y > p.y) != (last.y > p.y)
            && p.x < (last.x - next.x) * (p.y - next.y) / (last.y - next.y) + next.x
        {
            odd = !odd;
        }
        last = next;
    }
    odd
}

fn point_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t =
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (p.x - a.x - dx * t).dhypot(p.y - a.y - dy * t)
}

fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

fn segments(s: &Shape) -> impl Iterator<Item = (Point, Point)> + '_ {
    s.paths.iter().flat_map(|path| {
        let n = path.len();
        let count = if s.closed {
            n
        } else {
            n.saturating_sub(1).max(1)
        };
        (0..count).map(move |i| (path[i], path[(i + 1) % n]))
    })
}

fn touches(a: &Shape, b: &Shape, margin: f64) -> bool {
    if a.bbox[0] > b.bbox[2] + margin
        || b.bbox[0] > a.bbox[2] + margin
        || a.bbox[1] > b.bbox[3] + margin
        || b.bbox[1] > a.bbox[3] + margin
    {
        return false;
    }
    if a.paths.iter().any(|p| b.contains(p[0])) || b.paths.iter().any(|p| a.contains(p[0])) {
        return true;
    }
    segments(a).any(|(p, q)| {
        segments(b).any(|(r, t)| {
            crosses(p, q, r, t)
                || point_segment(p, r, t) <= margin
                || point_segment(q, r, t) <= margin
                || point_segment(r, p, q) <= margin
                || point_segment(t, p, q) <= margin
        })
    })
}

fn far(a: &str, b: &str) -> bool {
    let (Some(x), Some(y)) = (crate::media::rgb(a), crate::media::rgb(b)) else {
        return false;
    };
    ((x[0] - y[0]).powi(2) + (x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2)).sqrt() > 0.12
}

pub(crate) fn pick(color: &str, pick: f64, interior: bool) -> Option<String> {
    pick_from(color, pick, interior, None)
}

/// Sample just one knife plane or patch, and only if there are pigments nearby.
pub(crate) fn pick_area(
    color: &str,
    pick: f64,
    mut area: impl Iterator<Item = Point>,
) -> Option<String> {
    pick_from(color, pick, true, Some(&mut area))
}

fn pick_from(
    color: &str,
    pick: f64,
    interior: bool,
    area: Option<&mut dyn Iterator<Item = Point>>,
) -> Option<String> {
    HISTORY.with_borrow_mut(|h| {
        let h = h.as_mut()?;
        let current = h.current?;
        let mark = &h.shapes[current];
        let below = &h.shapes[..current];
        let choices = if let Some(index) = h.choices.iter().position(|c| c.pigment == color) {
            &mut h.choices[index]
        } else {
            let mut edge = Vec::new();
            for other in below {
                if other.color != color
                    && !edge.contains(&other.color)
                    && far(color, &other.color)
                    && touches(mark, other, h.margin)
                {
                    edge.push(other.color.clone());
                }
            }
            h.choices.push(Choices {
                pigment: color.to_owned(),
                edge,
                interior: None,
            });
            h.choices.last_mut()?
        };
        let local;
        let found = if choices.edge.is_empty() {
            &choices.edge
        } else if let Some(area) = area {
            let mut samples: Vec<_> = area
                .map(|p| {
                    h.turn.map_or(p, |(c, sin, cos)| {
                        let (dx, dy) = (p.x - c.x, p.y - c.y);
                        Point::new(c.x + dx * cos - dy * sin, c.y + dx * sin + dy * cos)
                    })
                })
                .filter(|&p| mark.in_bounds(p))
                .collect();
            // Most planes miss the earlier paint. Only clip to the exact
            // contour when a candidate's box contains at least one sample.
            if below.iter().any(|s| {
                s.filled
                    && choices.edge.contains(&s.color)
                    && samples.iter().any(|&p| s.in_bounds(p))
            }) {
                samples.retain(|&p| mark.contains(p));
                local = covered(below, &samples, &choices.edge);
            } else {
                local = Vec::new();
            }
            &local
        } else if interior {
            choices
                .interior
                .get_or_insert_with(|| overlaps(below, mark, &choices.edge))
        } else {
            &choices.edge
        };
        if found.is_empty() {
            let light = crate::media::lightness(color);
            let up = (pick < 0.5 && light < 0.8) || light < 0.15;
            return Some(crate::materials::bristle_tone(
                color,
                if up { 0.12 } else { -0.12 },
            ));
        }
        Some(found[((pick * found.len() as f64) as usize).min(found.len() - 1)].clone())
    })
}

// A sample belongs to a colour once, even where two earlier coats overlap.
fn overlaps(shapes: &[Shape], shape: &Shape, colors: &[String]) -> Vec<String> {
    let mut samples = Vec::new();
    if shape.filled {
        let [x0, y0, x1, y1] = shape.bbox;
        for i in 0..32 {
            for j in 0..32 {
                let p = Point::new(
                    x0 + (x1 - x0) * (f64::from(i) + 0.5) / 32.0,
                    y0 + (y1 - y0) * (f64::from(j) + 0.5) / 32.0,
                );
                if shape.contains(p) {
                    samples.push(p);
                }
            }
        }
    } else {
        for (a, b) in segments(shape) {
            for i in 0..16 {
                let t = (f64::from(i) + 0.5) / 16.0;
                samples.push(Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
            }
        }
    }
    covered(shapes, &samples, colors)
}

fn covered(shapes: &[Shape], samples: &[Point], colors: &[String]) -> Vec<String> {
    colors
        .iter()
        .filter(|color| {
            let below: Vec<_> = shapes
                .iter()
                .filter(|s| s.filled && &s.color == *color)
                .collect();
            let needed = (15 * samples.len().max(1)).div_ceil(100);
            samples
                .iter()
                .filter(|&&p| below.iter().any(|s| s.in_bounds(p) && s.contains(p)))
                .nth(needed - 1)
                .is_some()
        })
        .cloned()
        .collect()
}

#[test]
fn adjacent_strips_add_up_but_duplicate_coats_do_not() {
    let strip = |x: f64, w: f64| Shape {
        nonzero: false,
        color: "red".into(),
        closed: true,
        filled: true,
        bbox: [x, 0., x + w, 1.],
        paths: vec![vec![
            Point::new(x, 0.),
            Point::new(x + w, 0.),
            Point::new(x + w, 1.),
            Point::new(x, 1.),
        ]],
    };
    let colors = ["red".to_string()];
    let face = strip(0., 1.);
    assert!(overlaps(&[strip(0., 0.1), strip(0., 0.1)], &face, &colors).is_empty());
    assert_eq!(
        overlaps(&[strip(0., 0.1), strip(0.1, 0.1)], &face, &colors),
        colors
    );
}
