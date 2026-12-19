//! Small SVG-specific document tree serialized exactly once at the render boundary.

use std::cell::Cell;
use std::fmt::Write as _;

use crate::types::{CanvasSize, Point};

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
}

impl From<Element> for Node {
    fn from(value: Element) -> Self {
        Self::Element(value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

impl Element {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn attributes(&self) -> &[(String, String)] {
        &self.attributes
    }

    pub(crate) fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn children(&self) -> &[Node] {
        &self.children
    }

    pub(crate) fn into_children(self) -> Vec<Node> {
        self.children
    }

    pub(crate) fn with_children(mut self, children: Vec<Node>) -> Self {
        self.children = children;
        self
    }

    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.set_attr(name, value);
        self
    }

    /// Set or replace one attribute. An owned value is moved, not copied,
    /// which matters for path data of tens of kilobytes.
    pub fn set_attr(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, current)) = self
            .attributes
            .iter_mut()
            .find(|(current, _)| *current == name)
        {
            *current = value;
        } else {
            self.attributes.push((name, value));
        }
    }

    pub fn push(&mut self, child: impl Into<Node>) {
        self.children.push(child.into());
    }

    /// Every `id` this element and its descendants define.
    pub(crate) fn collect_ids(&self, out: &mut std::collections::BTreeSet<String>) {
        if let Some(id) = self.attribute("id") {
            out.insert(id.to_owned());
        }
        for child in &self.children {
            if let Node::Element(element) = child {
                element.collect_ids(out);
            }
        }
    }

    /// Whether a `url(#id)` or `#id` reference to `id` is written at or below this element.
    pub(crate) fn references(&self, id: &str) -> bool {
        let function = format!("url(#{id})");
        let reference = format!("#{id}");
        self.references_with(&function, &reference)
    }

    fn references_with(&self, function: &str, reference: &str) -> bool {
        self.attributes.iter().any(|(name, value)| {
            name != "d" && name != "id" && (value.contains(function) || value == reference)
        }) || self.children.iter().any(|child| match child {
            Node::Element(element) => element.references_with(function, reference),
            Node::Text(_) => false,
        })
    }

    /// Give the named ids a suffix, here and in every `url(#id)` and `#id`
    /// reference below this element, so a second copy of a mark defines
    /// nothing twice.
    pub(crate) fn rename_ids(&mut self, ids: &std::collections::BTreeSet<String>, suffix: &str) {
        for (name, value) in &mut self.attributes {
            if name == "id" {
                if ids.contains(value.as_str()) {
                    value.push_str(suffix);
                }
                continue;
            }
            if name == "d" || !value.contains('#') {
                continue;
            }
            if let Some(target) = value.strip_prefix('#')
                && ids.contains(target)
            {
                value.push_str(suffix);
                continue;
            }
            for id in ids {
                let reference = format!("url(#{id})");
                if value.contains(&reference) {
                    *value = value.replace(&reference, &format!("url(#{id}{suffix})"));
                }
            }
        }
        for child in &mut self.children {
            if let Node::Element(element) = child {
                element.rename_ids(ids, suffix);
            }
        }
    }

    pub fn push_text(&mut self, text: impl Into<String>) {
        self.children.push(Node::Text(text.into()));
    }

    /// Bytes [`Self::write`] produces before escaping, which only adds bytes.
    pub(crate) fn unescaped_len(&self) -> usize {
        let attributes = self
            .attributes
            .iter()
            .map(|(name, value)| name.len() + value.len() + 4)
            .sum::<usize>();
        let open = 1 + self.name.len() + attributes;
        if self.children.is_empty() {
            return open + 2;
        }
        let children = self
            .children
            .iter()
            .map(|child| match child {
                Node::Element(element) => element.unescaped_len(),
                Node::Text(text) => text.len(),
            })
            .sum::<usize>();
        open + 1 + children + 3 + self.name.len()
    }

    fn write(&self, output: &mut String) {
        output.push('<');
        output.push_str(&self.name);
        for (name, value) in &self.attributes {
            output.push(' ');
            output.push_str(name);
            output.push_str("=\"");
            escape_attribute(value, output);
            output.push('"');
        }
        if self.children.is_empty() {
            output.push_str("/>");
            return;
        }
        output.push('>');
        for child in &self.children {
            match child {
                Node::Element(element) => element.write(output),
                Node::Text(text) => escape_text(text, output),
            }
        }
        output.push_str("</");
        output.push_str(&self.name);
        output.push('>');
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    root: Element,
}

impl Document {
    #[must_use]
    pub fn new(canvas: CanvasSize) -> Self {
        let mut root = Element::new("svg")
            .attr("xmlns", "http://www.w3.org/2000/svg")
            .attr("version", "1.1")
            .attr("width", format_number(canvas.width))
            .attr("height", format_number(canvas.height))
            .attr(
                "viewBox",
                format!(
                    "0 0 {} {}",
                    format_number(canvas.width),
                    format_number(canvas.height)
                ),
            );
        root.push(Element::new("defs"));
        Self { root }
    }

    pub fn push(&mut self, child: impl Into<Node>) {
        self.root.push(child);
    }

    /// Add one reusable SVG definition without exposing document-tree internals.
    pub fn push_definition(&mut self, definition: Element) {
        match self.root.children.first_mut() {
            Some(Node::Element(defs)) if defs.name == "defs" => defs.push(definition),
            _ => {
                let mut defs = Element::new("defs");
                defs.push(definition);
                self.root.children.insert(0, defs.into());
            }
        }
    }

    /// The filters and clip-paths defined so far (copies), for a box walk that
    /// resolves a child's reference.
    #[cfg(feature = "geometry-export")]
    pub(crate) fn reference_definitions(&self) -> Vec<Element> {
        match self.root.children.first() {
            Some(Node::Element(defs)) if defs.name == "defs" => defs
                .children
                .iter()
                .filter_map(|node| match node {
                    Node::Element(element) if matches!(element.name(), "filter" | "clipPath") => {
                        Some(element.clone())
                    }
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Add a definition unless one with the same id is already there (the
    /// grain tiles that every face of one instruction shares, render engine 104).
    #[cfg(feature = "geometry-export")]
    pub(crate) fn push_definition_once(&mut self, definition: Element) {
        if let (Some(id), Some(Node::Element(defs))) =
            (definition.attribute("id"), self.root.children.first())
            && defs.name == "defs"
            && defs.children.iter().any(
                |node| matches!(node, Node::Element(existing) if existing.attribute("id") == Some(id)),
            )
        {
            return;
        }
        self.push_definition(definition);
    }

    #[must_use]
    pub fn serialize(&self) -> String {
        let mut output = String::with_capacity(self.root.unescaped_len().max(4096));
        self.root.write(&mut output);
        output
    }
}

#[must_use]
pub fn format_number(value: f64) -> String {
    let mut formatted = String::new();
    write_number(&mut formatted, value);
    formatted
}

thread_local! {
    /// How many non-finite numbers [`write_number`] has written on this thread.
    static NON_FINITE_WRITES: Cell<usize> = const { Cell::new(0) };
}

/// The running count of non-finite numbers written on this thread.
///
/// Rendering runs on one thread, so the count's change across one
/// instruction's marks tells whether that instruction wrote one.
pub(crate) fn non_finite_writes() -> usize {
    NON_FINITE_WRITES.with(Cell::get)
}

/// Append the text of [`format_number`] to `output`.
///
/// Six decimals, then trailing zeros and a bare point removed; a value that
/// rounds to zero is `0`, never `-0`. Path data writes thousands of numbers,
/// so they go straight into one buffer.
pub(crate) fn write_number(output: &mut String, value: f64) {
    let rounded = if value == -0.0 { 0.0 } else { value };
    if !write_micros(output, rounded) {
        write_exact(output, rounded);
    }
}

/// Numbers below this magnitude keep their millionths within an f64's
/// 53-bit integer range, where the fast path counts them exactly.
const FAST_NUMBER_LIMIT: f64 = 1.0e9;

/// Write `value` from its count of millionths, as [`write_exact`] would.
///
/// `{:.6}` rounds the exact binary value, while `value * 1e6` is itself
/// rounded once. The two agree unless the product lies within that rounding
/// error of a half, so such values, like very large and non-finite ones,
/// return `false` for the exact formatter.
fn write_micros(output: &mut String, value: f64) -> bool {
    if value.is_nan() || value.abs() >= FAST_NUMBER_LIMIT {
        return false;
    }
    let scaled = value.abs() * 1.0e6;
    if ((scaled - scaled.trunc()) - 0.5).abs() <= scaled * f64::EPSILON {
        return false;
    }
    // Below 1e15 the cast is exact.
    let mut micros = scaled.round() as u64;
    let negative = value < 0.0 && micros != 0;
    // Digits from the right: at most ten whole digits, a point and six decimals.
    let mut digits = [0u8; 18];
    let mut at = digits.len();
    let mut decimals = 6;
    while decimals > 0 && micros.is_multiple_of(10) {
        micros /= 10;
        decimals -= 1;
    }
    for _ in 0..decimals {
        at -= 1;
        digits[at] = b'0' + (micros % 10) as u8;
        micros /= 10;
    }
    if decimals > 0 {
        at -= 1;
        digits[at] = b'.';
    }
    loop {
        at -= 1;
        digits[at] = b'0' + (micros % 10) as u8;
        micros /= 10;
        if micros == 0 {
            break;
        }
    }
    if negative {
        output.push('-');
    }
    output.push_str(std::str::from_utf8(&digits[at..]).expect("ASCII digits"));
    true
}

/// Write `value` through `{:.6}`, then trim trailing zeros and a bare point.
///
/// `{:.6}` keeps the sign of a negative value that rounds to zero; that `-0`
/// is written as `0`.
fn write_exact(output: &mut String, value: f64) {
    let start = output.len();
    write!(output, "{value:.6}").expect("writing to a String cannot fail");
    // Non-finite values print without a point (`NaN`, `inf`) and are kept as
    // they are. The count lets the render boundary name the instruction when
    // it refuses them afterwards.
    if !value.is_finite() {
        NON_FINITE_WRITES.with(|count| count.set(count.get().wrapping_add(1)));
    }
    if output[start..].contains('.') {
        let trimmed = output.trim_end_matches('0').len();
        output.truncate(trimmed);
        if output.ends_with('.') {
            output.pop();
        }
        if &output[start..] == "-0" {
            output.replace_range(start.., "0");
        }
    }
}

fn write_point(output: &mut String, point: Point, separator: char) {
    write_number(output, point.x);
    output.push(separator);
    write_number(output, point.y);
}

/// `M x y L x y ... Z`, or an empty string for no points.
#[must_use]
pub(crate) fn closed_polyline_path(points: &[Point]) -> String {
    if points.is_empty() {
        return String::new();
    }
    let mut path = String::with_capacity(points.len() * 24 + 4);
    path.push_str("M ");
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            path.push_str(" L ");
        }
        write_point(&mut path, *point, ' ');
    }
    path.push_str(" Z");
    path
}

/// `M x y L x y ...`, or an empty string for no points.
#[must_use]
pub(crate) fn open_polyline_path(points: &[Point]) -> String {
    let mut path = String::with_capacity(points.len() * 24);
    for (index, point) in points.iter().enumerate() {
        path.push_str(if index == 0 { "M " } else { " L " });
        write_point(&mut path, *point, ' ');
    }
    path
}

/// `x,y x,y ...` for a `points` attribute.
#[must_use]
pub(crate) fn points_list(points: &[Point]) -> String {
    let mut list = String::with_capacity(points.len() * 22);
    for (index, point) in points.iter().enumerate() {
        if index > 0 {
            list.push(' ');
        }
        write_point(&mut list, *point, ',');
    }
    list
}

fn escape_attribute(value: &str, output: &mut String) {
    // The escaped characters are ASCII, which never occurs inside a multi-byte
    // UTF-8 character; a value without them (most path data) is written whole.
    if !value
        .bytes()
        .any(|byte| matches!(byte, b'&' | b'<' | b'>' | b'"' | b'\''))
    {
        output.push_str(value);
        return;
    }
    for character in value.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            _ => output.push(character),
        }
    }
}

fn escape_text(value: &str, output: &mut String) {
    if !value.bytes().any(|byte| matches!(byte, b'&' | b'<' | b'>')) {
        output.push_str(value);
        return;
    }
    for character in value.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            _ => output.push(character),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The escape writes the bytes the character-by-character escape wrote,
    /// with and without the escaped characters, among multi-byte ones.
    #[test]
    fn escaping_matches_the_character_by_character_form() {
        let by_character = |value: &str, attribute: bool| {
            let mut output = String::new();
            for character in value.chars() {
                match character {
                    '&' => output.push_str("&amp;"),
                    '<' => output.push_str("&lt;"),
                    '>' => output.push_str("&gt;"),
                    '"' if attribute => output.push_str("&quot;"),
                    '\'' if attribute => output.push_str("&apos;"),
                    _ => output.push(character),
                }
            }
            output
        };
        for value in [
            "",
            "M 1 2 L 3.5 -4 Z",
            "あい🖌",
            "a&b\"c'd<e>f",
            "墨&\"筆'<🖌>",
        ] {
            let (mut attribute, mut text) = (String::new(), String::new());
            escape_attribute(value, &mut attribute);
            escape_text(value, &mut text);
            assert_eq!(attribute, by_character(value, true));
            assert_eq!(text, by_character(value, false));
        }
    }

    fn exact(value: f64) -> String {
        let mut output = String::new();
        write_exact(&mut output, if value == -0.0 { 0.0 } else { value });
        output
    }

    #[test]
    fn the_fast_number_path_writes_what_the_exact_formatter_writes() {
        // A value one step either side of each half-millionth is where a
        // single rounding of `value * 1e6` could pick the other neighbour.
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..50_000 {
            let bits = next();
            let magnitude = 10f64.powi((bits % 13) as i32 - 4);
            let unit = (bits >> 11) as f64 / (1u64 << 53) as f64;
            let value = (unit - 0.5) * 2.0 * magnitude;
            let half = ((value * 1.0e6).trunc() + 0.5) / 1.0e6;
            for candidate in [
                value,
                half,
                f64::from_bits(half.to_bits() + 1),
                f64::from_bits(half.to_bits() - 1),
            ] {
                assert_eq!(format_number(candidate), exact(candidate), "{candidate:e}");
            }
        }
        assert_eq!(format_number(-1.0e-7), "0");
        assert_eq!(format_number(-4.0e-7), "0");
        for value in [
            0.0,
            -0.0,
            -1.0e-7,
            5.0e-7,
            -5.0e-7,
            0.9999995,
            999_999_999.9999995,
            1.0e9,
            -2.5e-6,
            1.5e-6,
        ] {
            assert_eq!(format_number(value), exact(value), "{value:e}");
        }
    }
}
