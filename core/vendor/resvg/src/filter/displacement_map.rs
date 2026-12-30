// Copyright 2020 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use super::{ImageRef, ImageRefMut};
use usvg::filter::{ColorChannel, DisplacementMap};

/// Applies a displacement map.
///
/// - `map` pixels should have a **unpremultiplied alpha**.
/// - `src` pixels can have any alpha method.
///
/// `scale_x` and `scale_y` are the `scale` attribute already converted
/// into the canvas coordinate system, i.e. the maximum displacement in pixels.
///
/// `src`, `map` and `dest` dimensions must match.
pub fn apply(
    fe: &DisplacementMap,
    scale_x: f32,
    scale_y: f32,
    src: ImageRef,
    map: ImageRef,
    dest: ImageRefMut,
) {
    debug_assert!(src.width == map.width && src.width == dest.width);
    debug_assert!(src.height == map.height && src.height == dest.height);

    for (i, row) in map.data.chunks_exact(src.width as usize).enumerate() {
        let start = i * src.width as usize;
        for (x, pixel) in row.iter().enumerate() {
            dest.data[start + x] = sample(fe, (scale_x, scale_y), src, pixel, x, i);
        }
    }
}

#[inline]
pub(super) fn sample(
    fe: &DisplacementMap,
    (scale_x, scale_y): (f32, f32),
    src: ImageRef,
    pixel: &rgb::RGBA8,
    x: usize,
    y: usize,
) -> rgb::RGBA8 {
    let calc_offset = |channel| {
        let c = match channel {
            ColorChannel::B => pixel.b,
            ColorChannel::G => pixel.g,
            ColorChannel::R => pixel.r,
            ColorChannel::A => pixel.a,
        };

        c as f32 / 255.0 - 0.5
    };

    let dx = calc_offset(fe.x_channel_selector());
    let dy = calc_offset(fe.y_channel_selector());
    let ox = (x as f32 + dx * scale_x).round() as i32;
    let oy = (y as f32 + dy * scale_y).round() as i32;

    if ox >= 0 && ox < src.width as i32 && oy >= 0 && oy < src.height as i32 {
        src.data[oy as usize * src.width as usize + ox as usize]
    } else {
        rgb::RGBA8::default()
    }
}
