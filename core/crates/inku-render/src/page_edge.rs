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

/// The corners of a face or a path in pixels, those on an edge moved out.
pub(crate) fn out(i: &Instruction, c: MarkContext<'_>, points: Vec<Point>) -> Vec<Point> {
    if !bleeds(i, c) {
        return points;
    }
    let margin = c.canvas.unit() * MARGIN;
    let moved = |value: f64, length: f64, side: f64| match side {
        s if s < 0. => -margin,
        s if s > 0. => length + margin,
        _ => value,
    };
    points
        .into_iter()
        .map(|p| {
            let [x, y] = edges(p, c);
            Point::new(
                moved(p.x, c.canvas.width, x),
                moved(p.y, c.canvas.height, y),
            )
        })
        .collect()
}

/// [`out`] for a Square, Triangle or Polygon, which bleeds only when painted or
/// textured.
pub(crate) fn face(i: &Instruction, c: MarkContext<'_>, corners: Vec<Point>) -> Vec<Point> {
    if i.filled || i.surface.is_some() {
        out(i, c, corners)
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
            // Every point of the notch above the edge is on one of its two sides.
            for p in outline
                .iter()
                .filter(|p| p.x > 198. && p.x < 302. && p.y < 999. && p.y > 900.)
            {
                let end = if p.x < 250. { 198. } else { 302. };
                let (dx, dy) = (end - 250., 1025. - 967.);
                let off = ((p.x - 250.) * dy - (p.y - 967.) * dx).abs() / f64::hypot(dx, dy);
                assert!(off < 1., "{p:?} {off}");
            }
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
