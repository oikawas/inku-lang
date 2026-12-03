//! The headnote line breaking of the shared card.
//!
//! Japanese breaks between characters and Latin between words, so a run of
//! characters that are not full-width is kept together until it no longer fits.
//! A character is what the eye sees as one (an extended grapheme cluster): a kana
//! with a combining voiced mark, an emoji sequence or a flag counts once, with the
//! width of its first scalar.

use unicode_segmentation::UnicodeSegmentation;

/// Python's `str.isspace` for one scalar (White_Space and U+001C..U+001F).
fn is_space(ch: char) -> bool {
    ch.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&ch)
}

/// Advance in em: the full-width forms take one em, everything else half.
fn advance_of(ch: char) -> f64 {
    let code = ch as u32;
    if matches!(
        code,
        0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
    ) {
        1.0
    } else {
        0.5
    }
}

fn flush(
    lines: &mut Vec<String>,
    line: &mut String,
    width: &mut f64,
    token: &mut String,
    token_width: &mut f64,
    max_em: f64,
) {
    if token.is_empty() {
        return;
    }
    if *width + *token_width > max_em && !line.is_empty() {
        lines.push(std::mem::take(line));
        *line = std::mem::take(token);
        *width = *token_width;
    } else {
        line.push_str(token);
        *width += *token_width;
        token.clear();
    }
    *token_width = 0.0;
}

/// Break `text` into lines of at most `max_em` ems.
pub fn wrap_headnote(text: &str, max_em: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    for paragraph in text.split('\n') {
        if paragraph.trim_matches(is_space).is_empty() {
            continue;
        }
        let (mut line, mut width) = (String::new(), 0.0);
        let (mut token, mut token_width) = (String::new(), 0.0);
        for cluster in paragraph.graphemes(true) {
            let first = cluster.chars().next().unwrap_or(' ');
            let advance = advance_of(first);
            let space = is_space(first);
            if advance == 1.0 || space {
                flush(
                    &mut lines,
                    &mut line,
                    &mut width,
                    &mut token,
                    &mut token_width,
                    max_em,
                );
                if space && line.is_empty() {
                    continue;
                }
                if width + advance > max_em && !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    width = 0.0;
                    if space {
                        continue;
                    }
                }
                line.push_str(cluster);
                width += advance;
            } else {
                token.push_str(cluster);
                token_width += advance;
            }
        }
        flush(
            &mut lines,
            &mut line,
            &mut width,
            &mut token,
            &mut token_width,
            max_em,
        );
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// The headnote lines of a card: at most `max_lines`, the last one ending in an
/// ellipsis (replacing its last character) when the text did not fit.
/// The second value is whether the text was cut.
pub fn headnote_lines(text: &str, max_em: f64, max_lines: usize) -> (Vec<String>, bool) {
    let mut lines = wrap_headnote(text, max_em);
    let cut = lines.len() > max_lines;
    if cut {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            let mut clusters: Vec<&str> = last.graphemes(true).collect();
            *last = if clusters.len() > 1 {
                clusters.pop();
                clusters.concat() + "…"
            } else {
                "…".to_string()
            };
        }
    }
    (lines, cut)
}
