// Copyright 2020 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

// An IIR blur.
//
// Based on http://www.getreuer.info/home/gaussianiir
//
// Licensed under 'Simplified BSD License'.
//
//
// Implements the fast Gaussian convolution algorithm of Alvarez and Mazorra,
// where the Gaussian is approximated by a cascade of first-order infinite
// impulsive response (IIR) filters.  Boundaries are handled with half-sample
// symmetric extension.
//
// Gaussian convolution is approached as approximating the heat equation and
// each timestep is performed with an efficient recursive computation.  Using
// more steps yields a more accurate approximation of the Gaussian.  A
// reasonable default value for `numsteps` is 4.
//
// Reference:
// Alvarez, Mazorra, "Signal and Image Restoration using Shock Filters and
// Anisotropic Diffusion," SIAM J. on Numerical Analysis, vol. 31, no. 2,
// pp. 590-605, 1994.

// TODO: Blurs right and bottom sides twice for some reason.

use super::ImageRefMut;

use super::sparse::Bands;

const STEPS: usize = 4;

/// Applies an IIR blur to premultiplied pixels. A nonpositive sigma disables that axis.
pub fn apply(sigma_x: f64, sigma_y: f64, src: ImageRefMut) {
    let bands = Bands::full(src.width as usize);
    apply_bands(sigma_x, sigma_y, src, &bands);
}

pub(super) fn apply_bands(sigma_x: f64, sigma_y: f64, src: ImageRefMut, bands: &Bands) {
    let (w, h) = (src.width as usize, src.height as usize);
    let coefficients = |s| {
        if s > 0.0 {
            gen_coefficients(s, STEPS)
        } else {
            (1.0, 1.0)
        }
    };
    let (lx, nx) = coefficients(sigma_x);
    let (ly, ny) = coefficients(sigma_y);
    let post_scale = ((nx * ny).sqrt() / (lx * ly).sqrt()).powi(2 * STEPS as i32);
    // Outside the bands the buffer stays zero through every pass and channel.
    let mut buf = vec![0.0; w * h];
    let data: &mut [u8] = bytemuck::cast_slice_mut(src.data);
    for channel in 0..4 {
        let mut any = false;
        for (y, row) in buf.chunks_exact_mut(w).enumerate() {
            for span in bands.row(y) {
                let start = (y * w + span.start) * 4;
                let row = &mut row[span.clone()];
                let mut filled = false;
                for (out, pixel) in row.iter_mut().zip(data[start..].chunks_exact(4)) {
                    filled |= pixel[channel] != 0;
                    *out = pixel[channel] as f64 / 255.0;
                }
                any |= filled;
                if filled && sigma_x > 0.0 {
                    for _ in 0..STEPS {
                        for x in 1..row.len() {
                            row[x] += nx * row[x - 1];
                        }
                        for x in (1..row.len()).rev() {
                            row[x - 1] += nx * row[x];
                        }
                    }
                }
            }
        }
        if !any {
            continue;
        }
        if sigma_y > 0.0 {
            // Columns are independent. Keep each column's operation order,
            // adding adjacent rows contiguously in each direction.
            let add = |y, dst: &mut [f64], from: &[f64]| {
                for span in bands.row(y) {
                    for (to, value) in dst[span.clone()].iter_mut().zip(&from[span.clone()]) {
                        *to += ny * value;
                    }
                }
            };
            for _ in 0..STEPS {
                for y in 1..h {
                    let (above, below) = buf.split_at_mut(w * y);
                    add(y, below, &above[w * (y - 1)..]);
                }
                for y in (1..h).rev() {
                    let (above, below) = buf.split_at_mut(w * y);
                    add(y - 1, &mut above[w * (y - 1)..], below);
                }
            }
        }
        for (y, row) in buf.chunks_exact(w).enumerate() {
            for span in bands.row(y) {
                let start = (y * w + span.start) * 4;
                for (v, pixel) in row[span.clone()]
                    .iter()
                    .zip(data[start..].chunks_exact_mut(4))
                {
                    pixel[channel] = (v * post_scale * 255.0) as u8;
                }
            }
        }
    }
}

fn gen_coefficients(sigma: f64, steps: usize) -> (f64, f64) {
    let lambda = (sigma * sigma) / (2.0 * steps as f64);
    let dnu = (1.0 + 2.0 * lambda - (1.0 + 4.0 * lambda).sqrt()) / (2.0 * lambda);
    (lambda, dnu)
}

#[cfg(test)]
mod tests;
