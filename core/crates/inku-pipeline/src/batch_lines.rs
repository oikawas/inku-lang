//! Shared physical-line normalization for batch input and prompt history.

use serde_json::{Map, Value, json};

use crate::shipping_defaults::{Refused, refused};

/// Fold CRLF as one break and every other supported separator to LF.
pub(crate) fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace(['\r', '\u{0085}', '\u{2028}', '\u{2029}'], "\n")
}

/// Trim Unicode White_Space and U+FEFF from the edges of batch text.
pub(crate) fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Option<Result<Value, Refused>> {
    if action != "batch_lines" {
        return None;
    }
    Some((|| {
        let text = request
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| refused("invalid", "text must be a string"))?;
        let text = normalize(text);
        let lines: Vec<Value> = text
            .split('\n')
            .enumerate()
            .map(|(index, line)| json!({"line":index + 1,"text":trim(line)}))
            .collect();
        Ok(json!({"outcome":"ok","text":text,"lines":lines}))
    })())
}
