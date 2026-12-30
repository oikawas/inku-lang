# inku changes to resvg 0.50.0

This directory vendors the published `resvg 0.50.0` crate from
<https://crates.io/crates/resvg/0.50.0>, corresponding to upstream commit
`5bdbae64eefadc4bf0caa56dcf91702037929086` in
<https://github.com/linebender/resvg>. The upstream MIT and Apache-2.0 licenses
are included unchanged. Cargo registry metadata and the upstream crate's
standalone lockfile are omitted; `core/Cargo.lock` pins dependencies.
The README's chart links point to the upstream commit because the published
crate does not include those images.

There are seven local patches. They are the turbulence patch, the mask layer
patch, the clipped blur patch, the noise position patch, the turned grid patch,
the sparse filter patch and the layer limit patch below. The displacement patch that the vendored 0.48.1 carried (2026-10-31) is
gone: it backported upstream's fix #1157 ("`feDisplacementMap` no longer applies
`scale` twice", and the map is read with non-premultiplied colors), which resvg
0.50.0 contains. Upstream 0.50.0's `src/filter/displacement_map.rs` and
`apply_displacement_map` are the patched 0.48.1's byte for byte, so its pixels are unchanged. resvg 0.48.1
multiplied the `scale` attribute in twice and read the map premultiplied, so
with scale `s` it moved a pixel by `s * s` times the premultiplied channel
where Chrome and Skia move it by `s` times the plain channel: a scale of 8
moved a square 32 px in resvg 0.48.1 and 4 px in Chrome. The media of Saijiki
v3 write the look resvg 0.48.1 gave them as a specification displacement
(`inku-render/src/media.rs`, `Displacement`), so they must not be drawn by a
resvg older than 0.50.0 without that fix (the Server's former `resvg_py`).

The turbulence patch is confined to `src/filter/turbulence.rs` and its Rayon
dependency in `Cargo.toml`. It computes lattice coordinates and interpolation
weights once per axis and octave, then evaluates RGBA together. Gradient
vectors are stored contiguously in channel order instead of thousands of
small allocations. An eight-entry LRU cache reuses the seed-dependent lattice
and gradients across filters. At most 200,000 axis entries are retained during
a filter; larger tables use the original constant-memory pixel path.

Regions of at least 32,768 pixels and 65,536 pixel-octaves can use a single
lazy Rayon pool capped at four workers on macOS and two on other targets,
clamped to available CPU parallelism. Smaller regions stay sequential, and
pool construction failure falls back to the sequential path. Android always
executes prepared rows sequentially: the
shared row workers regressed representative Pixel 9 preview latency. Other
targets share the pool across concurrent renders, not per filter. Seed generation, per-channel floating-point operation order,
stitching (including coordinate-dependent wraps), octave accumulation,
clamping, and byte rounding retain upstream behavior. The patch adds no
unsafe code and does not lower raster resolution.

The patch was written on 0.48.1 and carried to 0.50.0 unchanged (2026-12-08):
upstream's `src/filter/turbulence.rs` is the same file in 0.48.1 and 0.50.0,
`apply_turbulence` in `src/filter/mod.rs` calls it with the same arguments,
and since #1155 (0.49.0) a filter inside a rotated or skewed group is drawn in
the group's own axes, so the transform the patch receives still has no
rotation or skew.

On macOS, the public pencil fixture at 4320 by 4320 pixels with nine
2048-side tiles had a warm mean region-render time of 3750.519 ms with two
workers and 3035.656 ms with four, about 19% shorter. Each policy was measured
for one initial cold iteration and two warm iterations; preparation time was
reported separately. The SHA-256 of all nine tiles' raw bytes in fixed
row-major tile order matched in all three iterations of both policies:
`500af047a9007eda3ac11690185c6ea242085a9ff6fdb42c01c71ad236acdb2e`.
This is a limited result for one public fixture and one fixed workload, not
evidence of optimal performance for all Macs or works, or lower app memory.
That digest predates the displacement patch (2026-10-31), which moved this
fixture's two `feDisplacementMap`. On 2026-12-08 the same command, run once
with each build one after the other on a busy Mac (load average about 9), gave
warm means of 4589.636 ms with 0.48.1+inku.2 and 4594.368 ms with
0.50.0+inku.1, and both builds gave the tiles' SHA-256
`a13c79447bf7dba5a4341d848d41ad34980dffe2994ec40849ce0f580598e0cc` in all three
iterations: the update neither slowed nor changed this fixture. Those times
are not comparable with the ones above.

The mask layer patch (2026-12-29, I-782) is confined to `src/render.rs` and
`src/mask.rs`, besides the `clip_layers` field that the other constructors of
`Context` set to false. Upstream draws a group with opacity, a blend mode, a
clip or a mask into a layer as large as the group's content, bounded only by
five times the canvas on each axis. A faint gouache or brush fill writes, for
each mark, a mask whose group covers nine times the sheet's area, so a 20 px dot
filled a 3000 by 3000 layer that was then masked down to the dot. While a mask's
content is drawn, `render_group` now cuts such a layer to the pixmap it is drawn
onto. The cut is made in whole pixels, and nothing outside that pixmap was ever
visible. It is not applied:

- outside a mask: a trial that cut every group without a filter moved 25 of
  the saved works below by more than 8 levels, one by 151;
- to a group with a filter on it or below it (its masks and SVG images
  included), nor to the groups below a filter: a filter reads pixels outside the
  target, so clipping its input can change the result.

The flag reaches a mask's mask, a group's mask and a pattern inside a mask: each
layer is cut to the pixmap that receives it. A clip path draws its
children without these layers, and an SVG image or `feImage` starts with the flag off.

A cut layer has another origin, so the same point has other f32 coordinates in
it, and tiny-skia chops a curve at the edge of the layer. Straight edges and
upright patterns in the tests are identical to upstream; a turned pattern's
bicubic samples round differently in a few pixels, and a curved edge can gain or
lose antialiasing samples (26 levels at most in the test; inku writes only
rectangles into these groups). Keeping upstream's left and top edges and cutting
only the right and bottom ones brought every differing work below back to zero,
but left the layers large: 18.4 s against 0.7 s for the work with 100 faint
brush groups, at a load average of 44. Of 205 saved works drawn 1000 px high, 189 stayed identical, and the others changed by
at most 2 levels in at most 38 pixels. Their parsing and rasterizing took 371 s
in all before and 210 s after, and that work 32.2 s before and 0.4 s after (one run each, macOS, load average 5 to 24 before and 7
to 9 after). `mask_layer_size` in `inku-svg-raster` checks the size of the
layers, not a time.

The clipped blur patch (2026-12-29, I-800) is confined to `src/render.rs`,
besides the `cut_blurs` field that the other constructors of `Context` set to
false. A computer fill lays two sheet-sized rects of scan lines in a group
clipped to the mark, and one of them carries a blur of 0.65 px. usvg already
bounds the clipped group's layer by its clip path, but upstream gives the
blurred rect a layer of its whole filter region, so each mark blurred the whole
sheet for the few pixels its clip shows. `render_group` now cuts the blurred
group's layer to the pixmap it is drawn onto, turned into that layer's axes and
widened by the blur's reach. It applies only when all of these hold:

- the blurred group is drawn onto the layer of a group that has a clip path and
  neither a filter nor a mask of its own;
- its one filter is one `feGaussianBlur` of `SourceGraphic`, it has no clip path
  and no mask, and it holds only paths.

Other groups keep upstream's layer: a filter that depends on its position or
reads far away has no such reach, and cutting every group moved many works (see
the mask layer patch). An edge of the filter region that lies inside the cut
stays where it was, and a blur that does not meet the pixmap is not drawn.

The reach is 16 sigma + 8 px, of the larger of the two sigmas in pixels. The box
blur (sigma of 2 px or more) ends within 4 sigma + 5 px. The recursive blur never
ends, but there its remainder is under the precision of its f64 sums, so the cut
does not change the truncation to bytes. What is left is the f32 rounding of a
pattern sampled from another origin. Of 205 saved works drawn 1000 px high, all
stayed identical. Of 18 saved works with many computer fills and three sheets of
turned, small, faint and sheet-edge ones, at 333, 1000 and 2160 px high,
the works stayed identical at the first two sizes, and no channel of any picture
changed by more than 1 level: in at most 28 pixels at 1000 px and 3960 at 2160.
Parsing and rasterizing these 21 at 1000 px took 156 s before and 9 s after, and
the work with 283 fills 53.1 s before and 0.5 s after (one run each, five at a
time, macOS, load average 7 to 8). `mask_layer_size` checks the size of this layer too.

The noise position patch (2026-12-29, I-725) uses `noise_origin` in
`src/filter/mod.rs`. Upstream reads the noise at the pixel's corner. Skia, which
draws the screens (Chrome and the apps), reads it at the pixel's centre and half
a unit of noise space further (`SkRasterPipeline`'s perlin noise stage), so the two
were `0.5 + 0.5 * scale` pixels apart on each axis: one pixel at scale 1. A coarse
noise hides that, and a grain near a pixel's size was another grain. The patch adds
that offset. Against Skia at 130, 200 and 400 px of a 200-unit noise, 98% of the
pixels are then within 2 levels and none is beyond 12, which is rounding.

The turned grid patch (2026-12-29, I-802) is confined to `render_group` in
`src/render.rs`. A filter in a turned or skewed group is drawn unturned into a layer,
and the layer is then turned into place. Skia (`Mapping::decomposeCTM`) leaves the
translation to that second step, so the layer's pixels lie on the grid of the unturned
space's origin. Upstream moves the layer first, which shifts the grid by the fraction
of the translation: a fine grain is then another grain, and a shaken edge another edge.
The patch leaves the translation to the second step as Skia does. A group that is not
turned keeps upstream's layer, and so does one turned by 180 degrees, as in Skia. Against Skia, of two filters under three turns and a skew
at 200, 203 and 300 px, 0.4% to 12% of the pixels were beyond 32 levels before, and at
most 0.06% after.

The sparse filter patch (2026-12-30, I-823) changes the work done inside
`src/filter`. The four IIR passes keep the original sequence of additions
within each column. Adding adjacent rows in contiguous spans improves
locality. The horizontal passes skip empty spans and the vertical passes
skip empty channels. A standalone library test retains the earlier column
recurrence for byte comparisons.

`sparse.rs` handles only an unstitched `feTurbulence` used as the map of
an `feDisplacementMap` of `SourceGraphic`, optionally followed by a
`feGaussianBlur` of that result with both device sigmas below 2 px.
Every primitive must use sRGB and cover the same device region as the
filter. Other chains, degenerate scales, oversized axis tables and a
displacement reach above 128 px use the general path. The last bound
limits the number of neighbouring rows scanned per cell.

Each occupied 16 px square is extended by half the largest absolute device
scale of the displacement plus one pixel for rounding, rounded up to whole
cells. The blur adds another 16 times the larger sigma plus 8 px, rounded
up separately. Spans use full-image noise coordinates, the same bounded
row pool (serial on Android), both intermediate alpha conversions and the
same displacement sampler as the general path. Layer bounds stay unchanged.

On macOS, the old and new release builds produced identical raw RGBA
digests at a 1024 px long edge for 205 saved drawings and 411 sample SVGs.
Four of these drawings also matched at 256, 512, 1000 and 2160 px.
For nine drawings, one pair at a time, both builds started rendering
the same SVG together. The two slowest inputs by previous render time
went from 129.4 to 10.3 s and from 89.8 to 6.1 s at 1024 px.
The one-minute load average at the start of each pair ranged from
12.0 to 15.9. These timings exclude parsing and PNG encoding.
The upstream comparison passed on macOS and Linux amd64.

The layer limit patch (2026-12-30, I-824) backports upstream
[#1238](https://github.com/linebender/resvg/pull/1238) in `src/render.rs`.
Each nested layer translates the canvas limit into its own coordinates.
This keeps the fivefold size limit while preventing gaps in large groups
and in tiles of large exports. In `src/path.rs`, inku also computes a fresh
limit for each pattern tile from its own pixmap dimensions. Review both
changes when upgrading to 0.51.0. That release includes #1238 but still
needs the pattern fix. See `inku-svg-raster/tests/oversized_layers.rs`.

The seed is not a patch of this crate. `inku_svg_raster::screen_noise_seeds` writes
each `feTurbulence` seed of 2^24 or more as the one the screens draw before resvg
parses the SVG: Blink reads the digits into another float than the correctly rounded
one, and Skia holds a seed past 32 bits at 2147483520 where resvg holds it at
2147483647. Every caller that parses an SVG for a PNG passes through it.

`inku-svg-raster` keeps the published resvg 0.50.0 as a test-only dependency.
Its `raster_equivalence` integration test compares every pixel with that
independent upstream renderer, with upstream's noise moved by the one pixel of the
noise position patch, including a full region
above the parallel threshold, stitched turbulence below that threshold, and
the zero-octave boundary. A second test compares groups inside masks: nested,
turned, masked, clipped and filtered ones, and an SVG image. A third compares
blurs in clipped groups, and the groups the clipped blur patch leaves alone. A turned
one is compared with its own uncut layer instead, since the turned grid patch moves it. The
fixtures are
drawn as they are, displacement included, since upstream's displacement is the
vendored one; a separate test
pins the displacement to the specification's amount, which the media of
Saijiki v3 rely on. When updating resvg, compare the
upstream algorithm and re-evaluate these patches instead of silently carrying them
onto a different implementation.

On Linux, run the focused comparison with
`scripts/rust-toolchain.sh test --locked --release -p inku-svg-raster --test raster_equivalence -- --nocapture`.
`INKU_RASTER_EQUIVALENCE_CASE` selects one named case; absent preserves the
five-case default and an unknown name fails. The macOS worker-policy check
selected only `parallel-full-region` and found zero changed pixels against
upstream. From the product checkout, reproduce that check and the fixed
pencil-only measurement (its digests above predate the noise position patch) with:

```sh
INKU_RASTER_EQUIVALENCE_CASE=parallel-full-region scripts/rust-toolchain.sh test --release --locked --offline -p inku-svg-raster --test raster_equivalence optimized_turbulence_preserves_upstream_images -- --exact --nocapture
scripts/rust-toolchain.sh run --release --locked --offline -p inku-svg-raster --example prepared-scene-profile -- ../server/reference/render-engine-41/C-filter-display-pencil.svg 3 --pencil-tiles-only
```

The `raster-profile` example measures parsing and rasterization separately and
emits raw-pixel SHA-256 digests; image comparisons run on Linux. Android's
`SvgRasterPerformanceTest` measures the packaged JNI path and Bitmap transfer
at preview resolution through the safe instrumentation runner.

The Server and the CLI draw their PNGs with this crate through the Python
wheel (`inku_render.svg_to_png`). The CLI records
`inku_render.raster_identity_json()` beside its PNGs; the Server writes it
only to its startup log, and its saved PNGs and thumbnails carry no record of
the rasterizer. The identity is this crate's version and `inku.N`, N being the count of local
patches above (`0.50.0+inku.7`). A new version or a new patch changes
`RASTER_IDENTITY` in `inku-render-python/src/lib.rs` in the same commit; its
test reads this file and the vendored `Cargo.toml`.
