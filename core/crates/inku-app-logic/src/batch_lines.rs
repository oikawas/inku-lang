//! Shared physical-line normalization for batch input and prompt history.

use serde_json::{Map, Value, json};

use crate::input_whitespace::trim_input_whitespace;
use crate::shipping_defaults::{Refused, refused};

/// Fold CRLF as one break and every other supported separator to LF.
pub(crate) fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace(['\r', '\u{0085}', '\u{2028}', '\u{2029}'], "\n")
}

pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Option<Result<Value, Refused>> {
    if action != "batch_lines" && action != "batch_line_positions" {
        return None;
    }
    Some((|| {
        let text = request
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| refused("invalid", "text must be a string"))?;
        // Position the original physical lines, including CRLF as one break.
        let mut starts = vec![(0usize, 0usize)];
        let mut scalar = 0usize;
        let mut utf16 = 0usize;
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            scalar += 1;
            utf16 += ch.len_utf16();
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
                scalar += 1;
                utf16 += 1;
            }
            if matches!(ch, '\r' | '\n' | '\u{0085}' | '\u{2028}' | '\u{2029}') {
                starts.push((scalar, utf16));
            }
        }
        let text = normalize(text);
        let ranges: Vec<Value> = starts
            .into_iter()
            .map(|(start, start_utf16)| json!({"start":start,"start_utf16":start_utf16}))
            .collect();
        let lines: Vec<Value> = text
            .split('\n')
            .enumerate()
            .map(|(index, line)| json!({"line":index + 1,"text":trim_input_whitespace(line)}))
            .collect();
        if action == "batch_line_positions" {
            Ok(json!({"outcome":"ok","text":text,"lines":lines,"line_starts":ranges}))
        } else {
            Ok(json!({"outcome":"ok","text":text,"lines":lines}))
        }
    })())
}
