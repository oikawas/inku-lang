<p align="center">
  <a href="README.ja.md">日本語</a> ｜ <strong>English</strong>
</p>

# Scripts that make the example words

Python scripts that make the definitions (`inku.macro-definition.v2`, with words for tools and the like that Saijiki v5 reads) of the twelve words in the [water, sky and autumn grass examples](../README.md).
A definition has no arithmetic, so these scripts compute the tables of positions, sizes and angles and write them out. They need only the standard library of Python 3.10 or later.

| File | Content |
|---|---|
| [helpers.py](helpers.py) | Small functions that make expressions (`semantic_ref`, `exact_decimal`, `cycle` and so on), the materials the words share, builders of one instruction, a scattered band, a scene and an object, and `Box`, which places a tilted arc inside an object's box |
| [water.py](water.py) | `{river}` (River 2.0.0), `{sea}` (Sea 2.0.0), `{stream}` (Stream 2.0.0), `{ripples}` (Ripples 4.0.0), `{water surface}` (WaterSurface 1.0.0) |
| [sky.py](sky.py) | `{clouds}` (Clouds 2.0.0), `{mist}` (Haze 1.0.0), `{sky}` (Heavens 2.0.0), `{rain}` (Rain 3.0.0), `{snow}` (Snow 2.0.0) |
| [akikusa.py](akikusa.py) | `{silver grass}` (Susuki 2.0.0, scene), `{reeds}` (Reed 1.0.0, object) |
| [build_v2.py](build_v2.py) | Collects the definitions and checks them against, or writes them into, the example files |

## Use

Run it in this folder.

```sh
python3 build_v2.py            # compare with the example files' definitions; "all definitions match" when all are the same
python3 build_v2.py --write    # write the definitions into the example files
python3 build_v2.py --dump out.json
```

`--write` replaces only each word's `definition` in `../water-nihonga/package.json`, `../sky-nihonga/package.json`, `../akikusa-nihonga/package.json` and the `../*.ddl.json` files that carry the word.
Notes, examples, pictures and the order of the keys are kept. To add or remove a word, first edit the entries of `words` in `package.json` directly.

## Changing a word

1. Change the tables or values in the word's script and raise the definition's `version` (passed to `scene(...)` or `thing(...)`).
2. Write it with `python3 build_v2.py --write` and raise the `version` in `package.json` too. To change a note or an example, edit `package.json` directly.
3. Rebuild the zip.

   ```sh
   cd ../sky-nihonga   # water is ../water-nihonga, autumn grasses ../akikusa-nihonga
   TZ=UTC touch -t 202612250000 package.json previews previews/*.png
   rm -f ../sky-nihonga.zip && zip -X -r ../sky-nihonga.zip package.json previews
   ```

4. Draw the examples across seeds with `uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 preview ../akikusa-nihonga.zip --before Washi. --lang en` (or `validate` to check definitions only; see [CLI reference](../../../manual/en/cli-reference.md)).
   Switch Web or macOS Settings to "Detailed" mode and check the file with "Add a plugin" under "Plugins" ("Cancel" ends without adding it).
   For the definitions alone, pass them to `scripts/rust-toolchain.sh run -q -p inku-ddl --example compile-score --locked --offline` at the top of the repository ([PLUGIN §7](../../../PLUGIN.md)).

The Saijiki pictures (`previews/*.png`) are not made by these scripts. Each word's example was drawn on a square canvas, and the part that fits the frame (twice 216×92) was cut out and reduced (only the sky was squeezed vertically, so that its whole gradation shows).

## Rules learned while making them

They are also gathered, with figures, in the product guide's [PLUGIN §3.10](../../../PLUGIN.md).

- **Check the anchors.** A shape at a numeric point, including a long arc, can extend beyond the canvas or object box before or after a transform. The whole group is omitted if a fixed numeric anchor itself leaves the canvas or box after the outermost `transform` (`numeric_transform_group_position_conflict`).
- **Mind the rounding.** A semicircle's sagitta is half its chord, and if rounding pushes it past half it cannot be drawn (`geometry_dimension_mismatch`). Use values that divide cleanly, such as multiples of 0.002.
- **No branches.** A `repeat` count cannot be 0, and no statement can be chosen by a condition. Write per-ring or per-line differences as `cycle` tables.
- **Positions by `cycle`.** Choosing x and y with separate `vary` statements mixes the tables. Choose a candidate as an integer with `vary`, then look up both the x and the y `cycle` tables with it.
- **`scatter` is one instruction.** With `movement: scatter` and `count`, one instruction scatters many marks (rain, snow). A `transform` can tilt them.
- **Tools and thickness.** Thickness is written with `thinness` (`extra_fine`, `fine`, `thick`, `extra_thick`).
- **Wide and tall canvases.** Positions are fractions of the canvas width and height, sizes fractions of its short side. Draw a face that covers the canvas in several aspect ratios, such as 2.35:1 and a tall one, to see that no edge shows. A part shifted sideways to join another part leaves it on a wide canvas. To keep them together, turn both back by the same angle, shift one of them almost straight up, and turn the whole group forward again (`row` in `akikusa.py`). On a tall canvas they still part.
- **Do not squeeze a scattered band vertically.** A `transform` pivots on the center of the drawn marks, so squeezing moves the band up or down with each seed.
- **An object's color is its main color.** In an object word without a color parameter, a color word replaces the most frequent literal color. In a definition that writes no color at all, like the reed, lines are black or white, whichever is farther from the background, and a color word is dropped with a diagnostic.
- **Objects and the figure count.** An object counts as one figure instruction (at most 64 per work), and its content counts toward the work-wide template-node and primitive-mark limits. Keep the count down for large objects.
