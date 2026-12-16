//! Placement evidence belongs to saved works, never to compiler input.
use crate::completion_record::{RecordedRange, SENTENCE_RANGE_MARK, fraction_text};
use crate::numeric_range::{measure, number_text, numeric_range_at, placement_phrase};
use crate::{
    ClauseAtom, CompletionRangeRecord, ExactFraction, GeometryKeyword as Keyword,
    NormalizedDdlDocument, ResolvedInstructionLanguage as Language, SourceSpan,
    parse_clause_stream,
};
use serde_json::{Value, json};

pub const SCHEMA: &str = "inku.placement-record.v1";

#[derive(Debug)]
pub struct WrittenPlacement {
    pub kind: &'static str,
    pub words: String,
    pub numbers: Vec<String>,
    pub sentence: String,
    pub sentence_number: usize,
    pub span: SourceSpan,
    pub words_span: SourceSpan,
    pub number_spans: Vec<SourceSpan>,
    pub quotes: Option<(char, char)>,
}

/// A six-place decimal angle can have a reduced numerator larger than
/// the limit for a fraction typed into DDL. Only records use this fallback.
pub fn recorded_number(kind: &str, text: &str) -> Option<ExactFraction> {
    measure(text, Language::En).or_else(|| {
        let n = crate::completion_record::parse_fraction(text)?;
        (kind == "angle"
            && 1_000_000_u64.is_multiple_of(n.denominator())
            && valid(kind, &[n])
            && fraction_text(n) == text)
            .then_some(n)
    })
}

pub(crate) fn valid(kind: &str, values: &[ExactFraction]) -> bool {
    if kind == "angle" {
        return matches!(values,[x] if u128::from(x.numerator()) < 360*u128::from(x.denominator()));
    }
    values.iter().all(|x| x.is_at_most_one())
        && match (kind, values) {
            ("point", [_, _]) => true,
            ("range", [a, b, c, d]) => a.is_below(*b) && c.is_below(*d),
            ("path", v) => {
                (6..=32).contains(&v.len())
                    && v.len().is_multiple_of(2)
                    && v.windows(4).step_by(2).all(|w| w[..2] != w[2..])
            }
            ("segment", [a, b, c, d]) => a != c || b != d,
            _ => false,
        }
}

impl WrittenPlacement {
    fn read(
        doc: &NormalizedDdlDocument,
        span: SourceSpan,
        key: Keyword,
        sentence: SourceSpan,
        sentence_number: usize,
    ) -> Option<Self> {
        let s = doc.source();
        let lang = doc.language();
        let start = span.start_byte;
        let empty = SourceSpan {
            start_byte: start,
            end_byte: start,
        };
        let phrase = placement_phrase::at(s, start, lang).filter(|p| p.span == span);
        let (kind, words_span, values, number_spans) = match key {
            Keyword::NumericAngle => {
                let a = crate::numeric_range::numeric_angle_at(s, start, lang)?;
                (
                    "angle",
                    phrase.map_or(empty, |p| p.words),
                    vec![a.degrees],
                    vec![a.degrees_span],
                )
            }
            Keyword::Unplaced => (
                if phrase?.angle { "angle" } else { "unplaced" },
                phrase?.words,
                vec![],
                vec![],
            ),
            Keyword::NumericPoint => {
                let p = placement_phrase::point(s, phrase?, lang)?;
                ("point", phrase?.words, p.values.to_vec(), p.spans.to_vec())
            }
            Keyword::NumericSegment => {
                let seg = crate::numeric_range::numeric_segment_at(s, start, lang)?;
                (
                    if seg.via.is_empty() {
                        "segment"
                    } else {
                        "path"
                    },
                    phrase.map_or(empty, |p| p.words),
                    seg.ends[..2]
                        .iter()
                        .copied()
                        .chain(seg.via.iter().flat_map(|p| p.values))
                        .chain(seg.ends[2..].iter().copied())
                        .collect(),
                    seg.end_spans[..2]
                        .iter()
                        .copied()
                        .chain(seg.via.iter().flat_map(|p| p.spans))
                        .chain(seg.end_spans[2..].iter().copied())
                        .collect(),
                )
            }
            Keyword::NumericRange => {
                let r = numeric_range_at(s, start, lang).filter(|r| r.span == span)?;
                let order = [0, 2, 1, 3];
                (
                    "range",
                    r.annotation.unwrap_or(empty),
                    order.map(|i| r.bounds[i]).to_vec(),
                    order.map(|i| r.bound_spans[i]).to_vec(),
                )
            }
            _ => return None,
        };
        let values = values.into_iter().collect::<Option<Vec<_>>>()?;
        // Even an invalid shape is still a phrase while its numbers are being edited.
        let quotes = phrase.and_then(|p| {
            Some((
                s[..p.words.start_byte].chars().next_back()?,
                s[p.words.end_byte..].chars().next()?,
            ))
        });
        let before = s.get(
            sentence.start_byte
                ..phrase.map_or(start, |p| p.words.start_byte - quotes.unwrap().0.len_utf8()),
        )?;
        let after = s.get(span.end_byte..sentence.end_byte)?;
        Some(Self {
            kind,
            words: s.get(words_span.start_byte..words_span.end_byte)?.into(),
            numbers: values.into_iter().map(fraction_text).collect(),
            sentence: format!("{before}{SENTENCE_RANGE_MARK}{after}"),
            sentence_number,
            span,
            words_span,
            number_spans,
            quotes,
        })
    }

    /// Keep all punctuation, separators, whitespace and untouched number spellings.
    pub fn moved(&self, doc: &NormalizedDdlDocument, numbers: &[String]) -> Option<String> {
        let lang = doc.language();
        let values = numbers
            .iter()
            .map(|s| measure(s, lang))
            .collect::<Option<Vec<_>>>()?;
        if !valid(self.kind, &values) {
            return None;
        }
        let mut source = doc.source().to_owned();
        let mut printed = values;
        for ((span, old), value) in self
            .number_spans
            .iter()
            .zip(&self.numbers)
            .zip(&mut printed)
            .rev()
        {
            if *old == fraction_text(*value) {
                continue;
            }
            let text = if value.denominator() == 3 {
                fraction_text(*value)
            } else {
                number_text(value.numerator() as f64 / value.denominator() as f64)
            };
            *value = measure(&text, lang)?;
            if self.kind == "angle" && lang == Language::En {
                let rest = &source[span.end_byte..];
                if let Some(suffix) = rest.strip_prefix(" degree") {
                    let end = span.end_byte + 7 + usize::from(suffix.starts_with('s'));
                    source.replace_range(
                        span.end_byte..end,
                        if text == "1" { " degree" } else { " degrees" },
                    );
                }
            }
            source.replace_range(span.start_byte..span.end_byte, &text);
        }
        // Rounding must not collapse the width or the two endpoints.
        valid(self.kind, &printed).then_some(source)
    }
}

pub fn written(doc: &NormalizedDdlDocument) -> Vec<WrittenPlacement> {
    collect(doc, false, false)
}

/// Include unquoted numeric positions only for work with recorded numeric writers.
pub fn written_with_numbers(doc: &NormalizedDdlDocument) -> Vec<WrittenPlacement> {
    collect(doc, true, false)
}
/// Unquoted degree handles are editor controls only.
pub fn turns(doc: &NormalizedDdlDocument) -> Vec<WrittenPlacement> {
    collect(doc, true, true)
}
fn collect(doc: &NormalizedDdlDocument, bare: bool, turns: bool) -> Vec<WrittenPlacement> {
    let Ok(stream) = parse_clause_stream(doc) else {
        return vec![];
    };
    let mut out = vec![];
    for (i, clause) in stream.clauses.iter().enumerate() {
        for atom in &clause.atoms {
            if let ClauseAtom::FunctionWord {
                geometry_keyword:
                    Some(
                        k @ (Keyword::NumericAngle
                        | Keyword::Unplaced
                        | Keyword::NumericRange
                        | Keyword::NumericSegment
                        | Keyword::NumericPoint),
                    ),
                span,
                ..
            } = atom
                && let Some(p) = WrittenPlacement::read(doc, *span, *k, clause.span, i + 1)
                && (p.kind == "angle") == turns
                && (!turns || p.quotes.is_none())
                && (bare || !p.words.is_empty())
            {
                out.push(p)
            }
        }
        if bare
            && !turns
            && !out
                .iter()
                .rev()
                .take_while(|p| p.sentence_number == i + 1)
                .any(|p| p.kind != "angle")
        {
            let source = doc.source();
            let line = &source[clause.span.start_byte..clause.span.end_byte];
            let ja = doc.language() == Language::Ja;
            let prefix = if ja { "画面の" } else { "at " };
            for (offset, _) in line.match_indices(prefix) {
                let a = clause.span.start_byte + offset;
                let pos = a + prefix.len();
                let Some((end, point)) = (if ja {
                    crate::numeric_range::japanese_point(source, pos)
                } else {
                    crate::numeric_range::english_point(source, pos)
                }) else {
                    continue;
                };
                if end > clause.span.end_byte || ja && !source[end..].starts_with("の位置に") {
                    continue;
                }
                let [Some(x), Some(y)] = point.values else {
                    continue;
                };
                out.push(WrittenPlacement {
                    kind: "point",
                    words: String::new(),
                    numbers: vec![fraction_text(x), fraction_text(y)],
                    sentence: format!(
                        "{}{SENTENCE_RANGE_MARK}{}",
                        &source[clause.span.start_byte..a],
                        &source[end..clause.span.end_byte]
                    ),
                    sentence_number: i + 1,
                    span: SourceSpan {
                        start_byte: a,
                        end_byte: end,
                    },
                    words_span: SourceSpan {
                        start_byte: a,
                        end_byte: a,
                    },
                    number_spans: point.spans.to_vec(),
                    quotes: None,
                });
                break;
            }
        }
    }
    out.sort_by_key(|p| p.span.start_byte);
    out
}

fn unquote(words: &str) -> &str {
    for (a, b) in [('「', '」'), ('"', '"'), ('“', '”')] {
        if let Some(inner) = words.strip_prefix(a).and_then(|s| s.strip_suffix(b))
            && !inner.contains(b)
        {
            return inner;
        }
    }
    words
}

fn legacy_entry(r: &RecordedRange) -> Value {
    let [a, b] = r.horizontal;
    let [c, d] = r.vertical;
    json!({"kind":"range","by":"completion","words":unquote(&r.words),"numbers":([a,b,c,d].map(fraction_text)),"sentence":r.sentence})
}

pub fn from_legacy(old: &CompletionRangeRecord) -> Value {
    json!({"schema":SCHEMA,"placements":old.ranges.iter().map(legacy_entry).collect::<Vec<_>>()})
}

/// Unknown entries remain opaque. Never let an unfamiliar writer or stage
/// participate in a match that could trigger a request.
fn known(r: &Value) -> bool {
    let Some(kind) = r["kind"].as_str() else {
        return false;
    };
    let Some(numbers) = r["numbers"].as_array() else {
        return false;
    };
    let Some(values) = numbers
        .iter()
        .map(|n| recorded_number(kind, n.as_str()?))
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    valid(kind, &values)
        && r["words"].as_str().is_some_and(|words| {
            !words.is_empty()
                || (r.get("refs").is_none_or(|v| {
                    v.as_array().is_some_and(|a| {
                        a.iter()
                            .all(|x| x["sentence"].is_string() && x["numbers"].is_array())
                    })
                }) && (r["by"] == "law"
                    || r["by"] == "composition"
                        && r["refs"].as_array().is_some_and(|a| !a.is_empty())))
        })
        && r["sentence"].is_string()
        && matches!(
            r["by"].as_str(),
            Some("placer" | "completion" | "composition" | "author" | "law" | "drag_origin")
        )
        && (r.get("stage").is_none()
            || matches!(
                r["stage"].as_str(),
                Some("write" | "review" | "place" | "work_plan")
            ))
}

/// A3 edits entries in order and appends newly approved completions.
/// Keep non-A3 records, future fields and the positions of existing entries.
pub fn update_completions(
    record: &mut Option<Value>,
    old: Option<&CompletionRangeRecord>,
    reader: Option<&str>,
) {
    let mut rows = old.into_iter().flat_map(|r| &r.ranges).map(|r| {
        let mut row = legacy_entry(r);
        if let Some(reader) = reader {
            row["reader"] = json!(reader);
        }
        row
    });
    if record.is_none() && old.is_none() {
        return;
    }
    let value = record.get_or_insert_with(|| json!({"schema":SCHEMA,"placements":[]}));
    if !readable(value) {
        return;
    }
    let entries = value["placements"].as_array_mut().unwrap();
    entries.retain_mut(|r| {
        if !known(r) || r["kind"] != "range" || r["by"] != "completion" {
            return true;
        }
        let Some(next) = rows.next() else {
            return false;
        };
        if r["words"] != next["words"] || r["numbers"] != next["numbers"] {
            *r = next;
        } else {
            r["sentence"] = next["sentence"].clone();
        }
        true
    });
    entries.extend(rows);
}

pub fn readable(value: &Value) -> bool {
    value["schema"] == SCHEMA && value["placements"].is_array()
}

#[derive(Debug)]
pub struct Match {
    pub state: &'static str,
    pub index: Option<usize>,
}

/// Keep the original objects, including fields added by newer cores.
pub struct PlacementRecord {
    pub record: Value,
    pub phrases: Vec<WrittenPlacement>,
    pub matches: Vec<Match>,
}

impl PlacementRecord {
    pub fn resolve(
        doc: &NormalizedDdlDocument,
        record: Option<&Value>,
        old: Option<&CompletionRangeRecord>,
    ) -> Self {
        let record = record
            .filter(|r| readable(r))
            .cloned()
            .or_else(|| old.map(from_legacy))
            .unwrap_or_else(|| json!({"schema":SCHEMA,"placements":[]}));
        let entries = record["placements"].as_array().unwrap();
        let mut free = entries.iter().map(known).collect::<Vec<_>>();
        let phrases = if entries.iter().any(|r| known(r) && r["words"] == "") {
            written_with_numbers(doc)
        } else {
            written(doc)
        };
        let mut matches = phrases
            .iter()
            .map(|p| Match {
                index: None,
                state: if p.numbers.is_empty() {
                    "unplaced"
                } else {
                    "unrecorded"
                },
            })
            .collect::<Vec<_>>();
        for pass in 0..4 {
            for (p, m) in phrases.iter().zip(&mut matches) {
                if m.index.is_some() || m.state != "unrecorded" {
                    continue;
                }
                let mut best = None;
                for (j, r) in entries.iter().enumerate() {
                    if !free[j] || (p.kind == "angle") != (r["kind"] == "angle") {
                        continue;
                    }
                    let words = r["words"] == p.words;
                    let same = r["sentence"] == p.sentence;
                    let numbers = r["kind"] == p.kind
                        && r["numbers"].as_array().is_some_and(|v| {
                            v.len() == p.numbers.len()
                                && v.iter().zip(&p.numbers).all(|(a, b)| a == b)
                        });
                    if p.words.is_empty() || r["words"] == "" {
                        if !words
                            || !(pass == 0 && same
                                || pass == 2
                                    && numbers
                                    && phrases
                                        .iter()
                                        .filter(|q| {
                                            q.words.is_empty()
                                                && q.kind == p.kind
                                                && q.numbers == p.numbers
                                        })
                                        .count()
                                        == 1
                                    && entries
                                        .iter()
                                        .filter(|e| {
                                            e["words"] == "" && e["numbers"] == r["numbers"]
                                        })
                                        .count()
                                        == 1)
                        {
                            continue;
                        }
                        best = Some((j, if numbers { "placed" } else { "numbers_changed" }));
                        break;
                    }
                    if [words && numbers, same, numbers, words][pass] && (same || best.is_none()) {
                        best = Some((
                            j,
                            if !numbers {
                                "numbers_changed"
                            } else if r["by"] == "drag_origin" {
                                // The preview keeps the previous mark only while displaced.
                                // Commit discards it before automatic placement.
                                "unrecorded"
                            } else if !words {
                                "words_changed"
                            } else {
                                "placed"
                            },
                        ));
                        if same {
                            break;
                        }
                    }
                }
                if let Some((j, state)) = best {
                    free[j] = false;
                    m.index = Some(j);
                    m.state = state
                }
            }
        }
        Self {
            record,
            phrases,
            matches,
        }
    }

    pub fn bind(mut self, index: usize) -> Option<Value> {
        let p = self.phrases.get(index)?;
        if p.kind == "angle" || p.numbers.is_empty() {
            return None;
        }
        let mut entry = json!({"kind":p.kind,"by":"author","sentence":p.sentence,"words":p.words,"numbers":p.numbers});
        if !known(&entry) {
            return None;
        }
        let entries = self.record["placements"].as_array_mut()?;
        if let Some(j) = self.matches[index].index {
            if let Some(layer) = entries[j].get("layer") {
                entry["layer"] = layer.clone();
            }
            entries[j] = entry
        } else {
            entries.push(entry);
        }
        // Only a commit settles the other entries against the edited source.
        Some(self.record)
    }

    /// On commit update only the sentence. Replacing the recorded values here
    /// would silently accept an author's edits.
    pub fn settle(mut self) -> (Option<Value>, Option<CompletionRangeRecord>) {
        let entries = self.record["placements"].as_array_mut().unwrap();
        let mut tied = vec![None; entries.len()];
        for (p, m) in self.phrases.iter().zip(&self.matches) {
            if let Some(j) = m.index {
                tied[j] = Some(p)
            }
        }
        let mut old = CompletionRangeRecord::default();
        let mut kept = vec![];
        for (mut r, p) in entries.drain(..).zip(tied) {
            // A drag preview is not an author's explicit binding.
            if r["by"] == "drag_origin" {
                continue;
            }
            if let Some(p) = p {
                r["sentence"] = json!(p.sentence);
                if r["by"] == "completion" && r["kind"] == "range" {
                    let words = r["words"].as_str().unwrap();
                    let words = match p.quotes {
                        Some((a, b)) => format!("{a}{words}{b}"),
                        None => words.to_owned(),
                    };
                    let n = |i: usize| {
                        measure(r["numbers"][i].as_str().unwrap(), Language::En).unwrap()
                    };
                    old.ranges.push(RecordedRange {
                        words,
                        horizontal: [n(0), n(1)],
                        vertical: [n(2), n(3)],
                        sentence: p.sentence.clone(),
                    });
                }
            } else if known(&r) {
                continue;
            }
            kept.push(r);
        }
        *entries = kept;
        let keep = !entries.is_empty() || self.record.as_object().unwrap().len() > 2;
        (
            keep.then_some(self.record),
            (!old.is_empty()).then_some(old),
        )
    }
}
