# DDL grammar and Saijiki reference

DDL (Drawing Description Language) writes forms, tools, positions, and their relationships as sentences. This chapter explains how to assemble those sentences and which spellings the compiler accepts, for authors writing directly and for AI producing DDL. [Japanese is canonical](../ja/ddl-reference.md); this English adaptation describes the same meanings through English grammar.

The subject here is **visible DDL**. Interpreting a free description and compiling DDL are separate stages. A description may say “like dusk,” but that phrase does not thereby become a DDL modifier. Direct DDL must express its meaning with accepted words and finite constructions.

Meaning follows [SPEC.md](../../SPEC.md), vocabulary follows the shared core's [Saijiki asset](../../core/crates/inku-ddl/assets/saijiki-v5.json), and numeric and phrase attachment follows the [parser](../../core/crates/inku-ddl/src/parser.rs) and [shared grammar](../../core/crates/inku-pipeline/src/prompts.rs). The reference version is v2.15.628 (Saijiki v5, DDL 40). “Accepted” below describes that version's grammar and implementation boundaries. The position, angle, proportion and size words of Saijiki v4 and earlier are no longer read ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)). Executed counts also depend on resource limits, and actual colors depend on the work's color conditions.

## 1. Grammar principles

### 1.1 Say what to place and how

The ordinary English standalone form is:

```text
<action> [quantity] [modifiers] <shape> [line-up direction] [position] [relation].
```

Square brackets indicate optional parts and do not belong in the DDL. In `place one red circle at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3)`, `place` is the action, `one` the count, `red` a modifier, `circle` the drawing head, and `at "center" (…)` the position. Secure a head and an action first. A color, tool, width, or surface alone is not a drawing subject.

Japanese usually puts the action last:

```text
[位置句] [修飾句] 図形を [配置方向] [数量句] 動作。
```

### 1.2 Attach each modifier to its shape

English places attributes before the drawing head: `red pen solid empty circle`. A modifier phrase excludes the head itself. Numeric dimensions and numeric rotation also have dedicated post-head constructions.

Japanese joins noun modifiers with `の` and uses accepted adjective forms for adjectives.

| Role | Japanese modifier phrase | Following head |
|---|---|---|
| Color, tool, continuity, surface | `赤いペンの実線の空の` | `円` |
| Color, tool, surface | `青いチョークの塗りの` | `四角` |
| Sway, color, width | `小さく揺れる黒い細い` | `線` |

Japanese accepts color adjectives `赤い`, `青い`, `白い`, `黒い`, and `黄色い`. Colors also attach as nouns, including `灰の`, `黄の`, `橙の`, `紫の`, and `緑の`. Use the listed surface forms rather than inventing compound vocabulary.

### 1.3 A word list does not permit every combination

Words have roles. `semicircle` specifies an arc form; it is not an independent drawing head. `brushmarks` describes a closed face and cannot texture a line. Start, end, and partway select a target location in the connection grammar.

DDL does not guess unknown synonyms or ambiguous ownership. Expressions such as “beautifully,” “nestling,” or “randomly” do not become direct-DDL attributes merely because a free description can contain them. State the intended color, form, position, sway, or finite relation instead.

### 1.4 Distinguish omission from an explicit normal value

An explicit `normal-sized` and an omitted size are different inputs. Unwritten tools, colors, surfaces, and positions likewise remain unspecified in source meaning. The parser does not insert pen or black into the author's sentences.

Performance resolves supported omissions through shared rules. An omitted tool resolves to pen, omitted continuity to solid, and an omitted surface on a shape such as a circle or square to a flat fill. An omitted color compares the actual work background with the work's black and white, chooses the larger lightness distance, and chooses black on a tie. Charcoal ground and mezzotint use the color the ground shows over the background. Omission therefore does not mean “always black.”

### 1.5 Sentence order has meaning

Independent commands retain source order. “The previous shape” refers backward, and a sequence begins again at the start of each placement. Reordering sentences can change references, drawing order, and composition seeds.

A uniquely resolved marked subject, such as `the circle red.`, instead continues an existing subject. It differs from introducing another circle. See §3.3.

### 1.6 Separate core words from registered names

Core forms, colors, grounds, and grammar require no plugin. A name such as `｛若葉｝` requires a registered definition or a definition carried by the work or DDL export. Knowing the name does not make it available. Standard examples in this chapter use core DDL without plugins.

## 2. Start with simple examples

These forms follow existing successful shared-core examples. Enter an English block as English DDL or a Japanese block as Japanese DDL. Explanations and code fences are not part of the input.

### 2.1 Place one circle

```ddl-en
place one red circle at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
```

```ddl-ja
「中心」（横1/3〜2/3、縦1/3〜2/3）に、赤い円を置く。
```

The Japanese sentence omits count, which resolves to one for place. A position puts words in quotes and the numeric range in parentheses; the numbers in the parentheses determine placement, and here they name a central region. For exactly `(0.5, 0.5)`, use a numeric position.

### 2.2 Specify size and position numerically

```ddl-en
place one red circle radius 0.1 at horizontal 0.5, vertical 0.5.
```

```ddl-ja
画面の横0.5、縦0.5の位置に、半径0.1の赤い円を1個置く。
```

Horizontal and vertical position are fractions of canvas width and height respectively. Radius is a fraction of the canvas's short side.

### 2.3 Specify line width

```ddl-en
draw three thin black lines.
```

```ddl-ja
細い三本の黒い線を引く。
```

This draws three thin black lines. Width and tool identity are separate attributes.

### 2.4 Alternate red and gray

```ddl-en
Line up five circles, alternating red and gray.
```

```ddl-ja
赤と灰を交互にして、円を五つ並べる。
```

Five is the total count: red, gray, red, gray, red. It does not mean five of each color.

### 2.5 Fill a circle with points

```ddl-en
fill a circle diameter 0.5 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1) with 3 red points.
```

```ddl-ja
「下」（横0〜1、縦2/3〜1）に、直径0.5の円を三つの赤い点で埋める。
```

The circle is the target region and the points are its contents. Three points are placed and clipped to the circle. This differs from giving the circle a red flat fill.

## 3. Grammar reference

### 3.1 Language, case, and punctuation

DDL has two resolved languages, `ja` and `en`. If the host requests `auto`, Japanese script takes priority; otherwise ASCII letters select English. If neither occurs, a valid language fallback applies, with Japanese as the final default. This selects a language for the document, rather than allowing arbitrary mixing of both vocabularies in one sentence.

English core words and grammar are ASCII case-insensitive. `Place` and `place`, or `THE BACKGROUND WITH` and `the background with`, have the same grammar. Plugin names have separate identity rules and do not inherit that behavior.

`。`, `.`, and line breaks delimit clauses. `!`, `?`, and their full-width counterparts also close sentences. Decimal points remain inside numeric tokens. Commas, Japanese commas, and middle dots aid reading; they do not freely alter ownership or references.

Keep each command on one line. Close separate commands with a sentence terminator before a line break. Parentheses do not introduce command blocks or nested programs. Numeric-range annotations and noun-phrase groups have their own constructions.

A **title line** (DDL 27) is a line of only a quoted name, such as `"lighthouse"` (`「灯台」` in Japanese), and names the chunk of sentences up to the next title. A title draws nothing and takes no sentence number. Blank lines are decoration, an empty `""` ends a chunk, and a title whose name is already used goes on with that chunk. A title makes no block and nests nothing: each sentence in a chunk is still one command. Drawing `In words` with `Composition, laws, colors` passed writes each thing's title when the work is committed.

```text
Aspect ratio 1:1.
fill the background with white.

"upon a hill"
place one gray flat ellipse width 0.72, height 0.4 at horizontal 0.5, vertical 0.76.

"a jar in Tennessee"
place one red flat circle diameter 0.17 at horizontal 0.5, vertical 0.5.
```

### 3.2 Standalone shapes, modifiers, and counts

A reliable Japanese skeleton is:

```text
<位置>に、<修飾句><図形>を<数量句><動作>。
<修飾句><図形>を<位置>に<動作>。
```

Accepted ownership can also place a position after its shape. Color, tool, continuity, surface, handling, fineness, underlayer, sway, width, regularity, and sides must each have a clear owner. Position, angle, proportion and size are not Saijiki words; write them with numbers and quoted position phrases (3.7–3.10).

Japanese accepts both `円を四つ置く` and `四つの円を置く`. Prenominal modifiers may appear before or after a complete count phrase.

```ddl-ja
太い四本の赤い線を引く。
```

This has the same ownership as `四本の太い赤い線を引く。`, `赤い太い四本の線を引く。`, and `太い赤い線を四本引く。` Do not add a second counter to a count phrase that already contains one.

Modifiers can also stand before a numeric dimension:

```ddl-ja
赤い太いガッシュの長さ0.6の線を1本引く。
```

It means the same as `長さ0.6の赤い太いガッシュの線を1本引く。` A modifier does not travel past another drawing head: `赤い円の長さ0.6の線` is not a standard way to say “red line.”

Color and tool can also be written as a phrase with `with` or `in`: an optional article, then a color, a tool, or a color and a tool. The phrase may follow the shape or open the sentence before a comma.

```ddl-en
draw 100 green lines with chalk.
draw a line in red chalk.
place a circle in red.
With chalk, draw a green line.
```

These mean the same as `draw 100 green chalk lines.`, `draw a red chalk line.`, `place a red circle.`, and `draw a green chalk line.` `with` is read only when the phrase contains a tool, so `with red` is not a color; `in` takes a color, a tool, or both. Japanese writes the same phrase with で (`チョークで`, `黒いペンで`), before the shape phrase or between を and the action. A phrase is associated only when its sentence (a line ended by a newline counts as one) has exactly one shape. These stay diagnostics as before:

| Writing | Result |
|---|---|
| `With chalk, draw a line and a circle.` | Two shapes; the tool has no single owner |
| `draw a pen line with chalk.` / `draw a blue line in red.` | Conflicting tools or colors |
| `in red, blue, green` | Listed colors are not a phrase |
| `In chalk.` | No shape |
| `fill the background with blue.` | The background sentence (§3.21) |

The recommended form remains the modifier before the noun, which the stages that write the instructions (fill the plan, writing) also use.

### 3.3 Subject continuation

```ddl-en
place a circle. the circle red.
```

```ddl-ja
円を置く。円は赤い。
```

The second sentence makes the first circle red instead of introducing another circle. Japanese reintroduces a canonical head with `は` or `が`; English uses the corresponding definite noun-phrase topology. The predicate supplies accepted attributes or an action.

Continuation requires exactly one candidate and a clear clause boundary and predicate owner.

| Situation | Result |
|---|---|
| A continued line has no prior line | Missing target |
| Two independent lines precede a continued line | Ambiguous target |
| An unread clause prevents a clear continuation boundary | Boundary diagnostic |
| A predicate conflicts with an established field | Conflict diagnostic |
| Definite continuation and new coordinated subjects share an ambiguous scope | Ownership diagnostic |

The compiler does not select the nearest or last matching head. With several similar subjects, keep attributes in their introducing commands. Explicit previous-object relations are separate from subject continuation.

### 3.4 Counts

| Form | Examples and limits |
|---|---|
| ASCII integer | `1`, `12`, `233`; Japanese `1個`, `12本` |
| Full-width integer in Japanese | `９つ` |
| Japanese kanji | `三本`, `十個`, `二百三十三本` |
| Japanese native counts | `ひとつ`, `ふたつ`, `みっつ`, `よっつ`, `いつつ`, `むっつ`, `ななつ`, `やっつ`, `ここのつ`, `とお` |
| Japanese counters | `本`, `個`, `枚`, and `つ` for one through nine |
| English number words | Finite cardinal forms through 999, including `one` through `nineteen`, `twenty-one`, and `one hundred and five` |

Do not write Japanese `10つ` or `11つ`. Ten may be `10`, `十`, `とお`, `10個`, or `十個`. Spelling does not alter the exact count. Negative numbers, decimals, and fractions are not counts. An explicit zero receives a diagnostic instead of becoming a successful zero-mark command.

`a few`, `several`, `many`, `numerous`, and `countless`, and Japanese `少し`, `数個`, `いくつか`, `たくさん`, `多数`, and `無数`, are recognized as qualitative quantity candidates. They do not supply an exact direct-DDL count. Use an integer when specifying how many marks to draw.

| Structure | Omitted-count resolution |
|---|---|
| Standalone place or draw | One |
| Standalone line-up, scatter, or tile | Eight |
| Coordinated place or line-up | One for each omitted member |
| Coordinated scatter or tile | Preserve explicit counts; distribute the remainder up to eight among omitted members, equally, with source-order remainders and at least one per omitted member |
| Fill | Resolve from target area and reference mark size, rather than a fixed eight |
| A plugin word accepting count | Follow that definition's declaration |

The original DDL and meaning retain a requested count that exceeds resources. A standalone primitive can execute a safe source-order prefix and report requested and executed counts. A group or plugin whose structure cannot be partly executed may instead lose its outer placement as one unit. This is not a language rule for silently replacing large counts with representative counts.

### 3.5 Forms and finite shape modifiers

Ordinary drawing heads are circle, ellipse, triangle, square, line, arc, free line, point, and cloudform. Direct DDL also accepts the hidden finite `polygon` head. Declared parser spellings such as `rectangle`, 三角形, 四角形, and 長方形 appear in the vocabulary tables below.

| Construction | Meaning and boundary |
|---|---|
| `regular` / 正形 | A finite regularity constraint on triangle, square, or polygon |
| `equilateral triangle` / 正三角形 | A regular triangle; use side length for numeric dimensions |
| `regular square` / 正方形, 正四角形 | A regular square; unequal explicit width and height are invalid |
| `pentagon` through `octagon` / 五角形 through 八角形 | Regular polygons with five through eight sides |
| `polygon` with `sides 5` / 辺数5の多角形 | Current side counts are five through eight; omitted sides resolve to five |

A tall or wide form is written with a width and a height in numbers (3.7), not with a Saijiki word. `tall` / 縦長 and `wide` / 横長 belong to Saijiki v4 and earlier and are not read in direct input ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)). Giving a circle a width and a height does not turn it into an ellipse; mismatched dimensions are diagnosed.

Without a specified path, a free line has two ends like a line; performance decides the path between them. DDL does not provide arbitrary control points or an SVG path. The same conditions and seed reproduce its path. Use arc for a defined circular arc.

### 3.6 Line width and size

Lines, empty circles, empty ellipses and arcs that are not crescents can also take a thickness in numbers, such as `width 0.05` (a fraction of the short side). This is separate from the thickness words of the Saijiki, and an ellipse still needs its width and height pair.

Width is the Saijiki category `widths`: very thin, thin, thick and very thick.

A shape's size is written as numbers (3.7), not as a Saijiki word. The size words `small`, `large`, `normal-sized` and the like belong to Saijiki v4 and earlier and are not read in direct input ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)). To choose a number relative to the normal geometry (the size used when dimensions are omitted), use the normal values in 3.7. Writing two or more numeric dimensions for one shape is diagnosed as `ConflictingSizeSpecifications` and uses the smaller candidate.

### 3.7 Numeric dimensions

Dimensions use the canvas's short side as one unit. On a 1,000-pixel short side, radius 0.1 is equivalent to 100 pixels. The paper (canvas format) and output resolution are host choices. A DDL declares only the ratio it was laid out in, with `Aspect ratio W:H.` ([3.27](#327-aspect-ratio-declare-the-ratio-the-ddl-was-laid-out-in)).

| Owner | English | Japanese |
|---|---|---|
| Circle, point | `radius N`, `diameter N` | 半径N, 直径N |
| Ellipse, cloudform | `width W, height H` | 幅W、高さH |
| Square, ordinary triangle | `width W, height H` | 幅W、高さH |
| Square, equilateral triangle | `side length N` | 一辺N |
| Polygon | `radius N`, `diameter N` of its circumcircle | 半径N, 直径N |
| Line, free line | `length N` | 長さN |
| Ordinary arc | `chord C, sagitta S` | 弦長C、矢高S |
| Crescent arc (DDL 39) | `width W` | 幅W |

English may place dimensions after the head, as in `circle radius 0.1`. Japanese attaches them before it: `半径0.1の円`. Paired dimensions require both members; width alone, height alone, or chord alone is incomplete. The crescent arc is the exception: a width alone, as in `crescent arc width 0.36`, is complete, and the height is the width divided by the crescent's reference aspect ratio.

Arc sagitta is the bulge from its chord midpoint, positive and no larger than half the chord. A sagitta that exceeds half the chord slightly (by at most 0.000001) due to decimal rounding is read as half. A circle radius does not implicitly supply an arc chord.

Write coordinates and dimensions without signs and with at most six decimal places, including in Macro arguments. Use positive integer, decimal or fractional dimensions, such as `radius 1/3`. Omit `px`, `mm`, `%` and exponent notation. The original spelling remains available and the value stays exact until conversion to Score.

| Form | Normal dimensions, short side = 1 |
|---|---|
| Circle, square, ordinary triangle, polygon | Diameter, side, or reference width 6/25 = 0.24 |
| Ellipse, cloudform | Width 0.24, height 0.144; aspect 5:3 |
| Line | Length 0.24 |
| Free line | Length 11/20 = 0.55 |
| Arc | Chord 0.24, sagitta 0.06 |
| Point | Diameter 3/250 = 0.012 |

### 3.8 Numeric points, ranges, two points, and quoted position phrases

There are four ways to write a position.

| Authority | Construction | Meaning |
|---|---|---|
| Numeric point | `at horizontal X, vertical Y` | An exact anchor |
| Numeric range | `in the range horizontal a to b, vertical c to d` | A distribution or fill region |
| Two points | `from horizontal x1, vertical y1 to horizontal x2, vertical y2` ([3.9](#39-two-points-row-ends-and-line-ends)) | The ends of a line, the start and end of a row, or a path of three or more points |
| Quoted position phrase (DDL 33) | `at "below the moon" (horizontal 1/3, vertical 0.7)` | Words with numbers attached: a point, a range or two points |

X runs left 0 to right 1; Y runs top 0 to bottom 1. Write both axes. Japanese uses `画面の横X、縦Yの位置に`. Position measures each canvas axis separately, unlike short-side dimensions.

Up to Saijiki v4, names such as `top`, `center` and `left-edge` pointed at a region. v5 does not read those names ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)), but the ranges below remain useful as a guide when you choose numbers for a range.

| Word | Horizontal range | Vertical range |
|---|---|---|
| top / 上 | 0–1 | 0–1/3 |
| bottom / 下 | 0–1 | 2/3–1 |
| center / 中心 | 1/3–2/3 | 1/3–2/3 |
| left-edge / 左端 | 0–1/10 | 0–1 |
| right-edge / 右端 | 9/10–1 | 0–1 |
| top-edge / 上端 | 0–1 | 0–1/10 |
| bottom-edge / 下端 | 0–1 | 9/10–1 |
| corner / 隅 | One corner, with each edge one fifth long (for example horizontal 0–1/5, vertical 0–1/5) | Same |

For one shape placed in a range, performance chooses inside the range shrunk to two thirds about its center. It is not fixed at the range's center point. Omitted place/draw position likewise uses the shrunken center cell, `7/18–11/18` on both axes. Omitted position for line-up or scatter with at least two marks, and for tile, uses the whole canvas. A one-mark line-up or scatter is treated as place and uses the same shrunken center cell when position is omitted.

An exact numeric anchor must lie in 0–1. As with ranges, the canvas clips overflow after rotation or relation handling. The shape keeps its size and is never shifted to fit.

For a numeric range, each start must be below its end, and all bounds must lie in 0–1. Decimals allow at most six digits after the decimal point; fraction denominators must be 1–1,000,000. Two-point coordinates have the same limits.

```ddl-en
fill red circles diameter 0.12 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

```ddl-ja
「下」（横0〜1、縦2/3〜1）に、直径0.12の赤い円を埋める。
```

Putting the words before the parentheses in quotes is the current form (DDL 33, below). Unquoted words before a range (`in the left window (horizontal 0.1 to 0.35, vertical 0.2 to 0.8)`) are still read as the earlier form. In both, the words before the parentheses are preserved as an annotation; **the numeric bounds determine placement**. This does not add arbitrary natural-language position interpretation.

Do not give one object separate numeric point and range authorities. A numeric clause whose owner cannot be uniquely determined among several shapes receives a diagnostic.

**Quoted position phrases (DDL 33).** Follow `at`, `in` or `on` with words in straight or curly double quotes and numbers in parentheses. Use 1–200 characters on one line. Commas and periods are fine. The numbers determine placement.

- Point — `at "below the moon" (horizontal 1/3, vertical 0.7)`. You can use fractions for bare coordinates and dimensions too, as in `radius 1/3`.
- Range — `in "sky" (horizontal 0 to 1, vertical 0 to 1/3)`. Editing the numbers preserves the quoted words.
- Segment — `on "diagonal" (from horizontal 0, vertical 1 to horizontal 1, vertical 0)` gives the endpoints of a line or row.
- Unplaced — `at "shore" ()` gives a diagnostic and draws at the default for an omitted position.

Use unsigned ASCII integers, decimals with an integer part and up to six fractional digits, or fractions with both parts at most 1,000,000 and a positive denominator. Japanese also accepts full-width digits, decimal points and slashes.

### 3.9 Two points: row ends and line ends

```ddl-en
Line up 5 blue thin pen empty circles radius 0.03 from horizontal 0.118, vertical 0.5 to horizontal 0.882, vertical 0.5.
```

```ddl-ja
画面の横0.118、縦0.5から横0.882、縦0.5まで、半径0.03の青の細いペンの空の円を5個並べる。
```

The first and last mark centers land on those two points, with equal steps between them. Points may run right to left, bottom to top, or diagonally. The first written point owns the first occurrence.

Two points may also specify the ends of one line or free line:

```ddl-en
draw one gray pencil line from horizontal 0.118, vertical 0.118 to horizontal 0.882, vertical 0.882.
```

```ddl-ja
画面の横0.118、縦0.118から横0.882、縦0.882まで、灰の鉛筆の線を1本引く。
```

Points must differ and all four coordinates must lie in 0–1. As in 3.8, decimals allow at most six fractional digits and fraction denominators must be 1–1,000,000. This is not the construction for an arc, a one-mark row, scatter, tile, or fill. A two-point line already has length and direction: do not add length or angle. Appending two points to a group or plugin call does not provide a general endpoint operation.

#### Paths of three or more points

You can omit the name and write `from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2 to horizontal 0.8, vertical 0.4`. For either two points or a path, you can also leave the name unquoted, as in `on bend (from … to …)`.

For one line or free line between two endpoints or along a path, `width 0.03` makes a band 3% of the short side wide. Use `width 0.1 to 0.3` to vary it from start to end. Width must be greater than 0 and at most 1. In a row it applies to each line. On a path both kinds of line follow the same curve. Omit width for the usual tool stroke. A two-point free line keeps its own bends. Avoid grain, brush marks, hatching and sweeps on bands.

For example, `Draw one width 0.1 to 0.3 blue watercolor line on "bend" (from horizontal 0.1, vertical 0.5 to horizontal 0.5, vertical 0.3 to horizontal 0.9, vertical 0.5).`

Draw one line or free line back to its start with flat or a texture word. Leave out the width. Use at least three distinct points that are not all in a straight line. Give a straight side three points, both ends and the middle. Place a point about every 30 degrees along a curve. Count the repeated start in the limit of 48 points. An omitted surface or empty leaves only the outline. A specified width makes a band.

Use 3–48 points for a single line or 3–16 for a standalone row of at least two marks. For a row between two endpoints or on a path, `rotated with the path` aligns the horizontal axis with the path. Lines specified by length cross it at right angles. Omit numeric rotation. The top faces outward on loops, generally up on open paths and left of travel on straight vertical paths. Path strokes and aligned rows pass smoothly through the points except at turns of 120 degrees or more. Ordinary rows still follow straight segments.

The following example shows a row without rotation (DDL 35).

```ddl-en
Line up 8 black points on "around the pond" (from horizontal 0.3, vertical 0.3 to horizontal 0.7, vertical 0.3 to horizontal 0.7, vertical 0.7 to horizontal 0.3, vertical 0.7 to horizontal 0.3, vertical 0.3).
```

```ddl-ja
「池のまわり」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.7から横0.3、縦0.3まで）に、黒い点を8つ並べる。
```

- Adjacent points must differ. A path that repeats a point in a row is refused.
- On an open path the marks are equally spaced along the path length, including both ends. A path that returns to its start (a loop) does not draw a second mark on the start. On square paper the example above puts a dot at each corner and halfway along each side.
- A row of two or more on a loop accepts only “fading outward from the center”. A directional fade such as “fading from left to right” cannot be given.
- It is not available for a one-mark line-up, scatter, tile, or fill.
- The Score becomes 0.26.0 (§18). In the screen's “Show placements”, grabbing the polyline moves the whole path.

### 3.10 Shape angle

A shape's angle is written as a numeric rotation (`rotated N degrees`). The direction of a line or free line and the direction of a row are shown with two points ([3.9](#39-two-points-row-ends-and-line-ends)). `horizontal`, `vertical`, `diagonal`, `rising`, `falling`, bare `rotated`, and row-direction words such as 縦に並べる (“line up vertically”) belong to Saijiki v4 and earlier and are not read in direct input ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)). Japanese 横 and 縦 also occur as numeric axes; a numeric axis clause is read as such.

```ddl-en
Place one red square side length 0.1 rotated 30 degrees at horizontal 0.5, vertical 0.5.
```

```ddl-ja
画面の横0.5、縦0.5の位置に、一辺0.1の回転30度の赤い四角を1個置く。
```

Numeric rotation is clockwise on the canvas, `0 <= angle < 360`, with up to six decimal places. Japanese also accepts full-width digits. English uses `1 degree` and otherwise `degrees`. Fractions such as `rotated 1/2 degrees` are valid. Negative angles and values of 360 or more are invalid. A point does not accept an angle.

Write rotation in clockwise degrees, e.g. `rotated 30 degrees`. Show a line's or free line's direction with its endpoints and do not add an angle to the same line.

A row with no direction normally goes horizontally from left to right; when the numeric range is taller than wide in canvas fractions, it goes vertically. A multi-mark row over a range follows the segment cut across the canvas by a line through the range center in the row's direction; marks occupy equal cell centers. A narrow range therefore does not fix the first and last marks at its edges. Use [3.9](#39-two-points-row-ends-and-line-ends) for explicit row endpoints.

### 3.11 Actions

If the compiler cannot read a numeric placement and no shape in the sentence has a position, it omits the sentence instead of drawing at the center. A named position, relation, fill target or group placement keeps the sentence. Sentences without coordinates are unchanged by this rule.

When tiling leaves gaps in the last row, choose the complete grid whose cells are closest to square. Use it if the longer side of a cell is at most 1.25 times the shorter side. Otherwise keep the original grid.

In a horizontal row of two or more straight lines with no angle specified, lines longer than 1.5 times the center spacing turn 90 degrees. Specify a rotation of 0 degrees to keep them horizontal.

| Action | Meaning |
|---|---|
| place / 置く | Place at one location; multiple marks form a bounded bundle around it |
| draw / 引く | Draw a line, arc, or free line, rather than a general command for every primitive |
| line-up, line up, arrange / 並べる | Place in one row, optionally with explicit row direction |
| scatter / 散らす | Distribute over an area, distinct from a grid or fill |
| tile / 敷き詰める | Arrange on a grid according to the area's aspect |
| fill / 埋める | Place marks inside a region and clip them to its contour |

Japanese 描く is retired as a DDL action. 塗る is not a surface construction: use the noun 塗り in a phrase such as `塗りの円`.

Line-up, scatter, and tile retain explicit counts and per-mark dimensions. Crowding or overlap does not authorize silently reducing either. A tile preserves its grid rather than inheriting scatter-specific fading or clustering.

### 3.12 Fill target and contents

```text
fill <one target shape> with <marks>.
fill <marks> at <named area>.
<領域を表す形>を<痕の名詞句>で埋める。
<名前付き領域>を<痕の名詞句>で埋める。
<痕の名詞句>で埋める。
```

An omitted fill target is the whole canvas. In “fill a circle with red points,” the circle is the region and points are the contents. The target does not automatically receive an independent outline or flat fill.

A shape target must be one accepted closed contour with area. A line or point has no target area. Multiple circles as one target and a numeric point as the region are invalid. The target shape itself may have a numeric or named position.

Explicit contents count and size are preserved. Omitted count uses shared rules based on target area divided by reference mark extent squared, rounded up. Empty versus flat surface, tool, or handling does not change that count. Filling a large area with tiny points can require substantial resources.

Filling the background with a color is the separate background-color construction in §3.21. Filling it with red points instead puts marks over the canvas; it does not change its background color to red.

### 3.13 Coordination, groups, and sequences

Coordinate subjects with `and` or Japanese と, attaching each subject's modifiers to that subject.

```ddl-ja
「中心」（横1/3〜2/3、縦1/3〜2/3）に、赤い円と青い四角を並べて置く。
```

A coordinated place with no internal layout aligns member centers as an overlap. Japanese 重ねて置く makes overlap explicit; 並べて置く arranges a group horizontally in source order. Each member retains its own count.

A **group** is a noun phrase that can serve as one repeated unit:

```text
a group of <shape A> and <shape B>
<図形A>と<図形B>の組
```

Do not define it with parenthesized commands. Internal primitive count and outer occurrence count remain separate.

To repeat a group, count it once before `group of` or `groups of` (DDL 44). `Scatter 8 groups of a diameter 0.1 white circle and a diameter 0.02 black point.` places eight white circles with a black point at the center of each. This is equivalent to writing `Scatter 8, repeating a group of a diameter 0.1 white circle and a diameter 0.02 black point in order.` The same rule applies to line up, place and tile.

A sequence repeated in order can hold two or more groups. Separate the entries with commas. The sentence below repeats three entries: a red circle, a group of a blue square and a black point, and a group of a yellow circle and a gray square.

```ddl-en
In the range horizontal 0 to 1, vertical 0 to 1, tile 12, repeating a red circle, a group of a blue square and a black point, and a group of a yellow circle and a gray square in order.
```

A group ends at the shape after its first `and`; a further `and` with no comma before it joins one more shape. Give one count for the whole sequence, not a count on a single shape or group. A sentence whose entries cannot be told apart is not drawn.

**Alternation takes exactly two entries.**

```ddl-ja
鉛筆とガッシュを交互にして、線を五本並べる。
```

A field sequence can alternate colors or tools from one attribute category. Do not mix different categories as if a color and a tool were two equivalent entries. Listing multiple colors or tools without order does not imply alternation.

**An ordered finite sequence** must be nonempty. Order and duplicate entries are preserved.

```ddl-en
Line up eight, repeating a red circle, a blue line, and a gray arc in order.
```

```ddl-ja
赤い円・青い線・灰の弧の順に繰り返して、八つ並べる。
```

The eight units are circle, line, arc, circle, line, arc, circle, line. The same sequence structure applies to line-up, scatter, tile, and fill. List length does not multiply the total count.

```ddl-en
Line up five, alternating a group of a red circle and a blue line with a gray arc.
```

```ddl-ja
赤い円と青い線の組を、灰の弧と交互に5つ並べる。
```

This has three circle-and-line groups and two arcs: five outer units, containing three circles, three lines, and two arcs. Group and plugin internals also contribute to resource demand.

A group, or shapes that alternate or repeat in order, can take a single leading position for the whole, and a numeric size can be written before each member (a range since DDL 40, a point and two points since DDL 42). They are read as in a sentence of one shape.

- A range: the shapes stand in that region.
- Two points: the shapes stand at equal steps from one end to the other. Use them with a line-up only; a sentence that places, scatters or tiles between two points is left out with its reason.
- One point: a line-up runs horizontally with the point at its center, and placing puts every shape on the point.

```ddl-en
Line up 10 in the range horizontal 0.9 to 1, vertical 0 to 1, alternating a diameter 0.02 black point and a diameter 0.1 white circle.
```

```ddl-ja
「右端」（横0.9〜1、縦0〜1）に、直径0.02の黒い点と直径0.1の白い円を交互に10個並べる。
```

### 3.14 Color shift and fading

Repeating a color sequence cycles it; shifting through it assigns it once along the placement.

```ddl-en
Line up 9 circles diameter 0.12 in the range horizontal 0.1 to 0.9, vertical 0.45 to 0.55, shifting through yellow, orange, and red in order.
```

```ddl-ja
画面の横0.1〜0.9、縦0.45〜0.55の範囲に、黄・橙・赤の順に段々に移して、直径0.12の円を9個並べる。
```

The result is three yellow, three orange, and three red marks. This is a finite color assignment, not continuous color interpolation. Ten marks would be four yellow, three orange, and three red. Shift supports line-up and tile, with at least as many marks as colors. It does not support scatter or shifting a sequence of shapes.

Use one of the five phrases on one shape, line, free line, arc or cloudform. A line may follow a closed path or fade across its width. The named side or center keeps its strength and the opposite edge fades to zero. The fade turns with the shape. On a point, on a background or for an outward fade on an unfilled outline without texture, only the fade is omitted (`unsupported_fade`). A two-point line with no width and no extent in the chosen direction keeps the line and reports `fade_direction_off_axis`.

```
Place one flat blue gouache square width 1, height 0.6 fading from top to bottom at "upper sky" (horizontal 0.5, vertical 0.3).
```

For two or more marks, use the following rules.

| English | Japanese | Supported placement |
|---|---|---|
| fading from left to right | 左から右へ薄れさせて | A row of at least two with a horizontal component |
| fading from right to left | 右から左へ薄れさせて | The same |
| fading from top to bottom | 上から下へ薄れさせて | A row of at least two with a vertical component |
| fading from bottom to top | 下から上へ薄れさせて | The same |
| fading outward from the center | 中心から外へ薄れさせて | A row or scatter of at least two |

English appends `, fading …` to the command. Japanese puts `…薄れさせて、` before placement. Positions stay fixed while marks fade from the named end. A left-to-right fade on a vertical row is off-axis and invalid. Tile, fill and directional fading on a scatter of two or more are unsupported. Do not combine two fades on one command.

Handling `faint` still sets each mark's base intensity and may accompany a fade across several marks.

### 3.15 Relation: mirroring

In Saijiki v5, mirroring is the only relation DDL can write. Use this **complete fixed phrase**. A short word being recognized is not the same as a drawing relation with a target.

| Relation | English fixed phrase | Japanese fixed phrase |
|---|---|---|
| mirrored | mirrored with the previous shape | 前の形と鏡写し |

The previous target is resolved by statement order. DDL adds no arbitrary IDs or forward references, and a missing target is never replaced by an earlier unrelated one.

English puts the relation after the command.

```ddl-en
Place a red arc at "left-edge" (horizontal 0 to 1/10, vertical 0 to 1). Place a blue arc at "right-edge" (horizontal 9/10 to 1, vertical 0 to 1), mirrored with the previous shape.
```

```ddl-ja
「左端」（横0〜1/10、縦0〜1）に、赤い弧を置く。「右端」（横9/10〜1、縦0〜1）に、前の形と鏡写しの青い弧を置く。
```

Mirroring returns the previous shape's geometry and keeps the color and tool written on the later shape. Explicit dimensions, angles, and numeric positions are not changed for a relation. An invalid relation drops only the relation, records the reason, and draws the shape at its original placement. A group's `overlapping` placement is the group's internal arrangement, separate from a relation.

`along`, `not touching`, `touching`, `touching … at both ends`, `cutting`, `between`, `connected`, `resting on`, `inside`, `overlapping` and `crossing` are relation words of Saijiki v4 and earlier. v5 does not read them in direct input ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)). They remain as relations in saved Scores, and compositions and laws use them as joins written in numbers (points and two points). When you write new DDL, express positional relations with numeric ranges and two points ([3.8](#38-numeric-points-ranges-two-points-and-quoted-position-phrases), [3.9](#39-two-points-row-ends-and-line-ends)).

### 3.16 Connecting to a start, end, or interior (Saijiki v4 and earlier)

Connection phrases such as `connected to the start of the previous line`, `connected to the end of the previous arc` and `connected partway along the previous line` belong to Saijiki v4 and earlier. v5 does not read them (`start`, `end` and `partway` have left the Saijiki). In new DDL, write the ends of lines and free lines as the same numeric point so that they meet ([3.9](#39-two-points-row-ends-and-line-ends)). A saved Score's connections are still performed as before. DDL of an old work is rewritten by migration in some cases and stays an unreadable phrase in others (SPEC §3.3).

### 3.17 Tools, continuity, surfaces, and handling

Tools are independent modifiers, such as `pencil` and `gouache`, or Japanese 鉛筆の and ガッシュの. Omitted tool resolves to pen during execution; a texture or bleeding word does not silently make a tool explicit (bleeding is not read as watercolor, nor sweep as gouache).

Continuity is solid, dashed or dotted. Dashed and dotted on arcs and closed forms are omitted with `unsupported_continuity_without_line`; lines and free lines retain their behavior.

Surfaces are empty, flat, sweep, brushmarks, grain, stipple, hatch, crosshatch and mezzotint. Underpainted explicitly adds the tool's fill beneath a closed face.

| Combination | Current behavior |
|---|---|
| Closed form with empty | Unfilled |
| Closed form with flat or omitted surface | Filled |
| Closed form with named texture | Texture belongs to that face |
| Closed outline without width with flat or a texture | A face like a circle. Grain and sweep cover it and all five fades work |
| Open line, ordinary arc, or open free line with sweep | A band three times the tool width (thick and very thick: three default widths plus what the thinness word adds), at 0.8 times its opacity |
| Open line, ordinary arc, or open free line with grain | Increased ground tooth for that mark |
| Open line, ordinary arc, or open free line with stipple, hatch, crosshatch or mezzotint | `unsupported_surface_without_face` omits only the word |
| Open line, ordinary arc, or open free line with brushmarks | `unsupported_surface_brushmarks`; only the word is omitted |
| Point with an explicit surface | Unsupported surface diagnostic; omit that field |
| Crescent arc with flat | A filled crescent face |
| Crescent arc with another surface | Unsupported combination diagnostic |

Stipple is a surface technique; point is a drawing head. Placing many points differs from giving a circle a stipple face. Do not use the retired Japanese 点 spelling for stipple.

Handling is dense, moderate, faint and bleeding. Bleeding is independent of intensity and sway.
Diagnostics: `unsupported_surface_without_face` covers flat on open lines/free lines and unsupported open-mark surfaces; `unsupported_fluctuation_on_point` covers point sway; `unsupported_surface_intensity_for_digital` covers handling on digital lines/outlines; `unsupported_continuity_without_line` covers dashed/dotted arcs and closed shapes. `unsupported_ink_spread_for_technical_pen` covers bleeding with a technical pen. Only the offending word is omitted.

### 3.18 Fineness and underpainting

Fineness sets the size and packing of each texture mark, and the underpainting beneath the texture.

| English | Japanese | Meaning |
|---|---|---|
| fine-grained | 細かい | Smaller texture marks |
| coarse-grained | 粗い | Larger texture marks |
| packed | 密な | Closer texture marks |
| sparse | 疎な | More widely spaced texture marks |
| underpainted | 下塗り | The tool's fill beneath the texture |

```ddl-ja
「中心」（横1/3〜2/3、縦1/3〜2/3）に、赤の太いガッシュの下塗りの密な交差線の薄い四角を1個置く。
```

These apply to the seven named textures of closed forms, including mezzotint. Other combinations omit the word with `unsupported_surface_fineness` or `unsupported_surface_underlayer`.

A mark can take one word from each of three fields: size (fine-grained or coarse-grained), packing (packed or sparse), and underpainted. Fine-grained and packed work together. These cannot override Macro-emitted marks.

Japanese 細かい is fineness, while 小さく and 大きく are sway amplitude. Shape size is written as numbers, not as a Saijiki word (3.7).

### 3.19 Sway and bleeding

| Dimension | English | Japanese |
|---|---|---|
| Amplitude | narrowly, broadly | 小さく, 大きく |
| Frequency | loosely, tightly | ゆるやかに, 小刻みに |
| Quality | swaying, undulating | 揺れる, 波打つ |
| Ink spread | bleeding | にじみ |

Attach sway before a drawing head or in a uniquely resolved subject continuation. Swaying makes irregular motion; undulating makes a wave-like path.

Amplitude alone does not make a sway. Without swaying or undulating, narrowly and broadly are omitted with `fluctuation_amplitude_without_quality`. The existing behavior for a frequency word alone is separate.

Bleeding is independent of sway quality and can combine with it. Bleeding alone does not add irregular path motion. A point does not support explicit path sway. Tool-specific mark character and ground response remain separate from explicit sway.

Do not use retired words such as finely, slowly, trembling, blurring, ゆっくり, 震える, or 滲む in current DDL. Migrating older stored text to current words does not make the old spellings accepted in new DDL.

### 3.20 Arc forms: semicircle and crescent

Arc-form words modify an arc head:

```text
semicircle arc / 半円の弧

crescent arc / 三日月の弧
```

Semicircle is an upper open 180-degree arc; its direction can be rotated. Explicit chord and sagitta for a semicircle form must have sagitta equal to half the chord.

A crescent has a specific closed face between two curves, unlike an ordinary open arc. Its size can be given by a width alone (`crescent arc width 0.36`, DDL 39); the height is the width divided by the crescent's reference aspect ratio. Regularity and arbitrary chord/sagitta do not transfer to a crescent. Explicit width and height must match its defined aspect.

`full-width` and `half-width` (sizing a form to the canvas width or half of it before rotation) belong to Saijiki v4 and earlier and are not read in v5. Write a line or free line with a number, such as `length 1` or `length 0.5` ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)).

### 3.21 Ground and background color

Write a ground noun as its own sentence.

```ddl-en
washi.
```

```ddl-ja
和紙。
```

The seven grounds are paper, washi, ink wash ground, charcoal ground, canvas, drawing paper, and mezzotint. Ground belongs to the canvas, not a shape's surface. Do not use `Ground: washi`, `Surface: stipple`, 地: 和紙, or 面: 点描 as DDL headings. Ground alone is drawable content.

Background color has a fixed form:

```text
fill the background with <color>.
背景を<色>で埋める。
```

Ground and background color may coexist. Background alone is drawing context rather than a shape; if omissions leave nothing but a background, the result does not count as a successful surviving drawing. Filling the canvas with points or circles instead uses §3.12.

Write one of the nine abstract colors and let the work's color catalog resolve it. Arbitrary hex or RGB expressions are not color-name syntax. Catalog ID, catalog mode, canvas format (the paper), output size, and seeds are host settings rather than visible DDL grammar. The ratio a DDL was laid out in is declared with `Aspect ratio W:H.` ([3.27](#327-aspect-ratio-declare-the-ratio-the-ddl-was-laid-out-in)).

### 3.22 Plugin invocation

DDL 28 writes a visible plugin name in braces, as in `{young leaves}`. Full-width and ASCII braces may be mixed; names match locks after NFKC, lowercasing, and whitespace folding. An unknown or ambiguous name omits its sentence with a diagnostic. Only the migration function reads the old qualified form; drawing does not.

The editor completes names after a brace and marks the ranges and reasons returned by the shared core, including on hover.

A plugin is a data-only macro naming a composition of core meanings. It adds neither a primitive nor unrestricted plugin-specific natural grammar.

```text
{primary name}
{other name}
```

In a new definition, `id` is the stored lock identity and `names.ja/en` are visible DDL names. For bundled leaves, the primary names of `Nature.YoungLeaves` are `｛若葉｝` and `{young leaves}`. Only the migration function reads the old `Nature.若葉` spelling. A visible name cannot claim a core word.

Check the exact registered name and its public parameter types and bounds, and normally make a call one sentence. Versions, digests, locks, definition bodies, and transcribed output are not author-written DDL metadata. Do not invent function syntax such as `Name(count=3)`.

Parameters bind uniquely to compatible recognized facts in the same clause. A fixture definition declaring one integer can bind these forms:

```text
{Integer} with 8
｛Integer｝を八つ置く
```

They require that explanatory `Bind.Integer` definition; they are not core examples for an ordinary installation. Parameter names imply no meaning. Two same-type parameters with two possible assignments are ambiguous. A number in another sentence cannot supply a missing parameter.

Declared parameters are required except for a scene word's count declaration, which controls omitted count. Composition and rules place, size, and count objects through their outer aspect rectangle. Coloring changes a plugin only when its definition accepts color. For a scene call, an undeclared modifier is omitted with a diagnostic while the call itself remains drawable. A numeric range on a scene word applies once to the whole body. For a single copy its center falls in the central two thirds of each axis of the range. The body keeps its scale, so a page-sized scene placed in the top third can extend above the page. As for shapes, a row of two or more scenes follows the chord crossing the canvas through the center of the range in the direction of the row. Divide the chord into equal intervals and center one copy in each.

As a group or sequence member, a macro retains its internal counts, positions, and transforms while taking one outer placement slot. Keep outer count distinct from internal primitive demand.

| Diagnostic | Meaning |
|---|---|
| plugin_not_installed | No matching definition |
| plugin_disabled | Installed but disabled |
| plugin_name_mismatch | Name, alias, namespace, or case differs from registration |
| plugin_name_ambiguous | A bracketed name matches more than one definition |
| plugin_old_notation | The old qualified spelling must be rewritten with braces |
| plugin_version_mismatch | Same name, different pinned definition content |
| plugin_count_out_of_range | Count outside that word's range |

An unresolved plugin clause is omitted with its reason while other drawing continues. An LLM does not silently substitute another form. Saved works retain the definitions they used. Plain visible-text copying does not carry those definitions across environments; use DDL export when needed. Exported definitions can serve new works without installing them into the host catalog. See [PLUGIN.md](../../PLUGIN.md) for definition authoring.

### 3.23 Unspecified values, conflicts, and local recovery

Recognizing a word, assigning its meaning to an owner, and performing it are separate stages. A listed attribute still needs its subject. A valid placement or relation can also exceed resources.

| Common issue | Resolution |
|---|---|
| Unknown adjective or action | Express the meaning with accepted Saijiki words and finite modifiers |
| A word of Saijiki v4 and earlier (`at center`, `tall`, `large`, `diagonal`, `along the previous …` and the like) | Diagnosed as `unresolved_clause`; the word has no effect ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)). Rewrite it with a numeric range, numeric dimensions or two points |
| Two unordered colors on one shape | Choose one color or explicitly state alternation/order |
| Several size specifications | Inspect recovery to the smaller extent and retain the intended size alone |
| Numeric and named position together | Choose one position authority |
| A continued line after two independent lines | Move attributes into the introducing commands |
| Fineness on an empty surface | Choose a supported texture or remove fineness |
| Brushmarks on a line | Use a closed face or another accepted surface |
| Numeric point as a fill region | Specify an area or target shape |
| Missing or incompatible relation target | Check sentence order, target form, and complete literal |

Recoverable problems are diagnosed at the smallest field, relation, command, group, or macro unit that preserves independent drawing. Omitting one relation differs from omitting its entire outer placement. If every drawable target is omitted, or source, lock, or ownership integrity fails, the result stops.

AI writing DDL must not conceal these diagnostics. Removing requested subjects, counts, dimensions, colors, tools, or relationships merely to obtain formal acceptance does not preserve the author's specifications.

### 3.24 Before finishing

1. Does every drawing subject have an accepted head and action?
2. Does each attribute, count, and position have one clear owner?
3. Are shape angle and row direction in their separate grammatical positions?
4. Does the intention need an exact point, a range, or two endpoints?
5. Is each count one complete expression, without multiplying sequence or group internals?
6. Is a relation the mirrored fixed phrase, with its required prior target? Are position, angle and size written as numbers?
7. Can that form accept its surface, fineness, underlayer, and sway?
8. Do plugin names and parameters exist in the current environment?
9. Is explanatory prose, Score data, configuration, or metadata absent from the DDL?

### 3.25 Sources for implementation comparison

These are sources for the accepted boundaries above, rather than a list of language extensions.

| Subject | Source and existing examples |
|---|---|
| Language, finite spellings, numbers, shape constraints | [language.rs](../../core/crates/inku-ddl/src/language.rs), [parser.rs](../../core/crates/inku-ddl/src/parser.rs), [shape_constraint.rs](../../core/crates/inku-ddl/src/shape_constraint.rs) |
| Shared grammar and standalone skeleton | [prompts.rs](../../core/crates/inku-pipeline/src/prompts.rs) |
| Clauses, continuation, ownership | [clause.rs](../../core/crates/inku-ddl/src/clause.rs), [semantic_document.rs](../../core/crates/inku-ddl/src/semantic_document.rs), [continuation examples](../../core/crates/inku-ddl/tests/semantic_document.rs) |
| Modifiers before counts and dimensions | [pre_count_modifiers.rs](../../core/crates/inku-ddl/tests/pre_count_modifiers.rs), [pre_size_modifiers.rs](../../core/crates/inku-ddl/tests/pre_size_modifiers.rs) |
| Normal sizes, regions, omission, size recovery | [geometry.rs](../../core/crates/inku-ddl/src/geometry.rs), [score_lowering.rs](../../core/crates/inku-ddl/src/score_lowering.rs) |
| Numeric range, segment, rotation | [numeric_range.rs](../../core/crates/inku-ddl/src/numeric_range.rs), [numeric_segment.rs](../../core/crates/inku-ddl/tests/numeric_segment.rs), [numeric_angle.rs](../../core/crates/inku-ddl/tests/numeric_angle.rs) |
| Rows over regions | [line_up_chord.rs](../../core/crates/inku-ddl/tests/line_up_chord.rs) |
| Sequences, groups, color shift, fading | [ordinary_member_sequence.rs](../../core/crates/inku-ddl/tests/ordinary_member_sequence.rs), [fade_and_shift.rs](../../core/crates/inku-ddl/tests/fade_and_shift.rs) |
| Fill | [fill_region.rs](../../core/crates/inku-ddl/tests/fill_region.rs), [fill_numeric_range.rs](../../core/crates/inku-ddl/tests/fill_numeric_range.rs) |
| Surfaces, fineness, underpainting, bleeding | [brushmarks.rs](../../core/crates/inku-ddl/tests/brushmarks.rs), [texture_words.rs](../../core/crates/inku-ddl/tests/texture_words.rs), [endpoint_spread.rs](../../core/crates/inku-ddl/tests/endpoint_spread.rs) |
| Plugin binding | [macro_parameter_binding.rs](../../core/crates/inku-ddl/src/macro_parameter_binding.rs), [parameter fixtures](../../core/crates/inku-ddl/tests/fixtures/macro-parameter-binding-v1.json) |

### 3.26 Enter DDL through the CLI

Save only the DDL text as UTF-8 in `example.ddl` and use the CLI's existing connection settings.

```sh
inku-cli paint --file example.ddl --input-mode ddl \
  --stage1-model chatgpt:gpt-6.2-sol --instruction-lang ja \
  --no-save-artifacts -o ./out
```

Use `--instruction-lang en` for English text. `--input-mode ddl` skips free-description interpretation and sends visible DDL to the shared compiler. Complete accepted DDL needs no LLM call, so naming a model with `--stage1-model` does not prove that the model was called. Distinguish this from a path that actually needs an LLM, such as a proposed completion for unread wording.

`--no-save-artifacts` suppresses the server's derivative-file saving; `-o ./out` selects the CLI's output location. A library history entry is saved only when `--save-history` is supplied. See the [CLI reference](cli-reference.md) for connection, authentication, output, and saving details.

### 3.27 Aspect ratio: declare the ratio the DDL was laid out in

A DDL declares the paper ratio it was laid out in with a sentence of its own (DDL 26).

```ddl-en
Aspect ratio 16:9.
place one red circle radius 0.1 at horizontal 0.5, vertical 0.5.
```

```ddl-ja
画面比16:9。
画面の横0.5、縦0.5の位置に、半径0.1の赤い円を1個置く。
```

- The terms are integers from 1 to 10,000, width first. Japanese also accepts full-width digits and `：`. `Aspect ratio 32:18.` declares the same ratio as `16:9`. A sentence with a decimal, a zero or any other word is not a declaration.
- The declaration makes no instruction and is not counted among the sentences. Adding or removing it changes how no other sentence is read, and on a paper of the same ratio it changes no drawing.
- Only the first declaration is read. A later one is left out as an unread sentence, with its diagnostic.
- The app writes the paper's ratio first into a new DDL (one drawn from a description and one newly written). A declaration the author wrote is kept, and an edit or a redraw adds none.
- The declaration does not bind the paper. Drawn on a paper of another ratio, the app asks whether to fit it in or to draw it to the paper. Fitted, the composition keeps its ratio in a frame in the middle of the paper, and the ground and background fill the margins. Marks reaching out of the frame are drawn to the paper's edges.
- A format name (`square` and the like) is not written; the ratio is written in numbers. Golden is `809:500`, and A4 and B4 are `500:707`.

## 4. Saijiki: complete vocabulary and accepted spellings

Japanese is canonical. Spellings follow `inku.saijiki.v5` in `core/crates/inku-ddl/assets/saijiki-v5.json`: 81 words in 13 categories and one separate relation word (mirrored). The position, angle, proportion and size words of Saijiki v4 and earlier are not read in new DDL ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)).

### Reading and writing the words

The Japanese and English columns give the canonical spellings of the same word. Use the spelling for the instructions' language. Spaces and hyphens belong to the English word: `free line`, `oil paint`, `painting knife`, and `left-edge`. The examples show short ways to use a word; they do not fix the appearance of a work. Omitted positions and sizes follow the resolution rules below and the performance.

Use a form as the head noun, attach attributes to it, and join it to an action. For example: `赤の鉛筆の薄い点描の円を置く。` A ground is a separate sentence, such as `和紙。` / `Washi.`, rather than an attribute of a form. Do not use headings such as `地: 和紙` or `面: 点描`. Write a surface as a modifier: `点描の円を置く。` / `Place a stipple circle.`

Words in the same field conflict. Fineness has separate size, packing and underpainting fields, so fine-grained, packed and underpainted may be combined.

The `default=true` flags on pen, solid, empty, and black annotate the reference data. `（既定）` and `(default)` are not part of a DDL word. An unwritten attribute remains unspecified during reading; do not insert the table's annotations into the instructions. Current Score resolution uses pen for an omitted tool, solid for omitted continuity, and a flat fill for an omitted surface on a closed form. It chooses an omitted color from black and white by lightness contrast with the actual background or ground. The empty row's annotation therefore does not mean an omitted surface becomes empty.

### Categories

| Key | Japanese | English | Asset rows | Status |
|---|---|---|---:|---|
| `katachi` | かたち | forms | 12 | Public |
| `tezawari` | てざわり | touches | 12 | Public |
| `tsuranari` | つらなり | continuity | 3 | Public |
| `omote` | おもて | surfaces | 9 | Public |
| `sabaki` | さばき | handling | 4 | Public |
| `kime` | きめ | fineness | 5 | Public |
| `futosa` | ふとさ | widths | 4 | Public |
| `ji` | じ | grounds | 7 | Public |
| `iro` | いろ | colors | 9 | Public |
| `yuragi` | ゆらぎ | movements | 6 | Public |
| `ugoki` | うごき | motions | 6 | Public |
| `jun` | じゅん | order | 2 | Public |
| `kotei` | こうてい | processes | 3 | Public |
| `aida` | あいだ | relations | 1 | Displayed from the separate `relations` table (mirrored) |

The 13 categories hold 82 words in total. The four categories of Saijiki v4 — angles, places, proportions, and sizes — and ten relation words are not in the v5 Saijiki ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)).

### 4.1. Forms — かたち

These are form nouns. A closed form below means circle, ellipse, triangle, square, cloudform, or polygon. An open mark means line, arc, or free line. Point and the crescent form of an arc have their own restrictions.

| Japanese | English | Meaning and acceptance | Short usage |
|---|---|---|---|
| 円 | `circle` | A true circle; a closed form. Accepts a radius or diameter. | `赤い円を置く。` / `Place a red circle.` |
| 楕円 | `ellipse` | A circle stretched along an axis; a closed form. Accepts width and height. | `幅0.4、高さ0.2の楕円を置く。` / `Place an ellipse width 0.4, height 0.2.` |
| 三角 | `triangle` | A closed form with three vertices. Accepts width and height. An equilateral triangle uses the separate shape constraint grammar. | `三角を置く。` / `Place a triangle.` |
| 四角 | `square` | A closed rectangle. Accepts width and height. Its canonical English word is square; a rectangle is not a separate primitive. | `幅0.4、高さ0.2の四角を置く。` / `Place a square width 0.4, height 0.2.` |
| 線 | `line` | A straight line from its start to its end. Accepts draw, place, and the distribution actions. Its direction is written with two points. | `線を引く。` / `Draw a line.` |
| 弧 | `arc` | A circular arc, normally open. Semicircle and crescent modify this noun. | `半円の弧を引く。` / `Draw a semicircle arc.` |
| 自由線 | `free line` | A path between its ends, assembled for each performance from straight parts, arcs, and free bends. A path back to the start can take flat or a texture. | `自由線を引く。` / `Draw a free line.` |
| 点 | `point` | A small, round, filled mark with its own identity, separate from circle. Accepts no surface, mark angle, or sway. Bleeding is allowed. | `緑の点を置く。` / `Place a green point.` |
| 雲形 | `cloudform` | A closed irregular form whose contour is decided for each performance. Accepts width and height. | `幅0.4、高さ0.2の雲形を置く。` / `Place a cloudform width 0.4, height 0.2.` |
| 多角形 | `polygon` | Five to eight sides; five when omitted. | `多角形を置く。` / `Place a polygon.` |
| 半円 | `semicircle` | Makes an arc's sagitta half its chord length, producing an open 180-degree arc. Only modifies arc. | `半円の弧を引く。` / `Draw a semicircle arc.` |
| 三日月 | `crescent` | Turns an arc into a thin closed moon form. Accepts flat as its only surface, and accepts neither fineness nor underlayer. | `三日月の弧を引く。` / `Draw a crescent arc.` |

Direct DDL also reads 三角形 as 三角, 四角形 and 長方形 as 四角, `rectangle` as `square`, and `lines` as `line`. These are parser spellings of the same rows. Registered English form nouns also accept regular plurals, such as `circles` and `free lines`; a plural alone does not establish a count.

正三角形, 正方形, 正四角形, and 五角形 through 八角形 (`equilateral triangle`, `regular square`, and `pentagon` through `octagon`) belong to a finite grammar that adds regularity or a side count to a form identity. They are not additional Saijiki rows.

### 4.2. Positions, angles, proportions, and sizes through Saijiki v4

Saijiki v5 (DDL 40, 2026-12-15) removed the four categories below and ten words of the relations. New DDL does not read these words. In v5, write position, angle and size with numbers and quoted phrases. Saved documents are rewritten by edition migration (SPEC §3.3).

| Category up to v4 | Words | How to write it in v5 |
|---|---|---|
| angles / かたむき (8) | 水平 `horizontal`, 垂直 `vertical`, 斜め `diagonal`, 右上がり `rising`, 右下がり `falling`, 左上がり, 左下がり, 回転 `rotated` | A numeric angle, `rotated N degrees` ([3.10](#310-shape-angle)). The direction of a line, free line or row is two points ([3.9](#39-two-points-row-ends-and-line-ends)) |
| places / ばしょ (11) | top, bottom, center, left-edge, right-edge, top-edge, bottom-edge, corner; start, end, partway | A quoted position phrase, such as `at "top" (horizontal 0 to 1, vertical 0 to 1/3)` ([3.8](#38-numeric-points-ranges-two-points-and-quoted-position-phrases)). The table in 3.8 gives ranges as a guide. Start, end and partway become numeric two points |
| proportions / わりあい (4) | 縦長 `tall`, 横長 `wide`, 全幅 `full-width`, 半幅 `half-width` | Numbers for width and height or length ([3.7](#37-numeric-dimensions)). Full width is `length 1` and half width is `length 0.5` |
| sizes / おおきさ (5) | 大きな `large`, 小さな `small`, 普通の大きさ `normal-sized`, ごく小さな, ごく大きな | Numbers for radius, diameter, width and height, side or length (3.7). The old factors multiplied the normal dimensions by 3/8, 1/2, 1, 3/2 and 7/4 |
| relations / あいだ (10) | along, not touching, touching, cutting, between, connected, resting on, inside, overlapping, crossing | Write positional relations with numeric ranges and two points (3.8, 3.9). They remain as relations in saved Scores. The only relation word left is mirrored ([4.16](#416-relations--あいだ)) |

**What direct input of a v4 word gives** (checked on v2.15.628: the core compiled through the resource path). A word it cannot read neither passes silently nor is read as another word. A sentence containing it receives `unresolved_clause` (an unreadable phrase; the phrase is omitted). The omission is a per-sentence diagnostic and the other sentences are still drawn. What remains of the affected sentence depends on the kind of word.

| Word entered | Diagnostic | What is drawn |
|---|---|---|
| Position words (`中心に`, `上に`, `右下に`, `隅に`) | `unresolved_clause` | The word has no effect. The shape keeps its other words, such as color, and is drawn where it would be with no position |
| Angle words (`斜めの`, `水平の`, `右上がりの`) and proportion words (`縦長の`, `全幅の`) | `unresolved_clause` | The word has no effect. The shape keeps its other words and is drawn as if the angle or proportion word were absent |
| Size words (`大きな`, `小さな`, `ごく大きな`, `ごく小さな`) | `unresolved_clause` | The word has no effect, and the color word of the same phrase can be lost with it (`大きな赤い四角` becomes a black square). `普通の大きさの` keeps the color |
| Relation phrases (`前の円に沿う`, `前の円に触れる`, `前の線の始点につながる` and the like) | `unresolved_clause`, plus a diagnostic on the action of that sentence (`MissingPlaceAction`) | The whole sentence is omitted, and only the shapes of earlier sentences remain |

In English, a relation phrase (`along the previous circle` in `draw a red line along the previous circle.`) is omitted by itself and the shape is still drawn, but a sentence containing `large`, `small`, `tall` or `diagonal` is omitted as a whole, and when nothing is left to draw the compile stops without a Score. `at center` and `at the top` behave as in Japanese: the word has no effect and the shape remains. What remains of each sentence is an observation for each word, not a guaranteed behavior. Rewrite a sentence that receives the diagnostic with numbers.

The migration of saved works uses a table that turns these words into numbers: `中心に` becomes `「中心」（横1/3〜2/3、縦1/3〜2/3）に`, `小さな円` becomes `直径0.12の円`, `大きな円` becomes `直径0.36の円`, `縦長の四角` becomes `幅0.12、高さ0.24の四角`, and `全幅の線` becomes `長さ1の線`. A word that cannot be decided, such as `斜めの線`, becomes an empty parenthesis `「斜め」（）に`, and the placement helper places it when drawing (SPEC §12.17).

### 4.3. Touches — てざわり

Touches describe the tool's trace, rather than line width itself. All ten primitives accept them. The physical explanations below are prose about the words; the whole explanation is not DDL vocabulary. Specify width with separate finite modifiers such as 細い / `thin` and 太い / `thick`.

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 銀筆 | `silverpoint` | A fine line trace with almost no sway. | `銀筆の線を引く。` / `Draw a silverpoint line.` |
| 鉛筆 | `pencil` | A continuously swaying trace with faint secondary lines and fine grain. | `鉛筆の線を引く。` / `Draw a pencil line.` |
| ペン | `pen` | An ink line trace with slight variation. Carries the reference's default annotation. | `ペンの線を引く。` / `Draw a pen line.` |
| チョーク | `chalk` | Colored powdery or waxy rubbing with scratchiness, fine gaps, and granular breaks. | `チョークの線を引く。` / `Draw a chalk line.` |
| オイルパステル | `oil pastel` | Opaque waxy, oily color rubbed on thickly, leaving short stroke marks and the paper's tooth. | `オイルパステルの線を引く。` / `Draw an oil pastel line.` |
| ガッシュ | `gouache` | Opaque water-based color that dries to a flat, matte coat, with brush tonal variation and rubbed secondary lines. | `ガッシュの線を引く。` / `Draw a gouache line.` |
| 水彩 | `watercolor` | Transparent water-thinned color soaks into the paper, deepens where it overlaps, and pools at the edges. | `水彩の線を引く。` / `Draw a watercolor line.` |
| 油彩 | `oil paint` | Oil-bound paint laid on thickly, with bristle ridges, raised impasto, and glossy overlapping strokes. | `油彩の線を引く。` / `Draw an oil paint line.` |
| ペインティングナイフ | `painting knife` | Paint heaped and spread with a knife into flat planes, leaving ridges, edges, and dry streaks. | `ペインティングナイフの線を引く。` / `Draw a painting knife line.` |
| エッチング | `etching` | Acid-bitten lines of even width with slightly rough edges and round ends; shading is built by layering lines. | `エッチングの線を引く。` / `Draw an etching line.` |
| デジタル | `digital` | Line sway repeating at the same period. | `デジタルの線を引く。` / `Draw a digital line.` |
| 製図ペン | `technical pen` | Follows the given path at constant width, stopping at its endpoints and filling with the chosen color. `technical-pen` is the same word. | `製図ペンの破線を引く。` / `Draw a dashed technical pen line.` |

Saijiki v3 (2026-10-31) reduced the touches from twelve to eleven. `rotring` merged into `pen`, `crayon` into `chalk`, `fine-brush` and `thick-brush` into `gouache`, and `burin` and `drypoint` into `etching`; `oil pastel`, `watercolor`, and `painting knife` were added. Current instructions do not read the six retired words. Saved instructions and plugin definitions are rewritten once into the new words by the edition migration, which also moves each width word to the step nearest the original width (for example, `rotring line` becomes `thin pen line`, and `thick-brush line` becomes `thick gouache line`). A saved Score's retired tools are performed as before. English also reads `oil-pastel`, `painting-knife`, and `watercolour` as the same words.

Computer fills layer five-color dithering and white scanlines on the same lattice as the outline (render engine 96). `Dense` darkens the fill and `faint` lightens it. Lines and contours continue to be drawn with lattice cells.

### 4.4. Continuity — つらなり

Continuity describes a line or contour's breaks. Every primitive accepts these words, but a point remains one point; adding continuity does not turn it into a dotted row or supply a count. Stipple is a separate surface attribute.

In Japanese, 点線, 破線 and 実線 in a sentence without a shape word are read as lines of that kind (DDL 42): 「点線を引く。」 is the same as 「点線の線を引く。」. Beside another shape, write 点線の線. English needs `line`, as in `a dotted line`.

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 実線 | `solid` | An unbroken line. Carries the reference's default annotation. | `実線の線を引く。` / `Draw a solid line.` |
| 破線 | `dashed` | Short segments separated by gaps. | `破線の線を引く。` / `Draw a dashed line.` |
| 点線 | `dotted` | A line made of a run of dots. | `点線の線を引く。` / `Draw a dotted line.` |

`solid` is a continuity word. The English surface word for 塗り is `flat`; do not use the internal Score value `solid` as the surface word in the instructions.

### 4.5. Surfaces — おもて

Surfaces are state nouns describing a closed face or a trace. Handling describes opacity, fineness describes the texture's unit size and spacing, and grounds describe the canvas ground.

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 空 | `empty` | Leaves the face untouched and retains the contour. Carries the reference's default annotation. | `空の四角を置く。` / `Place an empty square.` |
| 塗り | `flat` | Fills the face evenly. | `塗りの四角を置く。` / `Place a flat square.` |
| 刷き | `sweep` | Sweeps the face twice at slightly different angles, merging each pass's bands into one film. On an open mark, makes a broad band. | `刷きの四角を置く。` / `Place a sweep square.` |
| 刷毛目 | `brushmarks` | Lays bands one by one, leaving darker ridges where they overlap. Use on a closed form or painted outline. | `刷毛目の四角を置く。` / `Place a brushmarks square.` |
| 粒 | `grain` | Directional strokes broken by paper tooth. On an open mark, increases the ground's tooth. | `粒の四角を置く。` / `Place a grain square.` |
| 点描 | `stipple` | Equal round dots build a tone that darkens from upper left to lower right. Separate from the point form. | `点描の円を置く。` / `Place a stipple circle.` |
| 平行線 | `hatch` | Parallel lines filling a face; not a request for several line primitives. | `平行線の四角を置く。` / `Place a hatch square.` |
| 交差線 | `crosshatch` | A second set of lines crossing the first. | `交差線の四角を置く。` / `Place a crosshatch square.` |
| メゾチント | `mezzotint` | A deep tone with fine light specks, brightening toward upper left. | `メゾチントの四角を置く。` / `Place a mezzotint square.` |

| Target | Acceptance and performance restrictions |
|---|---|
| Circle, ellipse, triangle, square, polygon, cloudform | Accept all nine words and perform the face. The seven named textures, alone, do not add a flat fill underneath. |
| Open line, ordinary arc, open free line | Sweep and grain affect the trace. Stipple, hatch, crosshatch and mezzotint are omitted with `unsupported_surface_without_face`; flat on an open line or open free line is omitted too. Brushmarks uses `unsupported_surface_brushmarks`. |
| A point mark | Accepts none of the nine surface words. The point remains a round filled mark. |
| A crescent arc | Accepts only flat as an explicit surface. Empty and the seven textures are not accepted. |

Sweep has no faintness of its own. Add faint handling for `薄い刷き` / `faint sweep`. An open mark's sweep is a band three times the tool width at 0.8 of the tool opacity. A thick or very thick band adds to three default widths only what the thinness word adds to a round mark (for example, an very thick oil paint sweep is 84 per 1000 of the short side, not 180). On a face, sweep makes two films at 0.6 opacity per pass; brushmarks layers each band at 0.5. The tool and handling also affect the result.

`塗りの弧` / `a flat arc` can also express the fill inside a closed contour made by two touching arcs. Adding flat to an ordinary arc or open line alone does not invent another closed form.

### 4.6. Handling — さばき

Handling sets intensity relative to the tool; it does not change the number or placement of dots or lines in named textures such as stipple and hatch, whose size and packing are governed by fineness. Some media show intensity through layers or streaks: etching fills space lines closer and add cross lines, oil pastel rubs over its marks, the knife adds raised ridges, and dense pen and oil-paint lines add pools and streaks. Lines, arcs, free lines, closed faces, and points accept it. Do not put several handling words on one mark.

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 濃い | `dense` | Lays the tool more densely than its own intensity. | `鉛筆の濃い点描の四角を置く。` / `Place a dense stipple pencil square.` |
| 程よい | `moderate` | Uses the tool's own intensity, as when handling is omitted, while retaining an explicit source word. | `鉛筆の程よい点描の四角を置く。` / `Place a moderate stipple pencil square.` |
| にじみ | `bleeding` | Uneven spread at the ink's edge, independent of sway. Alone, adds no sway. | `にじみの円を置く。` / `Place a bleeding circle.` |
| 薄い | `faint` | Lays the tool more faintly than its own intensity. | `鉛筆の薄い点描の四角を置く。` / `Place a faint stipple pencil square.` |

### 4.7. Fineness — きめ

Use fineness on the seven named textures of the six closed forms, including mezzotint. Choose one word each for size, packing and underpainting; fine-grained and packed can be combined.

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 細かい | `fine-grained` | Makes each texture dot or line smaller and adds more, retaining the covered area. | `細かい点描の円を置く。` / `Place a fine-grained stipple circle.` |
| 粗い | `coarse-grained` | Makes each texture dot or line larger and lays fewer, retaining the covered area. | `粗い粒の楕円を置く。` / `Place a coarse-grained grain ellipse.` |
| 密な | `packed` | Packs more dots or lines of the same size into the texture. | `密な平行線の四角を置く。` / `Place a packed hatch square.` |
| 疎な | `sparse` | Lays fewer dots or lines of the same size in the texture. | `疎なメゾチントの雲形を置く。` / `Place a sparse mezzotint cloudform.` |

細かい describes texture fineness, while 小さく describes sway amplitude. 密な describes packing, while 濃い describes opacity relative to the tool. Internally, fine-grained and coarse-grained set `scale` to 0.05 and 0.90; packed and sparse set `density` to 0.85 and 0.05. These numbers need not be written into DDL.

### 4.8. Underpainting in fineness

The acceptance range is the same as fineness: only the seven named textures of the six closed forms. It can be combined with handling and the size and packing fields of fineness.

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 下塗り | `underpainted` | Lays the tool's color as a fill beneath the texture. | `下塗りの密な点描の円を置く。` / `Place an underpainted packed stipple circle.` |

This is a fill beneath the form's texture, rather than a canvas ground. On empty, flat, or an omitted texture, only the word is omitted and the reason is recorded.

### 4.9. Grounds — じ

A ground belongs to the whole canvas, separately from a form or its face. Write its name as a sentence. Do not select several grounds at once. Valid instructions containing only a ground still have drawable content.

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 紙 | `paper` | A paper ground. | `紙。` / `Paper.` |
| 和紙 | `washi` | A washi ground. | `和紙。` / `Washi.` |
| 薄墨地 | `ink wash ground` | A pale gray ground swept with dilute ink. A current word distinct from the retired 薄墨. | `薄墨地。` / `Ink wash ground.` |
| 木炭地 | `charcoal ground` | A dark gray ground rubbed with charcoal. | `木炭地。` / `Charcoal ground.` |
| カンバス | `canvas` | A woven canvas ground, rather than a canvas format selection. | `カンバス。` / `Canvas.` |
| 画用紙 | `drawing paper` | A drawing paper ground. | `画用紙。` / `Drawing paper.` |
| メゾチント | `mezzotint` | A black ground covering the background with a plate's tone. | `メゾチント。` / `Mezzotint.` |

The saijiki screen also shows `aspect ratio` at the end of this category. It sits here because, like a ground, it speaks of the canvas itself, but it is no Saijiki word: it is the declaration of the ratio a DDL was laid out in (3.27, `Aspect ratio 16:9.` / `画面比16:9。`).

### 4.10. Colors — いろ

These are nine abstract colors, accepted by every primitive. The work's color catalog and saved record determine the actual colors; this table does not assign fixed RGB values. The same nine words can set a background through the grammar `背景を青で埋める。` / `Fill the background with blue.`

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| 白 | `white` | A white tone. | `白い円を置く。` / `Place a white circle.` |
| 黒 | `black` | A black tone. Carries the reference's default annotation. | `黒い円を置く。` / `Place a black circle.` |
| 青 | `blue` | A blue tone. | `青い線を引く。` / `Draw a blue line.` |
| 赤 | `red` | A red tone. | `赤い三角を置く。` / `Place a red triangle.` |
| 緑 | `green` | A green tone. | `緑の点を置く。` / `Place a green point.` |
| 灰 | `gray` | A gray tone. The canonical English spelling is gray. | `灰の四角を置く。` / `Place a gray square.` |
| 黄 | `yellow` | A yellow tone. | `黄の円を置く。` / `Place a yellow circle.` |
| 橙 | `orange` | An orange tone. | `橙の楕円を置く。` / `Place an orange ellipse.` |
| 紫 | `purple` | A purple tone. | `紫の三角を置く。` / `Place a purple triangle.` |

Japanese also accepts the い forms of white, black, blue, and red, 黄色い for yellow (DDL 42), and the 色 form of all nine colors, such as 白い, 赤色, and 灰色. 黒の円 is also valid. A list of colors or tools alone does not imply alternation or cycling.

### 4.11. Movements — ゆらぎ

Movements describe unevenness in a trace. One amplitude, one spacing, and one sway quality can be combined, with bleeding as a separate attribute. Lines, arcs, free lines, and the six closed forms accept sway. A point accepts bleeding, but no sway.

| Japanese | English | Meaning and combinations | Short usage |
|---|---|---|---|
| 小さく | `narrowly` | Smaller sway amplitude. | `小さく揺れる線を引く。` / `Draw a narrowly swaying line.` |
| 大きく | `broadly` | A larger sway amplitude, separate from a form's size. Must accompany swaying or undulating. | `大きく波打つ線を引く。` / `Draw a broadly undulating line.` |
| ゆるやかに | `loosely` | More space between waves; not drawing time or speed. | `ゆるやかに波打つ線を引く。` / `Draw a loosely undulating line.` |
| 小刻みに | `tightly` | Less space between waves; not drawing time or speed. | `小刻みに揺れる線を引く。` / `Draw a tightly swaying line.` |
| 揺れる | `swaying` | Continuous irregular sway. | `揺れる線を引く。` / `Draw a swaying line.` |
| 波打つ | `undulating` | Regular wave-shaped undulation. | `波打つ線を引く。` / `Draw an undulating line.` |

Narrowly or broadly without a sway quality is omitted alone with `fluctuation_amplitude_without_quality`. Loosely and tightly have no such restriction: when quality is omitted, they use irregular sway. Other omitted components of an explicit sway resolve to medium. This does not add an explicit sway to a mark with no movement words at all.

English `sways` and `undulates` are permitted grammatical forms of their rows. `fine` and `large` are not amplitude aliases.

### 4.12. Motions — うごき

Motions describe placement in a still work, rather than animation. All five public words other than draw accept all ten primitives. Draw accepts only line, arc, and free line.

| Japanese | English | Meaning and acceptance | Short usage |
|---|---|---|---|
| 置く | `place` | Places at one location. Omitted count is one. | `円を置く。` / `Place a circle.` |
| 並べる | `line-up` | Lines up forms or groups in one row. Row direction is distinct from each form's angle. Omitted count is eight. | `円を五つ並べる。` / `Line up five circles.` |
| 引く | `draw` | Places a line, arc, or free line. Not a general action for a closed form or point. | `線を三本引く。` / `Draw three lines.` |
| 描く | None | **Retired row.** `prompt=false`, `display=false`, `marker=false`; not a current parser candidate. English draw belongs to 引く, rather than this row. | Use `円を置く。` / `Place a circle.` in current DDL. |
| 散らす | `scatter` | Distributes irregularly, without changing the meaning to fill or regular tiling. Omitted count is eight. | `点を五つ散らす。` / `Scatter five points.` |
| 埋める | `fill` | Densely distributes marks irregularly inside a target region and clips to its boundary. | `三つの赤い円と四つの青い点で埋める。` / `Fill with three red circles and four blue points.` |
| 敷き詰める | `tile` | Places marks in a regular repeating grid. Omitted count is eight. | `四角を九つ敷き詰める。` / `Tile nine squares.` |

`line up` and `arrange` are parser spellings of line-up. The English closure marker retains `arrange` for compatibility; the canonical Saijiki word remains `line-up`.

Fill targets can be the whole canvas, a region given by a quoted position phrase or a numeric range, or one inline closed primitive. A target form is not an additional independent mark. An explicit count is retained; an omitted count is resolved from the target area and mark dimensions. Targets without area and unsupported geometry produce diagnostics. Resource limits apply to large counts, so a short example does not promise unlimited execution or delivery.

### 4.13. Order — じゅん

Connect a finite sequence of one attribute, forms, or groups to line-up, scatter, tile, or fill. The count is the total number of placement units, rather than the sequence length. A group's internal form count is not multiplied into the outer count.

| Japanese | English | Meaning and restrictions | Short usage |
|---|---|---|---|
| 交互に | `alternating` | Cycles exactly two items. Three or more items are not alternating. | `赤と灰を交互にして、円を五つ並べる。` / `Line up five circles, alternating red and gray.` |
| 順に | `in order` | Cycles a nonempty finite sequence in written order, retaining repeated items. | `赤・赤・青の順に繰り返して、円を八つ並べる。` / `Line up eight circles, repeating red, red, and blue in order.` |

繰り返して and 組 belong to grammar, rather than additional Saijiki rows. An in-order color sequence can also run once through its colors: `黄・橙・赤の順に段々に移して、円を九つ並べる。` This shift applies only to line-up and tile; it does not continuously morph a sequence of forms, groups, or tools.

### 4.14. Widths — ふとさ

Widths describe how thick a mark is: very thin, thin, thick and very thick (ごく細い・細い・太い・ごく太い). A shape's size is not a Saijiki word; write it as numbers (3.7).

| Japanese | English | Meaning | Short usage |
|---|---|---|---|
| ごく細い | `very thin` | Makes lines and outlines about a third of the tool's normal width. | `ごく細い線を引く。` / `Draw a very thin line.` |
| 細い | `thin` | Makes lines and outlines 0.6 of the tool's normal width. | `細い線を引く。` / `Draw a thin line.` |
| 太い | `thick` | Makes lines and outlines the thick width set for each tool (about 1.8 times normal for the pen). | `太い線を引く。` / `Draw a thick line.` |
| ごく太い | `very thick` | Makes lines and outlines the widest width set for each tool (three times normal for the pen). | `ごく太い線を引く。` / `Draw a very thick line.` |

With hand tools, outlines on narrow shapes are limited to half the shorter side. Watercolor, oil pastel, painting knife and etching omit outlines on texture alone, except on shapes such as tiny grains and slender shadows. When consecutive outlined flat fills share the same colour, tool, handling and opacity, later outlines disappear inside earlier faces. Faint fills and Compat keep these seams.

### 4.15. Processes — こうてい

These words say how a mark's making shows. One sentence takes at most one of them. They are recorded in the Score's `process` field (Score 0.25.0) as `scraped`, `reserved` and `restated`.

| Japanese | English | Meaning and acceptance | Short usage |
|---|---|---|---|
| 削り跡 | `scraped` | Draws the thing, then scrapes its paint off with a knife. Accepted on any mark except the box of an object type. | `削り跡の赤の四角を1個置く。` / `Place one scraped red square.` |
| 塗り残し | `reserved` | Does not draw the thing; inside its shape the marks of other statements are left out and the ground shows. Accepted only on a closed form (including a painted outline), a point or a crescent arc. On an open line, ordinary arc or open free line, `unsupported_process` omits only the word. | `塗り残しの楕円を1個置く。` / `Place one reserved ellipse.` |
| 重ね描き | `restated` | Draws the same thing three times, thinly, each shifted a little. Accepted on any mark except the box of an object type. | `重ね描きの赤の円を1個置く。` / `Place one restated red circle.` |

None of the three goes on the box of an object type or on a macro; the caller's word is turned away as unbound. Two or more of them in one sentence are all omitted with `conflicting_surface_processes`. They combine with the words of color, tool, handling and the like. On an arc of a pair whose two arcs close a fill, the word is dropped when drawing, and the pair is drawn as without it.

### 4.16. Relations — あいだ

In Saijiki v5, mirrored is the only relation word DDL can write. A short word names a relation but does not select a target. Use the complete phrase in the table below, which refers to the previous mark. A relation never moves to another surviving shape when its target is omitted. A command has at most one relation.

| Japanese | English short word | Complete Japanese phrase | Complete English phrase | Meaning and acceptance |
|---|---|---|---|---|
| 鏡写し | `mirrored` | `前の形と鏡写し` | `mirrored with the previous shape` | Mirrors position and orientation across the axis between two shapes or groups. It does not copy color or tool. Incompatible shapes or a free line drop the relation. |

A complete short example is `Place a red arc at "left-edge" (horizontal 0 to 1/10, vertical 0 to 1). Place a blue arc at "right-edge" (horizontal 9/10 to 1, vertical 0 to 1), mirrored with the previous shape.` Writing `mirrored` alone does not choose a nearby shape automatically.

Numeric positions are not moved for a relation. If the required movement conflicts, only the relation is dropped with a diagnostic. Explicit dimensions and angles are fixed conditions and are not stretched or rotated for a relation. Mirroring a whole Macro or group is handled separately as an external relation of the body.

Mirroring succeeds when the primitive sequence, instance counts, arc forms and side counts match and one rigid pose maps the internal placement as well. It also fails when the two anchors coincide and give no axis. A single shape with omitted current-side dimensions may receive the previous geometry, while explicit dimensions, angles and the internal forms of groups and Macros are checked as fixed conditions.

The ten words along, not touching, touching, cutting, between, connected, resting on, inside, overlapping and crossing are relation words of Saijiki v4 and earlier, and v5 does not read them in direct input ([4.2](#42-positions-angles-proportions-and-sizes-through-saijiki-v4)). They remain as relations and performance in saved Scores, and compositions and laws also use them as joins written in numbers (points and two points). Relations inside the definition of an object (Macro) remain in the form the definition holds ([PLUGIN.md](../../PLUGIN.md)). When you write new DDL, express positional relations with numeric ranges and two points ([3.8](#38-numeric-points-ranges-two-points-and-quoted-position-phrases), [3.9](#39-two-points-row-ends-and-line-ends)).

### Parser spellings, retired words, and internal values

Each canonical word appears in one row above. The current asset has no configured `semantic_alias` rows; alternative spellings belong to the same row's parser surfaces. They do not add displayed words or underdrawing enum choices.

| Class | Words or examples | Treatment |
|---|---|---|
| Current parser spellings | 三角形, 四角形, 長方形, `rectangle`, `lines`, 横, 縦, `arrange`, `line up`, `oil-pastel`, `painting-knife`, `watercolour` | The same identities as their canonical rows; public spellings remain those in the tables. |
| Current grammatical forms | 白い, 赤色, regular English form plurals, `sways`, `undulates` | Permitted grammar changes, rather than additional words or counts. |
| Words not displayed | 多角形 | Read in direct DDL, but not displayed in the Saijiki or offered to the reader. |
| Retired words | 描く, dash-dot, waxing, waning | Not accepted as current words. |
| Words used only up to v4 | The words of the angle, place, proportion and size categories, and the relation words other than mirrored (the table in 4.2) | Not read in new DDL (`unresolved_clause`). Only the edition migration of saved documents rewrites them into the number forms. |
| Words used only in v1 migration | 薄墨 / `pale ink wash`, ゆっくり / `slowly`, 速く / `quickly`, 震える / `trembling`, `trembles`, 滲む / `blurring`, 中央 / `middle`, and 点 meaning stipple | Not aliases in current instructions. Saved documents migrate to the current words. The point form and ink wash ground remain distinct current words. |
| Words used only in v2 migration | ロットリング / `rotring`, クレヨン / `crayon`, 細筆 / `fine-brush`, 太筆 / `thick-brush`, ビュラン / `burin`, ドライポイント / `drypoint` | Not aliases in current instructions. The edition migration of saved documents and plugin definitions rewrites them to pen, chalk, gouache, and etching, and corrects the width words (4.3). |
| v1 amplitude spellings | `fine`, `finely`, `large`, `largely` | Migrate to `narrowly` and `broadly` when they mean amplitude. |
| Internal values | `oil_pastel`, `painting_knife`, `oil_paint`, surface `none` and `solid`, `fine_grained`, `line_up`, `not_touching` | Score, typed meaning, or underdrawing identifiers. Keep them distinct from written DDL such as `oil pastel`, `flat`, `fine-grained`, and `line-up`. The retired tool values only saved Scores carry (`rotring`, `crayon`, `brush_thin`, `brush_thick`, `burin`, `drypoint`) cannot be reached from DDL. |
| Word annotations | `（既定）`, `(default)`, and tool guidance sentences | Explanations for readers or the underdrawing, rather than the DDL words themselves. |

### Finite grammar outside the Saijiki

The following constructions are available grammar, rather than new rows in the 13 categories or relations. Do not add them to the Saijiki word count.

| Grammar owner | Representative surfaces | Distinction |
|---|---|---|
| Line width | ごく細い, 細い, 太い, ごく太い / `very thin`, `thin`, `thick`, `very thick` | Saijiki widths (4.14). |
| Shape constraints | 正三角形, 正方形, 五角形 through 八角形, `regular` | Regularity and side count, without new Saijiki primitive identities. |
| Counts and counters | Japanese つ counts one through nine; 十, 10, とお, 本, 個, 枚; English `one`, `five`, and other counts | Quantity belongs to grammar. 少し, 数個, いくつか, たくさん, 多数, 無数, `a few`, `several`, `many`, `numerous`, and `countless` are also parser quantity candidates, rather than Saijiki words or exact counts. |
| Numeric geometry | Radius, diameter, length, side, width and height, chord and sagitta, numeric position, range, endpoints, and rotation in degrees | Finite constructions connecting numbers to dimensions and owners. Position, angle and size are written with this grammar, not with Saijiki words. |
| Groups, repetition, fading, color shift | 組, 繰り返して, 左から右へ薄れさせて, 順に段々に移して | Instructions about structure and distribution; no additional category or word chip. |
| Canvas formats | Host options such as `square`, `a4`, and `wide` | The paper, selected outside the DDL text; a format name is not written in DDL. What a DDL writes is the declaration of the ratio it was laid out in, `Aspect ratio W:H.` (3.27). Distinct from form and proportion words with the same spelling. |
| Title lines | `"lighthouse"`, `""` / `「灯台」`, `「」` | A line of only a quoted name; it names the chunk of sentences up to the next title (3.1). It draws nothing and takes no sentence number, and its words are not read as drawing words. |
| Vocabulary Macros | Bracketed names such as `｛若葉｝` / `{young leaves}` | Require a registered definition or one saved with the work; not counted among the core Saijiki words. `Nature.YoungLeaves` identifies a definition; old qualified names are not read for drawing (3.22). |

### Sources and verification scope

Spellings, flags, and order come from `core/crates/inku-ddl/assets/saijiki-v5.json`. `src/saijiki.rs` defines recognition eligibility and projections; `src/parser.rs` and `src/shape_constraint.rs` define parser spellings and grammar. Acceptance was compared with `src/score_lowering.rs`, `src/geometry.rs`, `src/score_angle.rs`, `src/fluctuation.rs`, `assets/work-plan-capabilities-v5.json`, and the relevant existing fixture and test source. The distinction between accepted surfaces and visible performance was checked in `inku-render/src/surfaces.rs`, `marks.rs`, and `support.rs`. Short interface explanations also informed the text: `web/src/routes/+page.svelte` and `web/src/lib/saijiki-surface.ts`.

The reference version is v2.15.628 (Saijiki v5, DDL 40). All 50 examples in chapter 5 were compiled with this version's core, using the example `compile-score` through the same resource path as production (`compile_ddl_to_score_with_resources`, which takes resource limits), in both Japanese and English, and each returned no diagnostics. The examples in chapters 2 and 3 were checked the same way. Actual performance also depends on the work's drawing conditions and sufficient resources.

## 5. Fifty complex DDL examples

Each example is an independent set of DDL sentences that can be entered on its own. Copy the entire English block, or its corresponding Japanese block. All 50 examples use standard vocabulary and ordinary grammar; they need no registered plugin. Titles and aims are explanations and do not belong in the DDL input.

Numeric positions are fractions of the canvas's horizontal and vertical axes. Dimensions use the canvas's short side as one unit. Choose the canvas format (the paper) and seeds in the app. Drawn from the app, a new DDL begins with the paper's ratio declaration (`Aspect ratio 1:1.` and the like). Details can vary with those choices. These examples describe new drawings; they are not records of reproducing a saved SVG with the current engine.

### 5.01. Three kinds of dimensions

Aim: Use a radius, width and height, and a side length to place three shapes at numeric positions.

English DDL:

```text
Paper.
Fill the background with white.
Place one red empty circle radius 0.1 at horizontal 0.25, vertical 0.3.
Place one blue flat ellipse width 0.25, height 0.15 at horizontal 0.7, vertical 0.3.
Place one black empty square side length 0.2 at horizontal 0.5, vertical 0.7.
```

Japanese DDL (reference):

```text
紙。
背景を白で埋める。
画面の横0.25、縦0.3の位置に、半径0.1の赤の空の円を1個置く。
画面の横0.7、縦0.3の位置に、幅0.25、高さ0.15の青の塗りの楕円を1個置く。
画面の横0.5、縦0.7の位置に、一辺0.2の黒の空の四角を1個置く。
```

### 5.02. Read radius and diameter separately

Aim: Give two circles the same size using radius and diameter, then add a row of small points below.

English DDL:

```text
Drawing paper.
Place one blue thin pen empty circle radius 0.12 at horizontal 0.3, vertical 0.4.
Place one red thin pen empty circle diameter 0.24 at horizontal 0.7, vertical 0.4.
Line up 7 black points radius 0.01 from horizontal 0.2, vertical 0.75 to horizontal 0.8, vertical 0.75.
```

Japanese DDL (reference):

```text
画用紙。
画面の横0.3、縦0.4の位置に、半径0.12の青の細いペンの空の円を1個置く。
画面の横0.7、縦0.4の位置に、直径0.24の赤の細いペンの空の円を1個置く。
画面の横0.2、縦0.75から横0.8、縦0.75まで、半径0.01の黒の点を7個並べる。
```

### 5.03. Arc depth and line length

Aim: Set arcs by their chord and sagitta, and compare them with a line of the same length.

English DDL:

```text
Paper.
Draw one blue pen arc chord 0.4, sagitta 0.05 at horizontal 0.5, vertical 0.25.
Draw one red pen arc chord 0.4, sagitta 0.15 at horizontal 0.5, vertical 0.5.
Draw one black line from horizontal 0.3, vertical 0.75 to horizontal 0.7, vertical 0.75.
```

Japanese DDL (reference):

```text
紙。
画面の横0.5、縦0.25の位置に、弦長0.4、矢高0.05の青のペンの弧を1個引く。
画面の横0.5、縦0.5の位置に、弦長0.4、矢高0.15の赤のペンの弧を1個引く。
画面の横0.3、縦0.75から横0.7、縦0.75まで、黒の線を1個引く。
```

### 5.04. Wide and tall forms

Aim: Set a wide ellipse and a tall ellipse by width and height in numbers.

English DDL:

```text
Washi.
Place one blue empty ellipse width 0.4, height 0.2 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Line up 3 red flat ellipses width 0.12, height 0.24 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Draw one black gouache line from horizontal 0.05, vertical 0.1 to horizontal 0.05, vertical 0.9.
```

Japanese DDL (reference):

```text
和紙。
「上」（横0〜1、縦0〜1/3）に、幅0.4、高さ0.2の青の空の楕円を1個置く。
「下」（横0〜1、縦2/3〜1）に、幅0.12、高さ0.24の赤の塗りの楕円を3個並べる。
画面の横0.05、縦0.1から横0.05、縦0.9まで、黒のガッシュの線を1個引く。
```

### 5.05. White marks on a dark ground

Aim: Set the background and ground separately, then add white faces and lines over a charcoal ground.

English DDL:

```text
Charcoal ground.
Fill the background with black.
Place one white chalk faint flat circle diameter 0.36 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Line up 5 white pencil triangles width 0.12, height 0.12 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Draw one white gouache line from horizontal 0.2, vertical 0.5 to horizontal 0.8, vertical 0.5.
```

Japanese DDL (reference):

```text
木炭地。
背景を黒で埋める。
「上」（横0〜1、縦0〜1/3）に、白のチョークの薄い塗りの直径0.36の円を1個置く。
「下」（横0〜1、縦2/3〜1）に、白の鉛筆の幅0.12、高さ0.12の三角を5個並べる。
画面の横0.2、縦0.5から横0.8、縦0.5まで、白のガッシュの線を1個引く。
```

### 5.06. An ink wash ground and bleeding contours

Aim: Set the ground, bleeding contours, and faint faces as separate properties.

English DDL:

```text
Ink wash ground.
Fill the background with white.
Place one blue thick gouache faint sweep ellipse width 0.36, height 0.18 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Line up 3 red gouache bleeding empty circles at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Draw one black pen dotted line from horizontal 0.2, vertical 0.5 to horizontal 0.8, vertical 0.5.
```

Japanese DDL (reference):

```text
薄墨地。
背景を白で埋める。
「上」（横0〜1、縦0〜1/3）に、青の太いガッシュの薄い刷きの幅0.36、高さ0.18の楕円を1個置く。
「下」（横0〜1、縦2/3〜1）に、にじみの赤のガッシュの空の円を3個並べる。
画面の横0.2、縦0.5から横0.8、縦0.5まで、黒のペンの点線の線を1個引く。
```

### 5.07. Three kinds of continuity

Aim: Keep the dimensions and tool of each line the same while writing solid, dashed and dotted.

English DDL:

```text
Paper.
Draw one black thin pen solid line from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2.
Draw one black thin pen dashed line from horizontal 0.2, vertical 0.4 to horizontal 0.8, vertical 0.4.
Draw one black thin pen dotted line from horizontal 0.2, vertical 0.6 to horizontal 0.8, vertical 0.6.
```

Japanese DDL (reference):

```text
紙。
画面の横0.2、縦0.2から横0.8、縦0.2まで、黒の細いペンの実線の線を1個引く。
画面の横0.2、縦0.4から横0.8、縦0.4まで、黒の細いペンの破線の線を1個引く。
画面の横0.2、縦0.6から横0.8、縦0.6まで、黒の細いペンの点線の線を1個引く。
```

### 5.08. Alternating tools and a mirror

Aim: Alternate tools in a row, then relate only the following two arcs through a mirror.

English DDL:

```text
Paper.
Line up five black lines, alternating pencil and gouache.
Place one red arc at "left-edge" (horizontal 0 to 1/10, vertical 0 to 1).
Place one blue arc at "right-edge" (horizontal 9/10 to 1, vertical 0 to 1), mirrored with the previous shape.
```

Japanese DDL (reference):

```text
紙。
鉛筆とガッシュを交互にして、黒い線を五本並べる。
「左端」（横0〜1/10、縦0〜1）に、赤い弧を置く。
「右端」（横9/10〜1、縦0〜1）に、前の形と鏡写しの青い弧を置く。
```

### 5.09. Three fine tools

Aim: Give separate marks silverpoint, thin pen, and etching tools.

English DDL:

```text
Drawing paper.
Line up 3 gray silverpoint thin lines at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Line up 3 black thin pen empty circles at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
Line up 5 red etching semicircle arcs at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
画用紙。
「上」（横0〜1、縦0〜1/3）に、灰の銀筆の細い線を3個並べる。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、黒の細いペンの空の円を3個並べる。
「下」（横0〜1、縦2/3〜1）に、赤のエッチングの半円の弧を5個並べる。
```

### 5.10. The film of sweep and the strokes of brushmarks

Aim: Give two squares made with the same tool different closed-face textures: sweep and brushmarks.

English DDL:

```text
Canvas.
Fill the background with gray.
Place one white thick gouache sweep square side length 0.3 at horizontal 0.3, vertical 0.5.
Place one white thick gouache brushmarks square side length 0.3 at horizontal 0.7, vertical 0.5.
```

Japanese DDL (reference):

```text
カンバス。
背景を灰で埋める。
画面の横0.3、縦0.5の位置に、一辺0.3の白の太いガッシュの刷きの四角を1個置く。
画面の横0.7、縦0.5の位置に、一辺0.3の白の太いガッシュの刷毛目の四角を1個置く。
```

### 5.11. Change the size of the texture

Aim: Use fine-grained stipple and coarse-grained grain to specify the size of the texture's marks.

English DDL:

```text
Paper.
Place one red pen fine-grained stipple circle at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Place one blue pen coarse-grained grain ellipse at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Draw one black thin pen line from horizontal 0.2, vertical 0.5 to horizontal 0.8, vertical 0.5.
```

Japanese DDL (reference):

```text
紙。
「上」（横0〜1、縦0〜1/3）に、赤のペンの細かい点描の円を1個置く。
「下」（横0〜1、縦2/3〜1）に、青のペンの粗い粒の楕円を1個置く。
画面の横0.2、縦0.5から横0.8、縦0.5まで、黒の細いペンの線を1個引く。
```

### 5.12. Lines over an underpainted face

Aim: Specify underpainting, texture density, and faint intensity together.

English DDL:

```text
Canvas.
Place one red thick gouache faint underpainted packed crosshatch square at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Place one blue pen underpainted sparse hatch ellipse at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Line up 3 black gouache empty circles diameter 0.12 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
```

Japanese DDL (reference):

```text
カンバス。
「上」（横0〜1、縦0〜1/3）に、赤の太いガッシュの下塗りの密な交差線の薄い四角を1個置く。
「下」（横0〜1、縦2/3〜1）に、青のペンの下塗りの疎な平行線の楕円を1個置く。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、黒のガッシュの直径0.12の空の円を3個並べる。
```

### 5.13. Packed and sparse stipple

Aim: Set only density here, in contrast with the texture-mark sizes in example 11.

English DDL:

```text
Paper.
Place one red pen packed stipple circle diameter 0.3 at horizontal 0.3, vertical 0.5.
Place one red pen sparse stipple circle diameter 0.3 at horizontal 0.7, vertical 0.5.
Line up 7 black pen points diameter 0.02 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
紙。
画面の横0.3、縦0.5の位置に、直径0.3の赤のペンの密な点描の円を1個置く。
画面の横0.7、縦0.5の位置に、直径0.3の赤のペンの疎な点描の円を1個置く。
「下」（横0〜1、縦2/3〜1）に、黒のペンの直径0.02の点を7個並べる。
```

### 5.14. Mezzotint and a cloudform

Aim: Use a cloudform as a standard closed shape, and combine texture with underpainting.

English DDL:

```text
Mezzotint.
Fill the background with white.
Place one red pen sparse mezzotint cloudform at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Line up 3 yellow thick gouache underpainted fine-grained mezzotint triangles at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
メゾチント。
背景を白で埋める。
「上」（横0〜1、縦0〜1/3）に、赤のペンの疎なメゾチントの雲形を1個置く。
「下」（横0〜1、縦2/3〜1）に、黄の太いガッシュの下塗りの細かいメゾチントの三角を3個並べる。
```

### 5.15. Different amplitudes of sway

Aim: Specify sway amplitude with narrowly and broadly, keeping it distinct from shape size.

English DDL:

```text
Washi.
Draw one blue gouache narrowly swaying line from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2.
Draw one red gouache broadly swaying line from horizontal 0.2, vertical 0.8 to horizontal 0.8, vertical 0.8.
Line up 5 black thin pen empty circles diameter 0.12 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
```

Japanese DDL (reference):

```text
和紙。
画面の横0.2、縦0.2から横0.8、縦0.2まで、小さく揺れる青のガッシュの線を1個引く。
画面の横0.2、縦0.8から横0.8、縦0.8まで、大きく揺れる赤のガッシュの線を1個引く。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、黒の細いペンの直径0.12の空の円を5個並べる。
```

### 5.16. Change the spacing of waves

Aim: Keep amplitude the same while combining loosely and tightly undulating marks.

English DDL:

```text
Drawing paper.
Draw one blue pen narrowly loosely undulating line from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2.
Draw one red pen narrowly tightly undulating line from horizontal 0.2, vertical 0.8 to horizontal 0.8, vertical 0.8.
Place one gray thick gouache faint flat ellipse width 0.36, height 0.18 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
```

Japanese DDL (reference):

```text
画用紙。
画面の横0.2、縦0.2から横0.8、縦0.2まで、小さくゆるやかに波打つ青のペンの線を1個引く。
画面の横0.2、縦0.8から横0.8、縦0.8まで、小さく小刻みに波打つ赤のペンの線を1個引く。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、灰の太いガッシュの薄い塗りの幅0.36、高さ0.18の楕円を1個置く。
```

### 5.17. Semicircle and crescent arcs

Aim: Write a semicircle by its chord and sagitta and a crescent by its width, then add a row of small circles below.

English DDL:

```text
Paper.
Place one red pen semicircle arc chord 0.5, sagitta 0.25 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Place one blue gouache crescent arc width 0.36 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
Line up 7 gray pencil empty circles diameter 0.12 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
紙。
「上」（横0〜1、縦0〜1/3）に、赤のペンの弦長0.5、矢高0.25の半円の弧を1個置く。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、青のガッシュの幅0.36の三日月の弧を1個置く。
「下」（横0〜1、縦2/3〜1）に、灰の鉛筆の直径0.12の空の円を7個並べる。
```

### 5.18. A semicircle and crescent pair

Aim: Give separate arcs semicircle and crescent forms, with a row of points between them.

English DDL:

```text
Washi.
Place one black gouache semicircle arc chord 0.5, sagitta 0.25 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Place one black gouache crescent arc width 0.5 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Line up 9 red pen points diameter 0.02 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
```

Japanese DDL (reference):

```text
和紙。
「上」（横0〜1、縦0〜1/3）に、黒のガッシュの弦長0.5、矢高0.25の半円の弧を1個置く。
「下」（横0〜1、縦2/3〜1）に、黒のガッシュの幅0.5の三日月の弧を1個置く。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、赤のペンの直径0.02の点を9個並べる。
```

### 5.19. A free line between two points

Aim: Set both ends of a free line in numbers, using the same endpoint syntax as a straight line.

English DDL:

```text
Paper.
Draw one blue gouache free line from horizontal 0.15, vertical 0.2 to horizontal 0.85, vertical 0.7.
Draw one gray pencil dashed line from horizontal 0.15, vertical 0.8 to horizontal 0.85, vertical 0.3.
Line up 3 red pen empty circles diameter 0.12 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
```

Japanese DDL (reference):

```text
紙。
画面の横0.15、縦0.2から横0.85、縦0.7まで、青のガッシュの自由線を1個引く。
画面の横0.15、縦0.8から横0.85、縦0.3まで、灰の鉛筆の破線の線を1個引く。
「上」（横0〜1、縦0〜1/3）に、赤のペンの直径0.12の空の円を3個並べる。
```

### 5.20. From a closed shape to a free line

Aim: Write a circle, the ends of a free line and the end of a line with the same numeric points, and join the three shapes.

English DDL:

```text
Washi.
Place one black pen circle diameter 0.2 at horizontal 0.3, vertical 0.5.
Draw one black gouache free line from horizontal 0.4, vertical 0.5 to horizontal 0.7, vertical 0.3.
Draw one red pen line from horizontal 0.7, vertical 0.3 to horizontal 0.7, vertical 0.8.
```

Japanese DDL (reference):

```text
和紙。
画面の横0.3、縦0.5の位置に、直径0.2の黒のペンの円を1個置く。
画面の横0.4、縦0.5から横0.7、縦0.3まで、黒のガッシュの自由線を1個引く。
画面の横0.7、縦0.3から横0.7、縦0.8まで、赤のペンの線を1個引く。
```

### 5.21. A polyline path

Aim: Line up points along a path through three or more points.

English DDL:

```text
Paper.
Line up 9 red points on "polyline" (from horizontal 0.1, vertical 0.8 to horizontal 0.4, vertical 0.2 to horizontal 0.6, vertical 0.8 to horizontal 0.9, vertical 0.2).
Draw a blue line from horizontal 0.1, vertical 0.9 to horizontal 0.9, vertical 0.9.
```

Japanese DDL (reference):

```text
紙。
「折れ線」（横0.1、縦0.8から横0.4、縦0.2から横0.6、縦0.8から横0.9、縦0.2まで）に、赤い点を9つ並べる。
画面の横0.1、縦0.9から横0.9、縦0.9まで、青い線を引く。
```

### 5.22. Marks branching from one point

Aim: Branch other marks off one point of an undulating line, using two numeric points for each.

English DDL:

```text
Paper.
Draw a red undulating line from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5.
Draw a blue narrowly swaying free line from horizontal 0.5, vertical 0.5 to horizontal 0.7, vertical 0.2.
Draw a black line from horizontal 0.5, vertical 0.5 to horizontal 0.5, vertical 0.85.
```

Japanese DDL (reference):

```text
紙。
画面の横0.1、縦0.5から横0.9、縦0.5まで、赤い波打つ線を引く。
画面の横0.5、縦0.5から横0.7、縦0.2まで、青の小さく揺れる自由線を引く。
画面の横0.5、縦0.5から横0.5、縦0.85まで、黒い線を引く。
```

### 5.23. Meeting the ends of a line and an arc

Aim: Write the ends of two marks at the same numeric point so that they meet.

English DDL:

```text
Paper.
Draw one red line from horizontal 0.2, vertical 0.5 to horizontal 0.6, vertical 0.5.
Line up 3 green empty circles diameter 0.12 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Draw one blue arc chord 0.3, sagitta 0.1 rotated 300 degrees at horizontal 0.6, vertical 0.5.
```

Japanese DDL (reference):

```text
紙。
画面の横0.2、縦0.5から横0.6、縦0.5まで、赤の線を1個引く。
「下」（横0〜1、縦2/3〜1）に、直径0.12の緑の空の円を3個並べる。
画面の横0.6、縦0.5の位置に、弦長0.3、矢高0.1の回転300度の青の弧を1個引く。
```

### 5.24. Two lines in the same direction

Aim: Write the ends of two lines with parallel pairs of points and draw them side by side.

English DDL:

```text
Drawing paper.
Draw one black pencil line from horizontal 0.2, vertical 0.45 to horizontal 0.8, vertical 0.45.
Draw one blue gouache line from horizontal 0.2, vertical 0.55 to horizontal 0.8, vertical 0.55.
Line up 5 red empty circles diameter 0.12 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
画用紙。
画面の横0.2、縦0.45から横0.8、縦0.45まで、黒の鉛筆の線を1個引く。
画面の横0.2、縦0.55から横0.8、縦0.55まで、青のガッシュの線を1個引く。
「下」（横0〜1、縦2/3〜1）に、赤の直径0.12の空の円を5個並べる。
```

### 5.25. Two crossing lines

Aim: Write the ends of two lines as two crossing pairs of points, and add a separate row of points.

English DDL:

```text
Paper.
Draw one black line from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5.
Draw one red line from horizontal 0.5, vertical 0.3 to horizontal 0.5, vertical 0.7.
Line up 7 blue points diameter 0.02 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
```

Japanese DDL (reference):

```text
紙。
画面の横0.1、縦0.5から横0.9、縦0.5まで、黒の線を1個引く。
画面の横0.5、縦0.3から横0.5、縦0.7まで、赤の線を1個引く。
「上」（横0〜1、縦0〜1/3）に、青の直径0.02の点を7個並べる。
```

### 5.26. Two shapes set apart

Aim: Even within one area, split the numeric ranges and set two shapes apart.

English DDL:

```text
Washi.
Place one red flat circle in the range horizontal 0.2 to 0.4, vertical 0.4 to 0.6.
Place one blue empty square in the range horizontal 0.6 to 0.8, vertical 0.4 to 0.6.
Line up 3 black gouache arcs chord 0.12, sagitta 0.03 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
和紙。
画面の横0.2〜0.4、縦0.4〜0.6の範囲に、赤の塗りの円を1個置く。
画面の横0.6〜0.8、縦0.4〜0.6の範囲に、青の空の四角を1個置く。
「下」（横0〜1、縦2/3〜1）に、黒のガッシュの弦長0.12、矢高0.03の弧を3個並べる。
```

### 5.27. Place a shape between two shapes

Aim: Write the positions of two shapes in numbers and place a small square in the range between them.

English DDL:

```text
Paper.
Place one red empty circle radius 0.1 at horizontal 0.25, vertical 0.4.
Place one blue empty ellipse width 0.2, height 0.1 at horizontal 0.75, vertical 0.6.
Place one green flat square side length 0.12 in the range horizontal 0.4 to 0.6, vertical 0.4 to 0.6.
```

Japanese DDL (reference):

```text
紙。
画面の横0.25、縦0.4の位置に、半径0.1の赤の空の円を1個置く。
画面の横0.75、縦0.6の位置に、幅0.2、高さ0.1の青の空の楕円を1個置く。
画面の横0.4〜0.6、縦0.4〜0.6の範囲に、一辺0.12の緑の塗りの四角を1個置く。
```

### 5.28. A group of points inside a shape

Aim: Scatter points over the same numeric range as a closed shape.

English DDL:

```text
Canvas.
Fill the background with black.
Place one yellow thick gouache faint sweep square side length 0.5 at "center" (horizontal 0.25 to 0.75, vertical 0.25 to 0.75).
Scatter 40 white pencil points diameter 0.02 at "inside" (horizontal 0.25 to 0.75, vertical 0.25 to 0.75).
```

Japanese DDL (reference):

```text
カンバス。
背景を黒で埋める。
「中心」（横0.25〜0.75、縦0.25〜0.75）に、黄の太いガッシュの薄い刷きの一辺0.5の四角を1個置く。
「内側」（横0.25〜0.75、縦0.25〜0.75）に、白の鉛筆の直径0.02の点を40個散らす。
```

### 5.29. A group of circles over a face

Aim: Draw a lower face first, then scatter circles over the same range.

English DDL:

```text
Drawing paper.
Fill the background with white.
Place one gray thick gouache faint flat square width 0.8, height 0.3 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Scatter 12 yellow chalk dense flat circles diameter 0.12 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
Draw one black pen line from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2.
```

Japanese DDL (reference):

```text
画用紙。
背景を白で埋める。
「下」（横0〜1、縦2/3〜1）に、灰の太いガッシュの薄い塗りの幅0.8、高さ0.3の四角を1個置く。
「下」（横0〜1、縦2/3〜1）に、黄のチョークの濃い塗りの直径0.12の円を12個散らす。
画面の横0.2、縦0.2から横0.8、縦0.2まで、黒のペンの線を1個引く。
```

### 5.30. An overlap and a crossing

Aim: Write an overlapping range in numbers, then draw a line over it with two points.

English DDL:

```text
Paper.
Place one red thick gouache faint flat square at horizontal 0.5, vertical 0.5.
Place one blue empty circle at horizontal 0.5, vertical 0.5.
Draw one black line from horizontal 0.25, vertical 0.75 to horizontal 0.75, vertical 0.25.
```

Japanese DDL (reference):

```text
紙。
画面の横0.5、縦0.5の位置に、赤の太いガッシュの薄い塗りの四角を1個置く。
画面の横0.5、縦0.5の位置に、青の空の円を1個置く。
画面の横0.25、縦0.75から横0.75、縦0.25まで、黒の線を1個引く。
```

### 5.31. A mirror with a different color

Aim: Mirror the geometry of the previous arc while keeping the color written for the next arc.

English DDL:

```text
Washi.
Place one red arc at "left-edge" (horizontal 0 to 1/10, vertical 0 to 1).
Place one blue arc at "right-edge" (horizontal 9/10 to 1, vertical 0 to 1), mirrored with the previous shape.
Line up 9 black pencil points diameter 0.02 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
和紙。
「左端」（横0〜1/10、縦0〜1）に、赤い弧を置く。
「右端」（横9/10〜1、縦0〜1）に、前の形と鏡写しの青い弧を置く。
「下」（横0〜1、縦2/3〜1）に、黒の鉛筆の直径0.02の点を9個並べる。
```

### 5.32. Place two shapes together

Aim: Place the shapes in one sentence as an overlapping group, then add separate placements.

English DDL:

```text
Paper.
At "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3), place a red circle and a blue square overlapping.
Line up 3 yellow triangles width 0.12, height 0.12 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Draw one black gouache arc at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
紙。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、赤い円と青い四角を重ねて置く。
「上」（横0〜1、縦0〜1/3）に、黄の幅0.12、高さ0.12の三角を3個並べる。
「下」（横0〜1、縦2/3〜1）に、黒のガッシュの弧を1個引く。
```

### 5.33. Repeat three kinds of shapes

Aim: Specify a total row count and repeat a finite sequence of circles, lines, and arcs.

English DDL:

```text
Drawing paper.
Line up eight, repeating a red circle, a blue line, and a gray arc in order.
Draw one black pen line from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2.
Scatter 5 yellow points diameter 0.02 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
画用紙。
赤い円・青い線・灰の弧の順に繰り返して、八つ並べる。
画面の横0.2、縦0.2から横0.8、縦0.2まで、黒のペンの線を1個引く。
「下」（横0〜1、縦2/3〜1）に、黄の直径0.02の点を5個散らす。
```

### 5.34. A pair of shapes alternating with an arc

Aim: Treat a circle and a line as one group, alternating it with an arc over five units.

English DDL:

```text
Paper.
Line up five, alternating a group of a red circle and a blue line with a gray arc.
Line up 7 black pencil points diameter 0.02 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Place one green thick gouache faint flat square at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
紙。
赤い円と青い線の組を、灰の弧と交互に5つ並べる。
「上」（横0〜1、縦0〜1/3）に、黒の鉛筆の直径0.02の点を7個並べる。
「下」（横0〜1、縦2/3〜1）に、緑の太いガッシュの薄い塗りの四角を1個置く。
```

### 5.35. Two alternating-color rows

Aim: Start each alternating sequence afresh in separate rows at the top and bottom.

English DDL:

```text
Paper.
Line up 5 empty circles diameter 0.12 at "top" (horizontal 0 to 1, vertical 0 to 1/3), alternating red and gray.
Line up 7 flat squares side length 0.12 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1), alternating blue and yellow.
Draw one black thin pen line from horizontal 0.2, vertical 0.5 to horizontal 0.8, vertical 0.5.
```

Japanese DDL (reference):

```text
紙。
「上」（横0〜1、縦0〜1/3）に、赤と灰を交互にして、直径0.12の空の円を5個並べる。
「下」（横0〜1、縦2/3〜1）に、青と黄を交互にして、一辺0.12の塗りの四角を7個並べる。
画面の横0.2、縦0.5から横0.8、縦0.5まで、黒の細いペンの線を1個引く。
```

### 5.36. Scatter a three-color cycle

Aim: Attach a finite color sequence to a scatter and keep a separate drawing a single color.

English DDL:

```text
Canvas.
Fill the background with black.
Scatter 30 points diameter 0.02 in the range horizontal 0.1 to 0.9, vertical 0.1 to 0.7, repeating red, orange, and yellow in order.
Place one white pen empty ellipse width 0.4, height 0.2 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
カンバス。
背景を黒で埋める。
画面の横0.1〜0.9、縦0.1〜0.7の範囲に、赤・橙・黄の順に繰り返して、直径0.02の点を30個散らす。
「下」（横0〜1、縦2/3〜1）に、白のペンの空の幅0.4、高さ0.2の楕円を1個置く。
```

### 5.37. A two-color grid and a foreground

Aim: Draw a tiled field of squares first, then add a circle and a line with later sentences.

English DDL:

```text
Paper.
Tile 49 flat squares side length 0.142857 in the range horizontal 0 to 1, vertical 0 to 1, alternating white and blue.
Place one red thick gouache empty circle diameter 0.36 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
Draw one black pen line from horizontal 0.25, vertical 0.9 to horizontal 0.75, vertical 0.9.
```

Japanese DDL (reference):

```text
紙。
画面の横0〜1、縦0〜1の範囲に、白と青を交互にして、一辺0.142857の塗りの四角を49個敷き詰める。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、赤の太いガッシュの空の直径0.36の円を1個置く。
画面の横0.25、縦0.9から横0.75、縦0.9まで、黒のペンの線を1個引く。
```

### 5.38. Fill the inside of a circle with points

Aim: Specify the target circle and the number of points inside it in one sentence.

English DDL:

```text
Paper.
Fill a circle diameter 0.5 at horizontal 0.5, vertical 0.5 with 3 red points.
Draw one blue pen line from horizontal 0.25, vertical 0.1 to horizontal 0.75, vertical 0.1.
Line up 3 black empty triangles at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
紙。
画面の横0.5、縦0.5の位置に、直径0.5の円を三つの赤い点で埋める。
画面の横0.25、縦0.1から横0.75、縦0.1まで、青のペンの線を1個引く。
「下」（横0〜1、縦2/3〜1）に、黒の空の三角を3個並べる。
```

### 5.39. Fill a numeric range

Aim: Use the lower strip itself as the region to fill, separate from a scatter in the upper strip.

English DDL:

```text
Drawing paper.
Fill the background with white.
Fill red circles diameter 0.12 in the range horizontal 0 to 1, vertical 2/3 to 1.
Scatter 12 blue points diameter 0.02 in the range horizontal 0 to 1, vertical 0 to 1/3.
Draw one black pen line from horizontal 0.2, vertical 0.5 to horizontal 0.8, vertical 0.5.
```

Japanese DDL (reference):

```text
画用紙。
背景を白で埋める。
画面の横0〜1、縦2/3〜1の範囲に、直径0.12の赤い円を埋める。
画面の横0〜1、縦0〜1/3の範囲に、青の直径0.02の点を12個散らす。
画面の横0.2、縦0.5から横0.8、縦0.5まで、黒のペンの線を1個引く。
```

### 5.40. Give a range a name of your own

Aim: Use the quoted words as a description and the numeric range inside the parentheses to determine placement.

English DDL:

```text
Washi.
Scatter 5 red empty circles diameter 0.12 at "left window" (horizontal 0.1 to 0.35, vertical 0.2 to 0.8).
Tile 6 blue flat squares side length 0.12 at "right window" (horizontal 0.65 to 0.9, vertical 0.2 to 0.8).
Draw one black line from horizontal 0.5, vertical 0.35 to horizontal 0.5, vertical 0.65.
```

Japanese DDL (reference):

```text
和紙。
「左の小窓」（横0.1〜0.35、縦0.2〜0.8）に、赤の直径0.12の空の円を5個散らす。
「右の小窓」（横0.65〜0.9、縦0.2〜0.8）に、青の一辺0.12の塗りの四角を6個敷き詰める。
画面の横0.5、縦0.35から横0.5、縦0.65まで、黒の線を1個引く。
```

**Line up marks along a path**

```text
Line up 8 black points on "around the pond" (from horizontal 0.3, vertical 0.3 to horizontal 0.7, vertical 0.3 to horizontal 0.7, vertical 0.7 to horizontal 0.3, vertical 0.7 to horizontal 0.3, vertical 0.3).
```

The rules for a path are in “Paths of three or more points” in [3.9](#39-two-points-row-ends-and-line-ends). On square paper this example puts a dot at each corner and halfway along each side.

### 5.41. Write angles in numbers

Aim: Give a square, ellipse, and arc separate numeric rotations.

English DDL:

```text
Paper.
Place one red empty square side length 0.15 rotated 30 degrees at horizontal 0.25, vertical 0.3.
Place one blue flat ellipse width 0.25, height 0.1 rotated 75 degrees at horizontal 0.7, vertical 0.3.
Draw one black arc chord 0.3, sagitta 0.1 rotated 315 degrees at horizontal 0.5, vertical 0.7.
```

Japanese DDL (reference):

```text
紙。
画面の横0.25、縦0.3の位置に、一辺0.15の回転30度の赤の空の四角を1個置く。
画面の横0.7、縦0.3の位置に、幅0.25、高さ0.1の回転75度の青の塗りの楕円を1個置く。
画面の横0.5、縦0.7の位置に、弦長0.3、矢高0.1の回転315度の黒の弧を1個引く。
```

### 5.42. Row direction and mark angle

Aim: Specify the direction between a row's endpoints separately from each ellipse's rotation.

English DDL:

```text
Paper.
Line up 4 black ellipses width 0.12, height 0.06 rotated 337.5 degrees from horizontal 0.2, vertical 0.3 to horizontal 0.8, vertical 0.3.
Line up 5 blue empty circles radius 0.03 from horizontal 0.8, vertical 0.8 to horizontal 0.2, vertical 0.5.
Scatter 3 red points diameter 0.02 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
```

Japanese DDL (reference):

```text
紙。
画面の横0.2、縦0.3から横0.8、縦0.3まで、回転337.5度の黒の幅0.12、高さ0.06の楕円を4個並べる。
画面の横0.8、縦0.8から横0.2、縦0.5まで、半径0.03の青の空の円を5個並べる。
「上」（横0〜1、縦0〜1/3）に、赤の直径0.02の点を3個散らす。
```

### 5.43. Hexagons in a field and a row

Aim: State a polygon's sides in its shape name, combining tiling with a row between two endpoints.

English DDL:

```text
Paper.
Tile 9 black empty hexagon radius 0.06 in the range horizontal 0.1 to 0.9, vertical 0.3 to 0.9.
Line up 7 red flat hexagon radius 0.04 from horizontal 0.1, vertical 0.15 to horizontal 0.9, vertical 0.15.
Place one blue gouache empty circle diameter 0.12 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
```

Japanese DDL (reference):

```text
紙。
画面の横0.1〜0.9、縦0.3〜0.9の範囲に、半径0.06の黒の空の六角形を9個敷き詰める。
画面の横0.1、縦0.15から横0.9、縦0.15まで、半径0.04の赤の塗りの六角形を7個並べる。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、青のガッシュの直径0.12の空の円を1個置く。
```

### 5.44. Small, middle, and large

Aim: Set three sizes in numbers: a row of small circles, a middle-sized square, and a large ellipse.

English DDL:

```text
Drawing paper.
Line up 7 red flat circles diameter 0.09 at "top" (horizontal 0 to 1, vertical 0 to 1/3).
Place one blue empty square side length 0.24 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
Place one gray faint sweep ellipse width 0.7, height 0.3 at "bottom" (horizontal 0 to 1, vertical 2/3 to 1).
```

Japanese DDL (reference):

```text
画用紙。
「上」（横0〜1、縦0〜1/3）に、赤の塗りの直径0.09の円を7個並べる。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、青の空の一辺0.24の四角を1個置く。
「下」（横0〜1、縦2/3〜1）に、灰の薄い刷きの幅0.7、高さ0.3の楕円を1個置く。
```

### 5.45. Opposing horizontal fades

Aim: Give two rows opposite fades while keeping each row's endpoints in numbers.

English DDL:

```text
Paper.
Line up 9 red empty circles radius 0.03 from horizontal 0.1, vertical 0.3 to horizontal 0.9, vertical 0.3, fading from left to right.
Line up 9 blue empty circles radius 0.03 from horizontal 0.1, vertical 0.7 to horizontal 0.9, vertical 0.7, fading from right to left.
Draw one black pen line from horizontal 0.2, vertical 0.5 to horizontal 0.8, vertical 0.5.
```

Japanese DDL (reference):

```text
紙。
画面の横0.1、縦0.3から横0.9、縦0.3まで、左から右へ薄れさせて、半径0.03の赤の空の円を9個並べる。
画面の横0.1、縦0.7から横0.9、縦0.7まで、右から左へ薄れさせて、半径0.03の青の空の円を9個並べる。
画面の横0.2、縦0.5から横0.8、縦0.5まで、黒のペンの線を1個引く。
```

### 5.46. A vertical fade and a diagonal row

Aim: Fade a vertical row from top to bottom, and give a separate diagonal row only alternating colors.

English DDL:

```text
Washi.
Line up 9 red empty circles radius 0.025 from horizontal 0.3, vertical 0.1 to horizontal 0.3, vertical 0.9, fading from top to bottom.
Line up 7 squares side length 0.12 from horizontal 0.5, vertical 0.2 to horizontal 0.85, vertical 0.8, alternating blue and gray.
Draw one black pen line from horizontal 0.25, vertical 0.92 to horizontal 0.75, vertical 0.92.
```

Japanese DDL (reference):

```text
和紙。
画面の横0.3、縦0.1から横0.3、縦0.9まで、上から下へ薄れさせて、半径0.025の赤の空の円を9個並べる。
画面の横0.5、縦0.2から横0.85、縦0.8まで、青と灰を交互にして、一辺0.12の四角を7個並べる。
画面の横0.25、縦0.92から横0.75、縦0.92まで、黒のペンの線を1個引く。
```

### 5.47. Points fading outward from the center

Aim: Combine the outward fade supported by scatters with a repeating three-color cycle.

English DDL:

```text
Canvas.
Fill the background with black.
Scatter 30 points diameter 0.02 in the whole canvas (horizontal 0 to 1, vertical 0 to 1), repeating red, orange, and yellow in order, fading outward from the center.
Place one white thin pen empty circle diameter 0.12 at "center" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3).
```

Japanese DDL (reference):

```text
カンバス。
背景を黒で埋める。
画面全体（横0〜1、縦0〜1）に、赤・橙・黄の順に繰り返して、中心から外へ薄れさせて、直径0.02の点を30個散らす。
「中心」（横1/3〜2/3、縦1/3〜2/3）に、白の細いペンの空の直径0.12の円を1個置く。
```

### 5.48. Colors that repeat and colors that shift once

Aim: Compare repeating colors with a single shift through the same colors in equal-length rows.

English DDL:

```text
Paper.
Line up 9 empty circles radius 0.03 from horizontal 0.1, vertical 0.3 to horizontal 0.9, vertical 0.3, repeating yellow, orange, and red in order.
Line up 9 empty circles radius 0.03 from horizontal 0.1, vertical 0.7 to horizontal 0.9, vertical 0.7, shifting through yellow, orange, and red in order.
Draw one black pencil line from horizontal 0.2, vertical 0.5 to horizontal 0.8, vertical 0.5.
```

Japanese DDL (reference):

```text
紙。
画面の横0.1、縦0.3から横0.9、縦0.3まで、黄・橙・赤の順に繰り返して、半径0.03の空の円を9個並べる。
画面の横0.1、縦0.7から横0.9、縦0.7まで、黄・橙・赤の順に段々に移して、半径0.03の空の円を9個並べる。
画面の横0.2、縦0.5から横0.8、縦0.5まで、黒の鉛筆の線を1個引く。
```

### 5.49. A color shift and a rotated grid

Aim: Combine a tiled field whose colors shift once with a separate grid at a fixed angle.

English DDL:

```text
Paper.
Tile 6 squares side length 0.12 in the upper band (horizontal 0.1 to 0.9, vertical 0.1 to 0.4), shifting through yellow, orange, and red in order.
Tile 9 blue empty squares side length 0.12 rotated 45 degrees in the lower band (horizontal 0.1 to 0.9, vertical 0.6 to 0.9).
Draw one black gouache line from horizontal 0.25, vertical 0.5 to horizontal 0.75, vertical 0.5.
```

Japanese DDL (reference):

```text
紙。
上の帯（横0.1〜0.9、縦0.1〜0.4）に、黄・橙・赤の順に段々に移して、一辺0.12の四角を6個敷き詰める。
下の帯（横0.1〜0.9、縦0.6〜0.9）に、回転45度の青の空の一辺0.12の四角を9個敷き詰める。
画面の横0.25、縦0.5から横0.75、縦0.5まで、黒のガッシュの線を1個引く。
```

### 5.50. Layer a ground, textures, a row, and a path

Aim: Combine a face in a numeric range, brushmarks, an alternating-color row, and a free line between explicit endpoints.

English DDL:

```text
Washi.
Fill the background with white.
Place one gray thick gouache faint sweep square width 0.7, height 0.3 in the range horizontal 0 to 1, vertical 2/3 to 1.
Place one red thick gouache underpainted fine-grained brushmarks cloudform width 0.35, height 0.2 at horizontal 0.5, vertical 0.35.
Line up 9 empty circles radius 0.025 from horizontal 0.1, vertical 0.7 to horizontal 0.9, vertical 0.7, alternating blue and yellow.
Draw one black gouache free line from horizontal 0.15, vertical 0.15 to horizontal 0.85, vertical 0.55.
```

Japanese DDL (reference):

```text
和紙。
背景を白で埋める。
画面の横0〜1、縦2/3〜1の範囲に、灰の太いガッシュの薄い刷きの幅0.7、高さ0.3の四角を1個置く。
画面の横0.5、縦0.35の位置に、幅0.35、高さ0.2の赤の太いガッシュの下塗りの細かい刷毛目の雲形を1個置く。
画面の横0.1、縦0.7から横0.9、縦0.7まで、青と黄を交互にして、半径0.025の空の円を9個並べる。
画面の横0.15、縦0.15から横0.85、縦0.55まで、黒のガッシュの自由線を1個引く。
```
