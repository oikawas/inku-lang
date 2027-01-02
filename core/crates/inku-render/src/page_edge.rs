//! I-866: a painted face or a band that reaches the paper's edge is drawn a
//! little past it, so that the hand's sway leaves no bare gap along the edge.
//!
//! Only the drawn shape goes out. Places, sizes, fades, mixing and the 3D
//! shapes keep to the stated one. A word's body (a part), whose 0 and 1 are
//! not the paper's edges, and a turned or grouped mark are left as stated.

use crate::marks::MarkContext;
use crate::types::{Instruction, Point};

/// Shares of the paper's short side: a point this near an edge is on it...
const ON: f64 = 0.0025;
/// ...and goes this far past it.
const MARGIN: f64 = 0.025;
/// How far the end of a straight band goes on along its line, so that both
/// corners of its cut leave the paper.
const END: f64 = 0.08;
/// How far at most a corner slides along its edge while it goes out along the
/// side that reaches it.
const SLIDE: f64 = 0.05;
/// Whether the mark is laid on the page as stated, where its edges may bleed.
pub(crate) fn bleeds(i: &Instruction, c: MarkContext<'_>) -> bool {
    // `clip_canvas` marks the body of a word.
    c.clip_canvas.is_none()
        && c.geometry_transform.is_identity()
        && i.rotation.is_none_or(|degrees| degrees.abs() < 1e-9)
}

/// Which of the paper's edges a point is on, along each axis: -1 for the left
/// or top, 1 for the right or bottom, 0 for neither. An axis on which the
/// paper goes on past the canvas (a fitted frame's margins, the wider paper of
/// a 3D view) has no edge.
fn edges(p: Point, c: MarkContext<'_>) -> [f64; 2] {
    let near = c.canvas.unit() * ON;
    let side = |value: f64, length: f64, beyond: f64| {
        if beyond != 0. {
            0.
        } else if value.abs() <= near {
            -1.
        } else if (value - length).abs() <= near {
            1.
        } else {
            0.
        }
    };
    [
        side(p.x, c.canvas.width, c.canvas.bleed.x),
        side(p.y, c.canvas.height, c.canvas.bleed.y),
    ]
}

/// A written path in pixels, its corners on an edge moved out. A path that
/// comes back to its start is a ring; the two ends of an open one go on the
/// way their last stretch reaches the edge.
pub(crate) fn out(i: &Instruction, c: MarkContext<'_>, mut points: Vec<Point>) -> Vec<Point> {
    if !bleeds(i, c) {
        return points;
    }
    let ring = points.len() > 2 && points.first() == points.last();
    if ring {
        points.pop();
    }
    let mut drawn = corners_out(c, &points, ring);
    if ring {
        drawn.push(drawn[0]);
    }
    drawn
}

/// Each corner on an edge moved out past it. Where one side runs along the edge
/// and the other comes in at a slant, the corner goes out along the slanted
/// side, which keeps its direction. A corner of the paper goes out both ways. A
/// tip that only touches the edge stays: no side of it can leave a gap there,
/// and moving it would turn both of its sides.
fn corners_out(c: MarkContext<'_>, points: &[Point], ring: bool) -> Vec<Point> {
    let n = points.len();
    let lengths = [c.canvas.width, c.canvas.height];
    let margin = c.canvas.unit() * MARGIN;
    let slide = c.canvas.unit() * SLIDE;
    (0..n)
        .map(|k| {
            let p = [points[k].x, points[k].y];
            let sides = edges(points[k], c);
            let mut drawn = p;
            for axis in 0..2 {
                if sides[axis] != 0. {
                    drawn[axis] = if sides[axis] < 0. {
                        -margin
                    } else {
                        lengths[axis] + margin
                    };
                }
            }
            let axis = usize::from(sides[0] == 0.);
            if n < 2 || sides[axis] == 0. || sides[1 - axis] != 0. {
                return Point::new(drawn[0], drawn[1]);
            }
            let reaching = if !ring && (k == 0 || k + 1 == n) {
                points[if k == 0 { 1 } else { n - 2 }]
            } else {
                let neighbors = [points[(k + n - 1) % n], points[(k + 1) % n]];
                match neighbors.map(|q| edges(q, c)[axis] == sides[axis]) {
                    [false, false] => return points[k],
                    [true, true] => return Point::new(drawn[0], drawn[1]),
                    [before, _] => neighbors[usize::from(before)],
                }
            };
            let q = [reaching.x, reaching.y];
            let (out, reach) = (drawn[axis] - p[axis], p[axis] - q[axis]);
            // The side comes from inside the paper.
            if reach * out > 0. {
                let other = 1 - axis;
                let shift = (p[other] - q[other]) * out / reach;
                drawn[other] += shift.clamp(-slide, slide);
            }
            Point::new(drawn[0], drawn[1])
        })
        .collect()
}

/// [`out`] for a Square, Triangle or Polygon, which bleeds only when painted or
/// textured.
pub(crate) fn face(i: &Instruction, c: MarkContext<'_>, corners: Vec<Point>) -> Vec<Point> {
    if (i.filled || i.surface.is_some()) && bleeds(i, c) {
        corners_out(c, &corners, true)
    } else {
        corners
    }
}

/// The ends of a straight band, lengthened where its line leaves the paper. A
/// band with both ends on one edge lies along it and is not made longer.
pub(crate) fn ends(i: &Instruction, c: MarkContext<'_>, a: Point, b: Point) -> [Point; 2] {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = (dx * dx + dy * dy).sqrt();
    if !bleeds(i, c) || length < 1e-6 {
        return [a, b];
    }
    let reach = c.canvas.unit() * END / length;
    let end = |p: Point, other: Point, sign: f64| {
        let (at, to) = (edges(p, c), edges(other, c));
        if (0..2).any(|axis| at[axis] != 0. && at[axis] != to[axis]) {
            Point::new(p.x + sign * dx * reach, p.y + sign * dy * reach)
        } else {
            p
        }
    };
    [end(a, b, -1.), end(b, a, 1.)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::affine::AffineTransform;
    use crate::fade_within::Field;
    use crate::mark_geometry::MarkGeometry;
    use crate::surface_geometry::{stated_contour, surface_contour};
    use crate::types::{CanvasSize, SvgProfile, Weight};
    use inku_score::math::DetFloat;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    fn mark(value: Value) -> Instruction {
        serde_json::from_value(value).unwrap()
    }

    fn square(position: f64, size: f64) -> Instruction {
        mark(
            json!({"primitive":"square","position":[position,position],"size":[size,size],"filled":true,"weight":"pen"}),
        )
    }

    fn face() -> Instruction {
        mark(
            json!({"primitive":"line","from":[0.,0.5],"to":[1.,0.5],"filled":true,"weight":"pen",
            "path":[[0.,0.5],[0.5,0.4],[1.,0.5],[1.,1.],[0.,1.],[0.,0.5]]}),
        )
    }

    fn with<R>(test: impl FnOnce(MarkContext<'_>) -> R) -> R {
        let colors = BTreeMap::new();
        test(MarkContext {
            canvas: CanvasSize::new(1000., 1000.),
            clip_canvas: None,
            color_map: &colors,
            work_assignment: &colors,
            render_seed: Some(17),
            instruction_seed_override: None,
            instruction_index: 0,
            mark_index: 0,
            wild: false,
            use_filters: false,
            profile: SvgProfile::Display,
            support: crate::support::DEFAULT_SUPPORT,
            geometry_transform: AffineTransform::identity(),
            oil_fill_pass_limit: 0,
            effects: Default::default(),
        })
    }

    fn range(points: &[Point]) -> [f64; 4] {
        points.iter().fold(
            [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
            |[l, t, r, b], p| [l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y)],
        )
    }

    fn drawn_and_stated(i: &Instruction, c: MarkContext<'_>) -> [Vec<Point>; 2] {
        let g = MarkGeometry::of(i).unwrap();
        [
            surface_contour(g, i, c).unwrap(),
            stated_contour(g, i, c).unwrap(),
        ]
    }

    #[test]
    fn a_painted_face_on_the_paper_s_edges_is_drawn_past_them() {
        with(|c| {
            let [drawn, stated] = drawn_and_stated(&square(0., 1.), c);
            assert_eq!(range(&drawn), [-25., -25., 1025., 1025.]);
            assert_eq!(range(&stated), [0., 0., 1000., 1000.]);
            let [drawn, stated] = drawn_and_stated(&face(), c);
            let [l, _, r, b] = range(&drawn);
            assert!(l < -20. && r > 1020. && b > 1020., "{l} {r} {b}");
            let [l, _, r, b] = range(&stated);
            assert!(l > -1. && r < 1001. && b < 1001.);
            let element = crate::marks::render_with_edge_mask(
                &square(0., 1.),
                MarkGeometry::of(&square(0., 1.)).unwrap(),
                c,
                None,
                &[],
                None,
            );
            let mut document = crate::svg::Document::new(c.canvas);
            document.push(element);
            assert!(document.serialize().contains("-25 -25"));
        });
    }

    #[test]
    fn faces_off_the_edges_in_parts_turned_or_hollow_keep_their_shape() {
        with(|c| {
            let same = |i: &Instruction, c| {
                let [drawn, stated] = drawn_and_stated(i, c);
                assert_eq!(drawn, stated);
            };
            same(&square(0.1, 0.8), c);
            let mut turned = square(0., 1.);
            turned.rotation = Some(5.);
            same(&turned, c);
            let mut hollow = square(0., 1.);
            hollow.filled = false;
            same(&hollow, c);
            for whole in [square(0., 1.), face()] {
                let part = MarkContext {
                    clip_canvas: Some(c.canvas),
                    ..c
                };
                same(&whole, part);
                let grouped = MarkContext {
                    geometry_transform: AffineTransform::translation(Point::new(1., 0.)),
                    ..c
                };
                same(&whole, grouped);
            }
        });
    }

    #[test]
    fn a_band_goes_on_only_where_its_line_leaves_the_paper() {
        with(|c| {
            let band = |from: [f64; 2], to: [f64; 2]| {
                let i = mark(
                    json!({"primitive":"line","from":from,"to":to,"stroke_width":[0.05,0.05],"weight":"pen"}),
                );
                let (a, b) = (Point::new(from[0], from[1]), Point::new(to[0], to[1]));
                range(&crate::marks::path_centerline(&i, a, b, c, &[]))
            };
            assert_eq!(band([0., 0.5], [1., 0.5]), [-80., 500., 1080., 500.]);
            assert_eq!(band([0.2, 0.], [0.8, 0.]), [200., 0., 800., 0.]);
            assert_eq!(band([0.2, 0.5], [0.8, 0.5]), [200., 500., 800., 500.]);
            // A shallow line still leaves the paper at its end.
            let [_, top, ..] = band([0.5, 0.05], [0.1, 0.]);
            assert!(top < -1., "{top}");
        });
    }

    #[test]
    fn a_written_side_stays_straight_when_its_end_goes_past_the_paper() {
        with(|c| {
            // A zigzag with a midpoint on each side, from edge to edge.
            let i = mark(json!({"primitive":"line","from":[0.,0.5],"to":[1.,0.5],
                "path":[[0.,0.5],[0.125,0.4],[0.25,0.3],[0.375,0.4],[0.5,0.5],[0.625,0.4],
                    [0.75,0.3],[0.875,0.4],[1.,0.5]],
                "stroke_width":[0.04,0.04],"weight":"pen"}));
            let (a, b) = (Point::new(0., 0.5), Point::new(1., 0.5));
            let line = crate::marks::path_centerline(&i, a, b, c, &[]);
            assert_eq!(line.len(), 9, "no curve");
            assert_eq!([line[0].x, line[8].x], [-25., 1025.]);
            // No bend at a midpoint beside a moved end.
            for w in [&line[0..3], &line[6..9]] {
                let (u, v) = (
                    (w[1].x - w[0].x, w[1].y - w[0].y),
                    (w[2].x - w[1].x, w[2].y - w[1].y),
                );
                assert!((u.0 * v.1 - u.1 * v.0).abs() < 1e-6, "{w:?}");
            }
        });
    }

    #[test]
    fn a_short_notch_in_a_side_on_the_edge_keeps_its_straight_sides() {
        with(|c| {
            let i = mark(
                json!({"primitive":"line","from":[0.,0.6],"to":[0.,0.6],"filled":true,
                "path":[[0.,0.6],[1.,0.6],[1.,1.],[0.375,1.],[0.302,1.],[0.276,0.983],
                    [0.25,0.967],[0.224,0.983],[0.198,1.],[0.125,1.],[0.,1.],[0.,0.6]]}),
            );
            let outline = crate::marks::outline_contour(&i, c, false);
            // Every point of the notch above the edge is on one of its stated
            // sides, carried past the edge.
            for p in outline
                .iter()
                .filter(|p| p.x > 198. && p.x < 302. && p.y < 999. && p.y > 900.)
            {
                let end = if p.x < 250. { 198. } else { 302. };
                let (dx, dy) = (end - 250., 1000. - 967.);
                let off = ((p.x - 250.) * dy - (p.y - 967.) * dx).abs() / dx.dhypot(dy);
                assert!(off < 1., "{p:?} {off}");
            }
        });
    }

    #[test]
    fn a_slanted_side_keeps_its_direction_past_the_edge() {
        with(|c| {
            let drawn = |points: &[[f64; 2]]| {
                let pixels = points
                    .iter()
                    .map(|p| Point::new(p[0] * 1000., p[1] * 1000.))
                    .collect();
                out(&face(), c, pixels)
                    .iter()
                    .map(|p| [p.x.round(), p.y.round()])
                    .collect::<Vec<_>>()
            };
            // A zigzag from the left edge to the right, closed along the bottom.
            let shape = drawn(&[
                [0., 0.42],
                [0.062, 0.46],
                [0.938, 0.46],
                [1., 0.42],
                [1., 1.],
                [0., 1.],
                [0., 0.42],
            ]);
            assert_eq!(shape[0], [-25., 404.]);
            assert_eq!(shape[3], [1025., 404.]);
            // The corners of the paper go out both ways.
            assert_eq!(shape[4..6], [[1025., 1025.], [-25., 1025.]]);
            assert_eq!(shape[6], shape[0]);
            // A side all but along the edge slides no further than its limit.
            let shallow = drawn(&[[0., 0.3], [0.005, 0.7], [0.5, 0.5], [0., 0.9], [0., 0.3]]);
            assert_eq!(shallow[0], [-25., 250.]);
            // A tip that only touches the edge keeps both of its sides.
            let diamond = [[0.5, 0.], [0.7, 0.3], [0.5, 0.6], [0.3, 0.3], [0.5, 0.]];
            assert_eq!(
                drawn(&diamond),
                diamond.map(|p| [p[0] * 1000., p[1] * 1000.])
            );
        });
    }

    #[test]
    fn the_ends_of_a_slanted_band_go_on_the_way_they_come() {
        with(|c| {
            let drawn = |points: &[[f64; 2]]| {
                let pixels = points
                    .iter()
                    .map(|p| Point::new(p[0] * 1000., p[1] * 1000.))
                    .collect();
                out(&face(), c, pixels)
                    .iter()
                    .map(|p| [p.x.round(), p.y.round()])
                    .collect::<Vec<_>>()
            };
            // Both ends reach their edge at two down for five across.
            let slanted = drawn(&[[0., 0.4], [0.25, 0.5], [0.75, 0.5], [1., 0.4]]);
            assert_eq!([slanted[0], slanted[3]], [[-25., 390.], [1025., 390.]]);
            let upright = drawn(&[[0., 0.4], [0.25, 0.4], [0.5, 0.7], [0.5, 1.]]);
            assert_eq!([upright[0], upright[3]], [[-25., 400.], [500., 1025.]]);
            // One all but along the edge slides no further than its limit.
            let shallow = drawn(&[[0., 0.3], [0.005, 0.7]]);
            assert_eq!(shallow[0], [-25., 250.]);
        });
    }

    #[test]
    fn a_fade_starts_and_ends_on_the_stated_face() {
        with(|c| {
            for weight in [Weight::Pen, Weight::OilPastel] {
                let mut i = square(0., 1.);
                i.weight = weight;
                i.fade_within = Some(inku_score::FadeWithin::LeftToRight);
                let g = MarkGeometry::of(&i).unwrap();
                let [drawn, _] = drawn_and_stated(&i, c);
                // The oil pastel lays its own fade over the fill it draws.
                let field = match weight {
                    Weight::Pen => Field::mask(&i, g, c, None, &[]),
                    _ => Field::for_fill(&i, c, &drawn),
                };
                assert_eq!(field.unwrap().bounds(), (0., 0., 1000., 1000.));
            }
        });
    }
}
