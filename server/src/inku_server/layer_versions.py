"""Independent versions for deterministic DDL layers and the DDL language."""

# 21 (2026-08-26): one positive whole `面:` / `Surface:` clause reaches the one
# closed shape left after structural dedupe. Stage 2 sometimes left an English
# `Surface: flat.` as `none`, and sometimes expressed Japanese 塗り twice --
# once as `surface.texture=solid` and once as `filled=true` on an otherwise
# identical duplicate. Coerce now recognizes those two fill spellings as the
# same structural instruction, then delivers the stated surface only when both
# sides are unambiguous: exactly one positive clause and exactly one closed
# shape. It reads the live saijiki mapping, preserves every non-texture surface
# field, and runs on both coerce exits immediately before the existing fill
# fold. Four cases join part B: the English miss, the Japanese duplicate, and
# one ambiguity and one empty-surface control. A branch name enters every B
# report, so all 34 B digests move; the 30 carried Scores stay byte-identical.
# 20 (2026-08-16): two of the nine surface words are about the mark, not about
# an interior. `_with_surface_on_a_closed_shape` has moved every surface off a
# line or an arc since engine 15, which was right for the seven words that
# describe what fills a shape and wrong for the two that describe how the mark
# itself runs: 粒 is the tool skipping on the sheet and にじみ is the ink
# spreading into it, and a line has no interior to put either one in. Both stay
# where the sentence put them now, and render engine 37 raises the sheet's own
# two quantities for that one instruction. `MARK_SURFACE_WORDS` lives beside
# `CLOSED_SHAPES` in `schema.py` for the reason written there -- two layers
# decide by it and a copy would freeze the day it was made. **One case moves**:
# `B-surface-with-nowhere-to-move`, the only input in this corpus holding a
# mark word on an open shape, whose 粒 used to be dropped for having no shape to
# go back to and is now kept. No branch is added, so the other twenty-nine
# `branch_report`s are byte-identical -- the opposite of engines 11, 15 and 18,
# which listed every coerce case because a new branch name enters every report.
# The seven interior words are untouched: `wash` on a line still moves back or
# is dropped, which is what the second half of T-11 measures.
# 19 (2026-08-14): the ground is a support you can name. The field held six
# values and only three of them ever arrived: Stage 1 rewrote 和紙 as 紙 on its
# very first ground line, `charcoal_ground` appeared in neither prompt nor
# example, and production carried 0 works on washi out of 3,086 and 0 on a
# charcoal ground while `paper` carried 127. Two supports join the enum (canvas
# and drawing paper -- the two most basic ones, author's ruling), the saijiki
# gains an eleventh category 「じ」 holding the seven supports that draw
# something, and Stage 1 and Stage 2 both gain a fixed phrase and an example per
# support in Japanese and English. `plain` is deliberately not a word: asking
# for no ground is not asking for a ground. **This corpus does not move.** The
# layer frozen here holds no prompt -- it is the expander, coerce, and the
# plugin closure -- and the new category carries `marker_class=None`, so the
# closure never quotes it. The empty `changed_from_previous` is the whole
# explanation of what this version did, the same way engine 3 and engine 5 said
# it: what moved is what the model is offered, and the frozen record of that
# lives in the Android prompt fixtures keyed by this number.
# 18 (2026-08-14): a fill is a surface word like the other eight. SPEC §3.1 calls
# the interior of a closed shape by nine quality words, and eight of them landed
# in `surface.texture` while 塗り alone landed in the boolean `filled`. Measured
# 2026-08-13 against a live model, that one road did not carry: `Surface: flat.`
# reached `filled` 0 times out of 14 in English and 2 out of 4 in Japanese --
# both of those riding a duplicated second clause -- while `Surface: hatch.`
# reached `texture` 4 out of 4 and the three texture words together 12 out of 14.
# It was not the language, the word count, or sentence-versus-field: `Fill it
# solid.` shortened to `Fill it.` still reached 0 of 3, and the field form
# `Surface: fill.` 0 of 4. The destination field was the only thing that moved.
# So `SurfaceTexture` gains `solid`, 塗り and 空 gain the `score_value` every
# other quality word already had, and Stage 2's four mapping lines send a fill to
# `texture` instead of to the boolean. `filled` stays: its declaration position
# is frozen (removing it moves twelve fields up and the tool schema's order
# decides what optional fields the model carries, I-038), 2,972 saved works hold
# it, and coerce writes it itself in four places for reasons that are not a
# sentence about a surface. A branch on both exits derives each from the other,
# so one interior state is said one way whichever way it arrived. The drawing
# does not move: `solid` is folded out of the performance seed, so an instruction
# that gains a `surface` here keeps the exact key it had with `filled` alone --
# without that, adding the surface would have re-rolled the stroke seed of every
# filled closed shape in production. Three of the thirty coerce cases move their
# Score (five instructions, all `filled=true` with no surface of their own); the
# other twenty-seven are listed only because the branch report gained a key, the
# same way engine 11's twenty-one were.
# 17 (2026-08-13): a pair leaves the expansion layer as one unit, not as six
# marks. `Arrangement.group_size` says how many consecutive instructions one
# repeated unit spans, and the document plugin now hands the API one prototype
# pair plus `count=N / group_size=2` where it used to hand over every resolved
# pair in full. The public expansion is untouched -- `instructions` still holds
# all six, and the DDL text is byte-identical -- so the change lives entirely in
# the form the render route consumes, which is why `score_instructions` joins
# the frozen part C: a record holding only the public expansion would freeze a
# version whose change it never reaches, the mistake ddl-engine 15 wrote down
# rather than repeat. The ceiling learned the same arithmetic: the whole-work
# budget counts `count * group_size`, and the instruction ceiling stops at a
# span boundary instead of cutting a unit in half. Where no span fits at all it
# dissolves the span rather than the marks -- an earlier reading emptied the
# instruction list, and a work with nothing in it is not a smaller work. The
# limits are settings, so what the ceiling drops at the merge point is recorded
# in the notes the response already carries. `group_size=1` is excluded from
# serialization, so every Score written before this reads and draws exactly as
# it did.
# 16 (2026-08-13): a mark the description called small is small whoever wrote it.
# Stage 2 writes a circle and leaves the radius empty often enough to matter --
# 115 of 2,972 production works carry a mark at coerce's default size -- and
# `_coerce_instruction` then fills it from `PRIMITIVE_SPECS` with 0.15, a number
# that reads not one character of the description. When coerce writes the mark
# itself it does read the clause and answers 0.038, so the same description
# produced marks four times apart depending on which layer wrote them.
# `_with_stated_size` runs on the instruction the model handed over, before the
# defaults erase the difference between a size omitted and a size stated, and
# fills an empty radius or ellipse size from the one clause that names that
# primitive with a size word in it. It borrows both the values and the two
# readers from `_fallback_instruction_from_clause` rather than writing a second
# table, which is the whole claim: the answer cannot drift apart again without
# both paths drifting together. It fills nothing where two clauses fit (the
# description does not say which one the mark answers) and overrules nothing the
# model stated. Both former coerce exits ran it: being
# faithful to a size the description stated is not a matter of style, for the
# same reason the two grid branches already run there. Four cases are new and
# they are the whole of `changed_from_previous` -- no branch name was added to
# the report, so the 26 carried-over cases are byte-identical, unlike engines 11
# and 15.
# 15 (2026-08-12): a shape can say how its surface is. The saijiki gains おもて /
# surfaces -- eleven state nouns for how the inside of a closed shape is, beside
# つらなり, which says the same about a line. The vocabulary grew, so the version
# rises, exactly as it did for yellow, orange, and purple at 3 and 4. The reason
# for the category is that the lower layers had the mechanism and the upper layer
# had no word: a fill was asked for in words in 1.3% of the works holding a
# closed shape, 96.7% of the works that came out filled had never been asked to
# be, and five descriptions that stated a fill outright reached `filled` zero
# times out of five -- because Stage 1 could write 埋める while Stage 2 read 塗る,
# an intersection that was empty in Japanese. The word is the noun 塗り and not
# the verb 塗る (author's ruling, 2026-08-12): principle 5 and the pruning of 描く
# in v1.92 both say a saijiki word names a state, not a hand's action.
# The transform this version moves is one branch, because the vocabulary and the
# two prompt tables are read by an LLM and the frozen corpus calls none. A
# surface attached to a primitive with no interior is moved to the nearest closed
# shape before it, and dropped where there is none or where that shape already
# carries one. Measured on production, 53.4% of every surface written sat on a
# `line` (739) or an `arc` (59) -- `wash` 453, `grain` 251, `bleed` 83,
# `paper_grain` 9, `hatch` 2 -- and the renderer draws none of them: both
# `_has_surface_texture` and the surface group require a closed shape. Stage 2
# attaches a 「面: ...」 sentence to whatever instruction precedes it, and where a
# line came between the sentence and its shape the request was lost whole. The
# repair corrects the attachment and never guesses an interior into being.
# Three cases join the coerce corpus. Not one of the 42 inputs frozen at
# ddl-engine 14 carried a 「面:」 clause -- the two files that hold one are plugin
# output -- so refreezing without them would have recorded a version whose change
# the corpus never traversed, and left T-11 green for having looked at nothing.
# 14 (2026-08-12): every count reader follows the same rules. The language of the
# description decides whether CJK beside an Arabic numeral excludes that numeral;
# a reference phrase that states no count may widen the search to its sentence,
# while a count already stated in the phrase wins; and a bare Arabic numeral in a
# Japanese reference phrase is now a count. The separate English scan and noun
# table were removed, and axis words and member indices are excluded because they
# say which one, not how many. Android adopted the same server semantics. The DDL
# reference corpus grew to 42 cases: two new cases cover widening beyond the phrase
# and a bare numeral inside it, while the English numeral beside CJK case changed
# from one unit to twelve.
# 13 (2026-08-11): a plugin hands over one whole unit, and the count stated in
# the phrase that names it says how many of those units to place. The document
# plugin layer placed the unit once and read nothing, so `Nature.青葉を三つ置く。`
# came back as one leaf group -- the body could ask for a macro, but not for
# three of it. The count is read by one reader now: the twelve definitions coerce
# used moved to `counts.py`, and the expansion layer reads the same words rather
# than a second table of its own. The count belongs to the phrase, not the
# sentence: five of seven production works stating a count beside a reference
# carry another number in the same sentence, and reading by sentence left them
# all at one unit. A count the work has no room for is declined whole rather than
# trimmed -- `N x unit` over the ceiling leaves the single unit standing and
# writes a line into `plugin_warnings` -- because a trimmed number is neither
# what the body asked for nor a number anybody chose. The English side of the
# reader also stops requiring a noun from a 32-word table and reads Arabic
# numerals, which is why `Draw 12 circles.` was invisible to it; numerals inside
# another number (decimals, fractions, ratios, percentages) are not counts, and a
# numeral with CJK beside it stays with the Japanese path. The Japanese path is
# untouched: a bare numeral with no counter is still not read, and whether it
# should be is undecided. Measured on the seven works: three now expand to the
# stated number, where none did. Part C of the DDL reference corpus is new --
# this layer carried a version number from the start and never a frozen output.
# 12 (2026-08-10): the stated number holds past what the eye can count. Engine 11
# stopped the repair at eleven, on the reading that a larger number is density
# rather than a promise. Measured on 1,346 production works that is not what the
# band above it holds: of the counts stated in 12..239 that never reached the
# Score, lifting the band makes 203 of 341 true, and the works whose branch fires
# go from 30 to 198. Thirty circles drawn as two is not a matter of density; it
# is the description not being read. The band is no longer a number of its own --
# it is `literal_count_threshold - 1`, the literal side of the line SPEC already
# draws between drawing a number and showing a group, so the boundary cannot move
# in one place and stay in the other. Above that line nothing changed. What did
# change is that the branch now declines a number it cannot deliver whole: it
# runs after both density budgets and before the hard ceiling at the exit, and
# that ceiling trims, so a forced 233 in a work with room for five came out as
# 200 -- neither the stated number, nor Stage 2's, nor a representative count.
# Two synthetic cases join the coerce corpus, which had no stated count above
# eleven in it and would otherwise have frozen a record of a layer this change
# never traversed.
# 11 (2026-08-10): the number the description states in plain words is the number
# that gets drawn. One branch made a stated count true and it answered only to
# "だけ / のみ / only / just"; a plain 「三つ」 was protected from thinning and
# nothing more, so a count Stage 2 had already missed stayed missed -- measured
# on 1,346 production works, a fifth of the counts in the band a reader can
# count by eye never reached the Score, and in 88.8% of those the group was
# there with the wrong number on it. `with_stated_count_fidelity` pairs a clause
# with the single group carrying its (primitive, color, weight) -- read through
# the same DDL hints the instructions themselves went through, or the material
# word in a neighbouring clause makes a matching group look like a stranger --
# and failing that with the single group carrying its figure. A clause matching
# two groups or none is left alone: a number pushed onto a guess changes the
# count of a group the clause never named. It sits after both budgets and after
# the strict road, so a repaired count is not thinned again and 「だけ」 keeps the
# last word, and it stops at 11, because above the band a number is read as
# density and which of density and the total budget wins there is not ruled on.
# It signs a note of its own so a stored Score still says which branch honoured
# the count. `_primitive_from_clause` also gained the 雲形 / cloudform branch it
# never had -- the one shape word no other test caught, which fell through to
# the `line` default and would have handed a cloud's count to a line.
# 10 (2026-08-10): a description that names one color is drawn in one color. The
# cycle hands `cycle[i % len(cycle)]` to each member, so a two-color cycle gave
# the named color half the group and an unnamed color the other half. Engine 8
# removed the order coerce was writing into the cycle; the cycle itself carrying
# a color the description never named survived that, and is what this removes.
# The rule reads the DDL with its background clauses dropped, fires only when
# exactly one color is named and no "colorful" phrase is present, and only on a
# cycle that carries the named color alongside another -- a cycle without it is
# a delivery failure, which is a different layer's work. The cycle is reduced to
# the one named color rather than emptied: `_apply_color_cycle` rebuilds
# `color_hint` and returns early on an empty cycle, so emptying it also skips
# that rebuild, and a stored Score whose `color_hint` still carries an old
# machine note ("black restored in color_cycle...") then hands the renderer a
# color the description never named -- measured, 58 of 100 cycled instructions
# in the [I-173] sample carry such a note. Both former coerce exits ran the
# branch because it was not treated as style repair.
# 9 (2026-08-09): coerce becomes a fixed point for a color it delivers. The
# promotion to a primary stroke ran before the repair that puts a color in a
# cycle, and it can only promote what a cycle already carries -- so a color the
# DDL asked for and this layer delivered could not be promoted until a second
# pass over the same DDL. Running the same input through coerce twice gave two
# different scores. The two now run repair-then-promote. Engine 8 made this
# visible rather than causing it: at engine 7 the six-word table dropped yellow
# before it could reach either stage, so only the older colors could show it.
# 8 (2026-08-09): the color cycle stops inventing an order. The cycle hands one
# color to each member in turn, so it has no head and no ranking, yet coerce was
# writing two kinds of order into it. It inserted the instruction's own color
# without looking, so a color already in the cycle took twice the members -- a
# weighting nobody asked for whose size depended on how long the cycle happened
# to be. And `_color_repair_order` ran the requested colors through a six-word
# table that predates yellow, orange, and purple, so a work naming an old color
# and a new one lost the new one entirely. The table is now a known order for
# determinism rather than a ranking, and colors it does not name follow it
# instead of falling out.
# 7 (2026-08-05): the staffage level was folded away. Stage 1.5 no longer appends
# candidate sentences of its own and coerce no longer runs the six branches that
# invented an instruction -- a visual event, a composition anchor, context energy,
# a motion floor, a surface tension mark, a focal-event reaction. Both layers now
# behave the way `tenkei=none` behaved, which is what 62% of the previous corpus
# moved to. The six cases that existed only to separate the three levels became
# copies of one another and were replaced.
# 6 (2026-08-04): coerce receives the DDL alone. The description used to be
# concatenated in front of it, so `_source_context` read the first line to get the
# description back and `_looks_like_generated_background_plan` judged that line's
# provenance. With no description left to judge, the guard only misfired on the
# ordinary shape of a DDL and was removed, and the context is now read whole.
# Three cases freeze the production input shape the corpus never carried.
# 5 (2026-08-03): `thinness` moved to sit immediately before `surface`, giving the
# last declaration slot back to `surface`. The deterministic layers behave exactly
# as before -- this is the declaration-order condition, the one the frozen corpora
# cannot catch, so ddl-engine-5 is byte-identical to ddl-engine-4 by design.
# 23: oil paint is a separate touch. Japanese and English DDL material markers
# lower deterministically to `weight=oil_paint`; thick brush remains independent.
# 24: surface_intensity is inserted before surface in Instruction declaration
# order. This is independent of activating the typed compiler.
# 25: typed Macro rotation groups reach Score 0.4 and symbolic placement plans.
# 26: typed Macro scale/translate reach Score 0.5 and symbolic plans; material scale stays fixed.
# 27: explicit non-drawing Anchors reach Score 0.6 and enclosing transforms.
# 28: recoverable failures keep drawable units; invalid relations alone are omitted.
# 29: NotTouching and Between share direct, Macro, and symbolic-plan delivery.
# 30: Coordinated groups preserve overlap or source-order row layout and one placement.
# 31: Coordinated actions preserve per-member counts or one shared default total.
# 32: Explicit group counts are preserved; omitted counts fill to eight with a minimum of one.
# 33: Coordinated placement preserves each Macro body as one source member.
# 34: Repeated Direct and Macro plans preserve checked relation targets and position
# authority; Anchor-only transformed Macro members retain valid contained ranges.
# 35: Typed documents retain source-owned background, deliver draw through the shared
# geometry/count/place resolver, preserve omitted position for central performance-time resolution,
# and resolve fill target/count/Macro footprint into symbolic plans.
# 36: Omitted placement is shared by tile and coordinated groups; resolved
# ground alone remains drawable in both Score and composition plans.
# 37: Resource-aware compilation materializes compact Score 0.10 placement,
# repetition, and fill recipes while preserving exact counts and atomic omission.
# 38: Bounded cyclic Macro expressions preserve ordered variable counts; explicit
# path connections reach Score 0.11 without changing ordinary adjacent relations.
# 39: Preserve an explicit solid fill on an Arc for the closed contour formed
# by a successfully performed Touching pair.
# 40: Shared endpoint selection and independent ink spread accompany the
# consolidated vocabulary. Existing stored Scores retain their prior meaning.
# 41: Ordinary color sequences preserve ordered duplicates and total placement
# counts through the shared compact Score color cycle.
# 42: Partway connections keep an interior path selector until performance.
# 43: Ordinary noun groups and finite non-color sequences preserve total counts.
# 44: Whole-body mirror relations preserve explicit follower facts.
# 45: Bundled Nature uses consolidated semantics; saved Macro IDs keep their locks.
# 46: An explicit named surface texture on a closed shape is the area's own
# performance and no longer carries a hidden flat base fill.
# 47: A Japanese modifier before a count phrase reaches the same head as one
# after it, so `大きな四つの円` and `細い三本の線` keep their count and action.
# 48: Bundled Nature.leaves 1.1.0 follows each word's image: curled withered
# leaves instead of cloudforms, upward young leaves, iris-sword undergrowth,
# leaves growing along the summer branch, a maple palm, a scattered drift of
# fallen leaves gathering low, and tall withered grass. Saved 1.0 locks keep
# their meaning.
# 49: A description that both alternates members and mirrors a shape compiles.
# Its mirror makes the Score 0.15.0, and 0.15.0 now keeps the cycle members that
# 0.14.0 introduced instead of stopping the whole work.
# 50: `center` (中心 / 中央 / middle) is the canvas-center region an omitted
# position uses. Stage 1.5 no longer moves it to one of six off-center focus
# regions, and an explicit variation has no axis to move.
# 51: A position word names a range built from three equal bands per axis, and
# `center` is the middle cell. One placed mark anchors in its range shrunk to
# two thirds; a line-up, scatter, or tile keeps its marks inside the range, and
# with the position omitted it uses the whole canvas.
# 52: A position range written in numbers draws by the same rules as a named
# range. A fill target, a Macro caller, or a group member with such a range is
# reported as unsupported instead of drawn.
# 53: Dense and faint reach strokes and textured surfaces, not only flat fills,
# and a sweep is drawn as the wash band without the wash's own paleness (Score
# 0.17.0). The compiler reads Saijiki v2 and refuses a saved v1 document until
# its host migrates it.
# 54: A Macro integer parameter declared with `receives: count` takes the count
# written on its word (`Nature.若葉を10枚`) instead of repeating the word, and
# an omitted count is the definition's choice. Bundled Nature.leaves 2.1.0
# lets every word but AutumnLeaves take its leaf or blade count. Saved locks
# keep their definitions.
# 55: A count outside a word's range is a reported omission, not a hole, so
# LLM completion is never asked to repair it and the rest of the work draws.
# 56: A fill range written in numbers is drawn as the position word with the
# same numbers instead of omitted. Its Score records the range's origin as
# `numeric_range` (Score 0.18.0).
# 57: A count written on a word that receives none no longer stacks every copy
# in one place. The copies become one member of a placement group: `cells`
# for no action, placing, scattering or drawing (Score 0.19.0), the line-up
# or tile layout for those actions.
# 58: Four joint relations (resting on, inside, overlapping, crossing the
# previous shape) are placed from the performed bounds by translation only, and
# a connection may start from the nearest point of a closed shape's outline
# (Score 0.20.0). A joint the shapes cannot satisfy omits only the relation.
# 59: 自由線 / free line becomes the free_line primitive (Score 0.21.0 for
# works that draw one): a line's ends, length 11/20 of the short side by
# default, whose path the performance builds. It takes only the connection
# and the touch, on either side; any other relation is omitted with its reason.
# 60: The work planner may choose 自由線 / free line, only when the description
# names one or draws a line without a set shape. The composition writes a free
# line's direction from how its reading moves it (rising, falling, horizontal
# for flowing) when the plan gave none, joins it only by the connection, and
# weighs it as a line.
# 61: On a support that covers the background (the mezzotint plate, the
# charcoal ground), a color the DDL omits is the farther of black and white
# from what the support shows there (its body over the background), not from
# the background it hides. A plan whose marks are lost in such a support (OKLab
# colour difference under 0.08) goes back to the reader once, whose ground
# choices then leave out the covering supports and whose background choices
# leave out the marks' colours, as on a background.
# 62: A source-unit sequence after a continuation sentence ("線は波打つ。")
# names the members it names without that sentence. Its members kept their
# numbers from before the continuation joined the instruction it continues,
# so they named the next instruction, or none when the sequence closed the
# description and the compiler stopped (I-722).
# 63: A line-up of two or more marks over a range runs on the chord that the
# line through the range's center, in the row's direction, cuts across the
# canvas, in equal cells. A horizontal or vertical row is centered on the
# canvas along itself, and a diagonal row's step is its chord over the count.
# A row as long as the canvas around an off-center range had put marks off the
# canvas (58 rows in 49 of the 500 works since 2026-10-02 in the 5173 export).
# 64: A Japanese prenominal modifier before a numeric size reaches the same
# head as one after it. The size word and its number stay inside the noun
# phrase, as a count does since 47; a size word may directly follow a
# recognized word; and a scale word looks past a size to its head. So
# `赤い太筆の長さ0.6の線` keeps 赤い and 太筆, and `赤い長さ0.6の線` and
# `大きな長さ0.6の線` are read instead of left as an unresolved clause. No
# saved work changes (the 4,712 works of the 2026-10-14 5173 export).
# 65: Two points written in numbers (`横0.118、縦0.5から横0.882、縦0.5まで`,
# `from horizontal 0.118, vertical 0.5 to horizontal 0.882, vertical 0.5`)
# set the ends of a row or of a line: a row of two marks or more puts its
# first and last mark on them in equal steps, and one line or free line runs
# from the first to the second. Such a sentence was an unresolved clause. No
# saved work changes (the 4,712 works of the 2026-10-14 5173 export).
# 66: An angle written in numbers (`回転30度`, `rotated 30 degrees`) turns
# every mark of its sentence by that many degrees, clockwise as the Score's
# rotation. Such a sentence was an unresolved clause, its whole number read
# as a count. No saved work changes (the 4,712 works of the 2026-10-14 5173
# export).
# 67: A fade written in words (`左から右へ薄れさせて`, `fading from left to
# right`, the other three directions, and `中心から外へ薄れさせて`, `fading
# outward from the center`) sets the Score's fade of a row, or of a row or a
# scatter outward, of two or more marks; a row fading from its other end is
# numbered from that end as a row stepping back, its marks in the same places.
# Colors in order may shift once through the marks (`黄・橙・赤の順に段々に移して`,
# `shifting through yellow, orange, and red in order`), each run of marks
# taking one color. Such sentences were unresolved clauses. No saved work
# changes (the 5,188 works of the 2026-10-17 5173 export).
# 68: A fineness word (細かい / fine-grained, 粗い / coarse-grained: the
# texture's scale 0.05 / 0.90; 密な / packed, 疎な / sparse: its density 0.85 /
# 0.05) and the underlayer word (下塗り / underpainted: filled) lay a named
# texture of a closed shape. On any other mark only the word is left out
# (`unsupported_surface_fineness`, `unsupported_surface_underlayer`), and two
# words of one class conflict. An amplitude word (細かく / narrowly, 大きく /
# broadly) without a sway word (揺れる / swaying, 波打つ / undulating) makes no
# sway and is left out (`fluctuation_amplitude_without_quality`); it was read
# as a sway of its own. No saved work's Score or state changes (the 5,188 works
# of the 2026-10-17 5173 export): the works that write these characters stop
# at their holes, and only the unread words of 315 of them change.
# 69: 刷毛目 / brushmarks lays a closed shape's face with the bands of 刷き laid
# one by one (the Score texture `brushmarks`; Score 0.22.0 for the works that
# use it). On a line, an open arc or a free line only the word is left out
# (`unsupported_surface_brushmarks`) and the mark is drawn as written; on a
# point it is left out as every surface word is.
# 70: The canvas ratio declaration (「画面比W:H。」 / `Aspect ratio W:H.`) goes
# into the Score as `canvas.declared_ratio`; it makes no instruction, takes no
# sentence number and is not seed material, so every other part of a declared
# DDL's Score is the undeclared DDL's. A host's `canvas_fit: "contain"` lays a
# DDL declaring another ratio than the paper's out in its declared ratio, to be
# fitted into the paper (`canvas.fit`). No undeclared DDL's Score changes (the
# 5,157 DDLs of the 2026-10-17 5173 export).
# 71: In English a period right after a whole number ends the sentence: a point
# is a decimal point only when a digit follows it, so two points or a range
# ending in a whole number (`… vertical 1.`) are read, where they fell to the
# default place with an unread clause. A sentence without a shape (a surface,
# tool or sway word written as a shape, or an action, place or direction that
# belongs to no shape) is named by a blocking diagnostic with its span and left
# out while the rest draws; with no hole to hold it, it stopped the whole
# document with an unnamed `missing_canonical_semantic_identity`. 14 saved works
# change, each from that stop to drawing its other sentences (the 5,157 DDLs of
# the 2026-10-17 5173 export).
# 72: A title line (DDL 27) is lexed as blank bytes of the same length, so it
# makes no instruction, takes no sentence number, adds no diagnostic and is no
# seed material, and the semantic document names each chunk's instructions. A
# title's words were read as drawing words: joined to the next sentence, or as
# a shape that took a sentence number and moved the seeds after it (32 of 284
# composed works changed when the prototype's titles were added); a titled DDL
# now lowers to its untitled Score. No saved DDL's compile changes (the 6,270
# DDLs of the 2026-10-27 5173 listing, none of whose lines is a title).
# 73: Read bracketed plugin names and omit unbound caller fields separately;
# saved-DDL comparison is measured during the owner's review.
# 74: Object plugin words resolve as invisible boxes carrying Score 0.23
# templates.
# Their templates are performed by render engine 94.
# 75: The five new touch words lower to the Score 0.24.0 weights gouache,
# watercolor, oil_pastel, painting_knife and etching; a Score that uses none
# of them keeps its edition. They are performed by render engine 95.
# 76: Color and tool phrases with Japanese で and English with or in bind to
# the shape when a clause contains exactly one shape.
# 77: Clamp a sagitta exceeding half its chord by at most 1/1,000,000 to
# that half; four of 7,017 works saved on 5173 regain an arc when redrawn
# (2026-11-04 census).
# 78: The compiler computes its sines, cosines and arcsines with the core's
# pure-Rust libm instead of the host's C library (I-733); 78 of 7,119 works
# saved on 5173 compile arc angles differing in their last bits (2026-11-07).
# 79 (2026-11-17): Saijiki v4 vocabulary and typed compiler semantics.
# 80 (2026-12-06): The three process words (削り跡 / scraped, 塗り残し /
# reserved, 重ね描き / restated) lower to the Score's `process` (Score 0.25.0);
# a Score that uses none keeps its edition, JSON and digest. 塗り残し goes on a
# closed shape only and needs no color; elsewhere only the word is left out
# (`unsupported_process`), and two words on one mark conflict
# (`conflicting_surface_processes`). They are performed by render engine 106.
# 81: Quoted placement and exact fractional angles.
# 82: Lower orientation phrases to numeric or omitted angles.
# 83: Compile absolute polyline rows without centroid translation.
# 84: Lower ranges on scene calls and exact nonterminating coordinates and dimensions.
# 85: Keep geometry beyond the canvas when the declared point is valid.
# 86: Saijiki v5. Preserve the vocabulary of locked Macro definitions.
# 87: A color or tool phrase before a quoted position (`円を赤で「中心」（…）に`) keeps its color.
# 88: Read the technical pen and omit incompatible appearances with diagnostics.
# 89: Name each sentence without a shape once, whatever is wrong in the others.
# Read `黄色い`, `点線を引く` as a dotted line, and a point or two points before a
# group of shapes.
# 90: Keep word and shape members separate from color cycles and bind the
# repetition count to the sequence, not to a scene word.
# 91: Omit rows with unreadable positions, fill near-square tile grids
# and stand long lines upright in horizontal rows.
# 92: Repeat a counted group as one unit and reserve its count for the group.
# 93: Resolve tapered paths and rows aligned to the local tangent.
# 94 keeps a single mark and the background when a fade is inapplicable.
# 95 keeps surface words on a closed path without a specified width.
# 96 splits an ordered sequence at every group and refuses a count on one entry.
# 97 keeps the length of lines whose sentence states it (Score 0.31.0), reads
# the width of a ring, and keeps the widths of lines and rings in sets,
# alternations and listed sequences.
# 98 counts a row made by one sentence as one drawing instruction when the
# instruction limit is reached (Score 0.32.0).
DDL_ENGINE_VERSION = "98"
# 4 (2026-07-30): yellow, orange, and purple become abstract Score colors, and
# coerce recognizes the corresponding Japanese and English DDL markers.
# 3 (2026-07-30): 黄 / 橙 / 紫 joined the saijiki color words, so an author can write
# them and Stage 1 offers them. This follows the same rule version 2 followed for the
# thinness word: the language version rises when its vocabulary grows, not when its
# grammar changes. Works saved earlier keep the version they were written under.
# (Since 13, an added grammar raises it as well, as SPEC states: grammar or
# vocabulary added, changed, or retired.)
# 4 (2026-09-07): 点 / point joins the independent shape vocabulary. Japanese
# 点 remains the existing stipple surface when phrase ownership attaches it to
# another explicit shape; a standalone shape head owns the new point identity.
# 5 (2026-09-07): つながる / connected joins the relation vocabulary through
# only the fixed previous-shape phrases. Existing works retain their language version.
# 6 (2026-09-11): 油彩 / oil paint joins the touch vocabulary as its own wire key.
# 7 (2026-09-14): Start/end become place words; center, stipple, swaying,
# and independent bleeding replace the duplicate public entries.
# 8 (2026-09-14): Alternating and in order join the new order category.
# 9 (2026-09-14): Partway joins place vocabulary for Line/Arc connections.
# 10 (2026-09-14): Noun groups and non-color sequences use ordinary count grammar.
# 11 (2026-09-14): Mirrored joins the relation vocabulary.
# 12 (2026-09-24): English amplitude large also accepts the adverb largely, so
# it no longer collides with relative size large in one phrase.
# 13 (2026-09-25): A Japanese modifier may stand before a count phrase
# (`大きな四つの円`, `細い三本の黒い線`) as well as after it.
# 14 (2026-09-25): A plugin may be invoked by an alias its definition
# declares, such as `Nature.若葉` beside the canonical `Nature.YoungLeaves`.
# 15 (2026-09-28): A position may be written as a range of canvas fractions,
# after the author's own words (`右下（横0.67〜1、縦0.67〜1）に`, `at the bottom
# right (horizontal 0.67 to 1, vertical 0.67 to 1)`) or alone. The words are
# kept and never read, and each language reads only its own form.
# 16 (2026-09-29): Saijiki v2 (`inku.saijiki.v2`). The handling category さばき
# holds 濃い / 薄い apart from the surface quality; 刷き / sweep replaces 薄墨 /
# pale ink wash; ゆるやかに / 小刻みに and the adverbs narrowly / broadly name
# the wave spacing and amplitude. The v1 aliases (点 for stipple, 震える, 滲む,
# 中央, trembling, blurring, middle) are not read. Saved documents and Macro
# definitions are rewritten once to the v2 words.
# 17 (2026-10-12): The English edges may also be written with a space (`left
# edge`, `right edge`, `top edge`, `bottom edge`) and are the same position
# words as `left-edge` and the others.
# 18 (2026-10-12): 載る / resting on, 中に / inside, 重なる / overlaps and
# 横切る / crossing join the relation vocabulary through the fixed
# previous-shape phrases (`前の形に載る`, `resting on the previous shape`, ...),
# and つながる / connected may follow a closed shape.
# 19 (2026-10-15): 自由線 / free line joins the shape vocabulary. Until the
# reader's rule for choosing it is written (I-715 stage B2), it is read in DDL
# but neither offered to Stage 1 nor listed in the saijiki.
# 20 (2026-10-19): A Japanese modifier may stand before a numeric size
# (`赤い太筆の長さ0.6の線`, `赤い半径0.1の円`, `赤い幅0.3、高さ0.2の四角`)
# as well as after it.
# 21 (2026-10-19): The two ends of a row or of a line may be written in
# numbers, `横A、縦Bから横C、縦Dまで` and `from horizontal A, vertical B to
# horizontal C, vertical D`.
# 22 (2026-10-20): The angle a mark turns may be written in numbers,
# `回転A度` and `rotated A degrees`.
# 23 (2026-10-20): A fade may be written in words, `左から右へ薄れさせて`
# (and from right to left, top to bottom, bottom to top, and `中心から外へ`)
# and `fading from left to right` (and the others, and `fading outward from
# the center`), and colors in order may shift once through the marks,
# `A・B・Cの順に段々に移して` and `shifting through A, B, and C in order`. Both
# are grammar, not Saijiki words.
# 24 (2026-10-22): The categories きめ / fineness (細かい / fine-grained, 粗い /
# coarse-grained, 密な / packed, 疎な / sparse) and したじ / underlayer (下塗り /
# underpainted) join the Saijiki, read in DDL, offered to Stage 1 as the plan
# fields `fineness` and `underlayer`, and listed in the saijiki.
# 25 (2026-10-22): 刷毛目 / brushmarks joins the surface category おもて, read in
# DDL on a closed shape, offered to Stage 1 as a plan `surface` value, and
# listed in the saijiki.
# 26 (2026-10-23): A DDL declares the ratio it was laid out in, 「画面比W:H。」 /
# `Aspect ratio W:H.` (the author retired the rule that a DDL carries no
# ratio). A host writes the paper's ratio into a new DDL. It is grammar, not a
# Saijiki word, and is not offered to a model; the saijiki lists it.
# 27 (2026-10-27): A title line, a whole line of one bracketed name (「灯台」,
# `"lighthouse"` or `“lighthouse”`), names the chunk of sentences up to the
# next title; an empty title ends a chunk and a name used again goes on with
# its chunk. It draws nothing. A composed read-and-draw run prints each thing's
# title when it commits. It is grammar, not a Saijiki word, and is not offered
# to a model.
# 28: Plugin names can be written in braces; qualified names remain readable
# while saved works migrate.
# 29 (2026-10-31): Saijiki v3 (`inku.saijiki.v3`). The touch category てざわり /
# touches is eleven words: 銀筆 silverpoint, 鉛筆 pencil, ペン pen, チョーク chalk,
# オイルパステル oil pastel, ガッシュ gouache, 水彩 watercolor, 油彩 oil paint,
# ペインティングナイフ painting knife, エッチング etching, コンピュータ computer.
# ロットリング, クレヨン, 細筆, 太筆, ビュラン and ドライポイント are no longer read;
# saved documents and Macro definitions move once (SPEC §3.3).
# 30 (2026-11-01): Color and tool phrases may use Japanese で or English with
# and in, binding to the shape when a clause contains exactly one shape.
# 31 (2026-11-17): Saijiki v4 vocabulary.
# 32 (2026-12-06): The category こうてい / stages (削り跡 / scraped, 塗り残し /
# reserved, 重ね描き / restated) joins the Saijiki, read in DDL and listed in the
# saijiki. It is not offered to a model.
# 33: Quoted points, ranges, segments, empty positions and fractional angles.
# 34: Orientation phrases, including empty angles.
# 35: Quoted path phrases for standalone rows.
# 36: Shared bare measurements and language-specific aspect ratios.
# 37: Numeric positions clip at the paper edge. Angles are written in degrees.
# 38: Numeric dimensions and rotation, quoted positions and mirrored relations.
# 39: The width of a crescent determines its height.
# 40: A group accepts one leading range and a numeric size before each member.
# 41: Add technical pen to the Saijiki v5 vocabulary.
# 42: `黄色い` is a color word. `点線`, `破線` and `実線` name a line in a sentence
# without a shape word. A leading point or two points, as well as a
# range, places a group of shapes or shapes that alternate or repeat in order.
# 43: Accept additional numeric positions and ranges for lines and rows.
# 44: Read a count after 組 or before group of / groups of, and an
# English group repeated in order.
# 45: Width on lines, single strokes through paths, and path rotation.
# 46 allows the five fade phrases on a single mark.
# 47 allows flat or textured fills inside a closed path.
# 48: A width written for an empty circle, an empty ellipse or an arc is the
# width of its ring.
DDL_VERSION = "48"
