// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Displace SourceGraphic only where a sample can reach nonzero ink.
//! Coordinates always belong to the entire filter, never to a local tile.

use super::*;
use std::ops::Range;
use usvg::filter::{ColorInterpolation, Input, Kind, TurbulenceKind};

const CELL: usize = 16;

// Consecutive active cells form a single horizontal interval. Adjacent
// rows share these intervals, so no allocation is needed per scanline.
pub(super) struct Bands(Vec<Vec<Range<usize>>>);

impl Bands {
    pub(super) fn full(width: usize) -> Self {
        Self(vec![std::iter::once(0..width).collect()])
    }

    pub(super) fn row(&self, y: usize) -> &[Range<usize>] {
        &self.0[if self.0.len() == 1 { 0 } else { y / CELL }]
    }

    fn pixels(&self) -> usize {
        self.0
            .iter()
            .flatten()
            .map(Range::len)
            .sum::<usize>()
            .saturating_mul(CELL)
    }
}

struct Grid {
    width: usize,
    cells: Vec<Vec<bool>>,
}

impl Grid {
    fn new(source: &tiny_skia::Pixmap) -> Self {
        let width = source.width() as usize;
        let mut cells =
            vec![vec![false; width.div_ceil(CELL)]; (source.height() as usize).div_ceil(CELL)];
        for (y, row) in source.data().chunks_exact(width * 4).enumerate() {
            for (active, block) in cells[y / CELL].iter_mut().zip(row.chunks(CELL * 4)) {
                *active = *active || block.iter().any(|&v| v != 0);
            }
        }
        Self { width, cells }
    }

    fn expanded(&self, radius: usize) -> Bands {
        let mut rows = Vec::with_capacity(self.cells.len());
        for y in 0..self.cells.len() {
            let mut spans: Vec<Range<usize>> = Vec::new();
            let neighbours =
                &self.cells[y.saturating_sub(radius)..=(y + radius).min(self.cells.len() - 1)];
            for x in 0..self.cells[0].len() {
                if !neighbours.iter().any(|row| row[x]) {
                    continue;
                }
                let start = x.saturating_sub(radius) * CELL;
                let end = ((x + radius + 1) * CELL).min(self.width);
                match spans.last_mut() {
                    Some(last) if last.end >= start => last.end = end,
                    _ => spans.push(start..end),
                }
            }
            rows.push(spans);
        }
        Bands(rows)
    }
}

pub(super) fn apply(
    filter: &usvg::filter::Filter,
    ts: usvg::Transform,
    region: IntRect,
    source: &tiny_skia::Pixmap,
) -> Option<Image> {
    let (first, second, last) = match filter.primitives() {
        [a, b] => (a, b, None),
        [a, b, c] => (a, b, Some(c)),
        _ => return None,
    };
    let (Kind::Turbulence(noise), Kind::DisplacementMap(map)) = (first.kind(), second.kind())
    else {
        return None;
    };
    if noise.stitch_tiles()
        || !matches!(map.input1(), Input::SourceGraphic)
        || !matches!(map.input2(), Input::Reference(name) if name == first.result())
    {
        return None;
    }
    for p in filter.primitives() {
        if p.color_interpolation() != ColorInterpolation::SRGB
            || p.rect().transform(ts)?.to_int_rect() != region
        {
            return None;
        }
    }
    let blur = if let Some(p) = last {
        let Kind::GaussianBlur(b) = p.kind() else {
            return None;
        };
        if !matches!(b.input(), Input::Reference(name) if name == second.result()) {
            return None;
        }
        match resolve_std_dev(b.std_dev_x().get(), b.std_dev_y().get(), ts) {
            Some((_, _, true)) => return None,
            Some((x, y, false)) => Some((x, y)),
            None => None,
        }
    } else {
        None
    };

    let (sx, sy) = ts.get_scale();
    if sx.approx_zero_ulps(4) || sy.approx_zero_ulps(4) {
        return None;
    }
    let scale = scale_coordinates(map.scale(), map.scale(), ts)?;
    // A channel varies from -1/2 to 1/2. Allow one extra pixel for
    // rounding. Bound the neighbourhood scan for unusual SVG scales.
    let reach = scale.0.abs().max(scale.1.abs()) * 0.5 + 1.0;
    if !reach.is_finite() || reach > 8.0 * CELL as f32 {
        return None;
    }
    let radius = (reach.ceil() as usize).div_ceil(CELL);
    let w = source.width() as usize;
    let (x, y) = noise_origin(region, ts);
    let octaves = noise.num_octaves();
    let coordinates = turbulence::Coordinates::new(
        w,
        source.height() as usize,
        x,
        y,
        sx as f64,
        sy as f64,
        noise.base_frequency_x().get() as f64,
        noise.base_frequency_y().get() as f64,
        octaves,
        false,
    )?;
    let grid = Grid::new(source);
    let bands = grid.expanded(radius);
    let mut output = tiny_skia::Pixmap::try_create(region.width(), region.height()).ok()?;
    let lattice = turbulence::lattice_for_seed(noise.seed());
    let fractal = noise.kind() == TurbulenceKind::FractalNoise;
    let src = source.as_image_ref();
    // Reuse the destination as row scratch. The two alpha conversions
    // intentionally retain the rounding of the intermediate noise image.
    turbulence::rows(
        output.data_mut().as_rgba_mut(),
        w,
        bands.pixels(),
        octaves,
        |(y, row)| {
            for span in bands.row(y) {
                let run = &mut row[span.clone()];
                turbulence::render_row(
                    y,
                    span.start,
                    run,
                    &coordinates,
                    octaves as usize,
                    fractal,
                    &lattice.0,
                    &lattice.1,
                );
                multiply_alpha(run);
                demultiply_alpha(run);
                for (x, pixel) in span.clone().zip(run) {
                    *pixel = displacement_map::sample(map, scale, src, pixel, x, y);
                }
            }
        },
    );
    if let Some((dx, dy)) = blur {
        // Same conservative margin as the clipped blur patch.
        let margin = ((16.0 * dx.max(dy) + 8.0).ceil() as usize).div_ceil(CELL);
        iir_blur::apply_bands(
            dx,
            dy,
            output.as_image_ref_mut(),
            &grid.expanded(radius + margin),
        );
    }
    Some(Image::from_image(output, ColorInterpolation::SRGB))
}

#[cfg(test)]
mod tests;
