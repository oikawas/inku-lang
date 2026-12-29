# inku Vocabulary Plugin Authoring and Installation Guide

This document is the complete reference for both human authors designing and installing `inku` vocabulary plugins and AI agents creating and validating new plugins from user instructions.

> The canonical source is [`PLUGIN.ja.md`](PLUGIN.ja.md) in Japanese. See [SPEC §4](SPEC.md) for the plugin boundary.

Plugins are **data-only vocabulary macros** with no executable code. Every definition expands into ordinary DDL drawing instructions. New plugin packages use `inku.plugin-package.v2` only (`v1` files are neither read nor converted).

---

## 1. End-to-End Workflow (Design, Validate, Install)

1. **Choose the kind**: Decide whether the word is an **object (`object`)** placed with caller-supplied position, count, and size, or a **scene (`scene`)** drawn across the canvas with its own layout.
2. **Write the definition**: Author the JSON definition in `inku.macro-definition.v2` (§2, §3). Compute complex geometry or curves outside (for example with a Python script) and emit them as `cycle` tables.
3. **Package it**: Bundle the definition, Japanese and English notes, optional examples, and optional preview PNGs into `package.json` (or a zip containing PNGs) using `inku.plugin-package.v2` (§5.1).
4. **Validate and visually inspect**: Run `inku-cli plugin validate` / `inku-cli plugin preview`, or open the "Add a plugin" check screen in the Web or macOS app to verify shape, definition, and example drawings (§5.1, §5.2).
5. **Install and call from DDL**: Install the verified file in the Web or macOS app, then call it in braces from DDL: `｛星｝を置く。` or `Place {stars}.` (§4).

### Choosing Between an Object and a Scene

A scene word’s line lists the colors its marks use. Marks without a specified color use black or white according to the ground. Words with a color parameter or no marks list no fixed colors.

| Aspect | Object (`kind: "object"`) | Scene (`kind: "scene"`) |
|---|---|---|
| Typical use | Stars, stones, birds, flowers, boats—motifs placed at arbitrary positions, counts, and sizes | Streams, sea, rain, young leaves, starry skies—full-canvas or self-arranged scenes |
| Coordinate frame | Invisible box (with declared `aspect`) from `(0.0, 0.0)` to `(1.0, 1.0)` | Whole canvas from `(0.0, 0.0)` to `(1.0, 1.0)` |
| `aspect` field | **Required** (two integers 1–16 joined by `:`, e.g. `"1:1"`, `"2:3"`) | Forbidden (`scene_has_aspect`) |
| `counter` field | Optional (`flat`, `long`, `general`) | Forbidden at top level (allowed only inside a `receives: "count"` parameter) |
| Caller position / count / size / angle | Applied automatically to the outer box (`Line up 3 {stars} in the range horizontal 0.1 to 0.9, vertical 0.2 to 0.4.`) | Inner coordinates stay fixed; declare `receives: "count"` to accept an inner count |
| Caller color | Replaces the primary literal color automatically even without a color parameter | Applied only when a color parameter is declared |
| Example syntax | **Needs a placing verb** (e.g. `Line up 3 {stars} in the range horizontal 0.1 to 0.9, vertical 0.2 to 0.4.`); bare `{stars}.` draws nothing | Bare name works (e.g. `{star field}.`) |

### Workflow for AI Agents Authoring a Plugin

When an AI agent creates a new plugin from a user's prompt, follow this sequence:

1. **Clarify requirements**: Determine `object` vs `scene`, Japanese and English names (`names.ja` / `names.en`), and whether color or count parameters are needed.
2. **Decompose geometry**: Only the **9 shapes** in §3.5 (`circle`, `ellipse`, `triangle`, `square`, `polygon`, `line`, `arc`, `point`, `cloudform`) are available. Because definitions have no arithmetic, compute symmetrical coordinates, circular layouts, or tilted arcs (§3.9 Figure 2) in an external script (e.g. Python) and emit `exact_decimal` values and `cycle` tables (see [docs/plugins/scripts/helpers.py](docs/plugins/scripts/helpers.py)).
3. **Self-check strict rules**: Verify every item in the §3.10 checklist—especially the `semantic_ref` IDs of §3.8, pairing `fluctuation_amplitude` with `fluctuation_quality`, unique local variable names across parallel `repeat`/`vary` blocks, full-width `｛｝` in `example_ja` and ASCII `{}` in `example_en`, staying inside `[0, 1]`, and keeping within §8 resource limits.
4. **Validate and preview**:
   - Run `inku-cli plugin validate package.json` where available and confirm zero problems.
   - Run `inku-cli plugin preview package.json` to inspect rendered SVGs across multiple seeds (add `--png` if needed) and verify visual intent and bounds.
   - Deliver `package.json` (or zip) to the user along with installation instructions (§5).

---

## 2. Object Example

This definition draws one yellow star. `id` is the stable lock identity; `names` are the visible DDL spellings. An object requires an aspect ratio (`aspect`), may declare a Japanese counter (`counter`), and never declares a `receives: "count"` parameter.

```json
{
  "schema": "inku.macro-definition.v2",
  "namespace": "Sky",
  "id": "Stars",
  "names": {"ja": ["星"], "en": ["stars"]},
  "kind": "object",
  "aspect": "1:1",
  "counter": "general",
  "version": "1.0.0",
  "parameters": {},
  "components": {},
  "body": [{
    "op": "emit",
    "fields": {
      "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
      "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
      "relative_scale": {"expr": "semantic_ref", "category": "relative_scale", "id": "small"},
      "color": {"expr": "semantic_ref", "category": "color", "id": "yellow"},
      "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
      "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
    }
  }]
}
```

For an object example, write a position and a count, such as `Line up 3 {stars} in the range horizontal 0.1 to 0.9, vertical 0.2 to 0.4.` The outer count repeats the whole object.

---

## 3. Definition Specification (inku.macro-definition.v2)

### 3.1 Top-Level Fields and a Scene Example

Write `schema`, `namespace`, `id`, `names`, `kind`, `version` (SemVer `MAJOR.MINOR.PATCH`), `parameters`, `components`, and `body`. `kind` is `"object"` or `"scene"`.

- **`object`**: Requires `aspect` (two integers from 1 to 16 separated by `:`) and may include `counter` (`"flat"`, `"long"`, or `"general"`).
- **`scene`**: Must omit both `aspect` and `counter`. A scene is drawn as an inserted composition.

```json
{
  "schema": "inku.macro-definition.v2",
  "namespace": "Sky",
  "id": "StarField",
  "names": {"ja": ["星原"], "en": ["star field"]},
  "kind": "scene",
  "version": "1.0.0",
  "parameters": {},
  "components": {},
  "body": [{"op": "emit", "fields": {
    "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
    "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
    "position_x": {"expr": "exact_decimal", "value": "0.500"},
    "position_y": {"expr": "exact_decimal", "value": "0.250"},
    "relative_scale": {"expr": "semantic_ref", "category": "relative_scale", "id": "small"},
    "color": {"expr": "semantic_ref", "category": "color", "id": "yellow"},
    "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
    "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
  }}]
}
```

### 3.2 Names and Identifiers

- **`namespace` and `id`**: Must start with an ASCII letter and contain only ASCII letters, digits, `_`, or `-`.
- **`names.ja` and `names.en`**: Arrays of visible names; **both languages must have at least one entry**. The first entry is the primary name; subsequent entries are aliases.
- **Allowed characters (strict whitelist)**:
  - No leading or trailing whitespace.
  - Must contain at least one alphabetic character (digits alone are rejected).
  - Only letters, digits, `ー`, `・`, and `-` are allowed. **Japanese names (`names.ja`) may not contain any whitespace** (ASCII or full-width). English names (`names.en`) allow single ASCII spaces `' '` only (no repeated spaces).
  - Punctuation such as `_`, `'`, braces, `.`, commas, control characters, and namespaced forms are forbidden (`invalid_plugin_name`).
- **Duplicates and collisions**:
  - Matching applies NFKC normalization, lowercasing, and whitespace collapsing.
  - A plugin may not claim a core Saijiki word (`name_is_core_word`).
  - Normalized duplicates within a definition—even across `names.ja` and `names.en`—are rejected (`duplicate_plugin_name`).
  - Within one catalog, each name belongs to a single word; installing a file that claims an already-installed name is refused (`name_taken`).

### 3.3 Expressions (`expr`) and Exact Decimals

Expression fields—such as `emit` `fields`, `use` `arguments`, `repeat` `count`, and `transform` amounts—are JSON objects identifying their kind with `expr` (structural fields `repeat.maximum`, `vary.range` numbers, and `relation.target_endpoint` take raw JSON values as exceptions).

| `expr` | Other fields | Meaning |
|---|---|---|
| `semantic_ref` | `category`, `id` | A vocabulary word (§3.8), e.g. `{"expr": "semantic_ref", "category": "color", "id": "red"}` |
| `exact_decimal` | `value` (string) | An exact decimal string used for all positions and dimensions, e.g. `{"expr": "exact_decimal", "value": "0.250"}` |
| `integer` | `value` (JSON integer) | An integer, used for `repeat` `count`, `cycle` `index`, `sides`, `emit` `count`, etc. |
| `number` | `value` (JSON number) | A floating-point number (f64), used for `transform` amounts and similar numeric fields |
| `boolean` | `value` (`true`/`false`) | A boolean value |
| `list` | `items` (array of exprs) | A fixed-length list |
| `cycle` | `items` (array of exprs), `index` (integer expr) | Picks the item at non-negative `index`, wrapping around to the start; all `items` must share the same type |
| `parameter` | `name` (string) | The value of a declared parameter |
| `local` | `name` (string) | The value of a `repeat` `index` or `vary` `binding` |

- **`exact_decimal` format**: Must be a JSON **string** with optional `+`/`-`, integer digits, and—if a decimal point is present—**at least one digit after the dot** (`"1."`, `"."`, scientific notation `"1e-3"`, units, and spaces fail with `invalid_exact_decimal`; `".5"` is accepted internally, though a leading zero such as `"0.5"` is recommended for readability). Coordinates normally lie in `0.000`–`1.000`, and dimensions are positive.
- **No arithmetic**: Addition, multiplication, and trigonometry are not supported inside definitions. Precompute values externally and emit them as `cycle` tables or `vary` choices.

### 3.4 Parameters and Primary-Color Replacement

- **Scene words (`scene`)**: Unbound caller position, size, angle, and similar modifiers are dropped individually with diagnostics while the body remains drawable. A numeric range on a scene word applies once to the whole body. For a single copy its center falls in the central two thirds of each axis of the range. The body keeps its scale, so a page-sized scene placed in the top third can extend above the page. As for shapes, a row of two or more scenes follows the chord crossing the canvas through the center of the range in the direction of the row. Divide the chord into equal intervals and center one copy in each.
- **Object words (`object`)**: Caller position, dimensions, tilt, count, movement, and relations act on the outer box. Appearance modifiers other than color reach the contents only when declared as parameters.

`parameters` maps parameter names to closed type definitions:

| `type` | Other fields | What a DDL call binds to it |
|---|---|---|
| `semantic_ref` | `category`, optional `dimension` | A word of that category written on the call (e.g. a color parameter receives "red" in `red {color stars}.`) |
| `exact_decimal` | optional `dimension` | A number written on the call. `dimension` is `radius`, `diameter`, `length`, `side`, `width`, `height`, `chord`, `sagitta`, `position_x`, or `position_y`. The caller may write a fraction such as `radius 1/3`. Literals inside the definition remain decimal. |
| `integer` | — | A number written on the call |
| `integer` (count) | `receives: "count"`, `minimum`, `maximum`, `omitted`, optional `counter` | The count written on a scene word (see below) |
| `number` | — | A number written on the call |
| `boolean` | — | Cannot be bound from DDL (**for `components` parameters only**) |
| `list` | `length`, `items` | Cannot be bound from DDL (**for `components` parameters only**) |

- **Required by default**: Every top-level parameter except a count parameter (`receives: "count"`) is **required**. A call that omits it is not drawn; no silent default is inserted. Consequently, `boolean` and `list` parameters should only be declared inside `components`.
- **One per category**: Parameter names never disambiguate two parameters of the same category; declare at most one per category.
- **Automatic primary-color replacement on objects**: An object word accepts a caller color even without declaring a color parameter. It replaces the definition's primary color: count all literal `color` `semantic_ref` values in `emit` statements across the body (including used components, repeats, varies, and transforms); the most frequent color wins (ties go to the first in body order). Emits whose color comes from a parameter, `cycle`, or `vary` are not counted. Accent colors remain unchanged. Without a primary color, the unbound color is omitted with a diagnostic.
- **Undeclared appearance words**: A declared color parameter binds explicitly as before. Undeclared appearance words of other categories—or an undeclared color on a scene word—are omitted alone with a diagnostic and do not override the definition.
- **Sway `dimension`**: A `variation` parameter can target a specific axis with `dimension`: `amplitude`, `frequency`, `quality`, or `spread` (bleeding), e.g. `{"type": "semantic_ref", "category": "variation", "dimension": "amplitude"}`.

**Receiving a count in a scene (`receives: "count"`)**: A count written on a scene word (`5 {star field}.`, `5個の｛星原｝。`) repeats the whole word from outside unless the definition declares an integer parameter with `receives: "count"` and reads it as the `count` of a body `repeat`:

```json
{
  "parameters": {
    "star_count": {
      "type": "integer",
      "receives": "count",
      "minimum": 1,
      "maximum": 9,
      "omitted": [3, 4, 5],
      "counter": "general"
    }
  }
}
```

- At most one top-level scene parameter may declare `receives: "count"` (forbidden on objects and component parameters).
- `minimum` must be at least 1 and at most `maximum`; `omitted` must be a non-empty list of distinct integers within `[minimum, maximum]`.
- Set the `repeat` `maximum` to at least the parameter's `maximum`.
- When the caller omits the count, one value from `omitted` is chosen deterministically from the call's seed.
- An out-of-range count drops only that word with `macro_binding_count_out_of_range` and draws the rest (never clamped).
- `counter` (`flat` for 枚, `long` for 本, `general` for 個) sets only the Japanese counter written by the underdrawing.

### 3.5 Positions and Sizes

- **Coordinates**: Positions inside a scene are fractions of the canvas; positions inside an object are fractions of its invisible box. In both cases `(0.0, 0.0)` is top left, `(1.0, 1.0)` bottom right, and `(0.5, 0.5)` the center; `x` scales with width and `y` with height. Named `place` values inside an object refer to regions of that box.
- **Reference edge for dimensions**: Scene dimensions are fractions of the canvas's short edge; object inner dimensions are fractions of the box's short edge. For example, `radius` `"0.24"` is 120 px when that short edge is 500 px, keeping circles round even on non-square canvases or boxes. Extending past the edge goes out of bounds.
- **`transform` units**: `translate_x` and `translate_y` use canvas units in a scene and box units inside an object. Scaling the outer box does not change stroke width or texture fineness.
- **Object outer box**: The whole object call resolves position, count, movement, size, angle, and relations as an ordinary rectangle with the declared `aspect`. Normal size and a single `side` scale the box's long edge; explicit `width` and `height` set both dimensions.
- **Size exclusivity**: Specify size with either numeric dimensions (such as `radius`) or `relative_scale`, never both. A shape with no size takes the ordinary DDL default (which differs from explicitly writing `relative_scale` `normal`).
- **Closed set of 9 shapes**: `circle`, `ellipse`, `triangle`, `square`, `polygon`, `line`, `arc`, `point`, and `cloudform`. (`free_line`, `semicircle`, and `crescent` are not valid in `shape`; express semicircles and crescents with `arc` + `proportion_arc_form`.) A plugin cannot add a tenth shape.

### 3.6 Body Statements and Concrete JSON Examples

`body` is an array of statements identified by `op`:

| `op` | Fields | Meaning and constraints |
|---|---|---|
| `emit` | `binding` (name or `null`, optional), `fields` | Emits one shape instruction (§3.7). Name `binding` to reference it in a `relation` |
| `repeat` | `count`, `maximum`, `index`, `body` | Repeats `body` `count` (integer expr) times. `maximum` is a raw JSON integer >= 1 and `count <= maximum`. `index` holds 0-based iteration index. A literal `0` count fails definition validation, and any count evaluating to `<= 0` at expansion fails with `RepeatCountInvalid` |
| `vary` | `binding`, `domain`, `choices` or `range`, `body` | Deterministically picks one value from the composition seed into `binding` for `body`. `choices` is a list of same-typed exprs; `range` is `{"start": ..., "end": ..., "step": ...}` (**raw JSON numbers**, not `expr` objects; mutually exclusive with `choices`). `domain` separates random streams across `vary` nodes |
| `use` | `component`, `arguments` | Invokes a component from the same definition's `components`, passing all of its declared parameters |
| `group` | `body` | Groups statements without adding placement or transforms |
| `transform` | `transform`, `body` | Moves, scales, or rotates all shapes in `body` together. `transform` holds at least one of `translate_x`, `translate_y`, `scale_x`, `scale_y`, `rotate_degrees` as **numeric exprs** (e.g. `{"expr": "number", ...}`). Scaling and rotation pivot on the group's bounding-box center; translation uses §3.5 units |
| `anchor` | `name`, `fields` | A non-drawing reference point. `fields` **must specify** either `place` or the `position_x` / `position_y` pair (empty `fields` fails during lowering) |
| `relation` | `kind`, `from`, `to`, optional `target_path_position`, optional `target_endpoint` | Declares a relation between two `emit` bindings or an `anchor` and an `emit`. Allowed `kind` values: `connected`, `touching`, `not_touching`, `between`, `along`, `cutting` |

**Critical implementation rules (common pitfalls)**:

- **Local variable names (`repeat` `index` and `vary` `binding`) must be unique across the whole body**: Reusing `"index": "i"` even in two separate, non-nested sibling `repeat` blocks inside the same root body (or same component body) fails with **`duplicate_local_binding`**. Always use distinct names such as `i1`, `i2`.
- **`vary` re-rolls every time it is reached**: Inside `repeat` it picks anew per iteration, and separate `vary` nodes for `x` and `y` pick independently. To avoid mixing coordinate pairs and overlapping shapes, keep coordinates in `cycle` tables and use `vary` for size, color, or an integer choice index.
- **No recursive or cross-definition components**: A component cannot invoke itself directly or indirectly, nor a component from another definition.
- **Ordering and adjacency rules for `relation`**:
  - `from` must precede `to` in expansion order (`from < to`).
  - Except for `anchor` → `emit` `connected` and `connected` with `target_path_position`, `relation` only connects **adjacent `emit` statements** (`to` immediately following `from` with no intervening `emit` or `anchor`).
  - `between` places `to` between `from` and the `emit` before `from`, so another `emit` must precede `from`.
  - An `anchor` can only be used with `kind: "connected"`, `from` naming the anchor and `to` naming an `emit` binding. Anchor connections cannot set `target_endpoint` or `target_path_position`, and the target `emit` should omit fixed `position_x`/`position_y` so it snaps to the anchor.
  - `target_endpoint` (raw string `"start"` / `"end"`) and `target_path_position` (numeric expr in `0.0`–`1.0` or `"interior"`) are valid only with `kind: "connected"` and are **mutually exclusive** (`invalid_endpoint_target`). `target_endpoint` requires `from` to be a `line` or `arc`; numeric `target_path_position` requires `from` to be a `line` only (`"interior"` works on both `line` and `arc`).
  - Joining two arcs with `touching` and setting `surface: solid` on the second fills their interior as a single closed contour (the leaf form; [SPEC §4.11](SPEC.md#411-the-boundary-of-freedom)).

#### Concrete JSON Example 1: `components` + `use` + `repeat` + `cycle` + `vary`

```json
{
  "components": {
    "petal": {
      "parameters": {
        "x": {"type": "exact_decimal", "dimension": "position_x"},
        "y": {"type": "exact_decimal", "dimension": "position_y"},
        "rot": {"type": "number"}
      },
      "body": [{
        "op": "transform",
        "transform": {
          "rotate_degrees": {"expr": "parameter", "name": "rot"}
        },
        "body": [{
          "op": "emit",
          "fields": {
            "shape": {"expr": "semantic_ref", "category": "shape", "id": "ellipse"},
            "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
            "position_x": {"expr": "parameter", "name": "x"},
            "position_y": {"expr": "parameter", "name": "y"},
            "width": {"expr": "exact_decimal", "value": "0.140"},
            "height": {"expr": "exact_decimal", "value": "0.060"},
            "color": {"expr": "semantic_ref", "category": "color", "id": "red"},
            "touch": {"expr": "semantic_ref", "category": "touch", "id": "watercolor"},
            "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
          }
        }]
      }]
    }
  },
  "body": [{
    "op": "repeat",
    "count": {"expr": "integer", "value": 4},
    "maximum": 4,
    "index": "petal_idx",
    "body": [{
      "op": "vary",
      "binding": "rot_jitter",
      "domain": "petal_angle",
      "range": {"start": -8.0, "end": 8.0, "step": 2.0},
      "body": [{
        "op": "use",
        "component": "petal",
        "arguments": {
          "x": {
            "expr": "cycle",
            "index": {"expr": "local", "name": "petal_idx"},
            "items": [
              {"expr": "exact_decimal", "value": "0.500"},
              {"expr": "exact_decimal", "value": "0.620"},
              {"expr": "exact_decimal", "value": "0.500"},
              {"expr": "exact_decimal", "value": "0.380"}
            ]
          },
          "y": {
            "expr": "cycle",
            "index": {"expr": "local", "name": "petal_idx"},
            "items": [
              {"expr": "exact_decimal", "value": "0.380"},
              {"expr": "exact_decimal", "value": "0.500"},
              {"expr": "exact_decimal", "value": "0.620"},
              {"expr": "exact_decimal", "value": "0.500"}
            ]
          },
          "rot": {"expr": "local", "name": "rot_jitter"}
        }
      }]
    }]
  }]
}
```

#### Concrete JSON Example 2: Closed Leaf Fill (`touching`) and `anchor` + `connected`

```json
[
  {
    "op": "anchor",
    "name": "stem_tip",
    "fields": {
      "position_x": {"expr": "exact_decimal", "value": "0.500"},
      "position_y": {"expr": "exact_decimal", "value": "0.620"}
    }
  },
  {
    "op": "emit",
    "binding": "leaf_a",
    "fields": {
      "shape": {"expr": "semantic_ref", "category": "shape", "id": "arc"},
      "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
      "chord": {"expr": "exact_decimal", "value": "0.180"},
      "sagitta": {"expr": "exact_decimal", "value": "0.040"},
      "color": {"expr": "semantic_ref", "category": "color", "id": "green"},
      "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
      "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
    }
  },
  {
    "op": "emit",
    "binding": "leaf_b",
    "fields": {
      "shape": {"expr": "semantic_ref", "category": "shape", "id": "arc"},
      "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
      "chord": {"expr": "exact_decimal", "value": "0.180"},
      "sagitta": {"expr": "exact_decimal", "value": "0.040"},
      "color": {"expr": "semantic_ref", "category": "color", "id": "green"},
      "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
      "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
    }
  },
  {
    "op": "relation",
    "kind": "connected",
    "from": "stem_tip",
    "to": "leaf_a"
  },
  {
    "op": "relation",
    "kind": "touching",
    "from": "leaf_a",
    "to": "leaf_b"
  }
]
```

### 3.7 `emit` Fields and Per-Shape Rules

An `emit` accepts exactly these **32 fields** and no others (`surface_fineness`, `surface_density`, `surface_underlayer`, `rotation`, etc. are rejected). Mismatched categories are rejected; omitted fields follow ordinary DDL defaults.

| Field | Type / Category | Notes |
|---|---|---|
| `shape` | `semantic_ref` (`shape`) | **Required**. One of the 9 shapes in §3.5 (`free_line` forbidden) |
| `movement` | `semantic_ref` (`movement`) | **Required**. Accepts `place`, `scatter`, `draw`, `line_up`, `tile`, `fill`; `place` and `scatter` are the most predictable inside composite macros |
| `place` | `semantic_ref` (`place`) | Mutually exclusive with `position_x` / `position_y`. Allowed 8 words only: `center`, `top`, `bottom`, `left_edge`, `right_edge`, `top_edge`, `bottom_edge`, `corner` (`start`/`end`/`partway` forbidden) |
| `position_x`, `position_y` | `exact_decimal` | Must be written as a pair (mutually exclusive with `place`). Fractions of canvas (scene) or box (object) |
| `radius`, `diameter`, `length`, `side`, `width`, `height`, `chord`, `sagitta` | `exact_decimal` | Numeric dimensions (mutually exclusive with `relative_scale`). `width`+`height` and `chord`+`sagitta` must be pairs |
| `relative_scale` | `semantic_ref` (`relative_scale`) | Scale factor on normal size (mutually exclusive with numeric dimensions) |
| `color` | `semantic_ref` (`color`) | Abstract color (9 colors) |
| `touch` | `semantic_ref` (`touch`) | Drawing medium (12 tools) |
| `continuity` | `semantic_ref` (`continuity`) | Stroke continuity (`solid`, `dashed`, `dotted`). `dashed`/`dotted` work on `line` only (dropped with diagnostics on arcs and closed shapes) |
| `surface` | `semantic_ref` (`surface`) | Fill/texture: `none` (outline only), `solid` (flat fill), `sweep`, `brushmarks`, `grain`, `stipple`, `hatch`, `crosshatch`, `aquatint` (mezzotint) |
| `surface_intensity` | `semantic_ref` (`handling`) | Density (`dense`, `temperate`, `faint`). Does not apply to `computer` (digital) lines/outlines |
| `angle` | `semantic_ref` (`angle`) | Tilt (8 words). Forbidden on `point` |
| `thinness` | `semantic_ref` (`thinness`) | Stroke/outline width (`extra_fine`, `fine`, `thick`, `extra_thick`) |
| `fluctuation_amplitude` | `semantic_ref` (`variation`) | Sway amplitude (`narrowly`, `broadly`). **Cannot be used alone: must be paired with `fluctuation_quality` (`swaying` or `undulating`)**—otherwise validation fails with `fluctuation_amplitude_without_quality` |
| `fluctuation_frequency` | `semantic_ref` (`variation`) | Sway interval (`loosely`, `tightly`) |
| `fluctuation_quality` | `semantic_ref` (`variation`) | Sway quality (`swaying`, `undulating`). Forbidden on `point` |
| `ink_spread` | `semantic_ref` (`variation`) | Ink bleeding (`bleeding` only). Independent of sway |
| `proportion_aspect` | `semantic_ref` (`ratio`) | `tall` or `wide` |
| `proportion_width_extent` | `semantic_ref` (`ratio`) | `full_width` or `half_width` |
| `proportion_arc_form` | `semantic_ref` (`ratio`) | Arc form (`semicircle` or `crescent` only) |
| `shape_form` | `semantic_ref` (`shape_form`) | `regular` only |
| `sides` | `integer` (5–8) | Polygon side count (defaults to 5) |
| `count` | `integer` (or count parameter) | Mark count for `scatter`, etc. Use `repeat` when individual members vary |
| `layout_direction` | `semantic_ref` (`angle`) | Arrangement direction (used with `line_up`, etc.) |

#### Per-Shape Quick Reference

| Shape | Primary dimensions | `surface` rules | Additional rules |
|---|---|---|---|
| `circle` | `radius` or `diameter` | Any surface | — |
| `ellipse` | `width` + `height` | Any surface | `width` and `height` pair required |
| `square` | `side`, or `width` + `height` | Any surface | — |
| `triangle` | `width` + `height` (`side` only when paired with `shape_form: regular`) | Any surface | `side` without `shape_form` is rejected |
| `polygon` | `radius` or `diameter` | Any surface | `sides` integer `5`–`8` |
| `cloudform` | `width` + `height` (pair required) | Any surface | `radius`/`diameter` forbidden; contour varies by seed |
| `line` | `length` | `none`, `sweep`, `grain` only (`solid`, `brushmarks`, `stipple`, `hatch`, `crosshatch`, `aquatint` forbidden) | `dashed` / `dotted` allowed |
| `arc` | `chord` + `sagitta` (pair required; crescents take `relative_scale` or aspect-matched `width`+`height`) | `none`, `sweep`, `grain` (`solid` allowed when closing two arcs via `touching` or with `proportion_arc_form: crescent`, where only `solid` or omitted is allowed) | `sagitta <= chord / 2` required; `dashed` / `dotted` forbidden |
| `point` | `radius` or `diameter` | No surface words | `angle` and `fluctuation_*` forbidden |

### 3.8 Complete `semantic_ref` Reference (Saijiki v5)

The document vocabulary is in `saijiki-v5.json`. Macro definitions use the closed list of `semantic_ref` identifiers below. Position, angle, size and relation IDs retired from documents remain valid inside definitions.

> **Watch for ID vs display-name differences**: The tool "digital" (`デジタル`) uses ID **`computer`**, and the surface "mezzotint" (`メゾチント`) uses ID **`aquatint`** (`mezzotint` is the `ground` ID). Retired `saijiki-v2` IDs (`rotring`, `crayon`, `brush_thin`, `brush_thick`, `burin`, `drypoint`, `dash_dot`, `waxing`, `waning`) are rejected with `unknown_semantic_id`.

| `category` | Valid `id` values (English / Japanese) | Notes for `emit` / macros |
|---|---|---|
| `shape` | `circle` (円), `ellipse` (楕円), `triangle` (三角), `square` (四角), `line` (線), `arc` (弧), `point` (点), `cloudform` (雲形), `polygon` (多角形) | **Only these 9** (`free_line` is rejected) |
| `angle` | `horizontal` (水平), `vertical` (垂直), `diagonal` (斜め), `rising` (右上がり), `falling` (右下がり), `left_rising` (左上がり), `left_falling` (左下がり), `rotated` (回転) | All 8 valid (not on `point`) |
| `touch` | `silverpoint` (銀筆), `pencil` (鉛筆), `pen` (ペン), `chalk` (チョーク), `oil_pastel` (オイルパステル), `gouache` (ガッシュ), `watercolor` (水彩), `oil_paint` (油彩), `painting_knife` (ペインティングナイフ), `etching` (エッチング), **`computer` (digital / デジタル)**, `technical_pen` (製図ペン) | All 12 valid |
| `continuity` | `solid` (実線), `dashed` (破線), `dotted` (点線) | `dashed` / `dotted` on `line` only |
| `surface` | `none` (empty / 空), `solid` (flat / 塗り), `sweep` (刷き), `brushmarks` (刷毛目), `grain` (粒), `stipple` (点描), `hatch` (平行線), `crosshatch` (交差線), **`aquatint` (mezzotint / メゾチント)** | See §3.7 for line/arc limits |
| `handling` | `dense` (濃い), `temperate` (moderate / 程よい), `faint` (薄い) | For `surface_intensity` (`bleeding` is in `variation`) |
| `color` | `white` (白), `black` (黒), `blue` (青), `red` (赤), `green` (緑), `gray` (灰), `yellow` (黄), `orange` (橙), `purple` (紫) | All 9 valid |
| `variation` | Amplitude: `narrowly` (小さく), `broadly` (大きく) / Frequency: `loosely` (ゆるやかに), `tightly` (小刻みに) / Quality: `swaying` (揺れる), `undulating` (波打つ) / Spread: `bleeding` (にじみ) | `narrowly`/`broadly` require `swaying`/`undulating` |
| `place` | `top` (上), `bottom` (下), `center` (中心), `left_edge` (左端), `right_edge` (右端), `top_edge` (上端), `bottom_edge` (下端), `corner` (隅) | **Only these 8** (`start`/`end`/`partway` forbidden) |
| `movement` | `place` (置く), `line_up` (並べる), `draw` (引く), `scatter` (散らす), `fill` (埋める), `tile` (敷き詰める) | All 6 accepted (`place` and `scatter` recommended) |
| `ratio` | `tall` (縦長), `wide` (横長), `full_width` (全幅), `half_width` (半幅), `semicircle` (半円), `crescent` (三日月) | Map to the matching `proportion_*` field |
| `thinness` | `extra_fine` (very thin / ごく細い), `fine` (thin / 細い), `thick` (太い), `extra_thick` (very thick / ごく太い) | Omitting uses the tool's normal width |
| `relative_scale` | `very_small` (ごく小さな), `small` (小さな), `normal` (普通の大きさ), `large` (大きな), `very_large` (ごく大きな) | Retired from documents. These 5 words are recommended (`slightly_small`, `slightly_large`, `extra_large`, `huge` also accepted internally for compatibility) |
| `shape_form` | `regular` (正形) | Closed core category outside Saijiki |
| `relation` (`op: "relation"` `kind`) | `along` (沿う), `not_touching` (触れない), `touching` (触れる), `cutting` (切る), `between` (間に), `connected` (つながる) | **Only these 6** in macro `relation` (`resting_on`, `inside`, `overlapping`, `crossing`, `mirrored` unsupported) |

> `ground`, `fineness`, `underlayer`, `sequence`, and `process` (`scraped`, `reserved`, `restated`) exist in Saijiki v5, but cannot be emitted from macro `emit` fields.

To print the live list directly from `saijiki-v5.json`, and from `saijiki-v4.json` for the words retired from documents, at the root of a repository checkout:

```sh
python3 - <<'PY'
import json
from collections import defaultdict

names = {
    "katachi": "shape", "katamuki": "angle", "tezawari": "touch", "tsuranari": "continuity",
    "omote": "surface", "sabaki": "handling", "kime": "fineness", "ji": "ground",
    "iro": "color", "yuragi": "variation", "basho": "place", "ugoki": "movement",
    "jun": "sequence", "wariai": "ratio", "futosa": "thinness", "ookisa": "relative_scale", "kotei": "process",
}
def words(edition):
    """category -> {id: names} of one Saijiki edition."""
    asset = json.load(open(f"core/crates/inku-ddl/assets/saijiki-{edition}.json", encoding="utf-8"))
    by_cat = defaultdict(dict)
    for cat in asset["categories"]:
        for w in cat["words"]:
            by_cat[w.get("semantic_category") or names[cat["key"]]][w["id"]] = f"{w['surface_ja']} / {w['surface_en']}"
    for r in asset["relations"]:
        by_cat["relation"][r["relation_type"]] = f"{r['surface_ja']} / {r['surface_en']}"
    return by_cat

current, before = words("v5"), words("v4")
for title, now, other in (("v5", current, {}), ("retired from documents", before, current)):
    print(f"[{title}]")
    for cat, items in now.items():
        left = [f"{i} ({n})" for i, n in items.items() if i not in other.get(cat, {})]
        if left:
            print(f"{cat}: " + ", ".join(left))
PY
```

### 3.9 Coordinates and Shapes in Figures

**Figure 1: An arc's reference point.** An arc's `position_x` and `position_y` are the midpoint of its chord. The chord lies level and the arc bulges up (toward smaller `y`) by `sagitta`. `chord` is the chord's length; a semicircle has `sagitta` equal to exactly half of `chord`.

<img src="docs/assets/plugin/arc.svg" width="440" alt="The midpoint of a level chord is position_x, position_y, and the arc bulges up from it by sagitta. The chord's length is chord">

**Figure 2: Making a tilted arc.** Construct an arc between two arbitrary points with `transform`:

1. Place it as a level arc at the center of the canvas (or box, inside an object). Set `position_y` to `0.5 + (sagitta / 2) / H` (where `H = height / short_side`; for a square or landscape canvas/box, `0.5 + sagitta / 2`) so its bounding-box center C sits at `(0.5, 0.5)`.
2. `scale_x`, `scale_y`, and `rotate_degrees` act around C.
3. `translate_x` and `translate_y` then move the whole group (in §3.5 units).

The initial level arc must already fit inside `[0, 1]` (§3.10). For a long arc, place it shrunk and restore it with `scale_x` / `scale_y`. See `Box.arc` in [docs/plugins/scripts/helpers.py](docs/plugins/scripts/helpers.py) for reference math.

<img src="docs/assets/plugin/tilted-arc.svg" width="660" alt="1 a flat arc placed at the canvas center. 2 scaled and turned about C, the center of its bounding box. 3 then the whole is moved">

**Figure 3: Inside an object's box.** An object draws inside an invisible box. Positions and `translate_x` / `translate_y` are fractions of the box's width and height; dimensions are fractions of its short side (§3.5).

<img src="docs/assets/plugin/object-box.svg" width="520" alt="Enlarging a box placed on the canvas: top left is (0, 0) and bottom right (1, 1). Positions and moves are fractions of the box's width and height, sizes of its short side">

### 3.10 Practical Tips and Pre-Submission Checklist

Validation verifies structure and rules, not aesthetics. The following practices were verified with the shared core while authoring the samples ([docs/plugins](docs/plugins/README.md)):

- **Draw to check**: Visual appearance can only be verified by rendering. `inku-cli plugin preview FILE` renders each word's example across multiple composition seeds without installing, writing SVGs and a side-by-side `index.html` ([CLI reference](manual/en/cli-reference.md)). On the Web, load an `inku.ddl-export.v2` via "New instructions" → "Load"; Web administrators and macOS users can also inspect example drawings in the "Add a plugin" check screen and click "Cancel".
- **Check anchor positions.** Shapes placed at numeric points may extend beyond the canvas or object box before and after a transform. If a fixed numeric anchor lies outside that boundary after the outermost `transform`, the whole group is omitted (`numeric_transform_group_position_conflict`). Check the anchors in every `vary` candidate.
- **Avoid rounding overflow**: Dimensions are evaluated as written. A semicircle whose `sagitta` rounds above `chord / 2` fails with `geometry_dimension_mismatch`. Choose cleanly divisible chords such as multiples of `0.002`.
- **Use `cycle` tables instead of branches**: A `repeat` count of `0` (literal `0`, or any expression evaluating to `<= 0` at expansion) fails. Express per-element variations with `cycle` tables.
- **`cycle` indices must be integers**: Values from `vary` `range` are floating-point and cannot index a `cycle`. Use integer `vary` `choices` to index tables.
- **Precompute with scripts**: Compute coordinates, angles, and dimensions externally (e.g. Python; see [docs/plugins/scripts](docs/plugins/scripts/README.md)).
- **Scattering (`scatter`)**: Combine `movement: "scatter"` with `count` (integer or count parameter) to distribute many marks in one `emit`. Set `place`, `length`/`radius`/`angle`, and an optional `transform`.
- **Sway guide**: `broadly` sways widely, `narrowly` slightly (always pair with `swaying` or `undulating`); `loosely` creates long gentle waves, `tightly` fine crinkles; `undulating` is regular, `swaying` irregular; `ink_spread: bleeding` adds a soft outer halo.
- **Object box sizing**: Non-square boxes (`aspect: "1:2"`, etc.) support `transform` as long as shapes stay inside the box. Because normal-sized objects can look small, test `"large"` in examples as well.
- **Object budget**: An object call counts as 1 instruction toward the work's 64-instruction limit (§8), while its expanded shapes count toward the work-wide template-node (128) and primitive-mark (400) limits. Keep example counts modest for complex objects.

#### Pre-Submission Checklist (Humans & AI Agents)

- [ ] `schema` is `"inku.plugin-package.v2"` on the package and `"inku.macro-definition.v2"` on every definition
- [ ] Every definition's `namespace` matches the package's `namespace`
- [ ] Both `names.ja` and `names.en` are non-empty, `names.ja` contains no spaces, and no name collides with core words or forbidden characters
- [ ] `object` definitions include `aspect`; `scene` definitions omit both `aspect` and `counter`
- [ ] All `semantic_ref` entries match §3.8 (watch `computer` and `aquatint`)
- [ ] Every `emit` with `fluctuation_amplitude` also specifies `fluctuation_quality`
- [ ] All `repeat` `index` and `vary` `binding` names are unique within each body
- [ ] `example_ja` wraps the primary name in **full-width** `｛…｝`, `example_en` uses **ASCII** `{…}`, and object examples include a placing verb (`置く` / `Place`)
- [ ] At least one of `note_ja` / `note_en` is present and <= 100 characters
- [ ] Every emitted shape fits inside `[0, 1]` and stays within §8 limits (128 nodes / 400 marks)

---

## 4. Calling a Plugin from DDL

The Web and macOS Saijiki and settings display each word's Japanese and English names, kind, note, example, and preview picture. The DDL editor autocompletes names after a brace and displays shared-core validation markers, reasons, and hover previews. Notes serve both the Stage 1 underdrawing prompt and the Saijiki description.

Call a visible name (primary or alias) inside braces: `｛星｝を置く。` or `Place {stars}.` Attach ordinary modifiers to the call. Composition and laws treat an object as a rectangle of its `aspect` while preserving its internal form; scenes remain inserted drawings. Saved works keep copies of their definitions and locks, so replays remain valid even if the installed plugin is later replaced or removed.

---

## 5. Packaging, Validation, and Installation

Platform support summary:

| Host | Toggle bundled plugin | Validate / install / replace / delete v2 packages | Load export file (single work) | Validation / preview CLI |
|---|---|---|---|---|
| **Web / Server** | Yes (admin) | Yes (admin, Settings "Detailed" mode) | Yes (all users) | — |
| **macOS app** | Yes | Yes (Settings "Detailed" mode) | Yes | — |
| **Android app** | Yes | No | Yes | — |
| **CLI (`inku-cli`)** | List (`list`) | Validate (`validate`, admin required) | Paint from file | Yes (`preview`, login required) |

### 5.1 Adding a plugin file from the Web

Save this one-word package as `package.json` to add it from Web settings. To bundle custom preview pictures, create a zip with `package.json` at the archive root alongside PNGs and set `"preview": "previews/stars.png"` (relative path; no leading `/` or `..`). If `preview` is omitted, a preview image is generated automatically from the rendered Japanese example (`example_ja`) fitted into 216×92 and 432×184 frames.

```json
{
  "schema": "inku.plugin-package.v2",
  "namespace": "Sky",
  "name": "night",
  "version": "1.0.0",
  "description_ja": "夜空の語。",
  "description_en": "Words of the night sky.",
  "words": [{
    "definition": {
      "schema": "inku.macro-definition.v2",
      "namespace": "Sky",
      "id": "Stars",
      "names": {"ja": ["星"], "en": ["stars"]},
      "kind": "object",
      "aspect": "1:1",
      "counter": "general",
      "version": "1.0.0",
      "parameters": {},
      "components": {},
      "body": [{"op": "emit", "fields": {
        "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
        "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
        "relative_scale": {"expr": "semantic_ref", "category": "relative_scale", "id": "small"},
        "color": {"expr": "semantic_ref", "category": "color", "id": "yellow"},
        "touch": {"expr": "semantic_ref", "category": "touch", "id": "pencil"},
        "surface": {"expr": "semantic_ref", "category": "surface", "id": "solid"}
      }}]
    },
    "note_ja": "夜空に黄色い星を描く。",
    "note_en": "Draws a yellow star in the night sky.",
    "example_ja": "｛星｝を置く。",
    "example_en": "Place {stars}."
  }]
}
```

**Package fields**: Top-level fields are `schema`, `namespace`, `name`, `version`, optional `description_ja` / `description_en`, `authors` (list of strings), `license`, and `words`. Each word accepts only `definition`, `note_ja` / `note_en`, `example_ja` / `example_en`, and `preview`.

- At least one note is required (at most 100 characters each); a missing language falls back to the other.
- Omitted examples default to `｛primary name｝。` / `{primary name}.` for scenes and `｛primary name｝を置く。` / `Place {primary name}.` for objects. Explicit examples must include a declared name of the word (normally the primary name) in **full-width `｛…｝`** for `example_ja` and **ASCII `{…}`** for `example_en` (otherwise `example_without_name`).

**Web UI installation steps (administrators only)**:

1. Sign in as an administrator and open "Settings".
2. Switch the display mode at the top of the settings modal from "Standard" to **"Detailed"** (the Plugins tab is hidden in Standard mode).
3. Under "Extensions and details", open the **"Plugins"** tab and click **"Add a plugin"** to choose `package.json` or a zip archive.
4. The server runs the three-stage check (file shape, shared-core definition, Japanese and English example drawings) and shows the preview and any problems. Only fully valid packages can be installed (or replace an existing package with the same id).

Installed packages are stored under `INKU_PLUGIN_PACKAGE_DIR` (default `~/.local/share/inku/plugin-packages`) and enter the catalog and Saijiki for new works. Administrators can install, replace, disable, delete, swap preview images, and export a zip. Bundled `Nature.leaves` can be disabled but cannot be deleted, exported as a zip, or given custom previews.

Related server APIs: `GET /api/plugins`, `POST /api/plugins/packages/validate`, `POST /api/plugins/packages` (body: `document` or base64 `archive`, `replace`), `GET /api/plugins/{id}/export`, `DELETE /api/plugins/{id}`, `PUT /api/plugins/{id}/enabled`, and `GET/PUT/DELETE /api/plugins/{id}/words/{heading}/preview`.

### 5.2 macOS App, Android App, and CLI Validation/Preview

- **macOS app**: Open Settings (`⌘,`), switch the display mode to **"Detailed"**, and open the **"Plugins"** tab. You can validate, install, replace, enable/disable, and delete `inku.plugin-package.v2` JSON or zip files (stored in `plugin-packages/` next to the app's SQLite DB).
- **Android app**: Supports enabling/disabling bundled `Nature.leaves` and importing `inku.ddl-export.v2` files for single-work use. Installing persistent user plugin packages is not supported on Android.
- **CLI (`inku-cli`) list, validate, and preview**: With a logged-in session against a running server (`validate` requires an admin session; `preview` requires a normal login session and renders through the server's compose API; place `--base-url` immediately after `plugin`, and pass `--no-sync` with `uv run` in a source checkout to keep the installed native wheel):

```sh
# List installed plugins
uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 list

# Run the three-stage validation on a JSON or zip package without installing
uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 validate package.json

# Render examples across multiple seeds and write SVGs + index.html without installing
uv run --no-sync inku-cli plugin --base-url http://127.0.0.1:8100 preview package.json
```

> When building a zip archive, keep `package.json` at the root of the archive (without a wrapping parent folder):
> `zip -r night.zip package.json previews/`

### 5.3 DDL Export Files (`inku.ddl-export.v2`)

`GET /api/pipeline/history/{id}/ddl-export` returns `inku.ddl-export.v2`. Its `plugins` array carries `{definition, note}` entries selected by the work's saved locks. Importing applies them to one new work without installing them globally; an imported definition takes precedence over an installed one with the same id (emitting a diagnostic if they differ). Re-export `v1` files as `v2` before importing. Always include `"saijiki": "inku.saijiki.v5"`; omitting it triggers legacy v2 migration and fails with `migration_refused` when a definition uses words added in v4 or later.

Minimal example (loadable in the Web via "New instructions" → "Load"):

```json
{
  "schema": "inku.ddl-export.v2",
  "saijiki": "inku.saijiki.v5",
  "ddl": "Line up 3 {stars} in the range horizontal 0.1 to 0.9, vertical 0.2 to 0.4.",
  "plugins": [{
    "definition": { "...": "inku.macro-definition.v2 body" },
    "note": "Draws a yellow star in the night sky."
  }]
}
```

### 5.4 Server Manifest and Bundled Plugins

- **Server manifest**: In the shared pipeline manifest (`inku.pipeline-host.v1`) referenced by `INKU_PIPELINE_CONFIG`, an administrator may place definitions in `pipeline.definitions` and matching short notes in `pipeline.macro_summaries`. Mismatched list lengths halt startup with `macro_catalog_summary_mismatch`.
- **Bundled plugin (`Nature.leaves`)**: The seven leaf definitions and PNGs live in `core/crates/inku-ddl/assets/nature-leaves-v2/` and are delivered to the Server, macOS, and Android hosts through the shared core's `plugin_package` entry point `bundled_nature`.

---

## 6. Writing a Note

Write one concise sentence stating what the word draws, at most 100 characters per language. The same text feeds both the Stage 1 underdrawing prompt and the Saijiki description. State observable drawing facts—position, tool, color, shape—rather than relying on seasonal allusions or metaphors.

---

## 7. Three-Stage Validation and Problem Codes

### 7.1 Three-Stage Checks

Shape errors do not suppress definition or example checks where those can still run; every problem reports its `path` and `code`. Examples are skipped when their definition is invalid. Web and macOS validation screens display localized explanations for every code.

### 7.2 Definition Codes

Primary definition codes: `invalid_canonical_definition`, `unknown_json_field`, `duplicate_qualified_name`, `name_taken`, `name_is_core_word`, `invalid_plugin_kind`, `invalid_plugin_aspect`, `invalid_plugin_counter`, `scene_has_aspect`, `scene_has_counter`, `object_count_parameter`, `unknown_semantic_id`, `unknown_semantic_category`, `unknown_semantic_field`, `semantic_field_requires_matching_reference`, `geometry_field_requires_exact_decimal`, `invalid_exact_decimal`, `exact_decimal_representation_limit`, `invalid_count_parameter`, `invalid_repeat_count`, `unbounded_repeat`, `undefined_parameter`, `undefined_local`, `undefined_anchor`, and `component_cycle`.

Additional definition codes: `anchor_requires_one_explicit_position`, `argument_type_mismatch`, `catalog_entry_limit`, `count_parameter_in_component`, `duplicate_alias`, `duplicate_anchor_or_binding`, `duplicate_count_parameter`, `duplicate_id`, `duplicate_local_binding`, `duplicate_plugin_name`, `empty_cycle`, `empty_transform`, `empty_vary`, `external_component_reference`, `heterogeneous_cycle`, `invalid_alias`, `invalid_anchor_or_binding_id`, `invalid_component_id`, `invalid_cycle_index`, `invalid_emit_count_type`, `invalid_endpoint_target`, `invalid_heading`, `invalid_json`, `invalid_local_binding_id`, `invalid_namespace`, `invalid_parameter_id`, `invalid_plugin_id`, `invalid_plugin_name`, `invalid_semantic_dimension`, `invalid_semantic_version`, `invalid_vary_domain`, `invalid_vary_range`, `invalid_vary_source`, `missing_argument`, `non_finite_number`, `path_position_requires_connected`, `path_position_requires_number`, `resource_bound_overflow`, `transform_requires_number`, `undefined_component`, `unknown_anchor_field`, `unknown_argument`, `unknown_operator`, `unknown_schema`, `vary_choice_type_mismatch`.

### 7.3 File, Example, and Picture Codes

- **File**: `invalid_json`, `package_too_large`, `not_an_object`, `unknown_field`, `wrong_schema`, `rewrite_as_v2` (rewrite a v1 package as v2 and reinstall), `definition_requires_v2`, `invalid_identifier`, `invalid_semantic_version`, `not_a_string`, `not_a_list_of_strings`, `text_too_long`, `no_words`, `too_many_words`, `namespace_differs_from_package`, `id_differs_from_directory`, `invalid_package_id`, `bundled_package_id`, `no_note`, `example_without_name`, `package_exists` (installing an existing id with `replace: false`).
- **Examples**: `macro_binding_count_out_of_range`, `macro_resolution_missing_lock`, `compiler_diagnostics`, `example_draws_nothing`, `example_not_drawn`. When a drawing diagnostic is structured, its reason's type name (e.g. `missing_place_action`, `numeric_transform_group_position_conflict`, `geometry_dimension_mismatch`, `fluctuation_amplitude_without_quality`, `budget_exceeded`) becomes `code`, and the remaining fields appear as JSON detail.
- **Pictures and zip**: `not_a_png`, `image_too_large`, `preview_needs_zip`, `preview_not_found`, `invalid_preview_path`, `invalid_zip`, `not_base64` (server request check), `archive_too_large`, `too_many_archive_members`, `archive_without_package_json`, `not_utf8`.

---

## 8. Limits (Package, Resources, and Expansion)

### Package, Preview, and Export Limits

| Item | Limit |
|---|---|
| `package.json` size | `1,000,000` bytes |
| Words per package | `64` |
| `description_ja` / `description_en` | `2,000` characters each |
| `note_ja` / `note_en` | `100` characters each |
| `example_ja` / `example_en` | `500` characters each |
| `license` | `200` characters |
| Single preview PNG | `2 MiB`, total pixels <= `4096 × 4096` (16,777,216 pixels) |
| Preview frame sizes | `216 × 92` px and 2× `432 × 184` px |
| Zip archive | `16 MiB`, `256` members, `64 MiB` total uncompressed PNGs |
| `inku.ddl-export.v2` import | `4 MiB`, up to `64` plugins |

### Default Work and Macro Expansion Limits

| Item | Default limit | Notes |
|---|---|---|
| Shape instructions per work (`max_instructions`) | `64` | One object call counts as 1 instruction |
| Work-wide template nodes (`template_nodes`) | `128` | Includes all expanded macro nodes |
| Work-wide primitive marks (`primitive_marks`) | `400` | Up to `240` per single instruction |
| Macro invocations (`max_invocations`) | `64` | Per work |
| Macro expansion depth (`max_depth`) | `16` | Static component chain limit is `64` |
| Evaluation steps (`max_evaluation_steps`) | `8,192` | Total `repeat` / `vary` / `use` steps |
| Expanded nodes per invocation (`max_nodes_per_invocation`) | `128` | Work-wide total (`max_total_nodes`) is also `128` |
| Catalog entries (`max_catalog_entries`) | `64` | Stage 1 prompt offers up to `8` (`max_offered_plugins`) |

---

## 9. Boundaries

A plugin cannot alter the meaning of core words or basic shapes, attach execution hooks, run arbitrary code, extend DDL syntax, or introduce a tenth primitive shape. `v1` packages and `v1` export files are not accepted.
