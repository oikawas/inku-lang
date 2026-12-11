//! Drawn marks → material marks (PLAN §4.3 item 5).
//!
//! A mark's points get its affine transform, are divided by the scene's
//! canvas (short-side units) and are kept on a 1/1024 grid. Rounding is half
//! away from zero (`f64::round`), the same on every host.

use std::collections::BTreeMap;

use inku_render::geometry_export::{GeometryMark, GeometryShape};
use inku_render::palette::work_color_assignment;
use inku_score::{Color, Instruction, Seed};

use crate::material::{MAXIMUM_MARKS_PER_INSTRUCTION, MaterialMark, name_of};

/// The grid of a material position.
pub const GRID: f64 = 1024.0;
/// The largest `size_q` (four short sides).
pub const MAXIMUM_SIZE_Q: f64 = 4096.0;

/// Drawn hex colour (lowercase) → the Score colour the work assigned it,
/// from the same assignment the renderer makes. The first name in Score
/// order wins where two names share a colour.
#[must_use]
pub fn color_names_by_hex(
    color_map: &BTreeMap<String, String>,
    render_seed: Option<Seed>,
    catalog_id: Option<&str>,
) -> BTreeMap<String, String> {
    let assignment = work_color_assignment(color_map, render_seed, catalog_id);
    let mut names = BTreeMap::new();
    for color in Color::ALL {
        let name = color.as_str();
        if let Some(hex) = assignment.get(name) {
            names
                .entry(hex.to_ascii_lowercase())
                .or_insert_with(|| name.to_owned());
        }
    }
    names
}

/// OKLab lightness and chroma × 1000 of a `#rrggbb` colour; zero when it is not one.
#[must_use]
pub fn lightness_chroma_milli(hex: &str) -> (u16, u16) {
    let Some(channels) = inku_score::srgb_channels(hex) else {
        return (0, 0);
    };
    let [lightness, a, b] = inku_score::oklab_from_srgb(channels);
    let to_milli = |value: f64| (value * 1000.0).round().clamp(0.0, 65_535.0) as u16;
    (to_milli(lightness), to_milli((a * a + b * b).sqrt()))
}

fn grid(value: f64) -> u16 {
    (value * GRID).round().clamp(0.0, GRID) as u16
}

fn size_grid(value: f64) -> u16 {
    (value * GRID).round().clamp(0.0, MAXIMUM_SIZE_Q) as u16
}

/// The centre (canvas units) and box diagonal (short-side units) of a drawn mark.
#[must_use]
pub fn mark_center_and_diagonal(mark: &GeometryMark) -> ([f64; 2], f64) {
    let [a, b, c, d, e, f] = mark.transform;
    let apply = |[x, y]: [f64; 2]| [a * x + c * y + e, b * x + d * y + f];
    match &mark.shape {
        GeometryShape::Round { center, radii } => {
            let half_x = ((a * radii[0]) * (a * radii[0]) + (c * radii[1]) * (c * radii[1])).sqrt();
            let half_y = ((b * radii[0]) * (b * radii[0]) + (d * radii[1]) * (d * radii[1])).sqrt();
            (
                apply(*center),
                2.0 * (half_x * half_x + half_y * half_y).sqrt(),
            )
        }
        GeometryShape::Contour { points } | GeometryShape::Path { points } => {
            let mut low = [f64::INFINITY; 2];
            let mut high = [f64::NEG_INFINITY; 2];
            for point in points.iter().copied().map(apply) {
                for axis in 0..2 {
                    low[axis] = low[axis].min(point[axis]);
                    high[axis] = high[axis].max(point[axis]);
                }
            }
            if points.is_empty() {
                return ([0.0, 0.0], 0.0);
            }
            let width = high[0] - low[0];
            let height = high[1] - low[1];
            (
                [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0],
                (width * width + height * height).sqrt(),
            )
        }
    }
}

/// One drawn mark on the material grid. Its colour name comes from the drawn
/// hex through the work's assignment, else the instruction's colour.
#[must_use]
pub fn material_mark(
    mark: &GeometryMark,
    canvas: [f64; 2],
    names_by_hex: &BTreeMap<String, String>,
    fallback_color: &str,
) -> MaterialMark {
    let ([x, y], diagonal) = mark_center_and_diagonal(mark);
    let (lightness_milli, chroma_milli) = lightness_chroma_milli(&mark.color);
    let [a, b, c, d, e, f] = mark.transform;
    let apply = |[x, y]: [f64; 2]| [a * x + c * y + e, b * x + d * y + f];
    let ends_q = match &mark.shape {
        GeometryShape::Path { points } => match (points.first(), points.last()) {
            (Some(&first), Some(&last)) => {
                let ([x0, y0], [x1, y1]) = (apply(first), apply(last));
                Some([
                    grid(x0 / canvas[0]),
                    grid(y0 / canvas[1]),
                    grid(x1 / canvas[0]),
                    grid(y1 / canvas[1]),
                ])
            }
            _ => None,
        },
        _ => None,
    };
    let axes_q = match &mark.shape {
        GeometryShape::Round { radii, .. } => {
            let axes = [
                size_grid(2.0 * radii[0] * (a * a + b * b).sqrt()),
                size_grid(2.0 * radii[1] * (c * c + d * d).sqrt()),
            ];
            (axes[0] != axes[1]).then_some(axes)
        }
        _ => None,
    };
    MaterialMark {
        x_q: grid(x / canvas[0]),
        y_q: grid(y / canvas[1]),
        size_q: size_grid(diagonal),
        color: names_by_hex
            .get(&mark.color.to_ascii_lowercase())
            .cloned()
            .unwrap_or_else(|| fallback_color.to_owned()),
        lightness_milli,
        chroma_milli,
        ends_q,
        axes_q,
    }
}

/// Without drawn geometry: `count` marks (at most 64) at the instruction's
/// centre, its `at` region's centre or the canvas centre, sized from its
/// radius or size (else a quarter short side).
#[must_use]
pub fn score_only_marks(
    instruction: &Instruction,
    color_map: &BTreeMap<String, String>,
) -> Vec<MaterialMark> {
    let [x, y] = if let Some(center) = instruction.center {
        [center.x, center.y]
    } else if let Some(at) = &instruction.at {
        let [x0, y0, x1, y1] = at.region;
        [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
    } else {
        [0.5, 0.5]
    };
    let diagonal = if let Some(radius) = instruction.radius {
        2.0 * radius * std::f64::consts::SQRT_2
    } else if let Some(size) = instruction.size {
        (size.x * size.x + size.y * size.y).sqrt()
    } else {
        0.25
    };
    let color = name_of(&instruction.color);
    let (lightness_milli, chroma_milli) = color_map
        .get(&color)
        .map_or((0, 0), |hex| lightness_chroma_milli(hex));
    let count = instruction
        .arrangement
        .as_ref()
        .map_or(1, |arrangement| arrangement.count as usize)
        .clamp(1, MAXIMUM_MARKS_PER_INSTRUCTION);
    vec![
        MaterialMark {
            x_q: grid(x),
            y_q: grid(y),
            size_q: size_grid(diagonal),
            color,
            lightness_milli,
            chroma_milli,
            ends_q: None,
            axes_q: None,
        };
        count
    ]
}
