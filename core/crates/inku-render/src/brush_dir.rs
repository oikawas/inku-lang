//! Choose a face’s brush direction in paper coordinates.

use inku_score::math::DetFloat;

use crate::determinism::hash01;
use crate::marks::MarkContext;
use crate::types::{Instruction, Point};

/// Area, and the direction and side ratio of the principal axes, of a polygon.
pub(crate) fn moments(points: &[Point]) -> Option<(f64, f64, f64)> {
    let n = points.len();
    if n < 3 {
        return None;
    }
    let origin = points[0];
    let (mut a, mut cx, mut cy, mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        let (p, q) = (points[i], points[(i + 1) % n]);
        let (x0, y0, x1, y1) = (
            p.x - origin.x,
            p.y - origin.y,
            q.x - origin.x,
            q.y - origin.y,
        );
        let c = x0 * y1 - x1 * y0;
        a += c;
        cx += (x0 + x1) * c;
        cy += (y0 + y1) * c;
        xx += (x0 * x0 + x0 * x1 + x1 * x1) * c;
        yy += (y0 * y0 + y0 * y1 + y1 * y1) * c;
        xy += (x0 * y1 + 2.0 * x0 * y0 + 2.0 * x1 * y1 + x1 * y0) * c;
    }
    a /= 2.0;
    if a.abs() < 1.0e-9 {
        return None;
    }
    cx /= 6.0 * a;
    cy /= 6.0 * a;
    let mxx = xx / (12.0 * a) - cx * cx;
    let myy = yy / (12.0 * a) - cy * cy;
    let mxy = xy / (24.0 * a) - cx * cy;
    let mean = (mxx + myy) / 2.0;
    let half = ((mxx - myy) / 2.0).dhypot(mxy);
    let low = (mean - half).max(1.0e-9);
    let theta = 0.5 * (2.0 * mxy).datan2(mxx - myy);
    Some((a.abs(), theta, ((mean + half) / low).sqrt()))
}

fn clip(points: &[Point], inside: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut out = Vec::new();
    for i in 0..points.len() {
        let (p, q) = (points[i], points[(i + 1) % points.len()]);
        let (dp, dq) = (inside(p), inside(q));
        if dp >= 0.0 {
            out.push(p);
        }
        if (dp >= 0.0) != (dq >= 0.0) {
            let t = dp / (dp - dq);
            out.push(Point::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t));
        }
    }
    out
}

/// The streak angle (radians, in the contour's own frame), or `None` where
/// the draw stays as it was.
pub(crate) fn angle(
    instruction: &Instruction,
    context: MarkContext<'_>,
    contour: &[Point],
    seed: crate::types::Seed,
) -> Option<f64> {
    face_angle(instruction, context, contour, seed, None)
}

// The oil pass uses a bounding rectangle and brush masks use a box.
// Neither box describes the direction or the painted area of a band.
#[derive(Clone, Copy)]
pub(crate) struct Band<'a> {
    pub instruction: &'a Instruction,
    pub outer: &'a [Point],
    pub rings: &'a [Vec<Point>],
    /// The road of a curved wide line, which its streaks follow (I-869).
    pub spine: Option<&'a crate::along_path::Spine>,
}

pub(crate) fn face_angle(
    instruction: &Instruction,
    context: MarkContext<'_>,
    contour: &[Point],
    seed: crate::types::Seed,
    band: Option<Band<'_>>,
) -> Option<f64> {
    let contour = band.map_or(contour, |b| b.outer);
    // Transform groups and object templates have already baked their rotations
    // into the contour. Only a standalone SVG rotation still lies outside it.
    let turned = context.geometry_transform.is_identity() && instruction.rotation.is_some();
    let page = |p: Point| {
        if turned {
            crate::marks::rotated_instruction_point(instruction, context, p)
        } else {
            p
        }
    };
    let offset = if turned {
        let (a, b) = (page(Point::new(0.0, 0.0)), page(Point::new(1000.0, 0.0)));
        (b.y - a.y).datan2(b.x - a.x)
    } else {
        0.0
    };
    let whole = contour.iter().map(|p| page(*p)).collect::<Vec<_>>();
    let (_, theta, ratio) = moments(&whole)?;
    let page_angle = if ratio >= 1.5 {
        theta
    } else {
        let [x0, y0, x1, y1] = context.clip_canvas.unwrap_or(context.canvas).paper();
        let visible = |ring: &[Point]| {
            let mut seen = clip(ring, |p| p.x - x0);
            seen = clip(&seen, |p| x1 - p.x);
            seen = clip(&seen, |p| p.y - y0);
            seen = clip(&seen, |p| y1 - p.y);
            moments(&seen).map_or(0., |m| m.0)
        };
        let mut area = visible(&whole);
        if let Some(b) = band {
            for ring in b.rings {
                if !std::ptr::eq(ring.as_slice(), b.outer) {
                    let hole = ring.iter().copied().map(page).collect::<Vec<_>>();
                    area -= visible(&hole);
                }
            }
        }
        if area <= 0.3 * (x1 - x0) * (y1 - y0) {
            return None;
        }
        0.0
    };
    let jitter = (hash01(0, seed, "fill-angle") - 0.5) * 2.0 * 6_f64.to_radians();
    Some(page_angle - offset + jitter)
}
