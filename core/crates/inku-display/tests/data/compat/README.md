`computer-lattice.svg` is a small synthetic display-profile computer fill: five-stop field, lattice paths, white scanline pattern, clip and glow. The support-table test checks that `display_svg` accepts this combination; it is not a pixel-parity reference.

`ink-spread-engine-104.svg` is a saved Score's pen line with ink spread
(`{"primitive":"line","from":[0.2,0.5],"to":[0.8,0.5],"weight":"pen","color":"black","ink_spread":"bleed"}`,
render seed 1, 1000 × 1000, the display profile) drawn by render engine 104, the core
of product `3a6c31b09` (2026-12-11, taken out with `git archive` and drawn with
`inku_render::render::render`). Its noise has `stitchTiles="stitch"`, which render
engine 105 stopped writing (`adf7aa410`). The support-table test checks that
`display_svg` still accepts it; it is not a pixel-parity reference.
