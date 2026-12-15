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
    if n % x.denominator() != 0 {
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
        Radius(x) | Diameter(x) | Length(x) | Side(x) => x,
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
    fn modifier(&mut self, mut s: SourceSpan, mut value: String) -> ResultOf<()> {
        let rest = &self.src[s.end_byte..];
        if self.ja {
            if rest.starts_with('の') {
                s.end_byte += 'の'.len_utf8();
            }
            if !value.is_empty() {
                value.push('の');
            }
        } else if rest.starts_with(' ') && value.is_empty() {
            s.end_byte += 1;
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
        max_invocations: 8,
        max_depth: 8,
        max_evaluation_steps: 128,
        max_nodes_per_invocation: 32,
        max_total_nodes: 64,
    };
    let exec = compile_ddl_to_score(
        doc.clone(),
        defs,
        seed,
        limits,
        context,
        ScoreErrorPolicy::OmitAndContinue,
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
    let mut lowered = std::collections::BTreeSet::new();
    if let Some(score) = exec.score() {
        for (origin, u) in exec.instruction_origins().iter().zip(&score.instructions) {
            if let ScoreInstructionOrigin::SourceInstruction { instruction_index } = origin {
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
    for (j, u) in ast.instructions.iter().enumerate() {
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
        let dim = || migration_dimensions(u, context, ast.canvas_ratio).ok_or("unsupported_size");
        let mut words = vec![];
        let mut place = u.position.as_ref().map(|p| p.provenance.source.span);
        let mut body = String::new();
        if let Some(p) = &u.position {
            words.push(w.text(p.provenance.source.span).to_owned());
            body = region(&p.identity.id, ja)?;
        }
        let mut segment = false;
        if let Some(a) = &e.angle {
            let span = a.provenance.source.span;
            if line && a.identity.id == "horizontal" && e.numeric_position.is_none() {
                w.modifier(span, String::new())?;
            } else if line {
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
                                ExecutionProjectionResult, project_compilation_for_execution,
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
                                    original_pre_expansion_digest: &projection.pre_expansion_digest,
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
                            c.span.start_byte <= span.start_byte && span.end_byte <= c.span.end_byte
                        })
                        .ok_or("missing_clause")?;
                    let prefix = &src[clause.span.start_byte..span.start_byte];
                    let start = prefix
                        .rfind(['、', '，', ','])
                        .map_or(0, |i| i + prefix[i..].chars().next().unwrap().len_utf8());
                    let mut boundary = clause.span.start_byte + start;
                    if let Some(pos) = place
                        .filter(|pos| pos.start_byte >= boundary && pos.end_byte <= span.start_byte)
                    {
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
            if row.identity.id != "horizontal" {
                words.push(w.text(s).to_owned());
                segment = true;
            }
            if ja && src[s.end_byte..].starts_with('に') {
                s.end_byte += 3;
            }
            w.edit(s, String::new())?;
        }
        if let Some(rel) = &u.relation
            && rel.kind.as_str() != "mirrored"
            && (effective.contains(&j) || place.is_some() || e.numeric_range.is_some())
        {
            let mut s = rel.provenance.span;
            if e.numeric_range.is_none() {
                words.push(w.text(s).to_owned());
                body.clear();
            }
            if src[..s.start_byte].ends_with('、') {
                s.start_byte -= 3;
            }
            w.edit(s, String::new())?;
        }
        if segment {
            body.clear();
            if let Some(r) = &e.numeric_range {
                place = Some(r.provenance.span);
                words.insert(
                    0,
                    w.text(r.provenance.span)
                        .split(['(', '（'])
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                );
            }
            if let Some(p) = &e.numeric_position {
                let angle = e.angle.as_ref().map(|a| a.identity.id.as_str());
                if !line || !matches!(angle, Some("horizontal" | "vertical")) {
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
                if [a, b, c, d]
                    .iter()
                    .any(|v| !(0.0..=1.0).contains(v) || (v * 1e6 - (v * 1e6).round()).abs() > 1e-8)
                {
                    return Err("segment_extent");
                }
                let [a, b, c, d] = [a, b, c, d].map(|v| ((v * 1e6).round() / 1e6).to_string());
                body = if ja {
                    format!("横{a}、縦{b}から横{c}、縦{d}まで")
                } else {
                    format!("from horizontal {a}, vertical {b} to horizontal {c}, vertical {d}")
                };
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
            if let Some(mut s) = place {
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
                        c.span.start_byte <= head.start_byte && head.end_byte <= c.span.end_byte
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
        if !sizes.is_empty() || (line && segment && e.explicit_geometry.is_some()) {
            let printed = if line && segment {
                String::new()
            } else {
                match dim() {
                    Ok(Dim::CenteredSize { width, .. })
                        if e.proportion
                            .arc_form
                            .as_ref()
                            .is_some_and(|a| a.identity.id == "crescent")
                            && width.to_f64().ok() == Some(0.24) =>
                    {
                        String::new()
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
            sizes.sort_by_key(|s| s.start_byte);
            for (i, s) in sizes.into_iter().enumerate() {
                w.modifier(
                    s,
                    if i == 0 {
                        printed.clone()
                    } else {
                        String::new()
                    },
                )?;
            }
        }
    }
    w.finish(lang, true)
}
