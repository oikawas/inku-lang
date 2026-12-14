//! Equal distances along a validated path, in canvas short-side units.
use crate::{Point, math::DetFloat};

#[must_use]
pub fn centers(points: &[Point], count: usize) -> Vec<Point> {
    if points.len() < 2 || count == 0 {
        return Vec::new();
    }
    let mut lengths = vec![0.0];
    let mut total = 0.0;
    for pair in points.windows(2) {
        total += (pair[1].x - pair[0].x).dhypot(pair[1].y - pair[0].y);
        lengths.push(total);
    }
    let last = points.len() - 1;
    let open = points[0] != points[last];
    let mut edge = 1;
    (0..count)
        .map(|i| {
            if count > 1 && i == 0 {
                return points[0];
            }
            if count > 1 && open && i + 1 == count {
                return points[last];
            }
            let d = if count == 1 {
                total / 2.0
            } else {
                total * (i as f64) / ((count - usize::from(open)) as f64)
            };
            while edge < last && lengths[edge] < d {
                edge += 1;
            }
            let span = lengths[edge] - lengths[edge - 1];
            if span == 0.0 || d >= lengths[edge] {
                return points[edge];
            }
            let t = (d - lengths[edge - 1]) / span;
            let (a, b) = (points[edge - 1], points[edge]);
            Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pond() {
        let p = Point::new;
        let vertices = [
            p(0.3, 0.3),
            p(0.7, 0.3),
            p(0.7, 0.7),
            p(0.3, 0.7),
            p(0.3, 0.3),
        ];
        let actual = centers(&vertices, 8);
        println!("pond {actual:?}");
        for (a, b) in actual.iter().zip([
            p(0.3, 0.3),
            p(0.5, 0.3),
            p(0.7, 0.3),
            p(0.7, 0.5),
            p(0.7, 0.7),
            p(0.5, 0.7),
            p(0.3, 0.7),
            p(0.3, 0.5),
        ]) {
            assert!((a.x - b.x).abs() < 1e-12 && (a.y - b.y).abs() < 1e-12);
        }
        assert_eq!(centers(&vertices, 2), [vertices[0], vertices[2]]);
        assert_eq!(centers(&vertices, 1), [vertices[2]]);
    }
    #[test]
    fn short_edge() {
        let p = Point::new;
        let path = [p(0., 0.), p(1., 0.), p(1., 0.5)];
        assert_eq!(centers(&path, 4), [path[0], p(0.5, 0.), path[1], path[2]]);
        assert_eq!(centers(&path, 2), [path[0], path[2]]);
        assert_eq!(centers(&path, 1), [p(0.75, 0.)]);
    }
}
