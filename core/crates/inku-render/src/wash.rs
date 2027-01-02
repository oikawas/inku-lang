//! The last compatible underpainting for a watercolour. Contours stay in
//! the painter's frame, with any group transform already applied.
use crate::affine::AffineTransform;
use crate::mark_geometry::MarkGeometry;
use crate::marks::MarkContext;
use crate::types::{CanvasSize, Instruction, Point};

struct Face {
    outline: Option<Vec<Point>>,
    position: usize,
    kind: (u8, usize),
    center: Point,
    size: Point,
    turn: f64,
    transform: AffineTransform,
    contour: Vec<Point>,
    /// `contour` without the bleed past the paper's edges.
    stated: Vec<Point>,
    half_width: f64,
}

#[derive(Default)]
pub(crate) struct Faces {
    painted: Vec<Face>,
    selected: Option<usize>,
}

impl Faces {
    pub fn select(
        &mut self,
        before: usize,
        geometry: MarkGeometry,
        i: &Instruction,
        c: MarkContext<'_>,
    ) {
        self.selected = None;
        if i.weight != crate::types::Weight::Watercolor
            || i.mode_ != crate::types::InstructionMode::Additive
        {
            return;
        }
        if let Some(path) = outline(i, c) {
            self.selected = self.painted.iter().rposition(|face| {
                face.position < before
                    && face.outline.as_ref().is_some_and(|other| {
                        let tol = crate::edges::sides(&path).1 * 0.02;
                        other.len() == path.len()
                            && other
                                .iter()
                                .zip(&path)
                                .all(|(a, b)| (a.x - b.x).dhypot(a.y - b.y) <= tol)
                    })
            });
            return;
        }
        self.selected = shape(geometry, c.canvas).and_then(|(kind, center, size)| {
            let tol = 0.02 * size.x.min(size.y);
            self.painted.iter().rposition(|face| {
                let d = (face.turn - i.rotation.unwrap_or(0.)).rem_euclid(360.);
                face.position < before
                    && face.kind == kind
                    && face.transform == c.geometry_transform
                    && d.min(360. - d) <= 3.
                    && (face.center.x - center.x).abs() <= tol
                    && (face.center.y - center.y).abs() <= tol
                    && (face.size.x - size.x).abs() <= 0.02 * size.x.max(face.size.x)
                    && (face.size.y - size.y).abs() <= 0.02 * size.y.max(face.size.y)
            })
        });
    }

    pub fn remember(
        &mut self,
        position: usize,
        geometry: MarkGeometry,
        i: &Instruction,
        c: MarkContext<'_>,
        [drawn, stated]: [&[Point]; 2],
    ) {
        let outline = outline(i, c);
        if let Some((kind, center, size)) = shape(geometry, c.canvas).or_else(|| {
            outline
                .as_ref()
                .map(|path| ((5, path.len()), path[0], Point::new(0., 0.)))
        }) {
            self.painted.push(Face {
                outline,
                position,
                kind,
                center,
                size,
                turn: i.rotation.unwrap_or(0.),
                transform: c.geometry_transform,
                contour: drawn.to_vec(),
                stated: stated.to_vec(),
                half_width: crate::marks::mark_style(i, c).width / 2.,
            });
        }
    }

    pub fn contour(&self, stated: bool) -> Option<Vec<Point>> {
        let face = &self.painted[self.selected?];
        Some(if stated { &face.stated } else { &face.contour }.clone())
    }
    pub fn width(&self, points: &[Point]) -> Option<f64> {
        let face = &self.painted[self.selected?];
        (face.contour == points).then_some(face.half_width)
    }
}

use inku_score::math::DetFloat;
fn outline(i: &Instruction, c: MarkContext<'_>) -> Option<Vec<Point>> {
    if !i.is_outline_face() {
        return None;
    }
    Some(
        i.path
            .as_ref()?
            .iter()
            .map(|&p| {
                crate::marks::geometry_point(i, c, crate::geometry::point_to_pixels(p, c.canvas))
            })
            .collect(),
    )
}

fn shape(geometry: MarkGeometry, canvas: CanvasSize) -> Option<((u8, usize), Point, Point)> {
    let u = canvas.unit();
    let px = |p: Point| crate::geometry::point_to_pixels(p, canvas);
    let sz = |p: Point| crate::geometry::size_to_pixels(p, canvas);
    let mid = |p: Point, s: Point| Point::new(p.x + s.x / 2.0, p.y + s.y / 2.0);
    Some(match geometry {
        MarkGeometry::Circle { center, radius } => (
            (0, 0),
            px(center),
            Point::new(2.0 * radius * u, 2.0 * radius * u),
        ),
        MarkGeometry::Ellipse { center, size } => ((0, 0), px(center), sz(size)),
        MarkGeometry::Square { position, size } => ((1, 0), mid(px(position), sz(size)), sz(size)),
        MarkGeometry::Triangle { position, size } => {
            ((2, 0), mid(px(position), sz(size)), sz(size))
        }
        MarkGeometry::Polygon {
            center,
            radius,
            sides,
        } => (
            (3, sides),
            px(center),
            Point::new(2.0 * radius * u, 2.0 * radius * u),
        ),
        MarkGeometry::Cloudform { center, size } => ((4, 0), px(center), sz(size)),
        _ => return None,
    })
}

/// `points` moved `by` pixels outwards.
pub(crate) fn grown(points: &[Point], by: f64) -> Vec<Point> {
    let n = points.len();
    if n < 3 || by == 0.0 {
        return points.to_vec();
    }
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    (0..n)
        .map(|i| {
            let (a, p, b) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l = (dx * dx + dy * dy).sqrt().max(1e-9);
            Point::new(p.x + sign * by * dy / l, p.y - sign * by * dx / l)
        })
        .collect()
}
