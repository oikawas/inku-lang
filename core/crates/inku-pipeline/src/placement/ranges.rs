//! Editing metadata lives outside the placement list: even a half-entered
//! number must not shift the indices used for a placement request.
use super::{mark, span};
use crate::composition::{NamedRange, named_ranges};
use inku_ddl::{
    NormalizedDdlDocument, ResolvedInstructionLanguage as Language, SourceSpan,
    numeric_range::{numeric_range_at, placement_phrase},
    placement_record::{PlacementRecord, WrittenPlacement, written_with_numbers},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

static TABLE: LazyLock<Vec<NamedRange>> = LazyLock::new(named_ranges);

fn name(row: &NamedRange, language: Language) -> &str {
    match language {
        Language::Ja => &row.words_ja,
        Language::En => &row.words_en,
    }
}

/// The old marker can sit on either side of "the". Keep the article
/// outside both spans and leave the entire prefix untouched on move.
fn split_name(words: &str, lang: Language) -> (&str, Option<std::ops::Range<usize>>) {
    let marker = if lang == Language::Ja {
        "［構図］"
    } else {
        "[composition]"
    };
    let article = if lang == Language::En {
        words.strip_prefix("the ").map(str::trim_start)
    } else {
        None
    };
    let rest = article.unwrap_or(words);
    let Some(after) = rest.strip_prefix(marker).map(str::trim_start) else {
        return (rest, None);
    };
    let range = words.len() - rest.len()..words.len() - after.len();
    let label = if lang == Language::En && article.is_none() {
        after.strip_prefix("the ").unwrap_or(after).trim_start()
    } else {
        after
    };
    (label, Some(range))
}

fn matching(source: &str, start: usize, lang: Language) -> Option<&'static str> {
    let range = numeric_range_at(source, start, lang)?;
    TABLE
        .iter()
        .find(|row| {
            row.bounds.iter().zip(range.bounds).all(|(&(n, d), value)| {
                value.is_some_and(|v| {
                    v.numerator() == u64::from(n) && v.denominator() == u64::from(d)
                })
            })
        })
        .map(|row| name(row, lang))
}

pub(super) struct EditorRanges {
    pub rows: Vec<Value>,
    folds: BTreeMap<usize, usize>,
}

impl EditorRanges {
    pub fn fold_from(&self, index: usize) -> Option<usize> {
        self.folds.get(&index).copied()
    }
}

pub(crate) fn body_span(source: &str, p: &WrittenPlacement) -> Option<SourceSpan> {
    let end = p.span.end_byte;
    if p.words.is_empty() {
        return Some(SourceSpan {
            start_byte: p.number_spans.first()?.start_byte,
            end_byte: p.number_spans.last()?.end_byte,
        });
    }
    range_body(source, p.words_span.end_byte, end)
}

pub(crate) fn range_body(source: &str, words_end: usize, end: usize) -> Option<SourceSpan> {
    let tail = source.get(words_end..end)?;
    let (offset, open) = tail.char_indices().find(|(_, c)| matches!(c, '(' | '（'))?;
    Some(SourceSpan {
        start_byte: words_end + offset + open.len_utf8(),
        end_byte: end - tail.chars().next_back()?.len_utf8(),
    })
}

pub(super) fn editor_ranges(doc: &NormalizedDdlDocument, set: &PlacementRecord) -> EditorRanges {
    let s = doc.source();
    let lang = doc.language();
    let indices: BTreeMap<_, _> = set
        .phrases
        .iter()
        .enumerate()
        .map(|(i, p)| (p.span.start_byte, i))
        .collect();
    let mut rows = BTreeMap::new();
    let mut folds = BTreeMap::new();
    for p in written_with_numbers(doc)
        .iter()
        .filter(|p| p.kind == "range")
    {
        let Some(body) = body_span(s, p) else {
            continue;
        };
        let index = indices.get(&p.span.start_byte);
        let overlay = mark("range", &p.numbers);
        let named = p.quotes.is_none() && !p.words.is_empty();
        let (label, marker) = split_name(&p.words, lang);
        let name_span = named.then(|| {
            span(
                s,
                SourceSpan {
                    start_byte: p.words_span.end_byte - label.len(),
                    end_byte: p.words_span.end_byte,
                },
            )
        });
        let marker_span = marker.filter(|_| named).map(|range| {
            span(
                s,
                SourceSpan {
                    start_byte: p.words_span.start_byte + range.start,
                    end_byte: p.words_span.start_byte + range.end,
                },
            )
        });
        let matches = named && matching(s, p.span.start_byte, lang) == Some(label);
        if matches && let Some(i) = index {
            folds.insert(*i, s[..p.words_span.end_byte].encode_utf16().count());
        }
        rows.insert(
            body.start_byte,
            json!({"span":span(s,p.span),"words_span":span(s,p.words_span),
            "name_span":name_span,"marker_span":marker_span,
            "body_span":span(s,body),"index":index,"numbers":p.numbers,"valid":overlay.is_some(),
            "overlay":overlay,"matches_name":matches,"quoted":p.quotes.is_some()}),
        );
    }
    // A missing bound can make the range disappear from the compiler's
    // clause stream. Recognise only range bodies, never points or segments.
    let mut phrases = placement_phrase::phrases(s, lang).peekable();
    for (at, open) in s.match_indices(['（', '(']) {
        let start = at + open.len();
        if rows.contains_key(&start) {
            continue;
        }
        while phrases.peek().is_some_and(|p| p.span.end_byte <= at) {
            phrases.next();
        }
        if phrases
            .peek()
            .is_some_and(|p| p.words.start_byte <= at && at < p.words.end_byte)
        {
            continue;
        }
        let Some((len, _)) = s[start..]
            .match_indices(['）', ')', '（', '(', '\n', '\r'])
            .next()
            .filter(|(_, c)| matches!(*c, "）" | ")"))
        else {
            continue;
        };
        let text = s[start..start + len].trim();
        let candidate = match lang {
            Language::Ja => {
                text.starts_with('横')
                    && !text.contains("から")
                    && text.contains(['〜', '～', '~', '－', '-'])
            }
            Language::En => {
                text.get(..10)
                    .is_some_and(|v| v.eq_ignore_ascii_case("horizontal"))
                    && (text
                        .split_whitespace()
                        .any(|w| w.eq_ignore_ascii_case("to"))
                        || text.contains(['-', '–']))
            }
        };
        if candidate {
            rows.insert(
                start,
                json!({"body_span":span(s,SourceSpan{start_byte:start,end_byte:start+len}),
                "valid":false,"matches_name":false,"index":null,"overlay":null}),
            );
        }
    }
    EditorRanges {
        rows: rows.into_values().collect(),
        folds,
    }
}

/// When editing text, the caller supplies the source at focus-in so the
/// author's own words survive intermediate matches with a table entry.
pub(super) fn follow(
    doc: &NormalizedDdlDocument,
    p: &WrittenPlacement,
    source: &mut String,
    opened: Option<&str>,
) -> Option<()> {
    let lang = doc.language();
    let start = p.span.start_byte;
    let original = opened.unwrap_or(doc.source());
    let before = numeric_range_at(original, start, lang)?;
    let after = numeric_range_at(source, start, lang)?;
    if original.get(..start)? != source.get(..start)?
        || original.get(before.span.end_byte..)? != source.get(after.span.end_byte..)?
        || placement_phrase::at(original, start, lang).is_some()
    {
        return None;
    }
    let a = before.annotation?;
    let (old, _) = split_name(original.get(a.start_byte..a.end_byte)?, lang);
    let chosen = if lang == Language::Ja {
        "指定の範囲"
    } else {
        "chosen place"
    };
    let (current, _) = split_name(&p.words, lang);
    let generated = |word: &str| word == chosen || TABLE.iter().any(|row| name(row, lang) == word);
    if current != old && !generated(current) {
        return Some(());
    }
    let next = if before.bounds == after.bounds {
        old
    } else {
        matching(source, start, lang).unwrap_or(if generated(old) { chosen } else { old })
    };
    let end = p.words_span.end_byte;
    let begin = end - current.len();
    source.replace_range(begin..end, next);
    Some(())
}
