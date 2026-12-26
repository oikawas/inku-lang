//! The shapes a melody is written from (`inku_onpu::chamber::melody`), read
//! from the unpainted geometry the composer already makes.
use inku_onpu::chamber::melody::Shape;
use inku_render::geometry_export::{GeometryScene, GeometryShape};
use inku_score::Primitive;

fn grid(v: f64) -> i32 {
    (1024.0 * v).round().clamp(0.0, 1024.0) as i32
}

/// Unpainted: the box of the drawn outline, widened by half the pen.
fn outline(shape: &GeometryShape, t: [f64; 6], pen: f64) -> [f64; 4] {
    let apply = |[x, y]: [f64; 2]| [t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5]];
    let [mut low, mut high] = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    let mut take = |p: [f64; 2]| {
        for i in 0..2 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    };
    match shape {
        GeometryShape::Round { center, radii } => {
            let half = [
                ((t[0] * radii[0]) * (t[0] * radii[0]) + (t[2] * radii[1]) * (t[2] * radii[1]))
                    .sqrt(),
                ((t[1] * radii[0]) * (t[1] * radii[0]) + (t[3] * radii[1]) * (t[3] * radii[1]))
                    .sqrt(),
            ];
            let c = apply(*center);
            take([c[0] - half[0], c[1] - half[1]]);
            take([c[0] + half[0], c[1] + half[1]]);
        }
        GeometryShape::Contour { points } | GeometryShape::Path { points } => {
            points.iter().for_each(|&p| take(apply(p)));
        }
    }
    let h = pen / 2.0;
    [
        low[0] - h,
        low[1] - h,
        high[0] - low[0] + pen,
        high[1] - low[1] + pen,
    ]
}

/// The marks a song is written from, in drawing order. Made here and nowhere
/// else: the exhibition, listening, the files and the apps then share a song.
pub fn song_shapes(scene: &GeometryScene) -> Vec<Shape> {
    let [w, h] = scene.canvas;
    (scene.marks.iter())
        .filter(|m| m.opacity > 0.0)
        .filter_map(|m| {
            let b = outline(&m.shape, m.transform, if m.filled { 0.0 } else { m.width });
            let (l, r) = (grid(b[0] / w), grid((b[0] + b[2]) / w));
            let (t, u) = (grid(b[1] / h), grid((b[1] + b[3]) / h));
            let hex =
                u32::from_str_radix(m.color.trim_start_matches('#'), 16).unwrap_or(0x80_80_80);
            (l < r && t < u).then(|| Shape {
                source: m.source_index as u32,
                x: ((l + r) / 2) as u16,
                y: ((t + u) / 2) as u16,
                width: (r - l) as u16,
                height: (u - t) as u16,
                rgb: [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8],
                curved: matches!(
                    m.primitive,
                    Primitive::Circle
                        | Primitive::Ellipse
                        | Primitive::Arc
                        | Primitive::Point
                        | Primitive::FreeLine
                ),
                filled: m.filled,
            })
        })
        .collect()
}
