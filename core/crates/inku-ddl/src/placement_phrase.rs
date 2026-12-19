//! Quoted position and orientation phrases. All spans refer to the original UTF-8 source.
use super::*;
use crate::GeometryKeyword;

#[derive(Clone, Copy, Debug)]
pub struct Phrase {
    pub span: SourceSpan,
    pub words: SourceSpan,
    pub body: SourceSpan,
    pub angle: bool,
    pub keyword: GeometryKeyword,
}

/// Only a complete envelope claims text. Once claimed, a bad numeric
/// body belongs to the corresponding geometry diagnostic.
pub fn at(source: &str, start: usize, language: ResolvedInstructionLanguage) -> Option<Phrase> {
    let ja = language == ResolvedInstructionLanguage::Ja;
    let initial = source.get(start..)?.chars().next()?;
    let quote = if !ja && matches!(initial, 'w' | 'W') {
        let with = english_word(source, start, "with")?;
        let orientation = english_word(
            source,
            skip_english_space_required(source, with)?,
            "orientation",
        )?;
        skip_english_space_required(source, orientation)?
    } else {
        start
    };
    let open = source[quote..].chars().next()?;
    let close = match (ja, open) {
        (true, '「')
            if japanese_keyword_left_boundary(source, start)
                || japanese_words_left_boundary(source, start) =>
        {
            '」'
        }
        (false, '"' | '“')
            if quote != start || english_follows_place_preposition(source, start) =>
        {
            if open == '“' { '”' } else { '"' }
        }
        _ => return None,
    };
    let first = quote + open.len_utf8();
    let (len, c) = source[first..]
        .char_indices()
        .take(201)
        .find(|(_, c)| matches!(c, '\r' | '\n') || *c == close)?;
    if len == 0 || c != close {
        return None;
    }
    let words = SourceSpan {
        start_byte: first,
        end_byte: first + len,
    };
    let skip_space = if ja {
        skip_japanese_space
    } else {
        skip_english_space
    };
    let left = skip_space(source, words.end_byte + close.len_utf8());
    let paren = source[left..].chars().next()?;
    if paren != '(' && !(ja && paren == '（') {
        return None;
    }
    let begin = skip_space(source, left + paren.len_utf8());
    let (offset, last) = source[begin..].char_indices().find(|(i, c)| {
        matches!(c, ')' | '\n' | '\r' | '(' | '。' | '!' | '?' | '！' | '？')
            || (ja && matches!(c, '）' | '（'))
            || (*c == '.'
                && source[begin + i + 1..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace))
    })?;
    if last != ')' && last != '）' {
        return None;
    }
    let end = begin + offset + last.len_utf8();
    let angle =
        quote != start || (ja && source[skip_japanese_space(source, end)..].starts_with('の'));
    if angle
        && crate::saijiki::reader()
            .grammar()
            .retires_orientation_phrase
    {
        return None;
    }
    if ja
        && !angle
        && (!japanese_words_left_boundary(source, start) || !followed_by_ni(source, end))
    {
        return None;
    }
    let text = source[begin..begin + offset].trim_end_matches(if ja {
        is_japanese_space
    } else {
        is_english_space
    });
    let keyword = if text.is_empty() {
        GeometryKeyword::Unplaced
    } else if angle {
        GeometryKeyword::NumericAngle
    } else if ja {
        if !text.starts_with('横') {
            return None;
        }
        if text.contains("から") {
            GeometryKeyword::NumericSegment
        } else if text.contains(['〜', '～', '~'])
            || text.char_indices().any(|(i, c)| {
                matches!(c, '-' | '－')
                    && text[..i]
                        .trim_end()
                        .ends_with(|x| measure_digit(x).is_some())
            })
        {
            GeometryKeyword::NumericRange
        } else {
            GeometryKeyword::NumericPoint
        }
    } else if english_word(text, 0, "from").is_some() {
        GeometryKeyword::NumericSegment
    } else if english_word(text, 0, "horizontal").is_some() {
        if text.char_indices().any(|(i, c)| {
            matches!(c, '-' | '–') && text[..i].trim_end().ends_with(|x: char| x.is_ascii_digit())
        }) || text
            .split_whitespace()
            .any(|w| w.eq_ignore_ascii_case("to"))
        {
            GeometryKeyword::NumericRange
        } else {
            GeometryKeyword::NumericPoint
        }
    } else {
        return None;
    };
    Some(Phrase {
        span: SourceSpan {
            start_byte: start,
            end_byte: end,
        },
        words,
        body: SourceSpan {
            start_byte: begin,
            end_byte: begin + text.len(),
        },
        angle,
        keyword,
    })
}

pub fn phrases(
    source: &str,
    language: ResolvedInstructionLanguage,
) -> impl Iterator<Item = Phrase> + '_ {
    let mut end = 0;
    source.char_indices().filter_map(move |(i, c)| {
        if i < end || !matches!(c, '「' | '"' | '“' | 'w' | 'W') {
            return None;
        }
        let p = at(source, i, language)?;
        end = p.span.end_byte;
        Some(p)
    })
}

/// Blank protected text without shifting any byte offsets.
pub fn masked(source: &str, language: ResolvedInstructionLanguage) -> String {
    let mut out = crate::chunk_title::blank_title_lines(source, &crate::ddl_title_lines(source));
    for p in phrases(source, language) {
        out.replace_range(
            p.span.start_byte..p.span.end_byte,
            &" ".repeat(p.span.end_byte - p.span.start_byte),
        );
    }
    out
}

pub(crate) fn point(
    source: &str,
    p: Phrase,
    lang: ResolvedInstructionLanguage,
) -> Option<SegmentPoint> {
    let (end, point) = match lang {
        ResolvedInstructionLanguage::Ja => japanese_point(source, p.body.start_byte),
        ResolvedInstructionLanguage::En => english_point(source, p.body.start_byte),
    }?;
    (end == p.body.end_byte).then_some(point)
}

pub(super) fn range(
    source: &str,
    p: Phrase,
    lang: ResolvedInstructionLanguage,
) -> Option<NumericRangeLexeme> {
    let body = match lang {
        ResolvedInstructionLanguage::Ja => japanese_body(source, p.body.start_byte),
        ResolvedInstructionLanguage::En => english_body(source, p.body.start_byte),
    }?;
    (body.end == p.body.end_byte).then_some(NumericRangeLexeme {
        span: p.span,
        bounds: body.bounds,
        bound_spans: body.bound_spans,
        annotation: Some(p.words),
    })
}

/// Keep the writer's wording when its retry still exceeds the vertex limit.
pub fn clear_overlong_paths(source: &str, lang: ResolvedInstructionLanguage) -> Option<String> {
    let spans: Vec<_> = phrases(source, lang)
        .filter(|p| {
            p.keyword == GeometryKeyword::NumericSegment
                && segment(source, *p, lang).is_some_and(|s| s.via.len() > MAX_PATH_VIA_POINTS)
        })
        .map(|p| p.body)
        .collect();
    if spans.is_empty() {
        return None;
    }
    let mut result = source.to_owned();
    for span in spans.into_iter().rev() {
        result.replace_range(span.start_byte..span.end_byte, "");
    }
    Some(result)
}

pub(super) fn segment(
    source: &str,
    p: Phrase,
    lang: ResolvedInstructionLanguage,
) -> Option<NumericSegmentLexeme> {
    let start = p.body.start_byte;
    let ja = lang == ResolvedInstructionLanguage::Ja;
    let (mut cursor, from) = if ja {
        japanese_point(
            source,
            if source[start..].starts_with("画面の") {
                start + "画面の".len()
            } else {
                start
            },
        )?
    } else {
        english_point(
            source,
            skip_english_space_required(source, english_word(source, start, "from")?)?,
        )?
    };
    let mut via = Vec::new();
    loop {
        let (end, to) = if ja {
            japanese_point(
                source,
                literal(source, skip_japanese_space(source, cursor), "から")?,
            )?
        } else {
            let word = english_word(source, skip_english_space_required(source, cursor)?, "to")?;
            english_point(source, skip_english_space_required(source, word)?)?
        };
        let finish = if ja {
            literal(source, skip_japanese_space(source, end), "まで")
        } else {
            Some(end)
        };
        if finish == Some(p.body.end_byte) {
            let mut segment = segment_lexeme(p.span.start_byte, p.span.end_byte, from, to);
            segment.via = via;
            return Some(segment);
        }
        via.push(to);
        cursor = end;
    }
}
