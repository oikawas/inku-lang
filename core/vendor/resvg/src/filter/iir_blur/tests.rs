// Copyright 2020 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use super::*;

// Reference recurrence before the row traversal change.
struct BlurData {
    width: usize,
    height: usize,
    sigma_x: f64,
    sigma_y: f64,
    steps: usize,
}

fn gaussianiir2d(d: &BlurData, buf: &mut [f64]) {
    // Filter horizontally along each row.
    let (lambda_x, dnu_x) = if d.sigma_x > 0.0 {
        let (lambda, dnu) = gen_coefficients(d.sigma_x, d.steps);

        for y in 0..d.height {
            for _ in 0..d.steps {
                let idx = d.width * y;

                // Filter rightwards.
                for x in 1..d.width {
                    buf[idx + x] += dnu * buf[idx + x - 1];
                }

                let mut x = d.width - 1;

                // Filter leftwards.
                while x > 0 {
                    buf[idx + x - 1] += dnu * buf[idx + x];
                    x -= 1;
                }
            }
        }

        (lambda, dnu)
    } else {
        (1.0, 1.0)
    };

    // Filter vertically along each column.
    let (lambda_y, dnu_y) = if d.sigma_y > 0.0 {
        let (lambda, dnu) = gen_coefficients(d.sigma_y, d.steps);
        for x in 0..d.width {
            for _ in 0..d.steps {
                let idx = x;

                // Filter downwards.
                let mut y = d.width;
                while y < buf.len() {
                    buf[idx + y] += dnu * buf[idx + y - d.width];
                    y += d.width;
                }

                y = buf.len() - d.width;

                // Filter upwards.
                while y > 0 {
                    buf[idx + y - d.width] += dnu * buf[idx + y];
                    y -= d.width;
                }
            }
        }

        (lambda, dnu)
    } else {
        (1.0, 1.0)
    };

    let post_scale =
        ((dnu_x * dnu_y).sqrt() / (lambda_x * lambda_y).sqrt()).powi(2 * d.steps as i32);
    buf.iter_mut().for_each(|v| *v *= post_scale);
}

#[test]
fn rows_match_the_original_column_passes() {
    let mut seed = 137u32;
    for (width, height) in [(1, 1), (1, 59), (67, 1), (37, 61), (129, 97)] {
        let n = width * height;
        for pattern in 0..3 {
            let mut input = vec![rgb::RGBA8::default(); n];
            for (i, p) in input.iter_mut().enumerate() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                if pattern == 1 && i % width == (i / width) % width {
                    *p = rgb::RGBA8::new(0, 53, 0, 129);
                } else if pattern == 2 {
                    *p = rgb::RGBA8::from(seed.to_le_bytes());
                }
            }
            for (sigma_x, sigma_y) in [
                (0.0, 0.0),
                (0.0, 1.75),
                (0.75, 0.0),
                (0.05, 0.25),
                (1.999, 1.3),
            ] {
                let d = BlurData {
                    width,
                    height,
                    sigma_x,
                    sigma_y,
                    steps: 4,
                };
                let mut expected = input.clone();
                let bytes: &mut [u8] = bytemuck::cast_slice_mut(&mut expected);
                for channel in 0..4 {
                    let mut buf: Vec<_> = bytes
                        .chunks_exact(4)
                        .map(|p| p[channel] as f64 / 255.0)
                        .collect();
                    gaussianiir2d(&d, &mut buf);
                    for (p, v) in bytes.chunks_exact_mut(4).zip(buf) {
                        p[channel] = (v * 255.0) as u8;
                    }
                }
                let mut actual = input.clone();
                apply(
                    sigma_x,
                    sigma_y,
                    ImageRefMut::new(width as u32, height as u32, &mut actual),
                );
                assert!(
                    actual == expected,
                    "{width}x{height}, {pattern}, {sigma_x}, {sigma_y}"
                );
            }
        }
    }
}
