//! Whitespace used at the edges and between words of description input.

/// Unicode White_Space and U+FEFF, used for input and lock comparisons.
pub fn is_input_whitespace(character: char) -> bool {
    character.is_whitespace() || character == '\u{feff}'
}

/// Trim input whitespace from both edges.
pub fn trim_input_whitespace(text: &str) -> &str {
    text.trim_matches(is_input_whitespace)
}
