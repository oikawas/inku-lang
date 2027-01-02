//! Move one v4 source using its old typed owners. Never infer an owner from
//! the saved performance, a substring of a title or the contents of a quote.
use crate::{
    score_angle::{ScoreAngleContext, ScoreAngleOccurrence, resolve_score_angle},
    score_lowering::{Rational, ResolvedGeometryDimensions as Dim, migration_dimensions},
    *,
};
use std::collections::BTreeMap;

#[derive(Debug, serde::Serialize)]
pub struct PlacementMigration {
    pub source: String,
    pub class: &'static str,
    pub reason: Option<&'static str>,
    pub targets: Vec<SourceSpan>,
}

type ResultOf<T> = Result<T, &'static str>;
fn number(x: Rational) -> ResultOf<String> {
    let n = x
        .numerator()
        .checked_mul(1_000_000)
        .ok_or("dimension_precision")?;
    if x.denominator() <= 0 || n % x.denominator() != 0 {
        return Err("dimension_precision");
    }
    let value = n / x.denominator();
    if value < 0 {
        return Err("negative_dimension");
    }
    Ok(format!("{}.{:06}", value / 1_000_000, value % 1_000_000)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned())
}
fn size(d: Dim, ja: bool) -> ResultOf<String> {
    let n = number;
    let out = match d {
        Dim::Bbox { width, height } | Dim::CenteredSize { width, height } => {
            if ja {
                format!("幅{}、高さ{}", n(width)?, n(height)?)
            } else {
                format!("width {} height {}", n(width)?, n(height)?)
            }
        }
        Dim::RegularTriangle { side } | Dim::Square { side } => {
            if ja {
                format!("一辺{}", n(side)?)
            } else {
                format!("side length {}", n(side)?)
            }
        }
        Dim::Circle { radius } | Dim::Point { radius } => {
            if ja {
                format!("直径{}", n(radius.mul_i128(2).map_err(|_| "diameter")?)?)
            } else {
                format!(
                    "diameter {}",
                    n(radius.mul_i128(2).map_err(|_| "diameter")?)?
                )
            }
        }
        Dim::Polygon { radius, .. } => {
            if ja {
                format!("半径{}", n(radius)?)
            } else {
                format!("radius {}", n(radius)?)
            }
        }
        Dim::Line { length } => {
            if ja {
                format!("長さ{}", n(length)?)
            } else {
                format!("length {}", n(length)?)
            }
        }
        Dim::Arc { chord, sagitta } => {
            if ja {
                format!("弦長{}、矢高{}", n(chord)?, n(sagitta)?)
            } else {
                format!("chord {} sagitta {}", n(chord)?, n(sagitta)?)
            }
        }
    };
    Ok(out)
}
fn explicit_span(g: &SemanticExplicitGeometry) -> SourceSpan {
    use SemanticExplicitGeometry::*;
    let last = match g {
        Radius(x) | Diameter(x) | Length(x) | CrescentWidth(x) | Side(x) => x,
        WidthHeight { height, .. } => height,
        ChordSagitta { sagitta, .. } => sagitta,
    };
    SourceSpan {
        start_byte: g.source().span.start_byte,
        end_byte: last.decimal.provenance.span.end_byte,
    }
}
fn region(id: &str, ja: bool) -> ResultOf<String> {
    if id == "corner" {
        return Ok(String::new());
    }
    let [b] = crate::geometry::place_word_ranges(id)[..] else {
        return Err("position_marker");
    };
    let [l, t, r, b] = b.map(|(n, d)| {
        if d == 3 {
            format!("{n}/3")
        } else {
            (f64::from(n) / f64::from(d)).to_string()
        }
    });
    Ok(if ja {
        format!("横{l}〜{r}、縦{t}〜{b}")
    } else {
        format!("horizontal {l} to {r}, vertical {t} to {b}")
    })
}

fn row_segment(
    arrangement: &inku_score::Arrangement,
    ratio: f64,
    ja: bool,
) -> ResultOf<Option<String>> {
    use inku_score::{ResolvedPlacementAnchor as Anchor, ResolvedPlacementRecipe as Recipe};
    let Some(r) = &arrangement.resolved else {
        return Ok(None);
    };
    let (x, y, named) = match &r.anchor {
        Anchor::Named {
            region: [a, b, c, d],
        } => ((a + c) / 2., (b + d) / 2., true),
        Anchor::Numeric { point } | Anchor::GeneratedNumeric { point } => (point.x, point.y, false),
        _ => return Ok(None),
    };
    let (dx, dy) = match &r.recipe {
        Recipe::HorizontalLine { cell_width } => (*cell_width, 0.),
        Recipe::VerticalLine { cell_height } => (0., *cell_height),
        Recipe::DiagonalLine { step } => (step.x, step.y),
        _ => return Ok(None),
    };
    if arrangement.count <= 1 {
        return Ok(None);
    }
    let half = f64::from(arrangement.count - 1) / 2.;
    let (a, b) = (dx * half / ratio.max(1.), dy * half * ratio.min(1.));
    let ends = [x - a, y - b, x + a, y + b];
    if ends.iter().any(|v| !(-1e-9..=1. + 1e-9).contains(v)) {
        return Err(if named { "row_extent" } else { "point_extent" });
    }
    let [a, b, c, d] = ends.map(|v| ((v.clamp(0., 1.) * 1e6).round() / 1e6).to_string());
    Ok(Some(if ja {
        format!("横{a}、縦{b}から横{c}、縦{d}まで")
    } else {
        format!("from horizontal {a}, vertical {b} to horizontal {c}, vertical {d}")
    }))
}
// Remove an unused relation together with its object. Restrict this to
// the tail of a rewritten sentence, outside quotes and numeric ranges.
fn clean_tail(line: &str, ja: bool, following: &str) -> String {
    if ja {
        if line.starts_with("回転") && line.contains("度の弧はで、") {
            let arc = line
                .replace("度の弧はで、", "度の弧は、")
                .replace("長さは弦長", "弦長");
            return arc.strip_suffix('の').unwrap_or(&arc).to_owned();
        }
        let mut out = line.to_owned();
        for (word, angle) in [("水平な", 0), ("垂直な", 90)] {
            if let Some((before, after)) = out.split_once(word)
                && !before.contains('「')
                && after.contains('線')
            {
                out = if before.contains("回転") {
                    format!("{before}{after}")
                } else {
                    format!("{before}回転{angle}度の{after}")
                };
            }
        }
        // Only reorder the modifier immediately following a placement.
        let start = out
            .rsplit_once("に、")
            .map_or(0, |(_, tail)| out.len() - tail.len());
        let (prefix, tail) = out.split_at(start);
        if let Some((rotation, body)) = tail.split_once("度の")
            && rotation.starts_with("回転")
            && let Some(place) = [
                "中央左に",
                "中央右に",
                "中央付近に",
                "中央右寄りに",
                "上方に",
                "上端付近に",
                "右側に",
                "上半分に",
                "下半分に",
                "左半分に",
                "右半分に",
                "上部に",
                "下部に",
                "左から右へ",
            ]
            .into_iter()
            .find(|place| body.starts_with(place))
        {
            let rest = &body[place.len()..];
            let comma = if rest.starts_with('、') { "、" } else { "" };
            out = format!(
                "{prefix}{place}{comma}{rotation}度の{}",
                rest.trim_start_matches('、')
            );
        }
        return out;
    }
    if line.contains("\" ()") {
        // A prefixed placement moves the initial verb inside the sentence.
        // Leave the quoted words and any existing targets intact.
        let mut result = line.to_owned();
        if let Some((prefix, rest)) = line.split_once("\" (), ")
            && prefix.trim_start().starts_with("At \"")
            && ["Draw ", "Scatter ", "Place ", "Line up ", "Fill "]
                .iter()
                .any(|verb| rest.starts_with(verb))
        {
            let start = line.len() - rest.len();
            result[start..start + 1].make_ascii_lowercase();
        }
        return result;
    }
    let core = line.trim_end_matches([' ', '.', '!', '?', '\n', '\r']);
    let suffix = &line[core.len()..];
    let mut stem = core.trim_end_matches(" the");
    // Removing a reference before a scatter can renumber its source
    // owner and change the random seed. Preserve that reference.
    if !(stem.contains(" from the previous ")
        && following
            .trim_start_matches(['.', ' ', '\n', '\r'])
            .starts_with("Scatter "))
    {
        stem = stem.trim_end_matches(" toward");
    }

    loop {
        let last = stem.split_whitespace().next_back().unwrap_or_default();
        let noun = last.trim_end_matches('s');
        if !matches!(
            noun,
            "line"
                | "circle"
                | "square"
                | "ellipse"
                | "arc"
                | "point"
                | "triangle"
                | "shape"
                | "object"
                | "polygon"
                | "cloudform"
        ) {
            break;
        }
        let lead = stem[..stem.len() - last.len()].trim_end();
        let Some(target) = lead
            .strip_suffix(" the previous")
            .or_else(|| lead.strip_suffix(" the"))
        else {
            break;
        };
        if target.contains(" of") && target.ends_with(" of") {
            break;
        }
        let mut end = target.trim_end_matches([' ', ',']);
        for prep in [
            " an undulating trace within",
            " an undulating trace",
            " dotted across",
            " falling from",
            " to the right from",
            " to the right",
            " to the left",
            " inside",
            " below",
            " above",
            " on",
            " over",
            " under",
            " along",
            " within",
            " across",
            " near",
            " from",
            " at",
            " in",
            " around",
            " touching",
            " between",
            " beside",
        ] {
            if let Some(prefix) = end.strip_suffix(prep) {
                end = prefix.trim_end_matches([' ', ',']);
                break;
            }
        }
        stem = end.trim_end_matches(" toward");
    }
    let suffix = if suffix.trim_start().starts_with(['.', '!', '?']) {
        suffix.trim_start()
    } else {
        suffix
    };
    format!("{}{suffix}", stem.trim_end_matches([' ', ',']))
}

fn relation_span(src: &str, mut span: SourceSpan, ja: bool) -> SourceSpan {
    if ja {
        for prefix in ["前の四角の", "前の線の", "前の円の", "その"] {
            if src[..span.start_byte].ends_with(prefix) {
                span.start_byte -= prefix.len();
                break;
            }
        }
    } else {
        let after = &src[span.end_byte..];
        for lead in [" the previous ", " the ", " previous ", " "] {
            if let Some(rest) = after.strip_prefix(lead) {
                for noun in [
                    "free line",
                    "line",
                    "circle",
                    "square",
                    "ellipse",
                    "arc",
                    "point",
                    "triangle",
                    "shape",
                    "object",
                    "polygon",
                    "cloudform",
                ] {
                    if rest
                        .strip_prefix(noun)
                        .is_some_and(|s| s.is_empty() || s.starts_with(['.', ',', ' ', '\n']))
                    {
                        span.end_byte += lead.len() + noun.len();
                        return span;
                    }
                }
            }
        }
        if after.starts_with(" the.") {
            span.end_byte += 4;
        }
    }
    span
}
fn phrase_span(src: &str, mut span: SourceSpan, ja: bool) -> SourceSpan {
    let before = &src[..span.start_byte];
    if ja {
        for prefix in [
            "前の四角の",
            "前の円の",
            "前の線の",
            "四角の",
            "楕円の",
            "円の",
            "線の",
            "画面の右",
            "画面の左",
            "画面の",
            "画面",
            "その",
            "右",
            "左",
            "中心の",
            "上から",
            "下から",
            "左端から",
            "右端から",
            "上端から",
            "下端から",
        ] {
            if before.ends_with(prefix) {
                span.start_byte -= prefix.len();
                break;
            }
        }
        if src[span.end_byte..].starts_with("から") {
            span.end_byte += "から".len();
        }
    } else {
        if src[span.end_byte..].starts_with(" of the ") {
            let end = span.end_byte + " of".len();
            let full = relation_span(
                src,
                SourceSpan {
                    start_byte: span.start_byte,
                    end_byte: end,
                },
                false,
            );
            if full.end_byte > end {
                return full;
            }
        }
        for suffix in ["-right", "-left", "-hand"] {
            if src[span.end_byte..].starts_with(suffix) {
                span.end_byte += suffix.len();
                break;
            }
        }
    }
    span
}
#[derive(Clone)]
struct Rewrite<'a> {
    src: &'a str,
    ja: bool,
    edits: BTreeMap<(usize, usize), String>,
}
impl Rewrite<'_> {
    fn text(&self, s: SourceSpan) -> &str {
        &self.src[s.start_byte..s.end_byte]
    }
    fn edit(&mut self, s: SourceSpan, value: String) -> ResultOf<()> {
        if self
            .edits
            .insert((s.start_byte, s.end_byte), value.clone())
            .is_some_and(|old| old != value)
        {
            return Err("shared_owner");
        }
        Ok(())
    }
    fn remove(&mut self, mut s: SourceSpan) -> ResultOf<()> {
        if !self.ja {
            if self.src[s.end_byte..].starts_with(' ') {
                s.end_byte += 1
            } else if self.src[..s.start_byte].ends_with(' ')
                && !self.edits.keys().any(|&(_, b)| b == s.start_byte)
            {
                s.start_byte -= 1
            }
        }
        if !self.ja
            && self.src[s.end_byte..].starts_with('.')
            && self.src[..s.start_byte].ends_with(' ')
            && !self.edits.keys().any(|&(_, b)| b == s.start_byte)
        {
            s.start_byte -= 1;
        }
        self.edit(s, String::new())
    }
    fn modifier(&mut self, mut s: SourceSpan, mut value: String) -> ResultOf<()> {
        let rest = &self.src[s.end_byte..];
        if self.ja {
            if rest.starts_with(['の', 'な']) {
                s.end_byte += 'の'.len_utf8();
            }
            if !value.is_empty() {
                value.push('の');
            }
        } else if value.is_empty() {
            return self.remove(s);
        }
        self.edit(s, value)
    }
    fn phrase(&self, words: &str, body: &str) -> String {
        if self.ja {
            format!("「{words}」（{body}）")
        } else {
            format!("\"{words}\" ({body})")
        }
    }
    fn finish(
        self,
        lang: ResolvedInstructionLanguage,
        retired: bool,
    ) -> ResultOf<PlacementMigration> {
        let mut source = String::new();
        let mut at = 0;
        let mut changed = vec![];
        for ((a, b), text) in self.edits {
            if a < at {
                return Err("overlap");
            }
            source.push_str(&self.src[at..a]);
            let start = source.len();
            changed.push((start, start + text.len()));
            source.push_str(&text);
            at = b;
        }
        source.push_str(&self.src[at..]);
        if source.chars().count() > 100_000 {
            return Err("output_limit");
        }
        let targets: Vec<_> = numeric_range::placement_phrase::phrases(&source, lang)
            .filter(|p| {
                p.keyword == GeometryKeyword::Unplaced
                    && changed
                        .iter()
                        .any(|&(a, b)| a <= p.span.start_byte && p.span.end_byte <= b)
            })
            .map(|p| p.span)
            .collect();
        let class = if !targets.is_empty() {
            "U"
        } else if source != self.src {
            "N"
        } else if retired {
            "K"
        } else {
            "-"
        };
        Ok(PlacementMigration {
            source,
            class,
            reason: None,
            targets,
        })
    }
}

/// The caller supplies the saved composition seed and paper, before any edits.
/// A refusal is terminal for this edition, but does not abort a batch.
pub fn migrate_document_from_saijiki_v4(
    doc: &NormalizedDdlDocument,
    defs: &[MacroDefinition],
    seed: Option<u64>,
    context: ScoreLoweringContext,
) -> PlacementMigration {
    crate::saijiki::read_v4(|| rewrite(doc, defs, seed, context)).unwrap_or_else(|reason| {
        PlacementMigration {
            source: doc.source().into(),
            class: "R",
            reason: Some(reason),
            targets: vec![],
        }
    })
}

fn rewrite(
    doc: &NormalizedDdlDocument,
    defs: &[MacroDefinition],
    seed: Option<u64>,
    context: ScoreLoweringContext,
) -> ResultOf<PlacementMigration> {
    let src = doc.source();
    let lang = doc.language();
    let ja = lang == ResolvedInstructionLanguage::Ja;
    let mut w = Rewrite {
        src,
        ja,
        edits: BTreeMap::new(),
    };
    let stream = parse_clause_stream(doc).map_err(|_| "invalid_document")?;
    let mut retired = false;
    for atom in stream.clauses.iter().flat_map(|s| &s.atoms) {
        match atom {
            ClauseAtom::CoreRole(x) => {
                retired |= matches!(x.category_key.as_str(), "basho" | "katamuki" | "wariai")
            }
            ClauseAtom::RemainingRole(x) => {
                retired |= matches!(x.category_key.as_str(), "basho" | "katamuki" | "wariai")
            }
            ClauseAtom::CoreModifier(x) => {
                retired |= x.identity.dimension.as_str() == "relative_scale"
            }
            ClauseAtom::SaijikiRelation { relation_type, .. } => {
                retired |= relation_type != "mirrored"
            }
            ClauseAtom::FunctionWord { span, .. } => {
                if let Some(p) = numeric_range::placement_phrase::at(src, span.start_byte, lang)
                    .filter(|p| p.angle && p.span == *span)
                {
                    let body = w.text(p.body).to_owned();
                    if body.is_empty() {
                        w.modifier(*span, String::new())?;
                    } else {
                        w.edit(*span, body)?;
                    }
                }
            }
            _ => {}
        }
    }
    if !retired {
        return w.finish(lang, false);
    }
    let limits = MacroExpansionLimits {
        max_invocations: 64,
        max_depth: 16,
        max_evaluation_steps: 8192,
        max_nodes_per_invocation: 128,
        max_total_nodes: 128,
    };
    // The single-mark compiler omits repeated counts. Use the same
    // arrangement materialization as a saved drawing, including row steps.
    use inku_score::{
        HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand,
    };
    let hard = {
        let budget = ResourceBudget {
            maximum: ResourceDemand {
                logical_objects: 4000,
                primitive_marks: 4000,
                object_templates: 64,
                maximum_per_template_primitive_marks: 240,
                maximum_resolved_count: 4000,
                template_nodes: 512,
                anchor_instances: 4000,
                transform_instances: 4000,
                placement_instances: 4000,
                fill_instances: 4000,
            },
        };
        HardResourcePolicy {
            identity: "saijiki-v5-migration.v1".into(),
            budget,
        }
    };
    let budget = OperationalResourceBudget(hard.budget);
    let exec = compile_ddl_to_score_with_resources(
        doc.clone(),
        defs,
        seed,
        limits,
        context,
        ScoreErrorPolicy::OmitAndContinue,
        hard.clone(),
        budget,
    );
    let comp = exec.compilation();
    let Some(sem) = &comp.semantic_document else {
        return w.finish(lang, true);
    };
    let ast = &sem.ast;
    // A document with holes has no canonical lock. Recover the same pair
    // of digests as Stage 1.5 from its executable projection.
    let projected = std::cell::OnceCell::new();
    let mut effective = std::collections::BTreeSet::new();
    let mut turns = BTreeMap::new();
    let mut arrangements = BTreeMap::new();
    let mut lowered = std::collections::BTreeSet::new();
    if let Some(score) = exec.score() {
        for (origin, u) in exec.instruction_origins().iter().zip(&score.instructions) {
            if let ScoreInstructionOrigin::MacroEmit {
                source_instruction_index,
                ..
            } = origin
            {
                lowered.insert(*source_instruction_index);
            }
            if let ScoreInstructionOrigin::SourceInstruction { instruction_index } = origin {
                if let Some(arr) = &u.arrangement {
                    arrangements.insert(*instruction_index, arr);
                }
                lowered.insert(*instruction_index);
                if u.relation.is_some() {
                    effective.insert(*instruction_index);
                }
                if let Some(deg) = u.rotation {
                    turns.insert(*instruction_index, deg);
                }
            }
        }
    }
    let mut refused = None;
    for clause in &stream.clauses {
        let belongs = |span: SourceSpan| {
            clause.span.start_byte <= span.start_byte && span.end_byte <= clause.span.end_byte
        };
        let mut members = ast
            .instructions
            .iter()
            .enumerate()
            .filter(|(_, u)| belongs(u.entity.head.source().span))
            .peekable();
        // A continuation can hold an earlier head's rotation and dimensions.
        let arc_continuation = ja && w.text(clause.span).starts_with("弧は");
        if members.peek().is_none() && !arc_continuation {
            continue;
        }
        let mut drawn = false;
        let before = w.edits.clone();
        let attempt = (|| -> ResultOf<()> {
            for (j, u) in members {
                if !lowered.contains(&j) {
                    continue;
                }
                drawn = true;
                let e = &u.entity;
                let head = e.head.source().span;
                let id = match &e.head {
                    SemanticHead::Primitive(p) => p.identity.id.as_str(),
                    _ => "object",
                };
                let multi = u.action.as_ref().is_some_and(|a| {
                    matches!(
                        a.identity.id.as_str(),
                        "line_up" | "scatter" | "fill" | "tile"
                    )
                }) || e.quantity.as_ref().is_some_and(|q| q.value > 1);
                let line = matches!(id, "line" | "free_line") && !multi;
                let mut sizes: Vec<_> = e
                    .relative_scale
                    .iter()
                    .chain(&e.additional_relative_scales)
                    .map(|s| s.provenance.span)
                    .chain(
                        e.proportion
                            .aspect
                            .iter()
                            .chain(&e.proportion.width_extent)
                            .chain(&e.additional_width_extents)
                            .map(|t| t.provenance.source.span),
                    )
                    .collect();
                let dim =
                    || migration_dimensions(u, context, ast.canvas_ratio).ok_or("unsupported_size");
                let mut words = vec![];
                let mut place = u
                    .position
                    .as_ref()
                    .map(|p| phrase_span(src, p.provenance.source.span, ja));
                let mut body = String::new();
                if let Some(p) = &u.position {
                    words.push(w.text(place.unwrap()).to_owned());
                    body = region(&p.identity.id, ja)?;
                }
                let mut segment = false;
                if let Some(a) = &e.angle {
                    let span = a.provenance.source.span;
                    if line
                        && e.numeric_range.is_none()
                        && a.identity.id == "horizontal"
                        && e.numeric_position.is_none()
                    {
                        w.modifier(span, String::new())?;
                    } else if line && e.numeric_range.is_none() {
                        words.push(w.text(span).to_owned());
                        w.modifier(span, String::new())?;
                        segment = true;
                    } else {
                        let degree = match a.identity.id.as_str() {
                            "horizontal" => 0.0,
                            "vertical" => 90.0,
                            _ => {
                                if let Some(turn) = turns.get(&j) {
                                    turn.rem_euclid(360.0)
                                } else if let Some(lock) = comp.compiler_lock.as_ref().filter(|l| {
                                    l.canonical_pre_expansion_digest.is_some()
                                        && l.expanded_meaning_digest.is_some()
                                }) {
                                    resolve_score_angle(
                                        &a.identity.id,
                                        ScoreAngleContext {
                                            composition_seed: seed,
                                            original_pre_expansion_digest: lock
                                                .canonical_pre_expansion_digest
                                                .as_deref()
                                                .ok_or("missing_angle_digest")?,
                                            original_expanded_meaning_digest: lock
                                                .expanded_meaning_digest
                                                .as_deref()
                                                .ok_or("missing_angle_digest")?,
                                            occurrence: ScoreAngleOccurrence::Direct {
                                                logical_ordinal: j as u64,
                                            },
                                        },
                                    )
                                    .ok_or("unknown_angle")?
                                    .rem_euclid(360.0)
                                } else {
                                    use crate::execution_projection::{
                                        ExecutionProjectionResult,
                                        project_compilation_for_execution,
                                    };
                                    let view = projected.get_or_init(|| {
                                        project_compilation_for_execution(comp, defs, seed, limits)
                                    });
                                    let ExecutionProjectionResult::Ready(ready) = view else {
                                        continue;
                                    };
                                    let projection = &ready.projection;
                                    if !projection.source_instruction_indices.contains(&j) {
                                        continue;
                                    }
                                    resolve_score_angle(
                                        &a.identity.id,
                                        ScoreAngleContext {
                                            composition_seed: seed,
                                            original_pre_expansion_digest: &projection
                                                .pre_expansion_digest,
                                            original_expanded_meaning_digest: &projection
                                                .expanded_meaning_digest,
                                            occurrence: ScoreAngleOccurrence::Direct {
                                                logical_ordinal: j as u64,
                                            },
                                        },
                                    )
                                    .ok_or("unknown_angle")?
                                    .rem_euclid(360.0)
                                }
                            }
                        };
                        // Degrees start the Japanese modifier sequence. In English they follow
                        // the head. Leaving them between a tool and its head splits the owner.
                        w.modifier(span, String::new())?;
                        let at = if ja {
                            let clause = stream
                                .clauses
                                .iter()
                                .find(|c| {
                                    c.span.start_byte <= span.start_byte
                                        && span.end_byte <= c.span.end_byte
                                })
                                .ok_or("missing_clause")?;
                            let prefix = &src[clause.span.start_byte..span.start_byte];
                            let start = prefix
                                .rfind(['、', '，', ','])
                                .map_or(0, |i| i + prefix[i..].chars().next().unwrap().len_utf8());
                            let mut boundary = clause.span.start_byte + start;
                            if span.start_byte < head.start_byte {
                                let attrs = &src[boundary..span.start_byte];
                                for part in [
                                    "画面右半分に",
                                    "画面左半分に",
                                    "画面下端付近に",
                                    "画面全体に",
                                    "画面の全体に",
                                    "周囲に",
                                    "左右に",
                                    "の中に",
                                    "の上に",
                                    "の下に",
                                    "画面下半分に",
                                    "画面上半分に",
                                ] {
                                    if let Some(end) = attrs.rfind(part) {
                                        boundary += end + part.len();
                                        break;
                                    }
                                }
                            }
                            if let Some(g) = e.explicit_geometry.as_ref().map(explicit_span)
                                && g.start_byte < boundary
                                && boundary < g.end_byte
                            {
                                boundary = g.start_byte;
                            }
                            if let Some(pos) = place.filter(|pos| {
                                pos.start_byte >= boundary && pos.end_byte <= span.start_byte
                            }) {
                                boundary = pos.end_byte;
                                if src[boundary..].starts_with(['に', 'へ']) {
                                    boundary += 3;
                                }
                            }
                            boundary + src[boundary..].len() - src[boundary..].trim_start().len()
                        } else {
                            head.end_byte
                        };
                        let key = (at, at);
                        let val = if ja {
                            format!("回転{degree}度の")
                        } else {
                            format!(" rotated {degree} degrees")
                        };
                        w.edits
                            .entry(key)
                            .and_modify(|s| s.push_str(&val))
                            .or_insert(val);
                    }
                }
                if let Some(row) = &u.layout_direction {
                    let mut s = row.provenance.source.span;
                    let bounds = e
                        .numeric_range
                        .as_ref()
                        .map(|r| r.bounds.map(|b| (b.numerator(), b.denominator())))
                        .or_else(|| {
                            u.position.as_ref().and_then(|p| {
                                let ranges = crate::geometry::place_word_ranges(&p.identity.id);
                                (ranges.len() == 1)
                                    .then(|| ranges[0].map(|(n, d)| (u64::from(n), u64::from(d))))
                            })
                        });
                    let vertical =
                        bounds.is_some_and(|b| crate::score_lowering::range_long_axis(b) == [0, 1]);
                    if row.identity.id != if vertical { "vertical" } else { "horizontal" } {
                        if let Some(r) = &e.numeric_range {
                            place = Some(r.provenance.span);
                            words.insert(
                                0,
                                w.text(r.provenance.span)
                                    .split(['(', '（'])
                                    .next()
                                    .unwrap_or_default()
                                    .trim()
                                    .to_owned(),
                            );
                        }
                        words.push(w.text(s).trim().to_owned());
                        body = if let Some(arr) = arrangements.get(&j) {
                            row_segment(arr, context.canvas_format().ratio_f64(), ja)?
                                .unwrap_or_default()
                        } else {
                            String::new()
                        };
                        segment = e.numeric_position.is_some();
                    }
                    if ja && src[s.end_byte..].starts_with('に') {
                        s.end_byte += 3;
                    }
                    w.remove(s)?;
                }
                if let Some(rel) = &u.relation
                    && rel.kind.as_str() != "mirrored"
                {
                    let mut s = rel.provenance.span;
                    if e.numeric_range.is_none() && effective.contains(&j) {
                        words.push(w.text(s).to_owned());
                        body.clear();
                    }
                    s = relation_span(src, s, ja);
                    if src[..s.start_byte].ends_with('、') {
                        s.start_byte -= 3;
                    }
                    w.remove(s)?;
                }
                if segment {
                    if line {
                        body.clear();
                    }
                    if let Some(p) = &e.numeric_position {
                        if line {
                            let angle = e.angle.as_ref().map(|a| a.identity.id.as_str());
                            if !matches!(angle, Some("horizontal" | "vertical")) {
                                return Err("point_direction");
                            }
                            let Dim::Line { length } = dim()? else {
                                return Err("line_length");
                            };
                            let ratio = context.canvas_format().ratio_f64();
                            let half = length.to_f64().map_err(|_| "line_length")? / 2.;
                            let (dx, dy) = if angle == Some("horizontal") {
                                (half / ratio.max(1.), 0.)
                            } else {
                                (0., half * ratio.min(1.))
                            };
                            let axis = |v: &crate::geometry::SemanticGeometryValue| {
                                Rational::from_decimal(v.decimal.value)
                                    .and_then(Rational::to_f64)
                                    .map_err(|_| "point")
                            };
                            let x = axis(&p.x)?;
                            let y = axis(&p.y)?;
                            let [a, b, c, d] = [x - dx, y - dy, x + dx, y + dy];
                            if [a, b, c, d].iter().any(|v| {
                                !(0.0..=1.0).contains(v)
                                    || (v * 1e6 - (v * 1e6).round()).abs() > 1e-8
                            }) {
                                return Err("segment_extent");
                            }
                            let [a, b, c, d] =
                                [a, b, c, d].map(|v| ((v * 1e6).round() / 1e6).to_string());
                            body = if ja {
                                format!("横{a}、縦{b}から横{c}、縦{d}まで")
                            } else {
                                format!(
                                    "from horizontal {a}, vertical {b} to horizontal {c}, vertical {d}"
                                )
                            };
                        }
                        let start = p.x.keyword_provenance.span.start_byte;
                        let end = p.y.decimal.provenance.span.end_byte;
                        place = Some(SourceSpan {
                            start_byte: start
                                - if src[..start].ends_with("画面の") {
                                    9
                                } else {
                                    0
                                },
                            end_byte: end
                                + if src[end..].starts_with("の位置") {
                                    9
                                } else {
                                    0
                                },
                        });
                    }
                }
                if !words.is_empty() {
                    let phrase = w.phrase(&words.join(if ja { "、" } else { ", " }), &body);
                    if ja
                        && u.sequence
                            .as_ref()
                            .is_some_and(|q| q.kind == SemanticSequenceKind::Units)
                        && let Some(mut s) = place.filter(|s| s.start_byte > head.end_byte)
                    {
                        // A noun inside a compound place can itself have drawn
                        // as the next member. Retain it outside the quote.
                        let member = ast
                            .instructions
                            .iter()
                            .map(|i| i.entity.head.source().span)
                            .find(|h| h.start_byte == s.start_byte && h.end_byte < s.end_byte);
                        let join = if let Some(h) = member {
                            format!("・{}を", w.text(h))
                        } else {
                            String::new()
                        };
                        if member.is_some() && src[..s.start_byte].ends_with('を') {
                            s.start_byte -= 3;
                        }
                        if src[s.end_byte..].starts_with(['に', 'へ']) {
                            s.end_byte += 3;
                        }
                        w.edit(s, join)?;
                        let at = clause.span.start_byte + src[clause.span.start_byte..].len()
                            - src[clause.span.start_byte..].trim_start().len();
                        w.edits
                            .entry((at, at))
                            .or_default()
                            .insert_str(0, &format!("{phrase}に、"));
                    } else if let Some(mut s) = place {
                        let before = &src[..s.start_byte];
                        let after = &src[s.end_byte..];
                        let mut text = phrase;
                        if ja {
                            if after.starts_with('へ') {
                                s.end_byte += 3;
                                text.push('に');
                            } else if !after.starts_with('に') {
                                text.push_str("に、");
                            }
                            if before.chars().next_back().is_some_and(|c| {
                                !"。、を，,．.!?！？\n\r".contains(c) && !c.is_whitespace()
                            }) {
                                text.insert(0, '、');
                            }
                        } else {
                            if before.ends_with("the ") {
                                s.start_byte -= 4;
                            }
                            let prep = src[..s.start_byte]
                                .split_whitespace()
                                .next_back()
                                .unwrap_or_default()
                                .to_ascii_lowercase();
                            if !matches!(prep.as_str(), "on" | "in" | "at") {
                                text.insert_str(0, "at ");
                            }
                        }
                        w.edit(s, text)?;
                    } else {
                        let clause = stream
                            .clauses
                            .iter()
                            .find(|c| {
                                c.span.start_byte <= head.start_byte
                                    && head.end_byte <= c.span.end_byte
                            })
                            .ok_or("missing_clause")?;
                        let start = clause.span.start_byte + src[clause.span.start_byte..].len()
                            - src[clause.span.start_byte..].trim_start().len();
                        let insert = if ja {
                            format!("{phrase}に、")
                        } else {
                            format!("At {phrase}, ")
                        };
                        let entry = w.edits.entry((start, start)).or_default();
                        if entry.contains(['「', '"']) {
                            return Err("shared_owner");
                        }
                        entry.insert_str(0, &insert);
                    }
                }
                if !sizes.is_empty()
                    || (line && segment && e.explicit_geometry.is_some())
                    || (line
                        && e.numeric_range.is_some()
                        && e.angle.is_some()
                        && e.explicit_geometry.is_none())
                {
                    let printed = if line && segment {
                        String::new()
                    } else {
                        match dim() {
                            Ok(Dim::CenteredSize { width, .. })
                                if e.proportion
                                    .arc_form
                                    .as_ref()
                                    .is_some_and(|a| a.identity.id == "crescent") =>
                            {
                                if ja {
                                    format!("幅{}", number(width)?)
                                } else {
                                    format!("width {}", number(width)?)
                                }
                            }
                            Ok(d) => size(d, ja)?,
                            Err(_) if !lowered.contains(&j) => continue,
                            Err(reason) => return Err(reason),
                        }
                    };
                    sizes.extend(
                        e.explicit_geometry
                            .iter()
                            .chain(&e.additional_explicit_geometries)
                            .map(explicit_span),
                    );
                    if sizes.is_empty() && !printed.is_empty() {
                        let at = if ja { head.start_byte } else { head.end_byte };
                        w.edits.entry((at, at)).or_default().push_str(&if ja {
                            format!("{printed}の")
                        } else {
                            format!(" {printed}")
                        });
                    }
                    let crescent = e
                        .proportion
                        .arc_form
                        .as_ref()
                        .filter(|a| a.identity.id == "crescent" && !sizes.is_empty());
                    if let Some(form) = crescent {
                        let at = if ja {
                            form.provenance.source.span.start_byte
                        } else {
                            head.end_byte
                        };
                        let value = if ja {
                            format!("{printed}の")
                        } else {
                            format!(" {printed}")
                        };
                        w.edits.entry((at, at)).or_default().push_str(&value);
                    }
                    sizes.sort_by_key(|s| s.start_byte);
                    for (i, s) in sizes.into_iter().enumerate() {
                        w.modifier(
                            s,
                            if i == 0 && crescent.is_none() {
                                printed.clone()
                            } else {
                                String::new()
                            },
                        )?;
                    }
                }
            }
            if drawn {
                // A v4 multi-shape cycle could not own a leading numeric
                // range. Spell out its actual full canvas instead of silently
                // activating that previously ignored restriction.
                if ja
                    && ast.instructions.iter().any(|i| {
                        belongs(i.entity.head.source().span)
                            && i.entity.numeric_range.is_none()
                            && i.position.is_none()
                            && i.sequence
                                .as_ref()
                                .is_some_and(|q| q.kind == SemanticSequenceKind::Units)
                    })
                {
                    for atom in &clause.atoms {
                        if let ClauseAtom::FunctionWord {
                            geometry_keyword: Some(crate::geometry::GeometryKeyword::NumericRange),
                            span,
                            ..
                        } = atom
                            && !ast.instructions.iter().any(|i| {
                                i.entity
                                    .numeric_range
                                    .as_ref()
                                    .is_some_and(|r| r.source().span == *span)
                            })
                        {
                            w.edit(*span, "画面の横0〜1、縦0〜1の範囲".to_owned())?;
                        }
                    }
                }
                for atom in &clause.atoms {
                    let span = atom.span();
                    if w.edits
                        .keys()
                        .any(|&(a, b)| a <= span.start_byte && b >= span.end_byte)
                    {
                        continue;
                    }
                    let unused = match atom {
                        ClauseAtom::CoreRole(x) => {
                            matches!(x.category_key.as_str(), "basho" | "katamuki" | "wariai")
                        }
                        ClauseAtom::RemainingRole(x) => {
                            matches!(x.category_key.as_str(), "basho" | "katamuki" | "wariai")
                        }
                        ClauseAtom::CoreModifier(x) => {
                            x.identity.dimension.as_str() == "relative_scale"
                        }
                        ClauseAtom::SaijikiRelation { relation_type, .. } => {
                            relation_type != "mirrored"
                        }
                        _ => false,
                    };
                    if unused {
                        let mut span = span;
                        if matches!(atom, ClauseAtom::SaijikiRelation { .. }) {
                            span = relation_span(src, span, ja);
                        }
                        if ja && matches!(atom, ClauseAtom::CoreRole(t) if t.category_key=="basho")
                            || ja
                                && matches!(atom,ClauseAtom::RemainingRole(t) if t.category_key=="basho")
                        {
                            let full = phrase_span(src, span, true);
                            if !w
                                .edits
                                .keys()
                                .any(|&(a, b)| a < full.end_byte && b > full.start_byte)
                            {
                                span = full;
                            }
                        }
                        if !ja {
                            let prefix = &src[..span.start_byte];
                            for lead in [
                                "near the ",
                                "near ",
                                "from the ",
                                "from ",
                                "at the ",
                                "at ",
                                "on the ",
                                "in the ",
                                "to the ",
                                "to ",
                            ] {
                                if prefix.ends_with(lead)
                                    && !w.edits.keys().any(|&(_, b)| {
                                        b > span.start_byte - lead.len() && b <= span.start_byte
                                    })
                                {
                                    span.start_byte -= lead.len();
                                    break;
                                }
                            }
                            if src[span.end_byte..].starts_with(" of the ") {
                                return Err("position_marker");
                            }
                        }
                        if ja && src[span.end_byte..].starts_with(['に', 'へ']) {
                            span.end_byte += 3;
                        }
                        w.modifier(span, String::new())?;
                    }
                }
            }
            Ok(())
        })();
        let mut end = clause.span.start_byte;
        let overlap = w
            .edits
            .range((clause.span.start_byte, 0)..(clause.span.end_byte, usize::MAX))
            .any(|(&(a, b), _)| {
                let bad = a < end;
                end = b;
                bad
            });
        if let Err(reason) = attempt.and(if overlap { Err("overlap") } else { Ok(()) }) {
            w.edits = before;
            refused.get_or_insert(reason);
        } else if drawn || arc_continuation {
            let span = clause.span;
            let keys: Vec<_> = w
                .edits
                .range((span.start_byte, 0)..(span.end_byte, 0))
                .map(|(&k, _)| k)
                .collect();
            if !keys.is_empty() {
                let mut line = String::new();
                let mut cursor = span.start_byte;
                for &(a, b) in &keys {
                    line.push_str(&src[cursor..a]);
                    line.push_str(&w.edits[&(a, b)]);
                    cursor = b;
                }
                if cursor <= span.end_byte {
                    line.push_str(&src[cursor..span.end_byte]);
                    let mut cleaned = clean_tail(&line, ja, &src[span.end_byte..]);
                    if !ja && src[span.end_byte..].starts_with(['.', '!', '?']) {
                        cleaned.truncate(cleaned.trim_end().len());
                    }
                    if line != cleaned && !line.contains("（）") {
                        for k in keys {
                            w.edits.remove(&k);
                        }
                        w.edit(span, cleaned)?;
                    }
                }
            }
        }
    }
    if !w.edits.is_empty() {
        let proposed = w.clone().finish(lang, true)?;
        let candidate =
            NormalizedDdlDocument::new(proposed.source.clone(), lang, doc.macro_locks().to_vec())
                .map_err(|_| "invalid_document")?;
        let next = crate::saijiki::with_reader(false, || {
            compile_ddl_to_score_with_resources(
                candidate,
                defs,
                seed,
                limits,
                context,
                ScoreErrorPolicy::OmitAndContinue,
                hard,
                budget,
            )
        });
        let offsets = w
            .edits
            .iter()
            .map(|(&(a, b), t)| (a, b, t.len()))
            .collect::<Vec<_>>();
        let shifted = |pos: usize| {
            offsets
                .iter()
                .take_while(|&&(a, _, _)| a < pos)
                .fold(pos, |n, &(a, b, len)| n + len - (b.min(pos) - a))
        };
        for clause in &stream.clauses {
            let span = clause.span;
            let edits = w
                .edits
                .range((span.start_byte, 0)..(span.end_byte, 0))
                .map(|(&k, v)| (k, v.len()))
                .collect::<Vec<_>>();
            let start = shifted(span.start_byte);
            let end = shifted(span.end_byte);
            if edits.is_empty()
                || proposed
                    .targets
                    .iter()
                    .any(|p| (start..end).contains(&p.start_byte))
            {
                continue;
            }
            let Some(text) = proposed.source.get(start..end) else {
                return Err("invalid_span");
            };
            if !equivalent(
                &exec,
                span.start_byte..span.end_byte,
                &next,
                start..end,
                text,
                context.canvas_format().ratio_f64(),
            ) {
                for (key, _) in edits {
                    w.edits.remove(&key);
                }
                refused.get_or_insert("score_mismatch");
            }
        }
    }
    let mut result = w.finish(lang, true)?;
    if refused.is_some() {
        result.class = "R";
        result.reason = refused;
    }
    Ok(result)
}

// Compare by source owner, not by absolute instruction number. A hole before
// the sentence can gain an instruction on the new reader.
fn owners(run: &CompilerResourceExecutionResult, bytes: std::ops::Range<usize>) -> Vec<usize> {
    let Some(doc) = &run.compilation().semantic_document else {
        return vec![];
    };
    run.instruction_origins()
        .iter()
        .enumerate()
        .filter_map(|(i, o)| {
            let index = match o {
                ScoreInstructionOrigin::SourceInstruction { instruction_index } => {
                    *instruction_index
                }
                ScoreInstructionOrigin::MacroEmit {
                    source_instruction_index,
                    ..
                } => *source_instruction_index,
            };
            bytes
                .contains(
                    &doc.ast
                        .instructions
                        .get(index)?
                        .entity
                        .head
                        .source()
                        .span
                        .start_byte,
                )
                .then_some(i)
        })
        .collect()
}

// Group bounds and member intervals are absolute in a Score.
fn relative_indices(value: &mut serde_json::Value, base: usize) {
    match value {
        serde_json::Value::Array(list) => {
            for item in list {
                relative_indices(item, base)
            }
        }
        serde_json::Value::Object(fields) => {
            // A source owner indexes the AST, not the expanded score.
            if fields.get("kind").and_then(|k| k.as_str()) == Some("source_instruction") {
                return;
            }
            for (key, v) in fields {
                if matches!(key.as_str(), "start" | "end" | "instruction_index")
                    && let Some(n) = v.as_u64()
                {
                    *v = serde_json::json!(i128::from(n) - base as i128);
                } else {
                    relative_indices(v, base)
                }
            }
        }
        _ => {}
    }
}

fn equivalent(
    old: &CompilerResourceExecutionResult,
    from: std::ops::Range<usize>,
    new: &CompilerResourceExecutionResult,
    to: std::ops::Range<usize>,
    text: &str,
    ratio: f64,
) -> bool {
    let composed = old
        .compilation()
        .semantic_document
        .as_ref()
        .is_some_and(|doc| {
            doc.ast.instructions.iter().any(|i| {
                i.entity.numeric_range.is_some()
                    && from.contains(&i.entity.head.source().span.start_byte)
            })
        });
    // Scene expansion draws its random seed from the whole document.
    // Compare the single locked call, not its randomly sized local body.
    fn scene(
        run: &CompilerResourceExecutionResult,
        span: &std::ops::Range<usize>,
    ) -> Option<serde_json::Value> {
        let mut members = run
            .compilation()
            .semantic_document
            .as_ref()?
            .ast
            .instructions
            .iter()
            .filter(|i| span.contains(&i.entity.head.source().span.start_byte));
        let i = members.next()?;
        let SemanticHead::MacroInvocation(h) = &i.entity.head else {
            return None;
        };
        if h.object_aspect.is_some()
            || members.next().is_some()
            || i.relation.is_some()
            || i.sequence.is_some()
            || i.fill_target.is_some()
        {
            return None;
        }
        let mut entity = i.entity.clone();
        // A named location may have been parsed but never applied to the
        // scene. Read the actual call layout independently of expansion size.
        entity.numeric_range = None;
        let score = run.score()?;
        let ids = owners(run, span.clone());
        let overlaps = |start, end| ids.iter().any(|id| (start..end).contains(id));
        let placements = score
            .placement_groups
            .iter()
            .filter(|g| overlaps(g.start, g.end))
            .map(|g| {
                (
                    &g.layout,
                    &g.at,
                    g.resolved.as_ref().map(|r| (&r.anchor, r.logical_count)),
                )
            })
            .collect::<Vec<_>>();
        let repetitions = score
            .repetition_groups
            .iter()
            .filter(|g| overlaps(g.member.start, g.member.end))
            .map(|g| g.member.symbolic.as_ref().map(|m| m.instance_count))
            .collect::<Vec<_>>();
        Some(serde_json::json!([
            h.definition_digest,
            crate::semantic_association::semantic_entity_value(&entity),
            placements,
            repetitions,
            i.action.as_ref().map(|a| &a.identity.id)
        ]))
    }
    if let (Some(a), Some(b)) = (scene(old, &from), scene(new, &to)) {
        return a == b && !owners(new, to).is_empty();
    }
    let indices = owners(old, from);
    if indices.is_empty() {
        return true;
    }
    let next = owners(new, to);
    let (Some(a), Some(b)) = (old.score(), new.score()) else {
        return false;
    };
    if indices.len() != next.len() {
        return false;
    }
    let groups = |s: &inku_score::Score, ids: &[usize]| {
        let mut values = serde_json::json!([
            s.object_templates
                .iter()
                .filter(|g| ids.contains(&g.instruction_index))
                // The locked definition is unchanged. Its private local score
                // draws from the document digest, independently of placement.
                .map(|g| (g.instruction_index - ids[0], g.aspect))
                .collect::<Vec<_>>(),
            s.transform_groups
                .iter()
                .filter(|g| ids.iter().any(|i| (g.start..g.end).contains(i)))
                .collect::<Vec<_>>(),
            s.placement_groups
                .iter()
                .filter(|g| ids.iter().any(|i| (g.start..g.end).contains(i)))
                .collect::<Vec<_>>(),
            s.repetition_groups
                .iter()
                .filter(|g| ids
                    .iter()
                    .any(|i| (g.member.start..g.member.end).contains(i)))
                .collect::<Vec<_>>(),
            s.fill_groups
                .iter()
                .filter(|g| ids.iter().any(|i| (g.start..g.end).contains(i)))
                .cloned()
                .map(|mut g| {
                    if matches!(
                        g.target.owner,
                        inku_score::FillTargetOwner::Named { .. }
                            | inku_score::FillTargetOwner::NumericRange { .. }
                    ) {
                        // Geometry and area are compared. Only the source of the same rectangle changes.
                        g.target.owner = inku_score::FillTargetOwner::OmittedCanvas;
                    }
                    g
                })
                .collect::<Vec<_>>()
        ]);
        relative_indices(&mut values, ids[0]);
        values
    };
    if groups(a, &indices) != groups(b, &next) {
        return false;
    }
    for (i, j) in indices.into_iter().zip(next) {
        let mut x = a.instructions[i].clone();
        let mut y = b.instructions[j].clone();
        if y.relation.is_none() && composed {
            x.relation = None;
        }
        x.rotation = Some(x.rotation.unwrap_or_default().rem_euclid(360.));
        y.rotation = Some(y.rotation.unwrap_or_default().rem_euclid(360.));
        // Writing a size word as a number adds the stated-length mark. It only
        // steadies the hand; where the marks go and how large they are stays.
        for arrangement in [&mut x.arrangement, &mut y.arrangement]
            .into_iter()
            .flatten()
        {
            arrangement.fixed_length = None;
        }
        if let (Some(u), Some(v)) = (&mut x.arrangement, &mut y.arrangement)
            && let (Some(r), Some(t)) = (&mut u.resolved, &mut v.resolved)
        {
            if let (
                inku_score::ResolvedPlacementAnchor::Numeric { point },
                inku_score::ResolvedPlacementAnchor::Named {
                    region: [l, top, rr, bb],
                },
            ) = (&r.anchor, &t.anchor)
                && [l, rr].iter().all(|&&v| (point.x - v).abs() < 1e-12)
                && [top, bb].iter().all(|&&v| (point.y - v).abs() < 1e-12)
            {
                if let (Some(start), Some(end), Some(first), Some(last)) =
                    (x.from_, x.to, y.from_, y.to)
                    && x.rotation == Some(90.)
                    && y.rotation == Some(0.)
                {
                    let equal = |p: inku_score::Point, q: inku_score::Point| {
                        (q.x - point.x).abs() < 1e-12
                            && (p.y - point.y).abs() < 1e-12
                            && ((p.x - point.x) * ratio - (q.y - point.y)).abs() < 1e-10
                    };
                    if equal(start, first) && equal(end, last) {
                        x.from_ = y.from_;
                        x.to = y.to;
                        x.rotation = y.rotation;
                    }
                }
                r.anchor = t.anchor.clone();
            }
            if matches!(
                r.owner,
                inku_score::ScoreSourceOwner::SourceInstruction { .. }
            ) && matches!(
                t.owner,
                inku_score::ScoreSourceOwner::SourceInstruction { .. }
            ) {
                r.owner = t.owner.clone();
            }
            if row_segment(u, ratio, true).ok().flatten().is_some()
                && (text.contains("から横") || text.contains("from horizontal"))
            {
                // Reprinting the two terminal centres rounds their coordinates.
                if row_segment(u, ratio, true).ok() != row_segment(v, ratio, true).ok() {
                    return false;
                }
                let (Some(left), Some(right)) = (&mut u.resolved, &v.resolved) else {
                    return false;
                };
                // Only jitter scales the offsets by the cell domain. Stroke
                // variation acts on the centres already checked above.
                if u.jitter > 0.0
                    && ((left.domain.x - right.domain.x).abs() > 4e-6
                        || (left.domain.y - right.domain.y).abs() > 4e-6)
                {
                    return false;
                }
                // row_segment accepted only straight recipes. With equal counts
                // their ordered endpoints determine the same step, including
                // an axis-aligned step encoded as a two-point diagonal.
                if left.owner != right.owner
                    || left.first_instance_ordinal != right.first_instance_ordinal
                    || left.count_origin != right.count_origin
                    || left.ordinal_scheme != right.ordinal_scheme
                {
                    return false;
                }
                u.resolved = None;
                v.resolved = None;
                x.at = y.at.clone();
            }
        }
        if x != y {
            return false;
        }
    }
    true
}
