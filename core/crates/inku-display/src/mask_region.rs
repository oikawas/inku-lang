//! How little of the canvas each mask has to cover.
//!
//! A tool's fill writes its mask nine canvases large, whatever it fills. Skia opens
//! two layers over a mask's region for every use, so a work of many small filled
//! shapes drew most of the canvas twice for each one. Nothing outside the masked
//! content is ever seen, so the region can end around that content.
//!
//! The bounds only ever err on the large side; content they cannot bound keeps its
//! mask as written.

use std::collections::HashMap;
use std::ops::Range;

use roxmltree::{Document, Node};

use crate::rewrite::plain_number;

const REGION: [&str; 4] = ["x", "y", "width", "height"];

/// The free space kept around the content, as a part of the canvas: at least one
/// pixel of any picture 64 or more pixels wide, so the region's own edge never
/// softens the content's.
const MARGIN: f64 = 1.0 / 64.0;

/// Only a region ending up under this part of the canvas's square is worth the edit:
/// a work has few larger ones, so they cost little, and moving a layer's edge can
/// round large soft surfaces a level or two differently.
const WORTHWHILE: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Bounds {
    fn around(points: impl IntoIterator<Item = (f64, f64)>) -> Option<Self> {
        points
            .into_iter()
            .map(|(x, y)| Self {
                left: x,
                top: y,
                right: x,
                bottom: y,
            })
            .reduce(Self::union)
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    fn outset(self, by: f64) -> Self {
        Self {
            left: self.left - by,
            top: self.top - by,
            right: self.right + by,
            bottom: self.bottom + by,
        }
    }

    fn intersection(self, other: Self) -> Option<Self> {
        let both = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (both.left < both.right && both.top < both.bottom).then_some(both)
    }
}

/// What a node draws: its geometry, which sizes a filter, and everything it paints.
#[derive(Clone, Copy)]
struct Extent {
    geometry: Bounds,
    painted: Bounds,
}

/// The attribute values to replace so that each mask ends around what it masks.
pub(crate) fn tightened(document: &Document<'_>, canvas: f64) -> Vec<(Range<usize>, String)> {
    let ids: HashMap<&str, Node<'_, '_>> = document
        .descendants()
        .filter_map(|node| node.attribute("id").map(|id| (id, node)))
        .collect();
    // Every use of a mask, in the coordinates of the masked element itself.
    let mut uses: HashMap<&str, Option<Bounds>> = HashMap::new();
    for node in document.descendants() {
        let Some(id) = node.attribute("mask").and_then(local_id) else {
            continue;
        };
        let content = extent(node, &ids).map(|extent| extent.painted);
        uses.entry(id)
            .and_modify(|all| *all = all.zip(content).map(|(all, one)| all.union(one)))
            .or_insert(content);
    }
    let mut edits = Vec::new();
    for (id, content) in uses {
        let (Some(content), Some(mask)) = (content, ids.get(id)) else {
            continue;
        };
        if mask.tag_name().name() != "mask" || mask.attribute("maskUnits") != Some("userSpaceOnUse")
        {
            continue;
        }
        let Some(written) = region(*mask) else {
            continue;
        };
        let Some(tight) = written.intersection(content.outset(canvas * MARGIN)) else {
            continue;
        };
        let area = (tight.right - tight.left) * (tight.bottom - tight.top);
        if tight == written || area > canvas * canvas * WORTHWHILE {
            continue;
        }
        let values = [
            tight.left,
            tight.top,
            tight.right - tight.left,
            tight.bottom - tight.top,
        ];
        for (name, value) in REGION.into_iter().zip(values) {
            if let Some(attribute) = mask.attribute_node(name) {
                edits.push((attribute.range_value(), value.to_string()));
            }
        }
    }
    edits
}

fn local_id(reference: &str) -> Option<&str> {
    reference
        .trim()
        .strip_prefix("url(#")
        .and_then(|rest| rest.strip_suffix(')'))
}

fn number(node: Node<'_, '_>, name: &str) -> Option<f64> {
    node.attribute(name).and_then(plain_number)
}

fn number_or(node: Node<'_, '_>, name: &str, default: f64) -> Option<f64> {
    match node.attribute(name) {
        Some(value) => plain_number(value),
        None => Some(default),
    }
}

fn region(node: Node<'_, '_>) -> Option<Bounds> {
    let [x, y, width, height] = REGION.map(|name| number(node, name));
    let (width, height) = (width?, height?);
    (width > 0.0 && height > 0.0).then_some(Bounds::rect(x?, y?, width, height))
}

/// The nearest value a node or its ancestors give, as presentation attributes inherit.
fn inherited<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.ancestors().find_map(|node| node.attribute(name))
}

/// `None` when the node holds something this cannot bound.
fn extent(node: Node<'_, '_>, ids: &HashMap<&str, Node<'_, '_>>) -> Option<Extent> {
    let drawn = if node.tag_name().name() == "g" {
        let mut all: Option<Extent> = None;
        for child in node.children().filter(Node::is_element) {
            if child.has_attribute("transform") {
                return None;
            }
            let one = extent(child, ids)?;
            all = Some(match all {
                Some(all) => Extent {
                    geometry: all.geometry.union(one.geometry),
                    painted: all.painted.union(one.painted),
                },
                None => one,
            });
        }
        all?
    } else {
        let geometry = shape(node)?;
        Extent {
            geometry,
            painted: geometry.outset(stroke_reach(node)?),
        }
    };
    match node.attribute("filter") {
        None | Some("none") => Some(drawn),
        Some(filter) => Some(Extent {
            // A filter paints nothing outside its region.
            painted: drawn
                .painted
                .union(filter_region(*ids.get(local_id(filter)?)?, drawn.geometry)?),
            ..drawn
        }),
    }
}

/// How far a stroke reaches past the geometry: a mitred join at its limit, or a square cap.
fn stroke_reach(node: Node<'_, '_>) -> Option<f64> {
    if matches!(inherited(node, "stroke"), None | Some("none")) {
        return Some(0.0);
    }
    let value = |name, default| match inherited(node, name) {
        Some(value) => plain_number(value),
        None => Some(default),
    };
    let miter = value("stroke-miterlimit", 4.0)?;
    Some(value("stroke-width", 1.0)?.abs() / 2.0 * miter.max(std::f64::consts::SQRT_2))
}

fn filter_region(filter: Node<'_, '_>, geometry: Bounds) -> Option<Bounds> {
    if filter.attribute("filterUnits") == Some("userSpaceOnUse") {
        return region(filter);
    }
    let part = |name, default| match filter.attribute(name) {
        Some(value) => match value.strip_suffix('%') {
            Some(percent) => plain_number(percent).map(|percent| percent / 100.0),
            None => plain_number(value),
        },
        None => Some(default),
    };
    let (width, height) = (
        geometry.right - geometry.left,
        geometry.bottom - geometry.top,
    );
    Some(Bounds::rect(
        geometry.left + part("x", -0.1)? * width,
        geometry.top + part("y", -0.1)? * height,
        part("width", 1.2)? * width,
        part("height", 1.2)? * height,
    ))
}

fn shape(node: Node<'_, '_>) -> Option<Bounds> {
    match node.tag_name().name() {
        "path" => path(node.attribute("d")?),
        "rect" => Some(Bounds::rect(
            number_or(node, "x", 0.0)?,
            number_or(node, "y", 0.0)?,
            number(node, "width")?,
            number(node, "height")?,
        )),
        "circle" | "ellipse" => {
            let (cx, cy) = (number_or(node, "cx", 0.0)?, number_or(node, "cy", 0.0)?);
            let (rx, ry) = match number(node, "r") {
                Some(r) => (r, r),
                None => (number(node, "rx")?, number(node, "ry")?),
            };
            Some(Bounds::rect(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry))
        }
        "line" => Bounds::around([
            (number_or(node, "x1", 0.0)?, number_or(node, "y1", 0.0)?),
            (number_or(node, "x2", 0.0)?, number_or(node, "y2", 0.0)?),
        ]),
        "polygon" | "polyline" => pairs(node.attribute("points")?),
        _ => None,
    }
}

fn pairs(numbers: &str) -> Option<Bounds> {
    let numbers: Vec<f64> = numbers
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .map(plain_number)
        .collect::<Option<_>>()?;
    let (points, []) = numbers.as_chunks::<2>() else {
        return None;
    };
    Bounds::around(points.iter().map(|[x, y]| (*x, *y)))
}

/// The box of every point and control point, which holds the curves. Only the
/// absolute commands that write out all such points are read: `S` and `T` leave one
/// to be reflected, which may lie outside the box.
fn path(d: &str) -> Option<Bounds> {
    let mut all: Option<Bounds> = None;
    for part in d.split_inclusive(|c: char| c.is_ascii_alphabetic()) {
        // Each part holds one command's numbers and the letter of the next command.
        let (numbers, next) = match part.char_indices().next_back() {
            Some((at, letter)) if letter.is_ascii_alphabetic() => (&part[..at], Some(letter)),
            _ => (part, None),
        };
        if next.is_some_and(|letter| !"MLQCZz".contains(letter)) {
            return None;
        }
        if numbers.trim().is_empty() {
            continue;
        }
        let one = pairs(numbers)?;
        all = Some(all.map_or(one, |all| all.union(one)));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASK: &str = r#"<mask id="m" maskUnits="userSpaceOnUse" x="-1000" y="-1000" width="3000" height="3000"><rect x="-1000" y="-1000" width="3000" height="3000" fill="white"/></mask>"#;

    /// The region the mask of `content` is given on a canvas 640 wide (a margin of 10).
    fn tight(content: &str) -> Option<Vec<f64>> {
        let svg = format!("<svg><defs>{MASK}</defs>{content}</svg>");
        let document = Document::parse(&svg).unwrap();
        let mut edits = tightened(&document, 640.0);
        edits.sort_by_key(|(range, _)| range.start);
        (!edits.is_empty()).then(|| {
            edits
                .iter()
                .map(|(_, value)| value.parse().unwrap())
                .collect()
        })
    }

    #[test]
    fn a_mask_ends_around_what_it_masks() {
        assert_eq!(
            tight(
                r#"<g mask="url(#m)" transform="rotate(30)"><path d="M 100 200 L 150 200 Q 160 230 100 240 Z"/></g>"#
            ),
            Some(vec![90.0, 190.0, 80.0, 60.0])
        );
        // Two uses share one region; a stroke reaches past its line by its mitre.
        assert_eq!(
            tight(
                r#"<g stroke="red" stroke-width="2"><g mask="url(#m)"><line x1="0" y1="50" x2="20" y2="50"/></g></g><circle mask="url(#m)" cx="100" cy="50" r="10"/>"#
            ),
            Some(vec![-14.0, 30.0, 134.0, 40.0])
        );
    }

    #[test]
    fn a_filter_widens_the_region_it_paints() {
        let filter = r#"<filter id="f" x="-50%" y="0" width="200%" height="1"><feGaussianBlur stdDeviation="1"/></filter>"#;
        assert_eq!(
            tight(&format!(
                r#"{filter}<g mask="url(#m)"><g filter="url(#f)"><rect x="100" y="100" width="40" height="20"/></g></g>"#
            )),
            Some(vec![70.0, 90.0, 100.0, 40.0])
        );
    }

    #[test]
    fn a_mask_over_much_of_the_canvas_stays_as_written() {
        assert_eq!(
            tight(r#"<rect mask="url(#m)" width="400" height="400"/>"#),
            None
        );
    }

    #[test]
    fn content_that_cannot_be_bounded_keeps_its_mask() {
        for content in [
            r#"<g mask="url(#m)"><path d="M 0 0 l 10 10"/></g>"#,
            r#"<g mask="url(#m)"><path d="M 0 0 Q 100 0 100 100 T 200 100"/></g>"#,
            r#"<g mask="url(#m)"><path d="M 0 0 A 5 5 0 0 1 10 10"/></g>"#,
            r#"<g mask="url(#m)"><g transform="scale(2)"><rect width="1" height="1"/></g></g>"#,
            r##"<g mask="url(#m)"><use href="#x"/></g>"##,
            r#"<g mask="url(#m)"><rect width="1" height="1" filter="url(#gone)"/></g>"#,
            // One use that cannot be bounded keeps the region for all of them.
            r##"<rect mask="url(#m)" width="1" height="1"/><g mask="url(#m)"><use href="#x"/></g>"##,
        ] {
            assert_eq!(tight(content), None, "{content}");
        }
    }
}
