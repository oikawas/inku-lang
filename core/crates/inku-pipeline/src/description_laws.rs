//! What the tool does with the DDL of a composed read-and-draw work
//! (2026-10-26): it measures each thing against the laws its composition gave
//! it, fits a thing a little off by rewriting its sentences' numbers, names the
//! things far off for the writing request to be asked again, and builds a
//! card's thing as the laws stage builds it.
//!
//! The measure and the fit are the prototype's (read-draw-laws-20261026,
//! `tools/laws_core.py`): a thing's box is the union of its sentences' boxes,
//! read from the numbers the sentences write. Here the parser reads the
//! numbers, and each one is rewritten at its place in the sentence, so no
//! other character changes. A bundle of lines stacked across a proportion
//! law's line is placed by its center (the prototype placed each line on the
//! law's line).

use std::collections::BTreeMap;

use inku_ddl::work_plan::{WorkPlan, WorkPlanLayer, plan_layer, print_work_plan_with_numbers};
use inku_ddl::{
    ExactFraction, MacroDefinition, MacroExpansionLimits, MacroLock, NormalizedDdlDocument,
    ResolvedInstructionLanguage, SemanticExplicitGeometry, SemanticGeometryValue, SemanticHead,
    SemanticInstruction, SourceSpan, compile_typed_ddl,
};
use inku_score::Score;
use inku_score::math::DetFloat;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::core_boundary::ResolvedPaletteDto;
use crate::description_composition::{
    At, CARDS, CompositionAnswer, GOLDEN, MARGIN, Takes, at_target, composition_targets,
    law_things, number, proportion, spot, thing_span,
};
use crate::laws::{ComposedPlan, GuideSpan, LawsContext, apply_cards, count_of, layers};

/// A place within this of its target is right (short-edge units).
pub const OK_PLACE: f64 = 0.02;
/// A ratio of size within this of its target is right.
pub(crate) const OK_RATIO: f64 = 0.05;
/// A move beyond this is far: asked again, not fitted.
pub const FAR_MOVE: f64 = 0.15;
/// A change of size beyond this factor is far.
pub(crate) const FAR_SCALE: f64 = 1.5;
/// A moved center stays this far inside the edges (the laws stage's).
const EDGE: f64 = 0.06;

pub(crate) const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 64,
    max_depth: 16,
    max_evaluation_steps: 8_192,
    max_nodes_per_invocation: 128,
    max_total_nodes: 128,
};

/// One sentence of a composed work's DDL and the thing it draws (0 for a
/// ground, a background or a sentence of no thing).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThingSentence {
    pub thing: u64,
    pub text: String,
}

/// How a law and thing measured.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasureState {
    /// Within the limit.
    Ok,
    /// Over the limit, measured without fitting.
    Off,
    /// Too far to fit: the writing request is asked again.
    Far,
    /// Fitted by rewriting the thing's numbers.
    Fitted,
    /// Fitted as far as the canvas's edge.
    Clamped,
    /// Fitting would put a mark off the canvas: left as it was.
    OffCanvas,
    /// Fitting would take apart sentences that met, or lay a sentence over one
    /// it did not touch: left as it was.
    Held,
    /// Nothing to measure (no numeric place, too few parts, a grid of
    /// sentences).
    Unmeasurable,
    /// A law the drawer draws or the tool builds, not measured.
    NotMeasured,
}

/// One law and thing's measure: how far the thing was from its target (in
/// short-edge units for a place, as a fraction for a ratio of size) and what
/// was done.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LawMeasure {
    pub law: String,
    pub thing: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deviation: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    pub state: MeasureState,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// A thing the writing request is asked again about: a law it is far from, a
/// thing no sentence draws, or a card's thing not written in one sentence.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThingProblem {
    pub thing: u64,
    pub law: String,
    pub measured: String,
    pub target: String,
}

// --- a sentence's numbers ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaceKind {
    /// A point: horizontal, vertical.
    Point,
    /// A range as it is written: horizontal from, to, vertical from, to.
    Range,
    /// Two points: horizontal, vertical, then horizontal, vertical.
    Segment,
}

/// A sentence's numbers as the parser reads them, each with its place in the
/// sentence.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Numbers {
    stroke_width: Option<[f64; 2]>,
    follow_path: bool,
    placed_triangle: bool,
    phrase: bool,
    preserve_components: bool,
    pub(crate) kind: PlaceKind,
    pub(crate) values: Vec<f64>,
    pub(crate) spans: Vec<(usize, usize)>,
    /// Each size written, by name, with its place.
    pub(crate) sizes: BTreeMap<&'static str, (f64, (usize, usize))>,
    pub(crate) rotation: f64,
    /// Where the rotation's degrees are written, when the sentence writes one
    /// (a chunk move turns a mark by rewriting them).
    pub(crate) rotation_span: Option<(usize, usize)>,
    /// The sentence lines its marks up (one sentence's row).
    pub(crate) row: bool,
    pub(crate) count: u64,
}

fn span_of(span: &SourceSpan) -> (usize, usize) {
    (span.start_byte, span.end_byte)
}

#[allow(clippy::cast_precision_loss)]
pub(crate) fn fraction(value: ExactFraction) -> f64 {
    value.numerator() as f64 / value.denominator() as f64
}

/// The numbers of one sentence, or `None` when it has no numeric place (a
/// ground, a background, a place in words) or when a number is not found
/// where the parser says it is.
#[cfg(test)]
pub(crate) fn parse(line: &str, language: ResolvedInstructionLanguage) -> Option<Numbers> {
    parse_with_definitions(line, language, &[])
}

#[cfg(test)]
pub(crate) fn parse_with_definitions(
    line: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<Numbers> {
    parse_with_locks(
        line,
        language,
        definitions,
        locks_of(definitions).as_deref(),
    )
}

/// Read with the definitions' locks made once by the caller
/// ([`locks_of`]; `None` when one of them has no identity).
pub(crate) fn parse_with_locks(
    line: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    locks: Option<&[MacroLock]>,
) -> Option<Numbers> {
    let document = NormalizedDdlDocument::new(line, language, locks?.to_vec()).ok()?;
    let compilation = compile_typed_ddl(document, definitions, None, LIMITS);
    let semantic = compilation.semantic_document.as_ref()?;
    let [instruction] = semantic.ast.instructions.as_slice() else {
        return None;
    };
    // A scene range locates a whole body. It is not a measurable object box.
    if instruction.entity.numeric_range.is_some()
        && matches!(&instruction.entity.head, SemanticHead::MacroInvocation(head) if head.object_aspect.is_none())
    {
        return None;
    }
    let numbers = numbers_of(instruction, line, language)?;
    let written = |(start, end): (usize, usize), value: f64| {
        line.get(start..end)
            .and_then(|text| inku_ddl::numeric_range::measure(text, language).map(fraction))
            .is_some_and(|read| (read - value).abs() < 1e-9)
    };
    let found = numbers
        .spans
        .iter()
        .zip(&numbers.values)
        .all(|(span, value)| written(*span, *value))
        && numbers
            .sizes
            .values()
            .all(|(value, span)| written(*span, *value));
    found.then_some(numbers)
}

/// Whether a sentence draws free lines (step 3, 2026-11-13: a free line may be
/// drawn again when another thing of the work moves, as the measure found).
pub(crate) fn draws_free_line(
    line: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> bool {
    let Some(document) = locked_document(line, language, definitions) else {
        return false;
    };
    let compilation = compile_typed_ddl(document, definitions, None, LIMITS);
    compilation
        .semantic_document
        .as_ref()
        .is_some_and(|semantic| {
            semantic.ast.instructions.iter().any(|instruction| {
                matches!(&instruction.entity.head, SemanticHead::Primitive(term)
                if term.identity.category == "shape" && term.identity.id == "free_line")
            })
        })
}

pub(crate) fn locked_document(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<NormalizedDdlDocument> {
    NormalizedDdlDocument::new(source, language, locks_of(definitions)?).ok()
}

/// The locks of `definitions` in their order, or `None` when one of them has
/// no identity (then no sentence is read with them).
pub(crate) fn locks_of(definitions: &[MacroDefinition]) -> Option<Vec<MacroLock>> {
    let identities: Vec<_> = definitions.iter().map(MacroDefinition::identity).collect();
    locks_of_with_identities(definitions, &identities)
}

pub(crate) fn locks_of_with_identities(
    definitions: &[MacroDefinition],
    identities: &[Result<inku_ddl::MacroDefinitionIdentity, inku_ddl::MacroDefinitionValidation>],
) -> Option<Vec<MacroLock>> {
    if definitions.len() != identities.len() {
        return None;
    }
    definitions
        .iter()
        .zip(identities)
        .map(|(definition, identity)| {
            let identity = identity.as_ref().ok()?;
            MacroLock::new(
                identity.qualified_name(),
                identity.version(),
                format!("sha256:{}", identity.full_digest_hex()),
            )
            .and_then(|lock| lock.with_aliases(definition.alias_qualified_names()))
            .ok()
        })
        .collect::<Option<Vec<_>>>()
}

/// Whether a sentence is a single scene word (a plugin word with no object
/// aspect), read with the definitions' locks made once by the caller
/// ([`locks_of`]; `None` reads no sentence).
pub(crate) fn scene_word_with_locks(
    line: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    locks: Option<&[MacroLock]>,
) -> bool {
    let Some(document) =
        locks.and_then(|locks| NormalizedDdlDocument::new(line, language, locks.to_vec()).ok())
    else {
        return false;
    };
    let compilation = compile_typed_ddl(document, definitions, None, LIMITS);
    compilation.semantic_document.as_ref().is_some_and(|semantic| {
        matches!(semantic.ast.instructions.as_slice(), [instruction]
            if matches!(&instruction.entity.head, SemanticHead::MacroInvocation(head) if head.object_aspect.is_none()))
    })
}

fn numbers_of(
    instruction: &SemanticInstruction,
    line: &str,
    language: ResolvedInstructionLanguage,
) -> Option<Numbers> {
    let entity = &instruction.entity;
    let (kind, values, spans) = if let Some(segment) = &entity.numeric_segment {
        (
            PlaceKind::Segment,
            segment.ends[..2]
                .iter()
                .copied()
                .chain(segment.via.iter().flatten().copied())
                .chain(segment.ends[2..].iter().copied())
                .map(fraction)
                .collect(),
            segment.end_spans[..2]
                .iter()
                .chain(segment.via_spans.iter().flatten())
                .chain(segment.end_spans[2..].iter())
                .map(span_of)
                .collect(),
        )
    } else if let Some(range) = &entity.numeric_range {
        // The bounds in region order (left, top, right, bottom), as written.
        let bounds = range.bounds.map(fraction);
        let at = &range.bound_spans;
        (
            PlaceKind::Range,
            vec![bounds[0], bounds[2], bounds[1], bounds[3]],
            vec![
                span_of(&at[0]),
                span_of(&at[2]),
                span_of(&at[1]),
                span_of(&at[3]),
            ],
        )
    } else if let Some(position) = &entity.numeric_position {
        (
            PlaceKind::Point,
            vec![
                position.x.decimal.value.to_f64().ok()?,
                position.y.decimal.value.to_f64().ok()?,
            ],
            vec![
                span_of(&position.x.decimal.provenance.span),
                span_of(&position.y.decimal.provenance.span),
            ],
        )
    } else {
        return None;
    };
    let mut sizes = BTreeMap::new();
    let mut size = |name: &'static str, value: &SemanticGeometryValue| -> Option<()> {
        sizes.insert(
            name,
            (
                value.decimal.value.to_f64().ok()?,
                span_of(&value.decimal.provenance.span),
            ),
        );
        Some(())
    };
    for geometry in entity
        .explicit_geometry
        .iter()
        .chain(&entity.additional_explicit_geometries)
    {
        match geometry {
            SemanticExplicitGeometry::CrescentWidth(width) => size("width", width)?,
            SemanticExplicitGeometry::Radius(value) => size("radius", value)?,
            SemanticExplicitGeometry::Diameter(value) => size("diameter", value)?,
            SemanticExplicitGeometry::Length(value) => size("length", value)?,
            SemanticExplicitGeometry::Side(value) => size("side", value)?,
            SemanticExplicitGeometry::WidthHeight { width, height } => {
                size("width", width)?;
                size("height", height)?;
            }
            SemanticExplicitGeometry::ChordSagitta { chord, sagitta } => {
                size("chord", chord)?;
                size("sagitta", sagitta)?;
            }
        }
    }
    let rotation = entity
        .numeric_angle
        .as_ref()
        .map_or(0.0, |angle| fraction(angle.degrees));
    let rotation_span = entity
        .numeric_angle
        .as_ref()
        .map(|angle| span_of(&angle.degrees_span));
    let row = match language {
        ResolvedInstructionLanguage::Ja => {
            let text = line.trim_end();
            text.ends_with("並べる。") || text.ends_with("並べる")
        }
        ResolvedInstructionLanguage::En => {
            let text = line.trim_start().to_lowercase();
            text.starts_with("line up") || text.starts_with("line-up")
        }
    };
    let phrase = inku_ddl::numeric_range::placement_phrase::phrases(line, language)
        .next()
        .is_some();
    let preserve_components = phrase
        || spans.iter().copied().chain(rotation_span).any(|(a, b)| {
            line.get(a..b)
                .is_some_and(|t| t.contains('/') || !t.is_ascii())
        });
    Some(Numbers {
        stroke_width: entity.stroke_width.map(|w| w.map(fraction)),
        follow_path: entity.follow_path,
        placed_triangle: matches!(&entity.head, SemanticHead::Primitive(term)
            if term.identity.category == "shape" && term.identity.id == "triangle")
            && instruction
                .action
                .as_ref()
                .is_some_and(|a| a.identity.id == "place"),
        phrase,
        preserve_components,
        kind,
        values,
        spans,
        sizes,
        rotation,
        rotation_span,
        count: entity.quantity.as_ref().map_or(1, |q| q.value),
        row,
    })
}

/// The width and height of one mark in short-edge units, before turning;
/// `None` when the sentence writes no size.
fn mark_size(numbers: &Numbers) -> Option<(f64, f64)> {
    let get = |name: &str| numbers.sizes.get(name).map(|(value, _)| *value);
    // A ring's width adds to the box its size names (I-875); a line writes a
    // length or two points instead.
    let ring = match numbers.stroke_width {
        Some([width, _]) if get("length").is_none() => width,
        _ => 0.,
    };
    let grown = |(width, height): (f64, f64)| (width + ring, height + ring);
    centerline_size(numbers).map(grown)
}

fn centerline_size(numbers: &Numbers) -> Option<(f64, f64)> {
    let get = |name: &str| numbers.sizes.get(name).map(|(value, _)| *value);
    if get("width").is_some() || get("height").is_some() {
        let width = get("width").or(get("height"))?;
        let height = get("height").or(get("width"))?;
        return Some((width, height));
    }
    if let Some(diameter) = get("diameter") {
        return Some((diameter, diameter));
    }
    if let Some(radius) = get("radius") {
        return Some((2.0 * radius, 2.0 * radius));
    }
    if let Some(side) = get("side") {
        return Some((side, side));
    }
    if let Some(chord) = get("chord") {
        return Some((chord, get("sagitta").unwrap_or(0.0)));
    }
    get("length").map(|length| (length, 0.0))
}

/// The box (left, top, right, bottom, in canvas fractions) a sentence's marks
/// take, as the prototype measured it.
pub(crate) fn sentence_box(numbers: &Numbers, units: [f64; 2]) -> [f64; 4] {
    let [ux, uy] = units;
    let values = &numbers.values;
    let size = mark_size(numbers);
    match numbers.kind {
        PlaceKind::Range => [
            values[0].min(values[1]),
            values[2].min(values[3]),
            values[0].max(values[1]),
            values[2].max(values[3]),
        ],
        PlaceKind::Segment => {
            let (hx, hy) = match (numbers.row, size) {
                (true, Some((width, height))) => (width / 2.0 / ux, height / 2.0 / uy),
                _ => (0.0, 0.0),
            };
            if !numbers.row && (values.len() > 4 || numbers.stroke_width.is_some()) {
                let path: Vec<_> = values
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| inku_score::Point::new(p[0] * ux, p[1] * uy))
                    .collect();
                let [x, y, r, b] = if numbers.stroke_width.is_none() && path.first() == path.last()
                {
                    inku_score::polyline::measure_outline(&path, Some(0.))
                } else {
                    inku_score::polyline::measure(&path, numbers.stroke_width.unwrap_or([0.; 2]))
                }
                .bounds;
                return [x / ux, y / uy, r / ux, b / uy];
            }
            if values.len() > 4 {
                let path: Vec<_> = values
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| inku_score::Point::new(p[0] * ux, p[1] * uy))
                    .collect();
                let mut bounds = [1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64];
                let path = if numbers.follow_path {
                    inku_score::polyline::smooth_row(&path)
                } else {
                    path
                };
                for p in inku_score::polyline::centers(
                    &path,
                    usize::try_from(numbers.count.min(65536)).unwrap(),
                ) {
                    bounds[0] = bounds[0].min(p.x / ux - hx);
                    bounds[1] = bounds[1].min(p.y / uy - hy);
                    bounds[2] = bounds[2].max(p.x / ux + hx);
                    bounds[3] = bounds[3].max(p.y / uy + hy);
                }
                return bounds;
            }
            [
                values[0].min(values[2]) - hx,
                values[1].min(values[3]) - hy,
                values[0].max(values[2]) + hx,
                values[1].max(values[3]) + hy,
            ]
        }
        PlaceKind::Point => {
            let (width, height) = size.unwrap_or((0.0, 0.0));
            let turn = numbers.rotation.to_radians();
            let hx = (width / 2.0 * turn.dcos()).abs() + (height / 2.0 * turn.dsin()).abs();
            let hy = (width / 2.0 * turn.dsin()).abs() + (height / 2.0 * turn.dcos()).abs();
            [
                values[0] - hx / ux,
                values[1] - hy / uy,
                values[0] + hx / ux,
                values[1] + hy / uy,
            ]
        }
    }
}

// Only the declared point must stay on paper. Other operations still measure the mark.
fn movement_bounds(n: &Numbers, units: [f64; 2]) -> [f64; 4] {
    if n.kind == PlaceKind::Point {
        [n.values[0], n.values[1], n.values[0], n.values[1]]
    } else {
        sentence_box(n, units)
    }
}

pub(crate) fn union(boxes: impl IntoIterator<Item = [f64; 4]>) -> Option<[f64; 4]> {
    boxes.into_iter().reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })
}

pub(crate) fn center(b: [f64; 4]) -> [f64; 2] {
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

/// A box's long side in short-edge units: the size the laws compare.
pub(crate) fn extent(b: [f64; 4], units: [f64; 2]) -> f64 {
    ((b[2] - b[0]) * units[0]).max((b[3] - b[1]) * units[1])
}

pub(crate) fn inside(b: [f64; 4]) -> bool {
    b[0] >= -1e-6 && b[1] >= -1e-6 && b[2] <= 1.0 + 1e-6 && b[3] <= 1.0 + 1e-6
}

/// The sentence with its place's numbers replaced and its sizes multiplied.
pub(crate) fn rewritten(
    line: &str,
    numbers: &Numbers,
    values: Option<&[f64]>,
    scale: Option<f64>,
) -> String {
    let mut edits: Vec<((usize, usize), String)> = Vec::new();
    if let Some(values) = values {
        edits.extend(
            numbers
                .spans
                .iter()
                .zip(values)
                .zip(&numbers.values)
                .filter(|((_, value), old)| {
                    !numbers.preserve_components || (*value - *old).abs() > f64::EPSILON
                })
                .map(|((span, value), _)| {
                    (
                        *span,
                        if numbers.phrase {
                            inku_ddl::numeric_range::number_text(*value)
                        } else {
                            number(*value)
                        },
                    )
                }),
        );
    }
    if let Some(scale) = scale {
        edits.extend(
            numbers
                .sizes
                .values()
                .map(|(value, span)| (*span, number(value * scale))),
        );
    }
    edits.sort_by_key(|((start, _), _)| std::cmp::Reverse(*start));
    let mut line = line.to_owned();
    for ((start, end), text) in edits {
        line.replace_range(start..end, &text);
    }
    line
}

/// The place's numbers moved by `(dx, dy)` and scaled by `s` about a point.
pub(crate) fn moved_values(
    numbers: &Numbers,
    dx: f64,
    dy: f64,
    s: f64,
    about: [f64; 2],
) -> Vec<f64> {
    let point = |x: f64, y: f64| {
        (
            about[0] + s * (x - about[0]) + dx,
            about[1] + s * (y - about[1]) + dy,
        )
    };
    let v = &numbers.values;
    match numbers.kind {
        PlaceKind::Point => {
            let (x, y) = point(v[0], v[1]);
            vec![x, y]
        }
        PlaceKind::Segment => v
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| {
                let (x, y) = point(p[0], p[1]);
                [x, y]
            })
            .collect(),
        PlaceKind::Range => {
            let (x0, y0) = point(v[0], v[2]);
            let (x1, y1) = point(v[1], v[3]);
            vec![x0, x1, y0, y1]
        }
    }
}

// --- the document and its things ---------------------------------------------------------------

/// A composed work's DDL after its paper's ratio, each sentence with its thing
/// and its numbers, on a canvas of `units` (its width and height over its short
/// side).
#[derive(Clone, Debug)]
pub struct ThingDocument {
    pub(crate) writers: BTreeMap<usize, (String, u64)>,
    lines: Vec<String>,
    things: Vec<u64>,
    parsed: Vec<Option<Numbers>>,
    language: ResolvedInstructionLanguage,
    units: [f64; 2],
    definitions: Vec<MacroDefinition>,
    locks: Option<Vec<MacroLock>>,
}

impl ThingDocument {
    #[must_use]
    pub fn new(
        sentences: &[ThingSentence],
        language: ResolvedInstructionLanguage,
        units: [f64; 2],
    ) -> Self {
        Self::new_with_definitions(sentences, language, units, &[])
    }

    #[must_use]
    pub fn new_with_definitions(
        sentences: &[ThingSentence],
        language: ResolvedInstructionLanguage,
        units: [f64; 2],
        definitions: &[MacroDefinition],
    ) -> Self {
        let locks = locks_of(definitions);
        Self::new_with_locks(sentences, language, units, definitions, locks)
    }

    pub(crate) fn new_with_locks(
        sentences: &[ThingSentence],
        language: ResolvedInstructionLanguage,
        units: [f64; 2],
        definitions: &[MacroDefinition],
        locks: Option<Vec<MacroLock>>,
    ) -> Self {
        Self {
            writers: BTreeMap::new(),
            lines: sentences.iter().map(|item| item.text.clone()).collect(),
            things: sentences.iter().map(|item| item.thing).collect(),
            parsed: sentences
                .iter()
                .map(|item| parse_with_locks(&item.text, language, definitions, locks.as_deref()))
                .collect(),
            language,
            units,
            definitions: definitions.to_vec(),
            locks,
        }
    }

    /// Follow resource reductions in the compiled document, even if a row
    /// was omitted or collapsed to a single mark.
    pub(crate) fn resolved_rows(
        &mut self,
        source: &str,
        result: &inku_ddl::CompilerResourceExecutionResult,
    ) {
        let Some(semantic) = &result.compilation().semantic_document else {
            return;
        };
        let Some(score) = result.score() else { return };
        let offset = source.lines().count().saturating_sub(self.lines.len());
        for (i, n) in self.parsed.iter_mut().enumerate() {
            let Some(n) = n.as_mut().filter(|n| n.row) else {
                continue;
            };
            n.count = result
                .instruction_origins()
                .iter()
                .zip(&score.instructions)
                .filter_map(|(origin, item)| {
                    let inku_ddl::ScoreInstructionOrigin::SourceInstruction { instruction_index } =
                        origin
                    else {
                        return None;
                    };
                    let start = semantic
                        .ast
                        .instructions
                        .get(*instruction_index)?
                        .entity
                        .head
                        .source()
                        .span
                        .start_byte;
                    (source[..start].bytes().filter(|b| *b == b'\n').count() == i + offset)
                        .then(|| item.arrangement.as_ref().map_or(1, |a| u64::from(a.count)))
                })
                .sum();
        }
    }

    /// The sentences, each with its thing.
    #[must_use]
    pub fn sentences(&self) -> Vec<ThingSentence> {
        self.lines
            .iter()
            .zip(&self.things)
            .map(|(text, thing)| ThingSentence {
                thing: *thing,
                text: text.clone(),
            })
            .collect()
    }

    /// The indexes of the thing's sentences.
    fn sentences_of(&self, thing: u64) -> Vec<usize> {
        (0..self.lines.len())
            .filter(|index| self.things[*index] == thing)
            .collect()
    }

    /// The indexes of the thing's sentences that have a numeric place.
    fn members(&self, thing: u64) -> Vec<usize> {
        let members = self.sentences_of(thing);
        if members.iter().all(|&i| self.parsed[i].is_some()) {
            members
        } else {
            vec![]
        }
    }

    fn numbers(&self, index: usize) -> &Numbers {
        self.parsed[index]
            .as_ref()
            .expect("a member has a numeric place")
    }

    fn box_of(&self, indexes: &[usize]) -> Option<[f64; 4]> {
        union(
            indexes
                .iter()
                .map(|index| sentence_box(self.numbers(*index), self.units)),
        )
    }

    /// The thing's parts: its sentences joined where one's box holds
    /// another's center or their centers nearly meet (a book's spine and its
    /// light stay together), each part in the order its sentences come.
    fn parts_of(&self, thing: u64) -> Vec<Vec<usize>> {
        let members = self.members(thing);
        let boxes: Vec<[f64; 4]> = members
            .iter()
            .map(|index| sentence_box(self.numbers(*index), self.units))
            .collect();
        let mut parent: Vec<usize> = (0..members.len()).collect();
        fn root(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        let holds = |outer: [f64; 4], point: [f64; 2]| {
            (outer[2] - outer[0]) * (outer[3] - outer[1]) > 0.0
                && outer[0] - 1e-9 <= point[0]
                && point[0] <= outer[2] + 1e-9
                && outer[1] - 1e-9 <= point[1]
                && point[1] <= outer[3] + 1e-9
        };
        for a in 0..members.len() {
            for b in a + 1..members.len() {
                let (ca, cb) = (center(boxes[a]), center(boxes[b]));
                if holds(boxes[a], cb)
                    || holds(boxes[b], ca)
                    || (ca[0] - cb[0]).dhypot(ca[1] - cb[1]) < 0.015
                {
                    let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                    parent[rb] = ra;
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, member) in members.iter().enumerate() {
            let r = root(&mut parent, i);
            groups.entry(r).or_default().push(*member);
        }
        let mut parts: Vec<Vec<usize>> = groups.into_values().collect();
        parts.sort_by_key(|part| part[0]);
        parts
    }

    /// Rewrite these sentences' numbers; `false`, leaving them as they were,
    /// when a rewritten sentence does not read back or a mark would leave the
    /// canvas.
    fn rewrite(&mut self, new: Vec<(usize, String)>) -> bool {
        let mut read = Vec::new();
        for (index, line) in new {
            let Some(numbers) = parse_with_locks(
                &line,
                self.language,
                &self.definitions,
                self.locks.as_deref(),
            ) else {
                return false;
            };
            if !inside(movement_bounds(&numbers, self.units)) {
                return false;
            }
            read.push((index, line, numbers));
        }
        for (index, line, numbers) in read {
            self.lines[index] = line;
            self.parsed[index] = Some(numbers);
        }
        true
    }

    /// Move (and scale) these sentences; `false` when a mark would leave the
    /// canvas.
    fn move_by(&mut self, indexes: &[usize], dx: f64, dy: f64, s: f64, about: [f64; 2]) -> bool {
        let new: Vec<(usize, String)> = indexes
            .iter()
            .map(|index| {
                let numbers = self.numbers(*index);
                let values = moved_values(numbers, dx, dy, s, about);
                let scale = ((s - 1.0).abs() > f64::EPSILON).then_some(s);
                (
                    *index,
                    rewritten(&self.lines[*index], numbers, Some(&values), scale),
                )
            })
            .collect();
        self.rewrite(new)
    }

    /// A step's length in short-edge units.
    fn length(&self, dx: f64, dy: f64) -> f64 {
        (dx * self.units[0]).dhypot(dy * self.units[1])
    }
}

// --- measuring and fitting ----------------------------------------------------------------------

enum Fit {
    Done,
    Clamped,
    Refused,
}

/// Two boxes this near (in short-edge units) meet.
const MEETING: f64 = 0.01;
/// Two boxes that met and stand farther than this came apart.
const APART: f64 = 0.015;
/// A box over this share of the canvas is a ground the others stand on, not
/// one they meet.
const GROUND_SHARE: f64 = 0.25;

/// The gap of two boxes in short-edge units (negative where they overlap).
fn gap(a: [f64; 4], b: [f64; 4], units: [f64; 2]) -> f64 {
    let x = (a[0].max(b[0]) - a[2].min(b[2])) * units[0];
    let y = (a[1].max(b[1]) - a[3].min(b[3])) * units[1];
    x.max(y)
}

/// Whether two boxes that met came apart, or two that did not overlap came to:
/// each box as it stood (`was`) and as it stands (`now`).
fn contact_broken(was: [[f64; 4]; 2], now: [[f64; 4]; 2], units: [f64; 2]) -> bool {
    let (was, now) = (gap(was[0], was[1], units), gap(now[0], now[1], units));
    (was <= MEETING && now > APART) || (was >= -MEETING && now < -MEETING)
}

/// A thing sized by a base thing: (thing, base) and (law, ratio).
type Sizing = ((u64, u64), (&'static str, f64));

struct Measurer<'a> {
    doc: &'a mut ThingDocument,
    answer: &'a CompositionAnswer,
    fit: bool,
    explicit: bool,
    records: Vec<LawMeasure>,
}

/// The document as one law found it, and the first of the law's records.
struct LawStart {
    lines: Vec<String>,
    parsed: Vec<Option<Numbers>>,
    writers: BTreeMap<usize, (String, u64)>,
    record: usize,
}

impl Measurer<'_> {
    fn record(
        &mut self,
        law: &str,
        thing: u64,
        deviation: Option<f64>,
        unit: &str,
        state: MeasureState,
        detail: &str,
    ) {
        self.records.push(LawMeasure {
            law: law.to_owned(),
            thing,
            deviation: deviation.map(|value| (value * 10_000.0).round() / 10_000.0),
            unit: unit.to_owned(),
            state,
            detail: detail.to_owned(),
        });
    }

    /// Record a measure; fit when asked, the deviation is over the limit and
    /// the move is not far.
    #[allow(clippy::too_many_arguments)]
    fn settle(
        &mut self,
        law: &str,
        thing: u64,
        deviation: Option<f64>,
        unit: &str,
        limit: f64,
        far: bool,
        apply: impl FnOnce(&mut ThingDocument) -> Fit,
    ) {
        let Some(deviation) = deviation else {
            self.record(law, thing, None, unit, MeasureState::Unmeasurable, "");
            return;
        };
        if deviation <= limit {
            self.record(law, thing, Some(deviation), unit, MeasureState::Ok, "");
        } else if !self.fit {
            self.record(law, thing, Some(deviation), unit, MeasureState::Off, "");
        } else if far && !self.explicit {
            self.record(law, thing, Some(deviation), unit, MeasureState::Far, "");
        } else {
            let before = (self.doc.lines.clone(), self.doc.parsed.clone());
            let result = apply(self.doc);
            if matches!(result, Fit::Done | Fit::Clamped) {
                for (i, (old, new)) in before.0.iter().zip(&self.doc.lines).enumerate() {
                    if old != new
                        && before.1[i].as_ref().map(|n| &n.values)
                            != self.doc.parsed[i].as_ref().map(|n| &n.values)
                    {
                        self.doc
                            .writers
                            .insert(i, (law.to_owned(), self.doc.things[i]));
                    }
                }
            }
            match result {
                Fit::Done => {
                    self.record(law, thing, Some(deviation), unit, MeasureState::Fitted, "")
                }
                Fit::Clamped => self.record(
                    law,
                    thing,
                    Some(deviation),
                    unit,
                    MeasureState::Clamped,
                    "the move stopped at the canvas's edge",
                ),
                Fit::Refused => {
                    (self.doc.lines, self.doc.parsed) = before;
                    self.record(
                        law,
                        thing,
                        Some(deviation),
                        unit,
                        MeasureState::OffCanvas,
                        "",
                    );
                }
            }
        }
    }

    fn law_start(&self) -> LawStart {
        LawStart {
            lines: self.doc.lines.clone(),
            parsed: self.doc.parsed.clone(),
            writers: self.doc.writers.clone(),
            record: self.records.len(),
        }
    }

    /// Once every thing of a law is fitted, put back the ones that came apart
    /// from what they met or came to lie over what they did not (things the
    /// law moved together keep their contact). Where a broken contact is
    /// between two things the law moved, the later goes back first.
    fn hold_broken(&mut self, law: &str, start: &LawStart) {
        let mut moved: Vec<u64> = Vec::new();
        for record in &self.records[start.record..] {
            if matches!(record.state, MeasureState::Fitted | MeasureState::Clamped)
                && !moved.contains(&record.thing)
            {
                moved.push(record.thing);
            }
        }
        while let Some(at) = self.broken_by(law, start, &moved) {
            let thing = moved.remove(at);
            for i in self.doc.sentences_of(thing) {
                self.doc.lines[i].clone_from(&start.lines[i]);
                self.doc.parsed[i].clone_from(&start.parsed[i]);
                match start.writers.get(&i) {
                    Some(writer) => self.doc.writers.insert(i, writer.clone()),
                    None => self.doc.writers.remove(&i),
                };
            }
            for record in &mut self.records[start.record..] {
                if record.thing == thing
                    && matches!(record.state, MeasureState::Fitted | MeasureState::Clamped)
                {
                    record.state = MeasureState::Held;
                    record.detail.clear();
                }
            }
        }
    }

    /// The last of the moved things (its place in `moved`) with a contact
    /// broken since the law's start.
    fn broken_by(&self, law: &str, start: &LawStart, moved: &[u64]) -> Option<usize> {
        let units = self.doc.units;
        let marks: Vec<(u64, [f64; 4], [f64; 4])> = (0..self.doc.lines.len())
            .filter_map(|i| {
                let was = sentence_box(start.parsed[i].as_ref()?, units);
                let now = sentence_box(self.doc.parsed[i].as_ref()?, units);
                Some((self.doc.things[i], was, now))
            })
            .collect();
        let ground = |b: [f64; 4]| (b[2] - b[0]) * (b[3] - b[1]) >= GROUND_SHARE;
        let mut last = None;
        for (i, a) in marks.iter().enumerate() {
            for b in &marks[i + 1..] {
                let place = |thing: u64| moved.iter().position(|item| *item == thing);
                let Some(later) = place(a.0).max(place(b.0)) else {
                    continue;
                };
                // B8 draws a thing's two parts together, however large.
                let pair = law == "B8" && a.0 == b.0;
                if (pair || !(ground(a.1) || ground(b.1)))
                    && contact_broken([a.1, b.1], [a.2, b.2], units)
                {
                    last = last.max(Some(later));
                }
            }
        }
        last
    }

    fn unmeasurable(&mut self, law: &str, thing: u64, detail: &str) {
        self.record(
            law,
            thing,
            None,
            "place",
            MeasureState::Unmeasurable,
            detail,
        );
    }

    fn kind(&self, thing: u64) -> &str {
        self.answer
            .thing(thing)
            .map_or("", |item| item.kind.as_str())
    }
}

/// Move a whole thing, stopping at the canvas's edge.
fn translate_thing(doc: &mut ThingDocument, thing: u64, dx: f64, dy: f64) -> Fit {
    let members = doc.members(thing);
    let Some(b) = union(
        members
            .iter()
            .map(|&i| movement_bounds(doc.numbers(i), doc.units)),
    ) else {
        return Fit::Refused;
    };
    let kept = (dx.max(-b[0]).min(1.0 - b[2]), dy.max(-b[1]).min(1.0 - b[3]));
    if !doc.move_by(&members, kept.0, kept.1, 1.0, [0.0, 0.0]) {
        return Fit::Refused;
    }
    if (kept.0 - dx).dhypot(kept.1 - dy) > 1e-9 {
        Fit::Clamped
    } else {
        Fit::Done
    }
}

/// B8 aligns a single triangle by the center closest to the requested axes.
/// Offsets are in short-edge units, rotated about the box center as in rendering.
fn axis_move(doc: &ThingDocument, members: &[usize], axis: &str) -> [f64; 2] {
    let [x, y] = center(doc.box_of(members).unwrap_or([0.5; 4]));
    let shift = |x: f64, y: f64| {
        [
            if matches!(axis, "vertical" | "both") {
                0.5 - x
            } else {
                0.0
            },
            if matches!(axis, "horizontal" | "both") {
                0.5 - y
            } else {
                0.0
            },
        ]
    };
    let mut best = shift(x, y);
    let [index] = members else { return best };
    let n = doc.numbers(*index);
    if !n.placed_triangle || n.count != 1 {
        return best;
    }
    let [ux, uy] = doc.units;
    let (w, h) = match n.kind {
        PlaceKind::Point => mark_size(n).unwrap_or_default(),
        PlaceKind::Range => (
            (n.values[1] - n.values[0]).abs() * ux,
            (n.values[3] - n.values[2]).abs() * uy,
        ),
        PlaceKind::Segment => return best,
    };
    if w <= 0.0 || h <= 0.0 {
        return best;
    }
    let turn = n.rotation.to_radians();
    // Centroid and circumcenter, relative to the box center.
    for offset in [h / 6.0, w * w / (8.0 * h)] {
        let delta = shift(x - offset * turn.dsin() / ux, y + offset * turn.dcos() / uy);
        // Do not break a tie on rounding when adding the offset.
        if doc.length(delta[0], delta[1]) + f64::EPSILON < doc.length(best[0], best[1]) {
            best = delta;
        }
    }
    best
}

/// Whether a thing's two parts are symmetric about the axis (`k` 0 the
/// vertical one, 1 the horizontal one) where they stand: as far from it on
/// either side, or both on it.
fn mirrored(centers: &[[f64; 2]], k: usize, units: [f64; 2]) -> bool {
    let [a, b] = centers else {
        return false;
    };
    let pair = (a[k] + b[k] - 1.0).abs() * units[k] < 0.04
        && (a[1 - k] - b[1 - k]).abs() * units[1 - k] < 0.04;
    pair || centers
        .iter()
        .all(|c| (c[k] - 0.5).abs() * units[k] < OK_PLACE)
}

fn move_parts(doc: &mut ThingDocument, moves: &[(Vec<usize>, f64, f64)]) -> Fit {
    for (part, dx, dy) in moves {
        if !doc.move_by(part, *dx, *dy, 1.0, [0.0, 0.0]) {
            return Fit::Refused;
        }
    }
    Fit::Done
}

/// Measure each measurable law and thing of a composed work; with `fit`, move
/// the things a little off as the law says (in the laws stage's order) and
/// leave the far ones. A card's thing is the tool's, and only C1's place is
/// measured, never fitted.
#[allow(clippy::too_many_lines)]
pub fn measure(doc: &mut ThingDocument, answer: &CompositionAnswer, fit: bool) -> Vec<LawMeasure> {
    measure_mode(doc, answer, fit, false, &[])
}

/// Only the final measure knows which cards survived the compile check.
pub(crate) fn measure_after_cards(
    doc: &mut ThingDocument,
    answer: &CompositionAnswer,
    cards: &[CardRecord],
) -> Vec<LawMeasure> {
    measure_mode(doc, answer, false, false, cards)
}

pub(crate) fn refit(doc: &mut ThingDocument, answer: &CompositionAnswer) {
    measure_mode(doc, answer, true, true, &[]);
}

#[allow(clippy::too_many_lines)]
fn measure_mode(
    doc: &mut ThingDocument,
    answer: &CompositionAnswer,
    fit: bool,
    explicit: bool,
    cards: &[CardRecord],
) -> Vec<LawMeasure> {
    let mut m = Measurer {
        explicit,
        doc,
        answer,
        fit,
        records: Vec::new(),
    };
    let laws = &answer.laws;
    for law in ["B1", "B2", "B3", "B4"] {
        let Some(value) = laws.get(law) else {
            continue;
        };
        let cuts = proportion(law, value);
        let start = m.law_start();
        for target in value["targets"].as_array().into_iter().flatten() {
            let thing = target["thing"].as_u64().unwrap_or_default();
            let members = m.doc.members(thing);
            let Some(b) = m.doc.box_of(&members) else {
                m.unmeasurable(law, thing, "no numeric place");
                continue;
            };
            let c = center(b);
            let (k, place) = match at_target(target["at"].as_str().unwrap_or_default(), cuts) {
                At::Point([x, y]) => {
                    let (dx, dy) = (x - c[0], y - c[1]);
                    let deviation = m.doc.length(dx, dy);
                    m.settle(
                        law,
                        thing,
                        Some(deviation),
                        "place",
                        OK_PLACE,
                        deviation > FAR_MOVE,
                        |doc| translate_thing(doc, thing, dx, dy),
                    );
                    continue;
                }
                At::Vertical(x) => (0, x),
                At::Horizontal(y) => (1, y),
            };
            let span = thing_span(target, m.kind(thing));
            // A guide may replace two ends, never a prefix of a path.
            let has_path = members.iter().any(|&idx| {
                let n = m.doc.numbers(idx);
                n.kind == PlaceKind::Segment && n.values.len() > 4
            });
            if !has_path && span == GuideSpan::Edge {
                measure_edge(&mut m, law, thing, &members, b, k, place);
                continue;
            }
            let full = span == GuideSpan::Full;
            let parts = m.doc.parts_of(thing);
            let first = m.doc.numbers(members[0]).clone();
            if !has_path && members.len() == 1 && first.kind == PlaceKind::Segment && !first.row {
                // One line lies along the law's line: full from 0.118 to 0.882,
                // current keeping its length.
                let goal = along(&first.values, k, place, full);
                let deviation = deviation_of(&first.values, &goal, m.doc.units);
                let index = members[0];
                m.settle(
                    law,
                    thing,
                    Some(deviation),
                    "place",
                    OK_PLACE,
                    deviation > FAR_MOVE,
                    |doc| {
                        let line =
                            rewritten(&doc.lines[index], doc.numbers(index), Some(&goal), None);
                        if doc.rewrite(vec![(index, line)]) {
                            Fit::Done
                        } else {
                            Fit::Refused
                        }
                    },
                );
                continue;
            }
            if !has_path && matches!(m.kind(thing), "line" | "row") && parts.len() >= 2 {
                if let Some(goals) = stacked(m.doc, &members, k, place, c, full) {
                    // A bundle of lines stacked across the law's line: its
                    // center goes onto the line, each line kept in the bundle.
                    let deviation = goals
                        .iter()
                        .map(|(index, goal)| {
                            deviation_of(&m.doc.numbers(*index).values, goal, m.doc.units)
                        })
                        .fold(0.0, f64::max);
                    m.settle(
                        law,
                        thing,
                        Some(deviation),
                        "place",
                        OK_PLACE,
                        deviation > FAR_MOVE,
                        |doc| {
                            let new = goals
                                .iter()
                                .map(|(index, goal)| {
                                    (
                                        *index,
                                        rewritten(
                                            &doc.lines[*index],
                                            doc.numbers(*index),
                                            Some(goal),
                                            None,
                                        ),
                                    )
                                })
                                .collect();
                            if doc.rewrite(new) {
                                Fit::Done
                            } else {
                                Fit::Refused
                            }
                        },
                    );
                    continue;
                }
                // Each part goes onto the line; with a full span the parts
                // spread from 0.118 to 0.882 in order.
                let centers: Vec<[f64; 2]> = parts
                    .iter()
                    .map(|part| center(m.doc.box_of(part).unwrap_or(b)))
                    .collect();
                let mut order: Vec<usize> = (0..parts.len()).collect();
                order.sort_by(|a, z| centers[*a][1 - k].total_cmp(&centers[*z][1 - k]));
                let mut moves = Vec::new();
                #[allow(clippy::cast_precision_loss)]
                let steps = (parts.len() - 1) as f64;
                for (rank, i) in order.iter().enumerate() {
                    let mut goal = centers[*i];
                    goal[k] = place;
                    if full {
                        #[allow(clippy::cast_precision_loss)]
                        let rank = rank as f64;
                        goal[1 - k] = MARGIN + rank * (1.0 - 2.0 * MARGIN) / steps;
                    }
                    moves.push((
                        parts[*i].clone(),
                        goal[0] - centers[*i][0],
                        goal[1] - centers[*i][1],
                    ));
                }
                let deviation = moves
                    .iter()
                    .map(|(_, dx, dy)| m.doc.length(*dx, *dy))
                    .fold(0.0, f64::max);
                m.settle(
                    law,
                    thing,
                    Some(deviation),
                    "place",
                    OK_PLACE,
                    deviation > FAR_MOVE,
                    |doc| move_parts(doc, &moves),
                );
                continue;
            }
            let mut delta = [0.0, 0.0];
            delta[k] = place - c[k];
            let deviation = m.doc.length(delta[0], delta[1]);
            m.settle(
                law,
                thing,
                Some(deviation),
                "place",
                OK_PLACE,
                deviation > FAR_MOVE,
                |doc| translate_thing(doc, thing, delta[0], delta[1]),
            );
        }
        m.hold_broken(law, &start);
    }

    if let Some(value) = laws.get("B5") {
        let start = m.law_start();
        for target in value["targets"].as_array().into_iter().flatten() {
            let thing = target["thing"].as_u64().unwrap_or_default();
            let parts = m.doc.parts_of(thing);
            if parts.is_empty() {
                m.unmeasurable("B5", thing, "no numeric place");
                continue;
            }
            let path = target["path"].as_str().unwrap_or_default().to_owned();
            let project = |[x, y]: [f64; 2]| -> [f64; 2] {
                match path.as_str() {
                    "diagonal_down" => {
                        let s = f64::midpoint(x, y);
                        [s, s]
                    }
                    "diagonal_up" => {
                        let s = (x - y + 1.0) / 2.0;
                        [s, 1.0 - s]
                    }
                    "center_vertical" => [0.5, y],
                    _ => [x, 0.5],
                }
            };
            let moves: Vec<(Vec<usize>, f64, f64)> = parts
                .iter()
                .filter_map(|part| {
                    let c = center(m.doc.box_of(part)?);
                    let q = project(c);
                    Some((part.clone(), q[0] - c[0], q[1] - c[1]))
                })
                .collect();
            let deviation = moves
                .iter()
                .map(|(_, dx, dy)| m.doc.length(*dx, *dy))
                .fold(0.0, f64::max);
            m.settle(
                "B5",
                thing,
                Some(deviation),
                "place",
                OK_PLACE,
                deviation > FAR_MOVE,
                |doc| move_parts(doc, &moves),
            );
        }
        m.hold_broken("B5", &start);
    }

    if let Some(value) = laws.get("B8") {
        let start = m.law_start();
        for target in value["targets"].as_array().into_iter().flatten() {
            let thing = target["thing"].as_u64().unwrap_or_default();
            let parts = m.doc.parts_of(thing);
            if parts.is_empty() {
                m.unmeasurable("B8", thing, "no numeric place");
                continue;
            }
            let axis = target["axis"].as_str().unwrap_or_default();
            let moves: Vec<(Vec<usize>, f64, f64)> =
                if parts.len() == 2 && matches!(axis, "vertical" | "horizontal") {
                    let cs: Vec<[f64; 2]> = parts
                        .iter()
                        .filter_map(|part| m.doc.box_of(part).map(center))
                        .collect();
                    let k = usize::from(axis != "vertical");
                    if mirrored(&cs, k, m.doc.units) {
                        m.record("B8", thing, Some(0.0), "place", MeasureState::Ok, "");
                        continue;
                    }
                    let mut order = [0, 1];
                    order.sort_by(|a, z| cs[*a][k].total_cmp(&cs[*z][k]));
                    let mean = f64::midpoint(cs[0][1 - k], cs[1][1 - k]);
                    order
                        .iter()
                        .enumerate()
                        .map(|(rank, i)| {
                            let mut goal = [0.0, 0.0];
                            goal[k] = if rank == 0 { GOLDEN.0 } else { GOLDEN.1 };
                            goal[1 - k] = mean;
                            (parts[*i].clone(), goal[0] - cs[*i][0], goal[1] - cs[*i][1])
                        })
                        .collect()
                } else {
                    let members = m.doc.members(thing);
                    let [dx, dy] = axis_move(m.doc, &members, axis);
                    vec![(members, dx, dy)]
                };
            let deviation = moves
                .iter()
                .map(|(_, dx, dy)| m.doc.length(*dx, *dy))
                .fold(0.0, f64::max);
            m.settle(
                "B8",
                thing,
                Some(deviation),
                "place",
                OK_PLACE,
                deviation > FAR_MOVE,
                |doc| move_parts(doc, &moves),
            );
        }
        m.hold_broken("B8", &start);
    }

    // (thing, base) to (law, ratio): B6's secondary 0.618 and accent 0.382 of
    // its main; B7's thing 0.382 of its partner unless B6 sizes the pair.
    let mut ratio_of: Vec<Sizing> = Vec::new();
    if let Some(value) = laws.get("B6") {
        let main = value["main"].as_u64().unwrap_or_default();
        for (key, ratio) in [("secondary", GOLDEN.1), ("accent", GOLDEN.0)] {
            for thing in value[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
            {
                if !ratio_of.iter().any(|(pair, _)| *pair == (thing, main)) {
                    ratio_of.push(((thing, main), ("B6", ratio)));
                }
            }
        }
    }
    if let Some(value) = laws.get("B7") {
        let thing = value["thing"].as_u64().unwrap_or_default();
        let against = value["against"].as_u64().unwrap_or_default();
        let partner = m.doc.members(against);
        let members = m.doc.members(thing);
        match (m.doc.box_of(&partner), m.doc.box_of(&members)) {
            (Some(pb), Some(tb)) => {
                let ca = center(pb);
                let d = [ca[0] - 0.5, ca[1] - 0.5];
                if d[0].dhypot(d[1]) < 0.05 {
                    m.unmeasurable("B7", thing, "the partner is at the center");
                } else {
                    let goal = [
                        (0.5 - 2.618 * d[0]).clamp(EDGE, 1.0 - EDGE),
                        (0.5 - 2.618 * d[1]).clamp(EDGE, 1.0 - EDGE),
                    ];
                    let cl = center(tb);
                    let (dx, dy) = (goal[0] - cl[0], goal[1] - cl[1]);
                    let deviation = m.doc.length(dx, dy);
                    let start = m.law_start();
                    m.settle(
                        "B7",
                        thing,
                        Some(deviation),
                        "place",
                        OK_PLACE,
                        deviation > FAR_MOVE,
                        |doc| translate_thing(doc, thing, dx, dy),
                    );
                    m.hold_broken("B7", &start);
                    if !ratio_of.iter().any(|(pair, _)| *pair == (thing, against)) {
                        ratio_of.push(((thing, against), ("B7", GOLDEN.0)));
                    }
                }
            }
            _ => m.unmeasurable("B7", thing, "no numeric place"),
        }
    }
    let mut start = m.law_start();
    let mut sizing = "B6";
    for ((thing, base), (law, ratio)) in ratio_of {
        if law != sizing {
            // B7's size follows B6's, held or not.
            m.hold_broken(sizing, &start);
            start = m.law_start();
            sizing = law;
        }
        let members = m.doc.members(thing);
        let based = m.doc.members(base);
        let (Some(tb), Some(bb)) = (m.doc.box_of(&members), m.doc.box_of(&based)) else {
            m.record(
                law,
                thing,
                None,
                "ratio",
                MeasureState::Unmeasurable,
                "no numeric place",
            );
            continue;
        };
        let (size, base_size) = (extent(tb, m.doc.units), extent(bb, m.doc.units));
        if size <= 0.0 || base_size <= 0.0 {
            m.record(
                law,
                thing,
                None,
                "ratio",
                MeasureState::Unmeasurable,
                "no size",
            );
            continue;
        }
        let factor = ratio * base_size / size;
        let deviation = (size / (ratio * base_size) - 1.0).abs();
        let far = !(1.0 / FAR_SCALE..=FAR_SCALE).contains(&factor);
        let about = center(tb);
        m.settle(law, thing, Some(deviation), "ratio", OK_RATIO, far, |doc| {
            if doc.move_by(&members, 0.0, 0.0, factor, about) {
                Fit::Done
            } else {
                Fit::Refused
            }
        });
    }
    m.hold_broken(sizing, &start);

    for law in ["B9", "B10", "B12"] {
        let Some(value) = laws.get(law) else {
            continue;
        };
        let start = m.law_start();
        for target in value["targets"].as_array().into_iter().flatten() {
            measure_row(&mut m, law, target);
        }
        m.hold_broken(law, &start);
    }

    let card_detail = |law: &str, thing| {
        if cards
            .iter()
            .any(|card| card.built && card.law == law && card.things.contains(&thing))
        {
            "built by the tool"
        } else {
            ""
        }
    };
    if let Some(value) = laws.get("C1") {
        // The dense place is the tool's: its distance from the spot is
        // recorded, never fitted.
        let [x, y] = spot(value["spot"].as_str().unwrap_or_default());
        for target in value["targets"].as_array().into_iter().flatten() {
            let thing = target["thing"].as_u64().unwrap_or_default();
            let members = m.doc.members(thing);
            let Some(b) = m.doc.box_of(&members) else {
                m.unmeasurable("C1", thing, "no numeric place");
                continue;
            };
            let c = center(b);
            let deviation = m.doc.length(x - c[0], y - c[1]);
            let state = if deviation <= OK_PLACE {
                MeasureState::Ok
            } else {
                MeasureState::Off
            };
            m.record(
                "C1",
                thing,
                Some(deviation),
                "place",
                state,
                card_detail("C1", thing),
            );
        }
    }
    for law in ["B15", "B21", "C2", "C3", "C4", "C5", "C6"] {
        if let Some(value) = laws.get(law) {
            for (thing, _) in law_things(law, value) {
                let detail = if CARDS.contains(&law) {
                    card_detail(law, thing)
                } else {
                    "drawn by the writer"
                };
                m.record(law, thing, None, "", MeasureState::NotMeasured, detail);
            }
        }
    }
    m.records
}

/// Transform all segments in the same frame. Moving them separately would
/// break joints and turn short highlights into full-length strokes.
fn measure_edge(
    m: &mut Measurer<'_>,
    law: &str,
    thing: u64,
    members: &[usize],
    bounds: [f64; 4],
    k: usize,
    place: f64,
) {
    let along_axis = 1 - k;
    let shift = place - center(bounds)[k];
    let across = shift.abs() * m.doc.units[k];
    let segments = members.iter().all(|&i| {
        let n = m.doc.numbers(i);
        n.kind == PlaceKind::Segment && n.values.len() == 4 && !n.row
    });
    if !segments {
        let mut delta = [0.0; 2];
        delta[k] = shift;
        m.settle(
            law,
            thing,
            Some(across),
            "place",
            OK_PLACE,
            across > FAR_MOVE,
            |doc| translate_thing(doc, thing, delta[0], delta[1]),
        );
        return;
    }

    let start = bounds[along_axis];
    let width = bounds[along_axis + 2] - start;
    let mut deviation = 0.0_f64;
    let mut transverse = across;
    let mut edits = Vec::new();
    for &index in members {
        let n = m.doc.numbers(index);
        let mut goal = n.values.clone();
        if members.len() == 1 {
            let reverse = goal[along_axis] > goal[along_axis + 2];
            (goal[along_axis], goal[along_axis + 2]) =
                if reverse { (1.0, 0.0) } else { (0.0, 1.0) };
            for end in [k, k + 2] {
                transverse = transverse.max((goal[end] - place).abs() * m.doc.units[k]);
                goal[end] = place;
            }
        } else {
            for point in goal.as_chunks_mut::<2>().0 {
                if width > 0.0 {
                    point[along_axis] = (point[along_axis] - start) / width;
                }
                point[k] += shift;
            }
        }
        deviation = deviation.max(deviation_of(&n.values, &goal, m.doc.units));
        edits.push((index, rewritten(&m.doc.lines[index], n, Some(&goal), None)));
    }
    let far = transverse > FAR_MOVE || width < 1.0 / FAR_SCALE;
    m.settle(law, thing, Some(deviation), "place", OK_PLACE, far, |doc| {
        if doc.rewrite(edits) {
            Fit::Done
        } else {
            Fit::Refused
        }
    });
}

/// A line's numbers laid along a law's line through `place` on axis `k`:
/// with `full`, from 0.118 to 0.882 the way it ran; else its length kept.
fn along(values: &[f64], k: usize, place: f64, full: bool) -> Vec<f64> {
    let (mut a, mut z) = if k == 0 {
        (values[1], values[3])
    } else {
        (values[0], values[2])
    };
    if full {
        (a, z) = if a <= z {
            (MARGIN, 1.0 - MARGIN)
        } else {
            (1.0 - MARGIN, MARGIN)
        };
    }
    if k == 0 {
        vec![place, a, place, z]
    } else {
        vec![a, place, z, place]
    }
}

fn deviation_of(values: &[f64], goal: &[f64], units: [f64; 2]) -> f64 {
    values
        .as_chunks::<2>()
        .0
        .iter()
        .zip(goal.as_chunks::<2>().0.iter())
        .map(|(a, b)| ((a[0] - b[0]) * units[0]).dhypot((a[1] - b[1]) * units[1]))
        .fold(0.0, f64::max)
}

/// The new numbers of a bundle of lines stacked across a law's line (each a
/// line, not a row, running along the law's line, the lines spread more across
/// it than along it): every line moved across by what brings the bundle's
/// center onto the line, and with `full` spanning 0.118 to 0.882 the way it
/// ran. `None` when the thing is not such a bundle.
fn stacked(
    doc: &ThingDocument,
    members: &[usize],
    k: usize,
    place: f64,
    c: [f64; 2],
    full: bool,
) -> Option<Vec<(usize, Vec<f64>)>> {
    let lines: Vec<&Numbers> = members.iter().map(|index| doc.numbers(*index)).collect();
    let runs_along = |numbers: &Numbers| {
        let v = &numbers.values;
        let (dx, dy) = ((v[2] - v[0]).abs(), (v[3] - v[1]).abs());
        if k == 0 { dy >= dx } else { dx >= dy }
    };
    if lines.len() < 2
        || !lines.iter().all(|numbers| {
            numbers.kind == PlaceKind::Segment && !numbers.row && runs_along(numbers)
        })
    {
        return None;
    }
    let centers: Vec<[f64; 2]> = lines
        .iter()
        .map(|numbers| center(sentence_box(numbers, doc.units)))
        .collect();
    let spread = |axis: usize| {
        let values = centers.iter().map(|point| point[axis]);
        values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
    };
    if spread(k) <= spread(1 - k) {
        return None;
    }
    let shift = place - c[k];
    Some(
        members
            .iter()
            .zip(&lines)
            .map(|(index, numbers)| {
                let mut goal = numbers.values.clone();
                goal[k] += shift;
                goal[k + 2] += shift;
                if full {
                    let (a, z) = (goal[1 - k], goal[3 - k]);
                    (goal[1 - k], goal[3 - k]) = if a <= z {
                        (MARGIN, 1.0 - MARGIN)
                    } else {
                        (1.0 - MARGIN, MARGIN)
                    };
                }
                (*index, goal)
            })
            .collect(),
    )
}

/// Measure curvature in physical paper units. A corner or a repeated center
/// is not evidence of a smooth path.
fn smooth_row(centers: &[[f64; 2]], order: &[usize], units: [f64; 2]) -> bool {
    if order.len() < 4 {
        return false;
    }
    let delta = |a: usize, b: usize| {
        [
            (centers[b][0] - centers[a][0]) * units[0],
            (centers[b][1] - centers[a][1]) * units[1],
        ]
    };
    let first = order[0];
    let [x, y] = delta(first, order[order.len() - 1]);
    let length = x.dhypot(y);
    if length == 0.0
        || !order.iter().any(|&i| {
            let [u, v] = delta(first, i);
            (x * v - y * u).abs() > OK_PLACE * length
        })
    {
        return false;
    }
    order.windows(3).all(|w| {
        let [a, b] = delta(w[0], w[1]);
        let [c, d] = delta(w[1], w[2]);
        let product = a.dhypot(b) * c.dhypot(d);
        product > 0.0 && a * c + b * d >= (3.0_f64.sqrt() / 2.0) * product
    })
}

/// B9, B10 and B12 on one thing: its parts' centers along the row's long
/// side, at equal spacing, in progression or in beat groups.
#[allow(clippy::too_many_lines)]
fn measure_row(m: &mut Measurer<'_>, law: &str, target: &Value) {
    let thing = target["thing"].as_u64().unwrap_or_default();
    let parts = m.doc.parts_of(thing);
    if let [part] = parts.as_slice()
        && let [index] = part.as_slice()
    {
        let numbers = m.doc.numbers(*index);
        if law == "B9" && numbers.row && numbers.count >= 3 {
            m.record(
                law,
                thing,
                Some(0.0),
                "place",
                MeasureState::Ok,
                "one sentence the compiler spaces",
            );
            return;
        }
    }
    if law == "B9" && target["form"].as_str() == Some("grid") {
        m.unmeasurable(law, thing, "a grid of sentences");
        return;
    }
    let spacing = target["change"].as_str() == Some("spacing");
    let need = match law {
        "B9" => 3,
        "B10" if spacing => 3,
        "B12" => {
            target["group"]
                .as_str()
                .and_then(|group| group.parse::<usize>().ok())
                .unwrap_or(2)
                + 1
        }
        _ => 2,
    };
    if parts.len() < need {
        m.unmeasurable(law, thing, &format!("{} parts", parts.len()));
        return;
    }
    let cs: Vec<[f64; 2]> = parts
        .iter()
        .map(|part| center(m.doc.box_of(part).unwrap_or([0.5; 4])))
        .collect();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    let k = if law == "B10" {
        let toward = target["toward"].as_str().unwrap_or_default();
        let k = usize::from(!matches!(toward, "left" | "right"));
        order.sort_by(|a, z| cs[*a][k].total_cmp(&cs[*z][k]));
        if matches!(toward, "left" | "top") {
            order.reverse();
        }
        k
    } else {
        let spread = |axis: usize| {
            let values = cs.iter().map(|point| point[axis]);
            values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
        };
        let k = usize::from(spread(0) < spread(1));
        order.sort_by(|a, z| cs[*a][k].total_cmp(&cs[*z][k]));
        k
    };
    let n = order.len();
    let positions: Vec<f64> = order.iter().map(|i| cs[*i][k]).collect();
    let (first, last) = (positions[0], positions[n - 1]);
    #[allow(clippy::cast_precision_loss)]
    let count = n as f64;
    if law == "B10" && !spacing {
        let sizes: Vec<f64> = order
            .iter()
            .map(|i| extent(m.doc.box_of(&parts[*i]).unwrap_or([0.0; 4]), m.doc.units))
            .collect();
        if sizes[0] <= 0.0 {
            m.record(
                law,
                thing,
                None,
                "ratio",
                MeasureState::Unmeasurable,
                "no size",
            );
            return;
        }
        let ratio: f64 = target["ratio"]
            .as_str()
            .and_then(|ratio| ratio.parse().ok())
            .unwrap_or(GOLDEN.1);
        let q = ratio.dpowf(1.0 / (count - 1.0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let goals: Vec<f64> = (0..n).map(|i| sizes[0] * q.powi(i as i32)).collect();
        let deviation = sizes
            .iter()
            .zip(&goals)
            .filter(|(size, _)| **size > 0.0)
            .map(|(size, goal)| (size / goal - 1.0).abs())
            .fold(0.0, f64::max);
        let factors: Vec<f64> = sizes
            .iter()
            .zip(&goals)
            .map(|(size, goal)| if *size > 0.0 { goal / size } else { 1.0 })
            .collect();
        let far = factors
            .iter()
            .any(|factor| !(1.0 / FAR_SCALE..=FAR_SCALE).contains(factor));
        let scaled: Vec<(Vec<usize>, f64)> = order
            .iter()
            .zip(&factors)
            .map(|(i, factor)| (parts[*i].clone(), *factor))
            .collect();
        if deviation > OK_RATIO && smooth_row(&cs, &order, m.doc.units) {
            m.record(
                law,
                thing,
                Some(deviation),
                "ratio",
                MeasureState::Held,
                "curved row",
            );
            return;
        }
        m.settle(law, thing, Some(deviation), "ratio", OK_RATIO, far, |doc| {
            scale_parts(doc, &scaled)
        });
        return;
    }
    let goals: Vec<f64> = match law {
        "B9" => (0..n)
            .map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let i = i as f64;
                first + (last - first) * i / (count - 1.0)
            })
            .collect(),
        "B10" => {
            let ratio: f64 = target["ratio"]
                .as_str()
                .and_then(|ratio| ratio.parse().ok())
                .unwrap_or(GOLDEN.1);
            let q = ratio.dpowf(1.0 / (count - 2.0));
            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            let gaps: Vec<f64> = (0..n - 1).map(|i| q.powi(i as i32)).collect();
            let total: f64 = gaps.iter().sum();
            let mut at = first;
            let mut goals = vec![first];
            for gap in gaps {
                at += (last - first) * gap / total;
                goals.push(at);
            }
            goals
        }
        _ => {
            let size = target["group"]
                .as_str()
                .and_then(|group| group.parse::<usize>().ok())
                .unwrap_or(2)
                .max(1);
            let rests = n.div_ceil(size) - 1;
            #[allow(clippy::cast_precision_loss)]
            let step = (last - first) / ((n - 1 + rests) as f64);
            #[allow(clippy::cast_precision_loss)]
            (0..n)
                .map(|i| first + step * ((i + i / size) as f64))
                .collect()
        }
    };
    let moves: Vec<(Vec<usize>, f64, f64)> = order
        .iter()
        .zip(&goals)
        .map(|(i, goal)| {
            let mut delta = [0.0, 0.0];
            delta[k] = goal - cs[*i][k];
            (parts[*i].clone(), delta[0], delta[1])
        })
        .collect();
    let deviation = moves
        .iter()
        .map(|(_, dx, dy)| m.doc.length(*dx, *dy))
        .fold(0.0, f64::max);
    if smooth_row(&cs, &order, m.doc.units) {
        if deviation <= OK_PLACE {
            m.record(law, thing, Some(deviation), "place", MeasureState::Ok, "");
        } else {
            m.record(
                law,
                thing,
                Some(deviation),
                "place",
                MeasureState::Held,
                "curved row",
            );
        }
        return;
    }
    m.settle(
        law,
        thing,
        Some(deviation),
        "place",
        OK_PLACE,
        deviation > FAR_MOVE,
        |doc| move_parts(doc, &moves),
    );
    if law == "B12" && target["strong"].as_str() == Some("first") {
        let size = target["group"]
            .as_str()
            .and_then(|group| group.parse::<usize>().ok())
            .unwrap_or(2)
            .max(1);
        let sizes: Vec<f64> = order
            .iter()
            .map(|i| extent(m.doc.box_of(&parts[*i]).unwrap_or([0.0; 4]), m.doc.units))
            .collect();
        let mut factors = Vec::new();
        let mut worst: f64 = 0.0;
        for rank in 0..n {
            let lead = sizes[rank - rank % size];
            let goal = if rank % size == 0 {
                lead
            } else {
                GOLDEN.1 * lead
            };
            factors.push(if sizes[rank] > 0.0 {
                goal / sizes[rank]
            } else {
                1.0
            });
            if sizes[rank] > 0.0 && goal > 0.0 {
                worst = worst.max((sizes[rank] / goal - 1.0).abs());
            }
        }
        let far = factors
            .iter()
            .any(|factor| !(1.0 / FAR_SCALE..=FAR_SCALE).contains(factor));
        let scaled: Vec<(Vec<usize>, f64)> = order
            .iter()
            .zip(&factors)
            .map(|(i, factor)| (parts[*i].clone(), *factor))
            .collect();
        m.settle("B12", thing, Some(worst), "ratio", OK_RATIO, far, |doc| {
            scale_parts(doc, &scaled)
        });
    }
}

fn scale_parts(doc: &mut ThingDocument, scaled: &[(Vec<usize>, f64)]) -> Fit {
    for (part, factor) in scaled {
        let Some(b) = doc.box_of(part) else {
            return Fit::Refused;
        };
        if !doc.move_by(part, 0.0, 0.0, *factor, center(b)) {
            return Fit::Refused;
        }
    }
    Fit::Done
}

/// The things the writing request is asked again about: each far measure
/// with its target's words, each thing of the composition no sentence draws,
/// and each card's thing not written in one sentence (C1's in one or two).
#[must_use]
pub fn thing_problems(
    doc: &ThingDocument,
    records: &[LawMeasure],
    answer: &CompositionAnswer,
    language: ResolvedInstructionLanguage,
) -> Vec<ThingProblem> {
    let ja = language == ResolvedInstructionLanguage::Ja;
    let words = composition_targets(answer, language);
    let name = |thing: u64| -> String {
        let what = answer.thing(thing).map_or("", |item| {
            if item.word.is_empty() {
                item.what.as_str()
            } else {
                item.word.as_str()
            }
        });
        if ja {
            format!("物{thing}（{what}）")
        } else {
            format!("thing {thing} ({what})")
        }
    };
    let mut out = Vec::new();
    for record in records
        .iter()
        .filter(|record| record.state == MeasureState::Far)
    {
        let named = name(record.thing);
        let target = words
            .iter()
            .find(|line| line.contains(&named) && names_law(line, &record.law))
            .cloned()
            .unwrap_or_default();
        let deviation = record.deviation.unwrap_or_default();
        out.push(ThingProblem {
            thing: record.thing,
            law: record.law.clone(),
            measured: match (ja, record.unit.as_str()) {
                (true, "place") => format!("ずれ {deviation}（短辺の比）"),
                (true, _) => format!("大きさの比のずれ {deviation}"),
                (false, "place") => format!("off by {deviation} of the short side"),
                (false, _) => format!("size ratio off by {deviation}"),
            },
            target,
        });
    }
    for thing in &answer.things {
        if doc.sentences_of(thing.thing).is_empty() {
            out.push(ThingProblem {
                thing: thing.thing,
                law: String::new(),
                measured: if ja { "文が無い" } else { "no sentence" }.to_owned(),
                target: if ja {
                    format!("{}を描く。", name(thing.thing))
                } else {
                    format!("Draw {}.", name(thing.thing))
                },
            });
        }
    }
    for (law, value) in answer.chosen() {
        if !CARDS.contains(&law) {
            continue;
        }
        let most = if law == "C1" { 2 } else { 1 };
        for (thing, takes) in law_things(law, value) {
            let written = doc.sentences_of(thing).len();
            if takes != Takes::Card || written == 0 || written <= most {
                continue;
            }
            out.push(ThingProblem {
                thing,
                law: law.to_owned(),
                measured: if ja {
                    format!("{written} 文")
                } else {
                    format!("{written} sentences")
                },
                target: match (ja, most) {
                    (true, 1) => format!("{}を 1 文で書く。", name(thing)),
                    (true, _) => format!("{}を 1〜2 文で書く。", name(thing)),
                    (false, 1) => format!("Write {} in one sentence.", name(thing)),
                    (false, _) => format!("Write {} in one or two sentences.", name(thing)),
                },
            });
        }
    }
    out
}

/// Whether a target's words name the law (`B1` and not `B10`).
fn names_law(line: &str, law: &str) -> bool {
    line.match_indices(law).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + law.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

// --- the cards ---------------------------------------------------------------------------------

/// What became of one card: the law, its things, the sentences it was built
/// from, and whether the tool built it (and why not).
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CardRecord {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unit_removed: bool,
    pub law: String,
    pub things: Vec<u64>,
    pub motif: Vec<ThingSentence>,
    pub built: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

impl CardRecord {
    /// Only remove a single placed shape, never a complete arrangement.
    pub(crate) fn unused_unit(
        &self,
        lines: &[ThingSentence],
        language: ResolvedInstructionLanguage,
        definitions: &[MacroDefinition],
    ) -> Option<usize> {
        if self.law != "C2" || !self.unarranged() {
            return None;
        }
        let [unit] = self.motif.as_slice() else {
            return None;
        };
        let mut found = lines
            .iter()
            .enumerate()
            .filter(|(_, s)| self.things.contains(&s.thing));
        let (index, line) = found.next()?;
        if line != unit || found.next().is_some() {
            return None;
        }
        let locks = locks_of(definitions)?;
        let (plan, _, read) = plan_of(&line.text, language, definitions, Some(&locks))?;
        let [layer] = plan.plan.layers.as_slice() else {
            return None;
        };
        (read == [true] && layer.action == "place" && layer.count == 1).then_some(index)
    }

    pub(crate) fn unarranged(&self) -> bool {
        !self.built && self.reason != "unchanged"
    }
}

/// What a card is built on: the work's Score as the run compiles it, its
/// palette and its paper.
pub struct CardGround<'a> {
    pub palette: &'a ResolvedPaletteDto,
    pub canvas_format_id: &'a str,
    /// What the Score a card leaves may hold: the run's (`ScoreLimits::of`).
    pub limits: crate::laws::ScoreLimits,
}

/// A sentence's instruction read as a plan layer without its numbers (a
/// numeric place, two points, a turn, sizes and a colour cycle): the words a
/// layer the laws stage prints again keeps.
pub(crate) fn layer_without_numbers(instruction: &SemanticInstruction) -> Option<WorkPlanLayer> {
    let mut cleared = SemanticInstruction {
        relation: None,
        sequence: None,
        ..instruction.clone()
    };
    let entity = &mut cleared.entity;
    entity.numeric_position = None;
    entity.numeric_segment = None;
    entity.numeric_angle = None;
    entity.explicit_geometry = None;
    entity.additional_explicit_geometries.clear();
    entity.additional_width_extents.clear();
    plan_layer(&cleared)
}

/// The composed plan the laws stage reads a work's DDL as: one layer for each
/// instruction, read without its numbers (a layer that does not read takes
/// another's words: the laws print only the layers they change), and the
/// sentence each instruction is written in. `None` when an instruction is not
/// one sentence's.
fn plan_of(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    locks: Option<&[MacroLock]>,
) -> Option<(ComposedPlan, Vec<usize>, Vec<bool>)> {
    let document = NormalizedDdlDocument::new(source, language, locks?.to_vec()).ok()?;
    let compilation = compile_typed_ddl(document, definitions, None, LIMITS);
    let ast = &compilation.semantic_document.as_ref()?.ast;
    let starts: Vec<usize> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(at, _)| at + 1))
        .collect();
    let line_of = |at: usize| starts.iter().rposition(|start| *start <= at);
    let mut lines = Vec::new();
    let mut read = Vec::new();
    let mut layers: Vec<Option<WorkPlanLayer>> = Vec::new();
    for instruction in &ast.instructions {
        lines.push(line_of(instruction.entity.head.source().span.start_byte)?);
        let layer = layer_without_numbers(instruction);
        read.push(layer.is_some());
        layers.push(layer);
    }
    let any = layers.iter().flatten().next()?.clone();
    let layers: Vec<WorkPlanLayer> = layers
        .into_iter()
        .map(|layer| layer.unwrap_or_else(|| any.clone()))
        .collect();
    let count = layers.len();
    Some((
        ComposedPlan {
            plan: WorkPlan {
                ground: None,
                background: None,
                plugins: Vec::new(),
                layers,
            },
            ranges: vec![None; count],
            joints: vec![None; count],
        },
        lines,
        read,
    ))
}

// Only the writing card has an opportunity to hand placement back to the writer.
fn crowded_small_card(score: &Score, value: &Value, format: &str) -> bool {
    let Some(targets) = value["targets"].as_array() else {
        return false;
    };
    let Some(extent) = value["extent"].as_str().and_then(|s| s.parse::<f64>().ok()) else {
        return false;
    };
    let positions = layers(score);
    let mut area = 0.0;
    for target in targets {
        let count = target["count"].as_u64().unwrap_or_default();

        let Some(mark) = target["layer"]
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| positions.get(&i))
            .and_then(|v| v.first())
            .map(|&i| &score.instructions[i])
        else {
            continue;
        };
        if mark.is_outline_face()
            && let Some(m) =
                crate::laws::Units::of(format).and_then(|u| crate::laws::stroke_metrics(mark, u))
        {
            area += m.area() * f64::from(u32::try_from(count).unwrap_or(u32::MAX));
            continue;
        }
        if let Some(ring) = crate::laws::ring_area(mark) {
            area += ring * f64::from(u32::try_from(count).unwrap_or(u32::MAX));
            continue;
        }
        if crate::laws::is_line(mark.primitive) || mark.primitive == inku_score::Primitive::Arc {
            continue;
        }
        let axes = mark
            .radius
            .map(|r| 4.0 * r * r)
            .or_else(|| mark.size.map(|s| s.x * s.y))
            .unwrap_or_default();
        area += std::f64::consts::FRAC_PI_4
            * axes
            * f64::from(u32::try_from(count).unwrap_or(u32::MAX));
    }
    area > extent * extent / 2.0
}

/// A card's value with its things named as the layers of their sentences: one
/// layer a thing, or for C1 each sentence of a thing, and the layers whose
/// count stays (each sentence of a C1 thing written in two keeps its own
/// count, `counts`). `None` when a thing's sentences are not one (C1: one or
/// two) or a sentence's layer did not read.
fn card_value(
    law: &str,
    value: &Value,
    layers_of: &dyn Fn(u64) -> Vec<usize>,
    read: &[bool],
    counts: &BTreeMap<usize, u64>,
) -> Option<(Value, Vec<usize>)> {
    let layer = |thing: &Value| -> Option<usize> {
        match layers_of(thing.as_u64()?).as_slice() {
            [layer] if read[*layer] => Some(*layer),
            _ => None,
        }
    };
    let mut out: Map<String, Value> = value.as_object()?.clone();
    let mut kept = Vec::new();
    match law {
        "C1" => {
            let mut targets = Vec::new();
            for target in value["targets"].as_array()? {
                let layers = layers_of(target["thing"].as_u64()?);
                match layers.as_slice() {
                    [one] if read[*one] => {
                        targets.push(json!({"layer": one, "count": target["count"]}))
                    }
                    [_, _] if layers.iter().all(|layer| read[*layer]) => {
                        for layer in &layers {
                            targets.push(json!({"layer": layer, "count": counts.get(layer)?}));
                            kept.push(*layer);
                        }
                    }
                    _ => return None,
                }
            }
            out.insert("targets".to_owned(), Value::Array(targets));
        }
        "C3" => {
            let voices: Option<Vec<Value>> = value["voices"]
                .as_array()?
                .iter()
                .map(|thing| layer(thing).map(|layer| json!(layer)))
                .collect();
            out.insert("voices".to_owned(), Value::Array(voices?));
        }
        _ => {
            out.remove("thing");
            out.insert("layer".to_owned(), json!(layer(&value["thing"])?));
        }
    }
    Some((Value::Object(out), kept))
}

#[expect(
    clippy::too_many_arguments,
    reason = "card construction takes the shared locks along with its context"
)]
pub(crate) fn build_cards_with_locks(
    sentences: &[ThingSentence],
    head: &str,
    answer: &CompositionAnswer,
    ground: &CardGround<'_>,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    locks: Option<&[MacroLock]>,
    compile: &dyn Fn(&str) -> Option<Score>,
    previous: &[CardRecord],
) -> (Vec<ThingSentence>, Vec<CardRecord>) {
    let mut sentences = sentences.to_vec();
    let mut records = Vec::new();
    for (law, value) in answer.chosen() {
        if !CARDS.contains(&law) {
            continue;
        }
        let things: Vec<u64> = law_things(law, value)
            .into_iter()
            .filter(|(_, takes)| *takes == Takes::Card)
            .map(|(thing, _)| thing)
            .collect();
        let prior = previous
            .iter()
            .find(|card| card.law == law && card.things == things);
        if let Some(card) = prior.filter(|card| card.unarranged()) {
            records.push(card.clone());
            continue;
        }
        let motif: Vec<ThingSentence> = sentences
            .iter()
            .filter(|item| things.contains(&item.thing))
            .cloned()
            .collect();
        if law == "C4" && prior.is_some_and(|card| card.built) && motif.len() >= 2 {
            records.push(CardRecord {
                unit_removed: false,
                law: law.to_owned(),
                things,
                motif,
                built: false,
                reason: "rewritten_in_review".into(),
            });
            continue;
        }
        match build_card(
            &sentences,
            head,
            law,
            value,
            ground,
            language,
            definitions,
            locks,
            compile,
        ) {
            Ok(built) => {
                sentences = built;
                records.push(CardRecord {
                    unit_removed: false,
                    law: law.to_owned(),
                    things,
                    motif,
                    built: true,
                    reason: String::new(),
                });
            }
            Err(reason) => records.push(CardRecord {
                unit_removed: false,
                law: law.to_owned(),
                things,
                motif,
                built: false,
                reason,
            }),
        }
    }
    (sentences, records)
}

#[expect(
    clippy::too_many_arguments,
    reason = "card construction needs its source and compilation context"
)]
fn build_card(
    sentences: &[ThingSentence],
    head: &str,
    law: &'static str,
    value: &Value,
    ground: &CardGround<'_>,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    locks: Option<&[MacroLock]>,
    compile: &dyn Fn(&str) -> Option<Score>,
) -> Result<Vec<ThingSentence>, String> {
    let source = std::iter::once(head.to_owned())
        .chain(sentences.iter().map(|item| item.text.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    let (composed, lines, read) =
        plan_of(&source, language, definitions, locks).ok_or("unreadable")?;
    // The source's line of each layer, as an index of `sentences`.
    let sentence_of: Vec<Option<usize>> = lines.iter().map(|line| line.checked_sub(1)).collect();
    let layers_of = |thing: u64| -> Vec<usize> {
        sentence_of
            .iter()
            .enumerate()
            .filter(|(_, sentence)| sentence.is_some_and(|index| sentences[index].thing == thing))
            .map(|(layer, _)| layer)
            .collect()
    };
    let score = compile(&source).ok_or("not_compiled")?;
    let mut counts: BTreeMap<usize, u64> = BTreeMap::new();
    for (layer, positions) in layers(&score) {
        let marks = positions
            .iter()
            .map(|position| u64::from(count_of(&score.instructions[*position])))
            .sum();
        counts.insert(layer, marks);
    }
    let requested = value["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["count"].as_u64())
        .sum::<u64>();
    let (value, kept) =
        card_value(law, value, &layers_of, &read, &counts).ok_or("not_one_sentence")?;
    if law == "C1" && requested <= 9 && crowded_small_card(&score, &value, ground.canvas_format_id)
    {
        return Err("crowded_marks".into());
    }
    let context = LawsContext::new_with_plugins(
        score,
        &composed,
        ground.palette,
        ground.canvas_format_id,
        &crate::prompts::work_plan_plugins(definitions.iter()),
        ground.limits,
    )
    .ok_or("laws_context")?;
    let kept: Vec<Value> = kept
        .into_iter()
        .map(|layer| json!({"layer": layer, "words": ""}))
        .collect();
    let answer = json!({
        "main_law": law,
        "description_counts": kept,
        "laws": {law: value},
        "reason": "",
    });
    let chosen =
        apply_cards(&answer, &context, &composed).map_err(|refusal| refusal.code.to_owned())?;
    let print = &chosen.print;
    let plugins = crate::prompts::work_plan_plugins(definitions.iter());
    // The printed layers of each changed composed layer, in print order.
    let mut printed: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (at, composed_layer) in print.composed.iter().enumerate() {
        if !print.changed.contains(composed_layer) {
            continue;
        }
        let original = sentence_of[*composed_layer]
            .and_then(|i| sentences.get(i))
            .ok_or("missing_source")?;
        let mut layer = print.plan.layers[at].clone();
        let mut numeric = print.numeric[at].clone();
        if let Some(p) =
            inku_ddl::numeric_range::placement_phrase::phrases(&original.text, language)
                .find(|p| !p.angle)
            && let Some(place) = numeric.as_mut().and_then(|n| n.place.take())
        {
            let doc = NormalizedDdlDocument::new(
                original.text.clone(),
                language,
                locks.ok_or("unreadable")?.to_vec(),
            )
            .ok()
            .ok_or("unreadable")?;
            let written = inku_ddl::placement_record::written(&doc);
            let previous = written
                .iter()
                .find(|q| q.span == p.span)
                .ok_or("missing_place")?;
            let mut phrase = inku_ddl::work_plan_phrase::PlanPhrase {
                kind: previous.kind.into(),
                numbers: previous
                    .number_spans
                    .iter()
                    .map(|span| original.text[span.start_byte..span.end_byte].to_owned())
                    .collect(),
                words: previous.words.clone(),
                law: true,
                ..Default::default()
            };
            crate::machine::plan_places::write_position(&mut phrase, place);
            layer.place = Some(phrase);
        }
        let text = print_work_plan_with_numbers(
            &WorkPlan {
                ground: None,
                background: None,
                plugins: Vec::new(),
                layers: vec![layer],
            },
            language,
            &plugins,
            &[print.ranges[at].clone()],
            &[None],
            &[numeric],
        );
        printed.entry(*composed_layer).or_default().push(text);
    }
    if printed.is_empty() {
        return Err("unchanged".to_owned());
    }
    let mut out = Vec::new();
    for (index, item) in sentences.iter().enumerate() {
        let layer = sentence_of
            .iter()
            .position(|sentence| *sentence == Some(index));
        match layer.and_then(|layer| printed.get(&layer)) {
            Some(lines) => out.extend(lines.iter().map(|text| ThingSentence {
                thing: item.thing,
                text: text.clone(),
            })),
            None => out.push(item.clone()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guide_answer(kind: &str, at: &str, span: &str) -> CompositionAnswer {
        serde_json::from_value(json!({
            "thesis":"x","form":"bands",
            "things":[{"thing":1,"what":"岸","role":"field","kind":kind,"quote":"岸"}],
            "main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":at,"span":span}]}},"reason":"r"
        }))
        .unwrap()
    }

    fn fit_segments(
        lines: &[[f64; 4]],
        at: &str,
        span: &str,
        units: [f64; 2],
    ) -> (LawMeasure, Vec<Vec<f64>>) {
        let written: Vec<_> = lines
            .iter()
            .map(|[x, y, u, v]| {
                format!("画面の横{x}、縦{y}から横{u}、縦{v}まで、黒の細い線を引く。")
            })
            .collect();
        let items: Vec<_> = written.iter().map(|s| (1, s.as_str())).collect();
        let mut doc =
            ThingDocument::new(&sentences(&items), ResolvedInstructionLanguage::Ja, units);
        let record = measure(&mut doc, &guide_answer("line", at, span), true).remove(0);
        (
            record,
            (0..lines.len())
                .map(|i| doc.numbers(i).values.clone())
                .collect(),
        )
    }

    #[test]
    fn only_a_refused_single_pattern_unit_can_be_removed() {
        for (text, eligible) in [
            (
                "place one yellow gouache thick empty sides 6 polygon diameter 0.125 rotated 30.0 degrees at horizontal 0.5, vertical 0.5.",
                true,
            ),
            ("tile 20 red squares.", false),
            ("place two blue circles.", false),
            ("place one red circle and one blue circle.", false),
        ] {
            let lines = sentences(&[(1, text), (2, "place one red circle.")]);
            let mut card:CardRecord=serde_json::from_value(json!({"law":"C2","things":[1],"motif":[lines[0]],"built":false,"reason":"too_many_instructions"})).unwrap();
            assert!(!card.unit_removed);
            assert_eq!(
                card.unused_unit(&lines, ResolvedInstructionLanguage::En, &[])
                    .is_some(),
                eligible,
                "{text}"
            );
            card.reason = "unchanged".into();
            assert!(
                card.unused_unit(&lines, ResolvedInstructionLanguage::En, &[])
                    .is_none()
            );
        }
    }

    #[test]
    fn pattern_instruction_budget_retries_one_step_only() {
        let mut lines = sentences(&[(
            1,
            "place one blue gouache flat square width 0.125, height 0.125 at horizontal 0.5, vertical 0.5.",
        )]);
        lines.extend((0..58).map(|_| ThingSentence {
            thing: 0,
            text: "place one red circle diameter 0.02 at horizontal 0.1, vertical 0.1.".into(),
        }));
        let run = |pattern, colors| {
            rhythm_card(
                &lines,
                "Aspect ratio 1:1.",
                ResolvedInstructionLanguage::En,
                "square",
                "C2",
                json!({"thing":1,"area":"whole","pattern":pattern,"unit":"1/8","colors":colors}),
            )
        };
        let pie = run("ichimatsu", json!(["blue", "white"])).unwrap();
        assert_eq!(pie.len(), 1);
        assert!(
            pie[0].text.contains("49") && pie[0].text.contains("0.142856"),
            "{pie:?}"
        );
        assert_eq!(
            run("kikko", json!(["yellow"])).unwrap_err(),
            "too_many_instructions"
        );
    }

    #[test]
    fn dense_card_refuses_only_small_crowded_sets() {
        let run = |count, diameter| {
            let text = format!(
                "scatter {count} blue pen circles diameter {diameter} in the range horizontal 0.1 to 0.4, vertical 0.1 to 0.4."
            );
            rhythm_card(
                &sentences(&[(1, &text)]),
                "Aspect ratio 1:1.",
                ResolvedInstructionLanguage::En,
                "square",
                "C1",
                json!({"targets":[{"thing":1,"count":count}],"spot":"center","extent":"0.25"}),
            )
        };
        assert_eq!(run(9, "0.066491").unwrap_err(), "crowded_marks");
        assert!(run(9, "0.066490").is_ok());
        assert!(run(10, "0.1").is_ok());
    }

    #[test]
    fn guides_translate_a_whole_path_including_the_closing_point() {
        for line in [
            "「岸」（横0.2、縦0.4から横0.6、縦0.4から横0.6、縦0.6から横0.2、縦0.4まで）に、赤のガッシュの塗りの線を1本引く。",
            "「川」（横0.2、縦0.4から横0.6、縦0.4から横0.6、縦0.6まで）に、幅0.1の青の水彩の線を1本引く。",
        ] {
            for span in ["edge", "full"] {
                let mut doc = ThingDocument::new(
                    &sentences(&[(1, line)]),
                    ResolvedInstructionLanguage::Ja,
                    [1., 1.],
                );
                let before = doc.numbers(0).values.clone();
                assert!(before.len() > 4);
                measure(&mut doc, &guide_answer("line", "line_top", span), true);
                let after = &doc.numbers(0).values;
                assert_ne!(&before, after);
                assert_eq!(before.len(), after.len());
                for (k, (a, b)) in before.iter().zip(after).enumerate() {
                    assert!(
                        (a - b - (before[k % 2] - after[k % 2])).abs() < 1e-6,
                        "{line} {after:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn paper_edges_keep_direction_and_ignore_the_long_side_when_testing_distance() {
        for units in [[1., 1.], [16. / 9., 1.], [1., 16. / 9.]] {
            for (at, line, want) in [
                (
                    "line_top",
                    [0.882, 0.4, 0.118, 0.4],
                    [1., 0.381966, 0., 0.381966],
                ),
                (
                    "line_left",
                    [0.4, 0.118, 0.4, 0.882],
                    [0.381966, 0., 0.381966, 1.],
                ),
            ] {
                let (record, values) = fit_segments(&[line], at, "edge", units);
                assert_eq!(record.state, MeasureState::Fitted, "{record:?}");
                assert_eq!(values[0], want);
            }
            for line in [[0.118, 0.54, 0.882, 0.54], [0.2, 0.38, 0.8, 0.38]] {
                assert_eq!(
                    fit_segments(&[line], "line_top", "edge", units).0.state,
                    MeasureState::Far
                );
            }
        }
        let line = [0.05, 0.42, 0.95, 0.42];
        for (span, a, b) in [("full", 0.118, 0.882), ("current", 0.05, 0.95)] {
            assert_eq!(
                fit_segments(&[line], "line_top", span, [1., 1.]).1[0],
                [a, 0.381966, b, 0.381966]
            );
        }
    }

    #[test]
    fn paper_edges_preserve_overprinting_and_both_tight_and_wide_bundles() {
        for (gap, y) in [(0., 0.4), (0.009, 0.409), (0.04, 0.44)] {
            let lines = [[0.118, 0.4, 0.882, 0.4], [0.118, y, 0.882, y]];
            let (record, values) = fit_segments(&lines, "line_top", "edge", [1., 1.]);
            assert_eq!(record.state, MeasureState::Fitted);
            for (v, y) in values
                .iter()
                .zip([0.381966 - gap / 2., 0.381966 + gap / 2.])
            {
                assert_eq!([v[0], v[2]], [0., 1.]);
                assert!((v[1] - y).abs() < 1e-6 && (v[3] - y).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn paper_edges_preserve_joints_and_relative_highlight_length() {
        let lines = [
            [0.1, 0.4, 0.3, 0.44],
            [0.3, 0.44, 0.7, 0.36],
            [0.7, 0.36, 0.9, 0.4],
            [0.3, 0.4, 0.5, 0.4],
        ];
        let (record, v) = fit_segments(&lines, "line_top", "edge", [1., 1.]);
        assert_eq!(record.state, MeasureState::Fitted);
        assert_eq!(v[0], [0., 0.381966, 0.25, 0.421966]);
        assert_eq!(v[0][2..], v[1][..2]);
        assert_eq!(v[1][2..], v[2][..2]);
        assert_eq!(v[2], [0.75, 0.341966, 1., 0.381966]);
        assert_eq!(v[3], [0.25, 0.381966, 0.5, 0.381966]);
    }

    #[test]
    fn paper_edges_leave_a_complete_or_interrupted_horizon_alone() {
        let line = |a, b| [a, 0.381966, b, 0.381966];
        for lines in [
            vec![line(0., 1.)],
            vec![line(0., 1.), line(0.2, 0.4)],
            vec![line(0., 0.38), line(0.62, 1.)],
        ] {
            let (record, v) = fit_segments(&lines, "line_top", "edge", [1., 1.]);
            assert_eq!(record.state, MeasureState::Ok);
            assert_eq!(record.deviation, Some(0.));
            assert_eq!(v, lines);
        }
    }

    #[test]
    fn paper_edges_move_an_arc_or_mixed_thing_as_a_unit() {
        let arc = "画面の横0.5、縦0.45の位置に、弦長0.32、矢高0.08の黒の弧を1個置く。";
        let line = "画面の横0.1、縦0.45から横0.9、縦0.45まで、黒の細い線を引く。";
        for lines in [vec![(1, arc)], vec![(1, arc), (1, line)]] {
            let mut doc = placed(&lines);
            let records = measure(&mut doc, &guide_answer("line", "line_top", "edge"), true);
            assert_eq!(records[0].state, MeasureState::Fitted, "{records:?}");
            assert_eq!(doc.numbers(0).values, [0.5, 0.381966]);
            assert!(doc.sentences()[0].text.contains("弦長0.32、矢高0.08"));
            if lines.len() == 2 {
                assert_eq!(doc.numbers(1).values, [0.1, 0.381966, 0.9, 0.381966]);
            }
        }
    }

    #[test]
    fn paper_edges_fall_back_to_margins_for_a_row() {
        let fit = |span| {
            let mut doc = placed(&[
                (
                    1,
                    "画面の横0.12、縦0.45の位置に、直径0.04の黒の円を1個置く。",
                ),
                (
                    1,
                    "画面の横0.88、縦0.45の位置に、直径0.04の黒の円を1個置く。",
                ),
            ]);
            let a = guide_answer("row", "line_top", span);
            let result = measure(&mut doc, &a, true);
            assert_eq!(result[0].state, MeasureState::Fitted);
            assert_eq!(doc.numbers(0).values, [0.118, 0.381966]);
            assert_eq!(doc.numbers(1).values, [0.882, 0.381966]);
            composition_targets(&a, ResolvedInstructionLanguage::Ja)
        };
        assert_eq!(fit("edge"), fit("full"));
    }

    #[test]
    fn object_word_has_the_numeric_place_of_its_square() {
        let definition = MacroDefinition::from_json(
            &json!({
                "schema":"inku.macro-definition.v2", "namespace":"TestObject", "id":"Boat",
                "names":{"ja":["舟"],"en":["boat"]}, "kind":"object", "aspect":"2:1",
                "counter":"general", "version":"1.0.0", "parameters":{}, "components":{},
                "body":[{"op":"emit","binding":"hull","fields":{
                    "shape":{"expr":"semantic_ref","category":"shape","id":"arc"},
                    "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
                    "color":{"expr":"semantic_ref","category":"color","id":"green"},
                    "position_x":{"expr":"exact_decimal","value":"0.5"},
                    "position_y":{"expr":"exact_decimal","value":"0.5"},
                    "chord":{"expr":"exact_decimal","value":"0.6"},
                    "sagitta":{"expr":"exact_decimal","value":"0.2"}
                }}]
            })
            .to_string(),
        )
        .unwrap();
        let object = parse_with_definitions(
            "画面の横0.3、縦0.7の位置に、一辺0.2の｛舟｝を置く。",
            ResolvedInstructionLanguage::Ja,
            std::slice::from_ref(&definition),
        )
        .expect("numeric object");
        assert_eq!(object.kind, PlaceKind::Point);
        assert_eq!(object.values, vec![0.3, 0.7]);
        assert_eq!(object.sizes["side"].0, 0.2);
        let range = parse_with_definitions(
            "画面の横0.2〜0.8、縦0.6〜0.7の範囲に、一辺0.1の｛舟｝を5個並べる。",
            ResolvedInstructionLanguage::Ja,
            std::slice::from_ref(&definition),
        )
        .expect("numeric object range");
        assert_eq!(range.kind, PlaceKind::Range);
        let english = parse_with_definitions(
            "place one {boat} width 0.12, height 0.05 at horizontal 0.28, vertical 0.62.",
            ResolvedInstructionLanguage::En,
            &[definition],
        )
        .expect("English numeric object");
        assert_eq!(english.values, vec![0.28, 0.62]);
    }

    fn sentences(items: &[(u64, &str)]) -> Vec<ThingSentence> {
        items
            .iter()
            .map(|(thing, text)| ThingSentence {
                thing: *thing,
                text: (*text).to_owned(),
            })
            .collect()
    }

    #[test]
    fn fitting_preserves_unmoved_components_only_where_required() {
        for (place, expected) in [
            (
                "「空」（横0.1〜1/3、縦０．６〜0.9）に",
                "「空」（横0.1〜1/3、縦0.5〜0.8）に",
            ),
            (
                "画面の横0.1〜1/3、縦0.6〜0.9の範囲に",
                "画面の横0.1〜1/3、縦0.5〜0.8の範囲に",
            ),
            (
                "画面の横0.1〜1、縦0.6〜0.9の範囲に",
                "画面の横0.1〜1.0、縦0.5〜0.8の範囲に",
            ),
        ] {
            let suffix = "、直径0.05の黒の点を30個散らす。";
            let line = format!("{place}{suffix}");
            let n = parse(&line, ResolvedInstructionLanguage::Ja).unwrap();
            let moved = super::moved_values(&n, 0.0, -0.1, 1.0, [0.0, 0.0]);
            assert_eq!(
                super::rewritten(&line, &n, Some(&moved), None),
                format!("{expected}{suffix}")
            );
        }
    }
    #[test]
    fn a_sentence_is_read_with_the_places_of_its_numbers() {
        let line = "画面の横0.0〜0.3、縦0.2〜1.0の範囲に、直径0.05の黒の点を30個散らす。";
        let numbers = parse(line, ResolvedInstructionLanguage::Ja).expect("a numeric range");
        assert_eq!(numbers.kind, PlaceKind::Range);
        assert_eq!(numbers.values, vec![0.0, 0.3, 0.2, 1.0]);
        let texts: Vec<&str> = numbers.spans.iter().map(|(a, z)| &line[*a..*z]).collect();
        assert_eq!(texts, vec!["0.0", "0.3", "0.2", "1.0"]);
        assert_eq!(numbers.sizes["diameter"].0, 0.05);
        let point = parse(
            "画面の横0.5、縦0.4の位置に、直径0.3の紫の塗りの円を1個置く。",
            ResolvedInstructionLanguage::Ja,
        )
        .expect("a numeric point");
        assert_eq!(point.kind, PlaceKind::Point);
        assert_eq!(point.values, vec![0.5, 0.4]);
        assert!(parse("背景を白で埋める。", ResolvedInstructionLanguage::Ja).is_none());
    }

    #[test]
    fn a_thing_a_little_off_is_fitted_and_a_far_one_is_named() {
        let answer: CompositionAnswer = serde_json::from_value(json!({
            "thesis": "x", "form": "one_corner",
            "things": [{"thing": 1, "what": "円", "role": "focal", "kind": "cluster", "quote": "円"},
                       {"thing": 2, "what": "月", "role": "accent", "kind": "cluster", "quote": "月"}],
            "main_law": "B1",
            "laws": {"B1": {"targets": [{"thing": 1, "at": "point_ul"}, {"thing": 2, "at": "point_lr"}]}},
            "reason": "r"
        }))
        .unwrap();
        let written = sentences(&[
            (0, "背景を白で埋める。"),
            (
                1,
                "画面の横0.42、縦0.40の位置に、直径0.1の黒の塗りの円を1個置く。",
            ),
            (
                2,
                "画面の横0.2、縦0.2の位置に、直径0.1の黄の塗りの円を1個置く。",
            ),
        ]);
        let mut doc = ThingDocument::new(&written, ResolvedInstructionLanguage::Ja, [1.0, 1.0]);
        let records = measure(&mut doc, &answer, true);
        assert_eq!(records[0].state, MeasureState::Fitted);
        assert_eq!(records[1].state, MeasureState::Far);
        let fitted = doc.sentences();
        assert_eq!(
            fitted[1].text,
            "画面の横0.381966、縦0.381966の位置に、直径0.1の黒の塗りの円を1個置く。"
        );
        assert_eq!(fitted[2].text, written[2].text);
        let problems = thing_problems(&doc, &records, &answer, ResolvedInstructionLanguage::Ja);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].thing, 2);
        assert!(problems[0].target.contains("物2（月）"), "{problems:?}");
        let mut word_answer = answer.clone();
        word_answer.things[1].word = "｛満月｝".into();
        let problems = thing_problems(
            &doc,
            &records,
            &word_answer,
            ResolvedInstructionLanguage::Ja,
        );
        assert!(
            problems[0].target.contains("物2（｛満月｝）"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_bundle_of_lines_goes_onto_the_law_line_by_its_center() {
        let answer: CompositionAnswer = serde_json::from_value(json!({
            "thesis": "x", "form": "bands",
            "things": [{"thing": 1, "what": "潮の線", "role": "field", "kind": "line", "quote": "潮"}],
            "main_law": "B1",
            "laws": {"B1": {"targets": [{"thing": 1, "at": "line_bottom", "span": "current"}]}},
            "reason": "r"
        }))
        .unwrap();
        let written = sentences(&[
            (
                1,
                "画面の横0.2、縦0.58から横0.8、縦0.58まで、黒の細い線を引く。",
            ),
            (
                1,
                "画面の横0.2、縦0.62から横0.8、縦0.62まで、黒の細い線を引く。",
            ),
            (
                1,
                "画面の横0.2、縦0.66から横0.8、縦0.66まで、黒の細い線を引く。",
            ),
        ]);
        let mut doc = ThingDocument::new(&written, ResolvedInstructionLanguage::Ja, [1.0, 1.0]);
        let records = measure(&mut doc, &answer, true);
        assert_eq!(records[0].state, MeasureState::Ok, "{records:?}");
        let mut low = ThingDocument::new(
            &sentences(&[
                (
                    1,
                    "画面の横0.2、縦0.62から横0.8、縦0.62まで、黒の細い線を引く。",
                ),
                (
                    1,
                    "画面の横0.2、縦0.66から横0.8、縦0.66まで、黒の細い線を引く。",
                ),
                (
                    1,
                    "画面の横0.2、縦0.70から横0.8、縦0.70まで、黒の細い線を引く。",
                ),
            ]),
            ResolvedInstructionLanguage::Ja,
            [1.0, 1.0],
        );
        let records = measure(&mut low, &answer, true);
        assert_eq!(records[0].state, MeasureState::Fitted, "{records:?}");
        let ys: Vec<String> = low
            .sentences()
            .iter()
            .map(|item| item.text.clone())
            .collect();
        assert!(ys[1].contains("縦0.618034から"), "{ys:?}");
    }

    fn placed(lines: &[(u64, &str)]) -> ThingDocument {
        ThingDocument::new(&sentences(lines), ResolvedInstructionLanguage::Ja, [1., 1.])
    }

    fn disc(x: f64, y: f64, d: f64) -> String {
        format!("「物」（横{x}、縦{y}）に、直径{d}の黒の塗りの円を1個置く。")
    }

    fn two_things(law: &str, rule: Value) -> CompositionAnswer {
        serde_json::from_value(json!({
            "thesis":"x","form":"one_corner","things":[
                {"thing":1,"what":"気球","role":"focal","kind":"cluster","quote":"気球"},
                {"thing":2,"what":"籠","role":"secondary","kind":"cluster","quote":"籠"}],
            "main_law":law,"laws":{(law):rule},"reason":"r"
        }))
        .unwrap()
    }

    /// A fit neither parts what met nor covers what stood apart; it leaves the
    /// thing as written and says so.
    #[test]
    fn a_fit_that_changes_what_meets_is_held() {
        let up_left = json!({"targets":[{"thing":1,"at":"point_ul"}]});
        let b1 = two_things("B1", up_left);
        let balloon = disc(0.45, 0.381966, 0.2);
        // Another thing's basket hangs from the balloon.
        let basket = disc(0.57, 0.381966, 0.04);
        // A small thing stands clear, where the balloon would go.
        let bird = disc(0.3, 0.381966, 0.04);
        for (other, moved) in [
            (basket.as_str(), false),
            (bird.as_str(), false),
            // Clear of the balloon before and after.
            (&disc(0.8, 0.8, 0.04), true),
            // The ground the balloon stands on does not count.
            (
                "「地」（横0.72、縦0.5）に、幅0.52、高さ0.9の黒の塗りの四角を1個置く。",
                true,
            ),
        ] {
            let lines = [(1, balloon.as_str()), (2, other)];
            let mut doc = placed(&lines);
            let records = measure(&mut doc, &b1, true);
            assert_eq!(records.len(), 1);
            if moved {
                assert_eq!(records[0].state, MeasureState::Fitted, "{other}");
                assert!((doc.numbers(0).values[0] - 0.381966).abs() < 1e-6);
            } else {
                assert_eq!(records[0].state, MeasureState::Held, "{other}");
                assert!((records[0].deviation.unwrap() - 0.068).abs() < 1e-3);
                assert_eq!(doc.lines, placed(&lines).lines);
                assert!(doc.writers.is_empty());
            }
        }
        assert_eq!(json!(MeasureState::Held), json!("held"));
    }

    /// Things a law moves together keep their contact and are both fitted;
    /// when only one of them can follow, neither moves.
    #[test]
    fn things_moved_together_by_one_law_keep_their_contact() {
        let b1 = two_things(
            "B1",
            json!({"targets":[{"thing":1,"at":"line_left"},{"thing":2,"at":"line_left"}]}),
        );
        for (basket, state) in [(0.45, MeasureState::Fitted), (0.55, MeasureState::Held)] {
            let lines = [disc(0.45, 0.4, 0.2), disc(basket, 0.5, 0.04)];
            let lines = [(1, lines[0].as_str()), (2, lines[1].as_str())];
            let mut doc = placed(&lines);
            let records = measure(&mut doc, &b1, true);
            assert!(records.iter().any(|r| r.state == state), "{records:?}");
            if state == MeasureState::Fitted {
                assert!(records.iter().all(|r| r.state == state), "{records:?}");
                assert!((doc.numbers(0).values[0] - 0.381966).abs() < 1e-6);
                assert!((doc.numbers(1).values[0] - 0.381966).abs() < 1e-6);
            }
        }
    }

    /// Two frames side by side, each over a quarter of the canvas or near it,
    /// are not laid over one another by B8.
    #[test]
    fn frames_that_only_touch_are_not_laid_over_one_another() {
        let b8 = two_things("B8", json!({"targets":[{"thing":1,"axis":"vertical"}]}));
        let frame = |x: f64, w: f64| {
            format!("「枠」（横{x}、縦0.5）に、幅{w}、高さ0.8の黒の塗りの四角を1個置く。")
        };
        let lines = [frame(0.25, 0.4), frame(0.7, 0.5)];
        let lines = [(1, lines[0].as_str()), (1, lines[1].as_str())];
        let mut doc = placed(&lines);
        assert_eq!(measure(&mut doc, &b8, true)[0].state, MeasureState::Held);
        assert_eq!(doc.lines, placed(&lines).lines);
    }

    /// A head and a body that touch are not drawn to either side of B8's axis;
    /// a row of houses that stand apart is still set at even steps.
    #[test]
    fn touching_parts_stay_together_and_a_row_apart_is_still_spaced() {
        let b8 = two_things("B8", json!({"targets":[{"thing":1,"axis":"vertical"}]}));
        let lines = [(1, disc(0.46, 0.4, 0.1)), (1, disc(0.52, 0.5, 0.14))];
        let lines: Vec<(u64, &str)> = lines.iter().map(|(t, l)| (*t, l.as_str())).collect();
        let mut doc = placed(&lines);
        assert_eq!(doc.parts_of(1).len(), 2);
        assert_eq!(measure(&mut doc, &b8, true)[0].state, MeasureState::Held);
        assert_eq!(doc.lines, placed(&lines).lines);

        let b9 = two_things("B9", json!({"targets":[{"thing":1}]}));
        let row = [0.2, 0.46, 0.8].map(|x| disc(x, 0.5, 0.05));
        let row: Vec<(u64, &str)> = row.iter().map(|line| (1, line.as_str())).collect();
        let mut doc = placed(&row);
        assert_eq!(measure(&mut doc, &b9, true)[0].state, MeasureState::Fitted);
        assert!((doc.numbers(1).values[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn b8_uses_the_nearest_triangle_center_in_paper_units() {
        use MeasureState::{Far, Fitted, Ok};
        let square = [1., 1.];
        let portrait = [1., 2.];
        for ([w, h, x, y], angle, units, axis, state, deviation, goal) in [
            (
                [0.335705, 0.290729, 0.5, 0.451545],
                0,
                square,
                "both",
                Ok,
                0.,
                0.451545,
            ),
            (
                [0.34999, 0.3031, 0.5, 0.449483],
                0,
                square,
                "both",
                Ok,
                0.,
                0.449483,
            ),
            (
                [0.357133, 0.309286, 0.5, 0.448452],
                0,
                square,
                "both",
                Ok,
                0.,
                0.448452,
            ),
            ([0.4, 0.2, 0.5, 0.5], 0, square, "both", Ok, 0., 0.5),
            // A wide triangle's circumcenter lies 0.1 below its box center.
            ([0.4, 0.2, 0.5, 0.3], 0, square, "both", Fitted, 0.1, 0.4),
            ([0.4, 0.2, 0.5, 0.2], 0, square, "both", Far, 0.2, 0.2),
            (
                [0.4, 0.2, 0.3, 0.55],
                180,
                portrait,
                "horizontal",
                Ok,
                0.,
                0.55,
            ),
            ([0.4, 0.2, 0.6, 0.3], 90, portrait, "vertical", Ok, 0., 0.3),
            ([0.2, 0.3, 0.5, 0.45], 0, square, "both", Ok, 0., 0.45),
            // The centroid and box center are equidistant. Prefer the box.
            (
                [0.4, 0.3, 0.5, 0.475],
                0,
                square,
                "both",
                Fitted,
                0.025,
                0.5,
            ),
        ] {
            let line = format!(
                "place one red triangle width {w}, height {h} rotated {angle} degrees at horizontal {x}, vertical {y}."
            );
            let b8 = two_things("B8", json!({"targets":[{"thing":1,"axis":axis}]}));
            let mut doc = ThingDocument::new(
                &sentences(&[(1, &line)]),
                ResolvedInstructionLanguage::En,
                units,
            );
            let r = measure(&mut doc, &b8, true);
            assert_eq!(r[0].state, state, "{line} {r:?}");
            assert!(
                (r[0].deviation.unwrap() - deviation).abs() < 1e-6,
                "{line} {r:?}"
            );
            assert!((doc.numbers(0).values[1] - goal).abs() < 1e-6);
            if state != MeasureState::Fitted {
                assert_eq!(doc.lines, [line]);
            }
        }
    }

    #[test]
    fn b8_keeps_the_box_center_for_a_composite_thing() {
        let b8 = two_things("B8", json!({"targets":[{"thing":1,"axis":"both"}]}));
        let lines = sentences(&[
            (
                1,
                "place one red triangle width 0.4, height 0.2 at horizontal 0.5, vertical 0.4.",
            ),
            (
                1,
                "place one black circle diameter 0.01 at horizontal 0.5, vertical 0.4.",
            ),
        ]);
        let mut doc = ThingDocument::new(&lines, ResolvedInstructionLanguage::En, [1., 1.]);
        assert_eq!(measure(&mut doc, &b8, true)[0].state, MeasureState::Fitted);
        for i in 0..2 {
            assert!((doc.numbers(i).values[1] - 0.5).abs() < 1e-6);
        }
    }

    /// Two parts symmetric about B8's axis, or both on it, stand as they are;
    /// two that are neither go to 0.382 and 0.618.
    #[test]
    fn a_symmetric_pair_is_not_moved() {
        for (axis, a, b, state) in [
            ("vertical", (0.3, 0.5), (0.7, 0.5), MeasureState::Ok),
            ("horizontal", (0.5, 0.3), (0.5, 0.7), MeasureState::Ok),
            ("vertical", (0.5, 0.25), (0.51, 0.7), MeasureState::Ok),
            ("horizontal", (0.25, 0.5), (0.7, 0.51), MeasureState::Ok),
            ("vertical", (0.3, 0.5), (0.6, 0.5), MeasureState::Fitted),
            ("vertical", (0.35, 0.45), (0.65, 0.55), MeasureState::Fitted),
        ] {
            let b8 = two_things("B8", json!({"targets":[{"thing":1,"axis":axis}]}));
            let (a, b) = (disc(a.0, a.1, 0.1), disc(b.0, b.1, 0.1));
            let lines = [(1, a.as_str()), (1, b.as_str())];
            let mut doc = placed(&lines);
            assert_eq!(
                measure(&mut doc, &b8, true)[0].state,
                state,
                "{axis} {a} {b}"
            );
            if state == MeasureState::Ok {
                assert_eq!(doc.lines, placed(&lines).lines);
            } else {
                assert!((doc.numbers(0).values[0] - GOLDEN.0).abs() < 1e-6);
                assert!((doc.numbers(1).values[0] - GOLDEN.1).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn placement_units_and_idempotence() {
        for units in [[1., 1.], [2., 1.], [1., 2.]] {
            let off = deviation_of(&[0., 0., 0.04 / units[0], 0.03 / units[1]], &[0.; 4], units);
            assert!((off - 0.05).abs() < 1e-12);
            let mut answer:CompositionAnswer=serde_json::from_value(json!({
                "thesis":"x","form":"one_corner","things":[{"thing":1,"what":"円","role":"focal","kind":"cluster","quote":"円"}],
                "main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"r"
            })).unwrap();
            let line = "「左上」（横2/5、縦０．４）に、直径0.1の黒の塗りの円を1個置く。";
            let make = |items: &[(u64, &str)]| {
                ThingDocument::new(&sentences(items), ResolvedInstructionLanguage::Ja, units)
            };
            let mut doc = make(&[(1, line)]);
            measure(&mut doc, &answer, false);
            assert_eq!(doc.lines[0], line);
            assert_eq!(
                measure(&mut doc, &answer, true)[0].state,
                MeasureState::Fitted
            );
            let once = doc.lines.clone();
            assert_eq!(
                once[0],
                line.replace("2/5", "0.381966")
                    .replace("０．４", "0.381966")
            );
            assert_eq!(measure(&mut doc, &answer, true)[0].state, MeasureState::Ok);
            assert_eq!(doc.lines, once);
            let mut partial = make(&[(1, line), (1, "「右」（）に、赤い円を1個置く。")]);
            assert_eq!(
                measure(&mut partial, &answer, true)[0].state,
                MeasureState::Unmeasurable
            );
            answer.laws.clear();
            let mut no_law = make(&[(1, line)]);
            measure(&mut no_law, &answer, true);
            assert_eq!(no_law.lines[0], line);
        }
    }

    #[test]
    fn curved_rows_survive_measurement_and_refit() {
        for (name, law, points, state) in [
            (
                "lane",
                "B9",
                &[
                    [0.340905, 0.965458],
                    [0.348126, 0.896753],
                    [0.362489, 0.829179],
                    [0.383837, 0.763477],
                    [0.411936, 0.700366],
                    [0.446477, 0.640538],
                    [0.487084, 0.584649],
                    [0.53331, 0.53331],
                    [0.584649, 0.487084],
                    [0.640538, 0.446477],
                    [0.700366, 0.411936],
                    [0.763477, 0.383837],
                    [0.829179, 0.362489],
                    [0.896753, 0.348126],
                    [0.965458, 0.340905],
                ] as &[[f64; 2]],
                MeasureState::Held,
            ),
            (
                "swing",
                "B9",
                &[
                    [0.211, 0.539667],
                    [0.089, 0.539667],
                    [0.329, 0.539667],
                    [0.451, 0.539667],
                    [0.27, 0.746],
                ] as &[[f64; 2]],
                MeasureState::Fitted,
            ),
            (
                "footprints",
                "B10",
                &[
                    [0.009, 0.978],
                    [0.0835, 0.9741],
                    [0.1538, 0.963],
                    [0.2193, 0.9454],
                    [0.2796, 0.9223],
                    [0.3345, 0.8944],
                    [0.3843, 0.8632],
                    [0.429, 0.8296],
                    [0.4686, 0.7939],
                    [0.5039, 0.7573],
                    [0.535, 0.7202],
                    [0.5621, 0.6829],
                    [0.5854, 0.6456],
                    [0.6051, 0.6085],
                    [0.622, 0.5723],
                    [0.6363, 0.537],
                    [0.6481, 0.5027],
                    [0.6576, 0.4695],
                    [0.665, 0.4374],
                    [0.6705, 0.4064],
                    [0.6741, 0.3767],
                    [0.6761, 0.3483],
                ] as &[[f64; 2]],
                MeasureState::Held,
            ),
            (
                "sparrows",
                "B9",
                &[[0.80725, 0.4215], [0.8095, 0.4645], [0.9025, 0.4675]] as &[[f64; 2]],
                MeasureState::Fitted,
            ),
            (
                "pencils",
                "B9",
                &[
                    [0.305, 0.25],
                    [0.825, 0.25],
                    [0.63, 0.855],
                    [0.11, 0.65],
                    [0.24, 0.65],
                    [0.37, 0.65],
                    [0.5, 0.65],
                    [0.63, 0.9525],
                    [0.76, 0.65],
                    [0.89, 0.65],
                ] as &[[f64; 2]],
                MeasureState::Fitted,
            ),
        ] {
            let answer:CompositionAnswer=serde_json::from_value(json!({
"thesis":"x","form":"one_corner","things":[{"thing":1,"what":"円","role":"focal","kind":"cluster","quote":"円"}],
"main_law":law,"laws":{(law):{"targets":[{"thing":1,"change":"spacing","toward":"top","ratio":"0.382"}]}},"reason":"r"
})).unwrap();
            let lines = points
                .iter()
                .map(|[x, y]| {
                    format!("「物」（横{x:.6}、縦{y:.6}）に、直径0.002の黒の塗りの円を1個置く。")
                })
                .collect::<Vec<_>>();
            let rows = lines.iter().map(|s| (1, s.as_str())).collect::<Vec<_>>();
            let mut doc =
                ThingDocument::new(&sentences(&rows), ResolvedInstructionLanguage::Ja, [1., 1.]);
            let before = doc.lines.clone();
            let records = measure(&mut doc, &answer, true);
            assert_eq!(records[0].state, state, "{name}: {records:?}");
            if state == MeasureState::Held {
                refit(&mut doc, &answer);
                assert_eq!(doc.lines, before);
            } else {
                assert_ne!(doc.lines, before);
            }
        }
    }

    #[test]
    fn placing_a_band_keeps_its_bend_and_both_widths() {
        let band = "「川」（横0.32、縦0.3から横0.4、縦0.45から横0.55、縦0.4まで）に、幅0.02から0.03の青のペンの線を1本引く。";
        let other = disc(0.8, 0.8, 0.1);
        for law in [
            "B1", "B2", "B3", "B4", "B5", "B6", "B7", "B8", "B9", "B10", "B12", "B15", "B21", "C1",
            "C2", "C3", "C4", "C5", "C6",
        ] {
            let rule = match law {
                "B6" => json!({"main":2,"secondary":[1]}),
                "B7" => json!({"thing":1,"against":2}),
                _ => {
                    json!({"targets":[{"thing":1,"at":"point_ul","path":"center_vertical","axis":"both","change":"spacing","toward":"right","ratio":"0.5","group":"2"}],"thing":1,"spot":"center"})
                }
            };
            let mut doc = placed(&[(1, band), (2, &other)]);
            measure(&mut doc, &two_things(law, rule), true);
            let n = doc.numbers(0);
            assert_eq!(n.values.len(), 6, "{law}");
            assert!(n.stroke_width.is_some(), "{law}");
            if ["B9", "B10", "B12"].contains(&law) {
                assert_eq!(doc.lines[0], band, "{law}");
            }
        }
    }

    #[test]
    fn placement_law_targets_with_and_without_fit() {
        let circle = |x: f64, y: f64, d: f64| {
            format!("「物」（横{x:.6}、縦{y:.6}）に、直径{d:.6}の黒の塗りの円を1個置く。")
        };
        let answer = |law: &str, rule: Value| -> CompositionAnswer {
            serde_json::from_value(json!({
            "thesis":"x","form":"one_corner","things":[{"thing":1,"what":"円","role":"focal","kind":"cluster","quote":"円"}],
            "main_law":law,"laws":{(law):rule},"reason":"r"
        })).unwrap()
        };
        let make = |lines: &[(u64, &str)]| {
            ThingDocument::new(&sentences(lines), ResolvedInstructionLanguage::Ja, [1., 1.])
        };
        let check = |a: &CompositionAnswer, mut doc: ThingDocument, expected: MeasureState| {
            let src = doc.lines.clone();
            let mut off = a.clone();
            off.laws.clear();
            assert!(measure(&mut doc, &off, true).is_empty());
            measure(&mut doc, a, false);
            assert_eq!(doc.lines, src);
            let r = measure(&mut doc, a, true);
            assert_eq!(r[0].state, expected, "{} {r:?}", a.main_law);
            if expected == MeasureState::Fitted {
                assert_ne!(doc.lines, src);
                let fitted = doc.lines.clone();
                assert_eq!(measure(&mut doc, a, true)[0].state, MeasureState::Ok);
                assert_eq!(doc.lines, fitted);
            } else {
                assert_eq!(doc.lines, src);
            }
            doc
        };
        let mut conflicting = answer("B1", json!({"targets":[{"thing":1,"at":"point_ul"}]}));
        for (offset, state) in [
            (0.01999, MeasureState::Ok),
            (0.02001, MeasureState::Fitted),
            (0.14999, MeasureState::Fitted),
            (0.15001, MeasureState::Far),
        ] {
            check(
                &conflicting,
                make(&[(1, &circle(0.381966 + offset, 0.381966, 0.05))]),
                state,
            );
        }
        conflicting.laws.insert(
            "B3".into(),
            json!({"targets":[{"thing":1,"at":"point_ul"}]}),
        );
        let mut disputed = make(&[(1, &circle(0.42, 0.42, 0.05))]);
        let attempts = measure(&mut disputed, &conflicting, true);
        assert_eq!(attempts.len(), 2);
        assert_eq!(disputed.writers[&0].0, "B3");
        let settled = disputed.lines.clone();
        measure(&mut disputed, &conflicting, true);
        assert_eq!(disputed.lines, settled);
        let empty = "「物」（）に、赤い円を1個置く。";
        for (law, goal) in [
            ("B1", 0.381966),
            ("B2", 0.414214),
            ("B3", 0.333333),
            ("B4", 0.4),
            ("B5", 0.5),
            ("B8", 0.5),
        ] {
            let a = answer(
                law,
                json!({"targets":[{"thing":1,"at":"point_ul","path":"center_vertical","axis":"vertical"}]}),
            );
            for (x, state) in [
                (goal, MeasureState::Ok),
                (goal + 0.04, MeasureState::Fitted),
                (0.85, MeasureState::Far),
            ] {
                let doc = check(&a, make(&[(1, &circle(x, goal, 0.05))]), state);
                if state == MeasureState::Fitted {
                    assert!((doc.numbers(0).values[0] - goal).abs() < 0.000002);
                }
            }
            check(&a, make(&[(1, empty)]), MeasureState::Unmeasurable);
        }
        for (law, mid) in [("B9", 0.5), ("B10", 0.6), ("B12", 0.4)] {
            let a = answer(
                law,
                json!({"targets":[{"thing":1,"change":"spacing","toward":"right","ratio":"0.5","group":"2"}]}),
            );
            for (x, state) in [
                (mid, MeasureState::Ok),
                (mid + 0.04, MeasureState::Fitted),
                (0.22, MeasureState::Far),
            ] {
                let doc = check(
                    &a,
                    make(&[
                        (1, &circle(0.2, 0.5, 0.01)),
                        (1, &circle(x, 0.5, 0.01)),
                        (1, &circle(0.8, 0.5, 0.01)),
                    ]),
                    state,
                );
                if state == MeasureState::Fitted {
                    assert!((doc.numbers(1).values[0] - mid).abs() < 0.000002);
                }
            }
            check(&a, make(&[(1, empty)]), MeasureState::Unmeasurable);
        }
        let main = circle(0.4, 0.5, 0.2);
        let b6 = answer("B6", json!({"main":2,"secondary":[1]}));
        let b7 = answer("B7", json!({"thing":1,"against":2}));
        for (size, state) in [
            (0.123607, MeasureState::Ok),
            (0.12978, MeasureState::Ok),
            (0.12980, MeasureState::Fitted),
            (0.18540, MeasureState::Fitted),
            (0.18542, MeasureState::Far),
            (0.14, MeasureState::Fitted),
            (0.04, MeasureState::Far),
        ] {
            check(
                &b6,
                make(&[(2, &main), (1, &circle(0.7, 0.5, size))]),
                state,
            );
        }
        for (x, state) in [
            (0.7618, MeasureState::Ok),
            (0.72, MeasureState::Fitted),
            (0.2, MeasureState::Far),
        ] {
            check(
                &b7,
                make(&[(2, &main), (1, &circle(x, 0.5, 0.076393))]),
                state,
            );
        }
        for a in [b6, b7] {
            check(
                &a,
                make(&[(2, &main), (1, empty)]),
                MeasureState::Unmeasurable,
            );
        }
        let a = answer("B9", json!({"targets":[{"thing":1}]}));
        let scatter = "「影」（横0.1〜0.3、縦0.1〜0.3）に、直径0.02の紫の点を20個散らす。";
        check(&a, make(&[(1, scatter)]), MeasureState::Unmeasurable);
        let row = "画面の横0.06、縦0.58から横0.94、縦0.58まで、幅0.05、高さ0.3の回転0度の塗りの四角を18個並べる。";
        let mut doc = check(&a, make(&[(1, row)]), MeasureState::Ok);
        let mut c = crate::focused_flow::config().compiler;
        c.operational_resource_budget.0.maximum.primitive_marks = 1;
        let compiled = crate::core_boundary::compile_with_resources(
            locked_document(row, ResolvedInstructionLanguage::Ja, &[]).unwrap(),
            &[],
            &c,
        )
        .unwrap();
        doc.resolved_rows(row, &compiled);
        assert_eq!(doc.parsed[0].as_ref().unwrap().count, 1);

        check(&a, doc, MeasureState::Unmeasurable);
    }

    fn rhythm_card(
        written: &[ThingSentence],
        head: &str,
        lang: ResolvedInstructionLanguage,
        format: &str,
        law: &str,
        value: Value,
    ) -> Result<Vec<ThingSentence>, String> {
        let palette = crate::image_ddl::tests::palette();
        let mut compiler = crate::focused_flow::config().compiler;
        compiler.host = crate::core_boundary::ResolvedHostOptions::new(
            format,
            inku_score::CANVAS_FORMAT_REGISTRY_ID,
            inku_score::canvas_format_registry_digest().unwrap(),
            "default",
            crate::core_boundary::CatalogMode::Default,
            inku_score::Color::White,
            palette.clone(),
        )
        .unwrap();
        let things: Vec<_> = (1..=if law == "C3" { 2 } else { 1 })
            .map(
                |id| json!({"thing":id,"what":"marks","role":"field","kind":"row","quote":"marks"}),
            )
            .collect();
        let answer: CompositionAnswer =
            serde_json::from_value(json!({"thesis":"x","form":"bands","things":things,
            "main_law":law,"laws":{(law):value},"reason":"r"}))
            .unwrap();
        let (built, records) = build_cards_with_locks(
            written,
            head,
            &answer,
            &CardGround {
                palette: &palette,
                canvas_format_id: format,
                limits: crate::laws::ScoreLimits::of(&compiler),
            },
            lang,
            &[],
            Some(&[]),
            &|src| {
                let doc = NormalizedDdlDocument::new(src, lang, Vec::new()).ok()?;
                crate::core_boundary::compile_committed(doc, &[], &compiler)
                    .ok()?
                    .score
            },
            &[],
        );
        if !records[0].built {
            assert_eq!(built, written);
            return Err(records[0].reason.clone());
        }
        // Apply the writing stage's acceptance gate to the printed sentences.
        let check = |lines: &[ThingSentence]| {
            let source = std::iter::once(head)
                .chain(lines.iter().map(|s| s.text.as_str()))
                .collect::<Vec<_>>()
                .join("\n");
            crate::image_ddl::check_image_ddl(&source, lang, &compiler).unwrap()
        };
        let before = check(written);
        let after = check(&built);
        if !after.drawable || after.problems.len() > before.problems.len() {
            return Err(format!("compile {:?}", after.problems));
        }
        Ok(built.into_iter().filter(|s| s.thing > 0).collect())
    }

    fn stages(
        text: &str,
        direction: &str,
        change: &str,
        density: &str,
        lengths: &str,
        format: &str,
    ) -> Result<Vec<Numbers>, String> {
        use ResolvedInstructionLanguage::{En, Ja};
        let lang = if text.is_ascii() { En } else { Ja };
        let head = match format {
            "wide" => "画面比47:20。",
            "vertical" => "画面比9:16。",
            _ if lang == En => "Aspect ratio 1:1.",
            _ => "画面比1:1。",
        };
        let background = if lang == En {
            "Fill the background with black."
        } else {
            "背景を青で埋める。"
        };
        let v = json!({"thing":1,"direction":direction,"break_change":change,"break_color":"white","lengths":lengths,"kyu_density":density});
        let lines = rhythm_card(
            &sentences(&[(0, background), (1, text)]),
            head,
            lang,
            format,
            "C5",
            v,
        )?;
        assert_eq!(lines.len(), 3);
        Ok(lines
            .iter()
            .map(|line| parse(&line.text, lang).unwrap_or_else(|| panic!("{}", line.text)))
            .collect())
    }

    fn check_ends(rows: &[Numbers], expected: [f64; 4]) {
        let first = &rows[0].values;
        let last = &rows.last().unwrap().values;
        for (got, want) in [
            first[0],
            first[1],
            last[last.len() - 2],
            last[last.len() - 1],
        ]
        .into_iter()
        .zip(expected)
        {
            assert!((got - want).abs() < 0.001, "{rows:?}");
        }
    }

    #[test]
    fn turning_round_marks_enlarges_ha_and_fits_it_as_a_size_change() {
        let lang = ResolvedInstructionLanguage::Ja;
        for (text, diameter) in [
            (
                "画面の横0.145〜0.745、縦0.045〜0.975の範囲に、直径0.006の黒の製図ペンの点を60個散らす。",
                0.006,
            ),
            (
                "画面の横0.5、縦0.1から横0.5、縦0.9まで、直径0.006の黒の製図ペンの点を12個並べる。",
                0.006,
            ),
            (
                "画面の横0.5、縦0.1から横0.5、縦0.9まで、直径0.12の黒の塗りの円を12個並べる。",
                0.12,
            ),
        ] {
            let build = |change: &str| {
                rhythm_card(
                    &sentences(&[(0, "背景を白で埋める。"), (1, text)]),
                    "画面比1:1。",
                    lang,
                    "square",
                    "C5",
                    json!({"thing":1,"direction":"top_to_bottom","lengths":"3:2:1",
                        "kyu_density":"3","break_change":change,"break_color":"red"}),
                )
                .unwrap()
            };
            let rows = build("rotate");
            assert_eq!(rows, build("size"));
            assert_eq!(rows.len(), 3);
            let widths: Vec<_> = rows
                .iter()
                .map(|row| {
                    assert!(!row.text.contains("回転"));
                    mark_size(&parse(&row.text, lang).unwrap()).unwrap().0
                })
                .collect();
            if text.contains('円') {
                // The enlarged middle stage sets the common scale.
                assert!(widths[0] < diameter);
            } else {
                assert!((widths[0] - diameter).abs() < 1e-9);
            }
            assert!((widths[1] - 1.45 * widths[0]).abs() < 0.000003);
            assert!((widths[2] - widths[0]).abs() < 1e-9);
        }
    }

    #[test]
    fn turning_ellipses_still_adds_twenty_five_degrees_only_in_ha() {
        let rows = stages(
            "画面の横0.1、縦0.5から横0.9、縦0.5まで、幅0.01、高さ0.02の黒の塗りの楕円を12個並べる。",
            "left_to_right", "rotate", "3", "3:2:1", "square",
        ).unwrap();
        for (row, angle) in rows.iter().zip([0.0, 25.0, 0.0]) {
            assert!((row.rotation - angle).abs() < 1e-9);
            assert_eq!(mark_size(row), Some((0.01, 0.02)));
        }
    }

    #[test]
    fn rhythm_recorded_rows_keep_their_ends_and_overlap() {
        for (text, direction, change, density, ends, width) in [
            (
                "line up 32 white chalk faint points diameter 0.003 on \"lower breadth\" (from horizontal 0.665, vertical 0.64 to horizontal 0.164, vertical 0.64).",
                "right_to_left",
                "size",
                "4",
                [0.665, 0.64, 0.164, 0.64],
                0.003,
            ),
            (
                "画面の横0.1、縦0.78から横0.59、縦0.78まで、幅0.022、高さ0.22の回転335.0度の緑のチョークの濃い塗りの楕円を18個並べる。",
                "left_to_right",
                "rotate",
                "3",
                [0.1, 0.78, 0.59, 0.78],
                0.022,
            ),
            (
                "画面の横0.18、縦0.16から横0.77、縦0.9まで、弦長0.34、矢高0.055の回転45.0度の灰のチョークの大きく揺れる太い弧を12本並べる。",
                "top_to_bottom",
                "size",
                "3",
                [0.18, 0.16, 0.77, 0.9],
                0.34,
            ),
            (
                "画面の横0.681、縦0.023から横0.681、縦0.225まで、直径0.004の白のペンの点を36個並べる。",
                "top_to_bottom",
                "size",
                "4",
                [0.681, 0.023, 0.681, 0.225],
                0.004,
            ),
            (
                "画面の横0.14、縦0.48から横0.86、縦0.55まで、幅0.24、高さ0.3の白のガッシュの塗りの雲形を12個並べる。",
                "left_to_right",
                "size",
                "4",
                [0.14, 0.48, 0.86, 0.55],
                0.24,
            ),
            (
                "line up 72 yellow pen thick lines length 0.28 rotated 105 degrees from horizontal 0.7, vertical 0.51 to horizontal 0.38, vertical 0.85.",
                "top_to_bottom",
                "rotate",
                "4",
                [0.7, 0.51, 0.38, 0.85],
                0.28,
            ),
            (
                "画面の横0.62、縦0.6の位置に、幅0.48、高さ0.1の白のガッシュの刷毛目の楕円を垂直に12個並べる。",
                "top_to_bottom",
                "size",
                "3",
                [0.62, 0.141667, 0.62, 1.0],
                0.48,
            ),
            (
                "画面の横0.5、縦0.5の位置に、幅0.72、高さ0.012の回転0.0度の灰の水彩の濃い塗りの楕円を垂直に18個並べる。",
                "top_to_bottom",
                "rotate",
                "3",
                [0.5, 0.027777777777777776, 0.5, 0.9722222222222222],
                0.72,
            ),
        ] {
            let rows = stages(text, direction, change, density, "3:2:1", "square").unwrap();
            check_ends(&rows, ends);
            let sizes: Vec<_> = rows
                .iter()
                .map(|n| mark_size(n).unwrap().0 / width)
                .collect();
            assert!(sizes[0] >= 0.43 && sizes[0] <= 1.001);
            assert!((sizes[0] - sizes[2]).abs() < 0.001);
            assert!(
                (sizes[1] - sizes[0] * if change == "size" { 1.45 } else { 1.0 }).abs() < 0.001
            );
            if text.is_ascii() {
                assert!((sizes[0] - 1.0).abs() < 1e-6);
            }
            if text.contains("length") {
                assert_eq!(rows[1].rotation, 130.0);
            }
            if text.contains("雲形") {
                // All stages follow the same ray. The directional width factor cancels.
                let original = (ends[2] - ends[0]) / 11.0;
                for (row, scale) in rows.iter().zip(sizes) {
                    let gap = (row.values[2] - row.values[0]) / (row.count - 1) as f64;
                    assert!(scale * original <= gap + 1e-5);
                }
            }
        }
    }

    #[test]
    fn rhythm_fields_use_bands_and_bundles_shift_inside_the_paper() {
        let bands = stages(
            "画面の横0.08〜0.92、縦0.07〜0.94の範囲に、直径0.005の黒のペンの点を60個散らす。",
            "top_to_bottom",
            "size",
            "2",
            "3:2:1",
            "square",
        )
        .unwrap();
        assert_eq!(bands[0].values, [0.08, 0.92, 0.07, 0.505]);
        assert_eq!(bands[2].values, [0.08, 0.92, 0.795, 0.94]);
        for verb in ["散らす", "敷き詰める"] {
            let text = format!("画面の横0.3、縦0.3の位置に、直径0.01の黒のペンの点を24個{verb}。");
            let rows = stages(&text, "right_to_left", "size", "3", "3:2:1", "square").unwrap();
            assert!(
                rows.iter().all(|r| r.kind == PlaceKind::Range
                    && r.values.iter().all(|v| (0.0..=1.0).contains(v)))
            );
            assert!(rows[0].values[0] > rows[2].values[0]);
        }
        let sparse = stages(
            "画面の横0.2〜0.8、縦0.1〜0.7の範囲に、長さ0.12の黒のペンの線を6本散らす。",
            "left_to_right",
            "size",
            "4",
            "1:1:1",
            "square",
        )
        .unwrap();
        assert_eq!(sparse[0].count, 1);
        assert_eq!(sparse[0].values, [0.24, 0.4, 0.36, 0.4]);
        for (x, y, start) in [(0.3, 0.2, 0.204), (1.0, 0.0, 0.808)] {
            let text = format!("画面の横{x}、縦{y}の位置に、直径0.01の黒のペンの点を12個置く。");
            let rows = stages(&text, "right_to_left", "size", "3", "3:2:1", "square").unwrap();
            check_ends(&rows, [start + 0.192, y, start, y]);
            assert!((mark_size(&rows[0]).unwrap().0 - 0.01).abs() < 1e-6);
        }
    }

    #[test]
    fn rhythm_explicit_ends_override_direction_and_paths_stay_intact() {
        let text = "画面の横0、縦0.35から横1、縦0.35まで、直径0.01の黒のペンの点を8個並べる。";
        check_ends(
            &stages(text, "top_to_bottom", "size", "3", "3:2:1", "square").unwrap(),
            [0.0, 0.35, 1.0, 0.35],
        );
        let path = "「池のまわり」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.7から横0.3、縦0.3まで）に、黒い点を8つ並べる。";
        assert_eq!(
            stages(path, "left_to_right", "rotate", "3", "3:2:1", "square").unwrap_err(),
            "jo_ha_kyu_path"
        );
        let rows = stages(
            "画面の横0.3、縦0.2から横0.3、縦0.8まで、長さ0.28の黒のペンの線を6本並べる。",
            "bottom_to_top",
            "size",
            "4",
            "1:1:1",
            "square",
        )
        .unwrap();
        // A lone line prints its own ends, not the row's two centres.
        assert_eq!(rows[0].count, 1);
        assert_eq!(rows[0].values, [0.16, 0.8, 0.44, 0.8]);
        assert_eq!(&rows[2].values[2..], &[0.3, 0.2]);
        for (row, length) in rows[1..].iter().zip([0.406, 0.28]) {
            assert!((mark_size(row).unwrap().0 - length).abs() < 1e-6, "{row:?}");
        }
    }

    #[test]
    fn rhythm_spacing_uses_short_edge_units() {
        for (format, x, y) in [("wide", 2.35, 1.0), ("vertical", 1.0, 16.0 / 9.0)] {
            for (a, b) in [(0.8, 0.2), (0.2, 0.8), (0.8, 0.8)] {
                let text = format!(
                    "画面の横0.2、縦0.2から横{a}、縦{b}まで、直径0.06の黒のペンの点を12個並べる。"
                );
                let rows = stages(&text, "left_to_right", "color", "4", "3:2:1", format).unwrap();
                check_ends(&rows, [0.2, 0.2, a, b]);
                let run = ((a - 0.2) * x).dhypot((b - 0.2) * y);
                let gap = run / 24.0 / (1.0 - 0.5 / 6.0 - 0.5 / 24.0);
                let expected = if 0.06 > gap {
                    gap * 0.8_f64.max(0.06 * 11.0 / run)
                } else {
                    0.06
                };
                assert!((mark_size(&rows[0]).unwrap().0 - expected).abs() < 0.00001);
            }
        }
    }

    #[test]
    fn rhythm_arc_turns_from_its_sagitta_to_its_chord() {
        // The original run crosses the 0.04 rise. The new one crosses the
        // 0.1 chord, just wider than one of the eleven gaps.
        let written = sentences(&[
            (0, "背景を黒で埋める。"),
            (
                1,
                "画面の横0.12、縦0.2から横0.8、縦0.88まで、弦長0.1、矢高0.04の回転315.0度の白の太筆の刷きのゆるやかに揺れる弧を12本並べる。",
            ),
            (
                2,
                "画面の横0.2、縦0.12から横0.88、縦0.8まで、長さ0.22の回転240.0度の白の細筆の破線の細い小刻みに揺れる線を16本並べる。",
            ),
        ]);
        let lines = rhythm_card(
            &written,
            "画面比1:1。",
            ResolvedInstructionLanguage::Ja,
            "square",
            "C3",
            json!({"voices":[1,2],"axis":"diagonal","band":"0.618","base":4,"ratio":"3:4"}),
        )
        .unwrap();
        let arc = parse(&lines[0].text, ResolvedInstructionLanguage::Ja).unwrap();
        let chord = 0.8 * 0.76 * std::f64::consts::SQRT_2 / 11.0;
        assert!((mark_size(&arc).unwrap().0 - chord).abs() < 1e-6);
    }

    #[test]
    fn rhythm_voices_keep_their_counts_and_positions() {
        for (one, two, axis, band, base, ratio, counts) in [
            (
                "画面の横0.09、縦0.454から横0.91、縦0.454まで、幅0.17、高さ0.535の紫の水彩のにじみの粗い密な下塗りの点描の小刻みに揺れる雲形を6個並べる。",
                "画面の横0.09、縦0.31から横0.91、縦0.31まで、幅0.16、高さ0.415の紫の水彩の薄い塗りのゆるやかに揺れる雲形を9個並べる。",
                "horizontal",
                "0.382",
                3,
                "2:3",
                [6, 9],
            ),
            (
                "画面の横0.16、縦0.35から横0.84、縦0.35まで、直径0.018の灰のチョークの点描の細かくゆるやかに揺れる円を6個並べる。",
                "画面の横0.16、縦0.414から横0.84、縦0.414まで、幅0.1、高さ0.26の回転0.0度の白の水彩の薄い塗りの細かくゆるやかに揺れる四角を9個並べる。",
                "horizontal",
                "0.382",
                3,
                "2:3",
                [6, 9],
            ),
            (
                "画面の横0.0、縦0.5から横1.0、縦0.5まで、長さ1.12の回転90.0度の紫の銀筆の小さく揺れる細い線を18本並べる。",
                "画面の横0.0、縦0.5から横1.0、縦0.5まで、長さ1.12の回転90.0度の白の鉛筆の小さく揺れる細い線を30本並べる。",
                "horizontal",
                "0.5",
                6,
                "3:5",
                [18, 30],
            ),
            (
                "画面の横0.19〜0.81、縦0.395〜0.705の範囲に、弦長0.217、矢高0.042の回転38.0度の緑のガッシュの濃い小さく揺れるごく太い弧を右下がりに12本並べる。",
                "画面の横0.19〜0.81、縦0.505〜0.815の範囲に、弦長0.184、矢高0.052の回転31.0度の橙のチョークの粒の小さく揺れる太い弧を右下がりに18本並べる。",
                "diagonal",
                "0.618",
                6,
                "2:3",
                [12, 18],
            ),
        ] {
            let lang = ResolvedInstructionLanguage::Ja;
            let v = json!({"voices":[1,2],"axis":axis,"band":band,"base":base,"ratio":ratio});
            let lines = rhythm_card(
                &sentences(&[(0, "背景を黒で埋める。"), (1, one), (2, two)]),
                "画面比1:1。",
                lang,
                "square",
                "C3",
                v,
            )
            .unwrap();
            assert_eq!(lines.len(), 2);
            for (k, line) in lines.iter().enumerate() {
                let row = parse(&line.text, lang).unwrap();
                assert_eq!(row.count, counts[k]);
                let offset = if k == 0 { -0.05 } else { 0.05 };
                let y = band.parse::<f64>().unwrap() + offset;
                let d = offset / std::f64::consts::SQRT_2;
                check_ends(
                    std::slice::from_ref(&row),
                    if axis == "horizontal" {
                        [0.1, y, 0.9, y]
                    } else {
                        [0.12 + d, 0.88 + d, 0.88 + d, 0.12 + d]
                    },
                );
                let original = parse([one, two][k], lang).unwrap();
                let ratio = mark_size(&row).unwrap().0 / mark_size(&original).unwrap().0;
                assert!((0.8..=1.00001).contains(&ratio));
                if original.sizes.contains_key("length") {
                    assert!((ratio - 1.0).abs() < 1e-6);
                }
            }
        }
    }
    /// The sentences C2 lays for one thing on a ground, or the card's reason.
    fn tiled(
        ground: &str,
        pattern: &str,
        colors: &[&str],
        area: &str,
    ) -> Result<Vec<String>, String> {
        tiled_with_palette(
            ground,
            pattern,
            colors,
            area,
            &crate::laws::board_test_palette(false),
        )
    }

    fn tiled_with_palette(
        ground: &str,
        pattern: &str,
        colors: &[&str],
        area: &str,
        palette: &ResolvedPaletteDto,
    ) -> Result<Vec<String>, String> {
        let config = crate::focused_flow::config();
        let answer: CompositionAnswer = serde_json::from_value(json!({
            "thesis": "x", "form": "grid",
            "things": [{"thing": 1, "what": "board", "role": "field", "kind": "surface", "quote": "board"}],
            "main_law": "C2",
            "laws": {"C2": {"thing": 1, "pattern": pattern, "area": area, "unit": "1/8", "colors": colors}},
            "reason": "r"
        }))
        .unwrap();
        let written = sentences(&[
            (0, &format!("Fill the background with {ground}.")),
            (
                1,
                "Place one red flat square side length 0.125 at horizontal 0.5, vertical 0.5.",
            ),
        ]);
        let (built, records) = build_cards_with_locks(
            &written,
            "Aspect ratio 1:1.",
            &answer,
            &CardGround {
                palette,
                canvas_format_id: config.compiler.host.canvas_format_id(),
                limits: crate::laws::ScoreLimits::of(&config.compiler),
            },
            ResolvedInstructionLanguage::En,
            &[],
            Some(&[]),
            &|source| {
                let document =
                    NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, Vec::new())
                        .ok()?;
                crate::core_boundary::compile_committed(document, &[], &config.compiler)
                    .ok()?
                    .score
            },
            &[],
        );
        if records[0].built {
            Ok(built[1..].iter().map(|item| item.text.clone()).collect())
        } else {
            Err(records[0].reason.clone())
        }
    }

    #[test]
    fn neon_tiles_are_visible_by_color_but_line_patterns_need_lightness() {
        let palette = crate::laws::board_test_palette(true);
        for ground in ["blue", "green"] {
            for pattern in ["ichimatsu", "uroko"] {
                let rows =
                    tiled_with_palette(ground, pattern, &["blue", "green"], "whole", &palette)
                        .unwrap();
                assert!(rows.len() > 1);
                assert!(
                    rows.iter()
                        .all(|row| row.contains("blue") && row.contains("green"))
                );
            }
            let other = if ground == "blue" { "green" } else { "blue" };
            for pattern in ["seigaiha", "shippo", "kikko"] {
                assert_eq!(
                    tiled_with_palette(ground, pattern, &[other], "whole", &palette),
                    Err("invisible_color".to_owned())
                );
            }
        }
    }

    #[test]
    fn card_measures_only_credit_a_successful_build() {
        let written = sentences(&[(
            1,
            "画面の横0.4、縦0.4の位置に、直径0.3の紫の塗りの円を1個置く。",
        )]);
        for (law, value) in [
            (
                "C1",
                json!({"targets":[{"thing":1,"count":20}],"spot":"golden_lr","extent":"0.15"}),
            ),
            (
                "C2",
                json!({"thing":1,"pattern":"ichimatsu","area":"whole","unit":"1/8","colors":["green","blue"]}),
            ),
        ] {
            let answer:CompositionAnswer = serde_json::from_value(json!({
                "thesis":"x","form":"grid","things":[{"thing":1,"what":"tile","role":"field","kind":"surface","quote":"tile"}],
                "main_law":law,"laws":{(law):value},"reason":"r"
            })).unwrap();
            let mut doc = ThingDocument::new(&written, ResolvedInstructionLanguage::Ja, [1.0, 1.0]);
            for fit in [false, true] {
                assert!(measure(&mut doc, &answer, fit)[0].detail.is_empty());
            }
            for built in [false, true] {
                let card = CardRecord {
                    unit_removed: false,
                    law: law.to_owned(),
                    things: vec![1],
                    motif: written.clone(),
                    built,
                    reason: if built {
                        String::new()
                    } else {
                        "compile".into()
                    },
                };
                let after = measure_after_cards(&mut doc, &answer, &[card]);
                assert_eq!(
                    after[0].detail,
                    if built { "built by the tool" } else { "" }
                );
            }
        }
    }

    #[test]
    fn a_board_is_drawn_when_one_of_its_two_colors_is_seen() {
        for (ground, colors) in [
            ("white", vec!["black", "white"]),
            ("black", vec!["black", "white"]),
            ("white", vec!["black"]),
        ] {
            for pattern in ["ichimatsu", "uroko"] {
                let rows = tiled(ground, pattern, &colors, "whole").unwrap();
                assert!(
                    rows[0].contains("black") && rows[0].contains("white"),
                    "{rows:?}"
                );
            }
        }
        for (ground, colors) in [("white", vec!["white"]), ("black", vec!["black", "blue"])] {
            assert_eq!(
                tiled(ground, "ichimatsu", &colors, "whole"),
                Err("invisible_color".to_owned())
            );
        }
        // A pattern of lines draws its first color only.
        for pattern in ["seigaiha", "shippo", "kikko"] {
            assert!(tiled("white", pattern, &["black", "white"], "whole").is_ok());
            assert_eq!(
                tiled("white", pattern, &["white", "black"], "whole"),
                Err("invisible_color".to_owned())
            );
        }
    }

    #[test]
    fn a_board_of_an_even_length_keeps_its_columns() {
        let rows = tiled("white", "ichimatsu", &["black", "red"], "whole").unwrap();
        assert_eq!(rows.len(), 8, "{rows:?}");
        for (k, row) in rows.iter().enumerate() {
            let begins = if k % 2 == 0 {
                ("black", "red")
            } else {
                ("red", "black")
            };
            assert!(
                row.find(begins.0).unwrap() < row.find(begins.1).unwrap(),
                "row {k}: {row}"
            );
            assert!(
                row.contains("Tile 8 flat") && row.contains("horizontal 0 to 1,"),
                "{row}"
            );
        }
    }
}
