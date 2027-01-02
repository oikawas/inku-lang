//! I-865: the sides of the faces drawn so far. A straight line laid on one of
//! them loses the hand's bow, which would lift it off the face's edge.
//!
//! The list lives as long as one drawing's [`crate::mix::Scope`], and a word's
//! body (a part) neither adds to it nor reads it.

use std::cell::RefCell;

use inku_score::math::DetFloat;

use crate::mark_geometry::MarkGeometry;
use crate::marks::{MarkContext, geometry_point, rotated_instruction_point};
use crate::types::{Instruction, Point, Weight};

/// Shares of the paper's short side. A line lies on a side when both its ends
/// are this near it...
const OFF: f64 = 0.004;
/// ...and no farther than this past its ends...
const PAST: f64 = 0.02;
/// ...with its direction this near (degrees). Shorter sides and lines than
/// `PAST` are left alone.
const SKEW_DEGREES: f64 = 1.5;
/// Points this near one straight side belong to it.
const JOIN: f64 = 0.001;

struct Face {
    /// The sides' box, widened by all a line on them may reach.
    bounds: [f64; 4],
    sides: Vec<(Point, Point)>,
}

impl Face {
    fn new(ring: &[Point], unit: f64) -> Option<Self> {
        let mut closed = ring.to_vec();
        closed.push(*ring.first()?);
        let simple = crate::band::simplify(&closed, unit * JOIN);
        let reach = unit * (PAST + OFF);
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for p in &simple {
            bounds = [
                bounds[0].min(p.x - reach),
                bounds[1].min(p.y - reach),
                bounds[2].max(p.x + reach),
                bounds[3].max(p.y + reach),
            ];
        }
        Some(Self {
            bounds,
            sides: simple.windows(2).map(|w| (w[0], w[1])).collect(),
        })
    }

    fn holds(&self, a: Point, b: Point, unit: f64) -> bool {
        let [x0, y0, x1, y1] = self.bounds;
        if [a, b]
            .iter()
            .any(|p| p.x < x0 || p.x > x1 || p.y < y0 || p.y > y1)
        {
            return false;
        }
        let line = (b.x - a.x).dhypot(b.y - a.y);
        if line < unit * PAST {
            return false;
        }
        self.sides.iter().any(|&(p, q)| {
            let length = (q.x - p.x).dhypot(q.y - p.y);
            if length < unit * PAST {
                return false;
            }
            let (ux, uy) = ((q.x - p.x) / length, (q.y - p.y) / length);
            let along = |e: Point| (e.x - p.x) * ux + (e.y - p.y) * uy;
            let off = |e: Point| (e.y - p.y) * ux - (e.x - p.x) * uy;
            let sine = (((b.y - a.y) * ux - (b.x - a.x) * uy) / line).abs();
            sine <= SKEW_DEGREES.to_radians().dsin()
                && [a, b].into_iter().all(|e| {
                    off(e).abs() <= unit * OFF
                        && along(e) >= -unit * PAST
                        && along(e) <= length + unit * PAST
                })
        })
    }
}

thread_local! {
    static FACES: RefCell<Option<Vec<Face>>> = const { RefCell::new(None) };
}

/// An empty list for one drawing. The enclosing drawing's list comes back on
/// drop, also on an early error.
pub(crate) struct Scope(Option<Vec<Face>>);

impl Scope {
    pub(crate) fn enter() -> Self {
        Self(FACES.replace(Some(Vec::new())))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        FACES.set(self.0.take());
    }
}

/// Remember the sides of a mark that has a face: a painted or textured Square,
/// Triangle, Polygon or path face, or both banks of a line with width.
pub(crate) fn remember(geometry: MarkGeometry, i: &Instruction, c: MarkContext<'_>) {
    // `clip_canvas` marks the body of a word.
    if c.clip_canvas.is_some() || FACES.with_borrow(Option::is_none) {
        return;
    }
    let unit = c.canvas.unit();
    let add = |ring: &[Point]| {
        if let Some(face) = Face::new(ring, unit) {
            FACES.with_borrow_mut(|faces| {
                if let Some(faces) = faces {
                    faces.push(face);
                }
            });
        }
    };
    if i.is_outline_face() {
        let zero = Point::new(0., 0.);
        return add(&crate::marks::stated_centerline(i, zero, zero, c, &[]));
    }
    if let Some(width) = i.stroke_width {
        if let MarkGeometry::Line { from, to } | MarkGeometry::FreeLine { from, to } = geometry {
            let line = crate::marks::stated_centerline(i, from, to, c, &[]);
            let ratio = if i.weight == Weight::TechnicalPen {
                crate::band::TECHNICAL_OUTLINE
            } else {
                crate::band::STANDARD_OUTLINE
            };
            for ring in crate::band::rings(&line, width, unit, unit * ratio) {
                add(&ring);
            }
        }
        return;
    }
    if let Some(width) = i.ring_width() {
        if let Some(line) = crate::marks::ring_line(i, geometry, c) {
            let ratio = if i.weight == Weight::TechnicalPen {
                crate::band::TECHNICAL_OUTLINE
            } else {
                crate::band::STANDARD_OUTLINE
            };
            for ring in crate::band::rings(&line, [width; 2], unit, unit * ratio) {
                add(&ring);
            }
        }
        return;
    }
    if !(i.filled || i.surface.is_some()) {
        return;
    }
    let corners = match geometry {
        MarkGeometry::Square { position, size } => {
            crate::marks::square_corners(position, size, c.canvas)
        }
        MarkGeometry::Triangle { position, size } => {
            crate::marks::triangle_corners(position, size, c.canvas)
        }
        MarkGeometry::Polygon {
            center,
            radius,
            sides,
        } => crate::marks::polygon_corners(center, radius, sides, c.canvas),
        _ => return,
    };
    let placed: Vec<_> = corners.into_iter().map(|p| placed(i, c, p)).collect();
    add(&placed);
}

/// A mark's own point where it is drawn on the page.
fn placed(i: &Instruction, c: MarkContext<'_>, p: Point) -> Point {
    if c.geometry_transform.is_identity() {
        rotated_instruction_point(i, c, p)
    } else {
        geometry_point(i, c, p)
    }
}

/// Whether a straight line from `start` to `end`, in its mark's own pixels,
/// lies on a side of an earlier face.
pub(crate) fn lies_on_side(i: &Instruction, c: MarkContext<'_>, start: Point, end: Point) -> bool {
    if c.clip_canvas.is_some() || !c.geometry_transform.is_identity() || i.path.is_some() {
        return false;
    }
    let (a, b) = (placed(i, c, start), placed(i, c, end));
    FACES.with_borrow(|faces| {
        faces
            .as_ref()
            .is_some_and(|faces| faces.iter().any(|face| face.holds(a, b, c.canvas.unit())))
    })
}

#[cfg(test)]
mod tests {
    use crate::render::render;
    use crate::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
    use serde_json::{Value, json};

    fn request(instructions: Value) -> RenderRequest {
        RenderRequest {
            score: serde_json::from_value(json!({"version":"0.25.0","instructions":instructions}))
                .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000., 1000.),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Editable,
                render_seed: Some(17),
                composition_seed: None,
                wild: false,
                error_policy: Default::default(),
            },
        }
    }

    /// What the second instruction, a line, drew.
    fn second(request: RenderRequest) -> String {
        let svg = render(request).unwrap().svg;
        let start = svg.find("<g id=\"instruction_001_").expect("a line");
        svg[start..].to_owned()
    }

    fn line(from: [f64; 2], to: [f64; 2]) -> Value {
        json!({"primitive":"line","from":from,"to":to,"weight":"pen","color":"red"})
    }

    fn square(x: f64, y: f64) -> Value {
        json!({"primitive":"square","position":[x,y],"size":[0.4,0.2],"filled":true,"weight":"pen","color":"blue"})
    }

    const ON_TOP: ([f64; 2], [f64; 2]) = ([0.32, 0.5], [0.68, 0.5]);

    fn drawn(first: Value, ends: ([f64; 2], [f64; 2])) -> String {
        second(request(json!([first, line(ends.0, ends.1)])))
    }

    #[test]
    fn only_a_line_on_an_earlier_side_loses_its_bow() {
        let away = || square(0.3, 0.05);
        let near = || square(0.3, 0.5);
        let bowed = drawn(away(), ON_TOP);
        assert_ne!(drawn(near(), ON_TOP), bowed, "on the side");
        // 5 per mille off, 2 degrees off, and a mark with no face.
        for ends in [
            ([0.32, 0.495], [0.68, 0.495]),
            ([0.45, 0.4983], [0.55, 0.5017]),
        ] {
            assert_eq!(drawn(near(), ends), drawn(away(), ends), "{ends:?}");
        }
        let mut hollow = near();
        hollow["filled"] = json!(false);
        assert_eq!(drawn(hollow, ON_TOP), bowed);
        // The bank of a line with width is a side too.
        let band = |y: f64| json!({"primitive":"line","from":[0.2,y],"to":[0.8,y],"stroke_width":[0.1,0.1],"weight":"pen","color":"blue"});
        assert_ne!(drawn(band(0.55), ON_TOP), drawn(band(0.1), ON_TOP));
    }

    #[test]
    fn faces_of_another_drawing_or_of_a_part_are_not_followed() {
        let alone = drawn(square(0.3, 0.05), ON_TOP);
        assert_ne!(drawn(square(0.3, 0.5), ON_TOP), alone);
        assert_eq!(drawn(square(0.3, 0.05), ON_TOP), alone, "the next drawing");
        // A word whose body is a painted square with its top on the line.
        let body = |y: f64| {
            let mut request = request(json!([
                {"primitive":"square","position":[0.3,y],"size":[0.4,0.2]},
                line(ON_TOP.0, ON_TOP.1)
            ]));
            request.score.object_templates.push(inku_score::ObjectTemplate {
                instruction_index: 0,
                aspect: [2, 1],
                body: Box::new(
                    serde_json::from_value(json!({"version":"0.22.0","instructions":[
                        {"primitive":"square","position":[0.0,0.0],"size":[1.0,1.0],"filled":true,"weight":"pen"}
                    ]}))
                    .unwrap(),
                ),
            });
            second(request)
        };
        assert_eq!(body(0.5), body(0.05));
    }

    #[test]
    fn a_line_on_a_side_does_not_skip_on_the_paper_s_tooth() {
        use crate::mark_geometry::MarkGeometry;
        let colors = Default::default();
        let mark =
            |value: Value| -> crate::types::Instruction { serde_json::from_value(value).unwrap() };
        let mut face = square(0.0, 0.5);
        face["size"] = json!([1.0, 0.2]);
        let face = mark(face);
        let mut edge = mark(line([0.0, 0.5], [1.0, 0.5]));
        edge.weight = crate::types::Weight::OilPastel;
        edge.thinness = Some(crate::types::Thinness::ExtraThick);
        let drawn = |seed: i128, tooth: f64, on_side: bool| {
            let context = crate::marks::MarkContext {
                canvas: CanvasSize::new(1000., 1000.),
                clip_canvas: None,
                color_map: &colors,
                work_assignment: &colors,
                render_seed: Some(seed),
                instruction_seed_override: None,
                instruction_index: 1,
                mark_index: 0,
                wild: false,
                use_filters: false,
                profile: SvgProfile::Editable,
                support: crate::support::Support { absorb: 1., tooth },
                geometry_transform: crate::affine::AffineTransform::identity(),
                oil_fill_pass_limit: 0,
                effects: Default::default(),
            };
            let _faces = super::Scope::enter();
            if on_side {
                super::remember(MarkGeometry::of(&face).unwrap(), &face, context);
            }
            let geometry = MarkGeometry::of(&edge).unwrap();
            let mut document = crate::svg::Document::new(context.canvas);
            document.push(crate::marks::render_with_edge_mask(
                &edge,
                geometry,
                context,
                None,
                &[],
                None,
            ));
            document.serialize()
        };
        // A seed whose line skips off a side.
        let seed = (0..200)
            .find(|&seed| drawn(seed, 0., false) != drawn(seed, 2.4, false))
            .expect("a skip");
        assert_eq!(drawn(seed, 0., true), drawn(seed, 2.4, true));
    }
}
