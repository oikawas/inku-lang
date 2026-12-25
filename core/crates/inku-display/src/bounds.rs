//! What the elements of a display SVG paint, as boxes.
//!
//! The bounds only ever err on the large side; content they cannot bound is `None`,
//! and the rewrites that use them leave it as written.

use std::collections::HashMap;

use roxmltree::{Document, Node};

use crate::filter_reach;
use crate::rewrite::plain_number;

pub(crate) const REGION: [&str; 4] = ["x", "y", "width", "height"];

/// The free space kept around content, as a part of the canvas: at least one pixel
/// of any picture 64 or more pixels wide, so an edge drawn there never softens it.
pub(crate) const MARGIN: f64 = 1.0 / 64.0;

pub(crate) type Ids<'a, 'input> = HashMap<&'a str, Node<'a, 'input>>;

pub(crate) fn ids<'a, 'input>(document: &'a Document<'input>) -> Ids<'a, 'input> {
    document
        .descendants()
        .filter_map(|node| node.attribute("id").map(|id| (id, node)))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Bounds {
    pub(crate) fn around(points: impl IntoIterator<Item = (f64, f64)>) -> Option<Self> {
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

    pub(crate) fn rect(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        }
    }

    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub(crate) fn outset(self, by: f64) -> Self {
        Self {
            left: self.left - by,
            top: self.top - by,
            right: self.right + by,
            bottom: self.bottom + by,
        }
    }

    pub(crate) fn area(self) -> f64 {
        (self.right - self.left) * (self.bottom - self.top)
    }

    pub(crate) fn contains(self, other: Self) -> bool {
        self.union(other) == self
    }

    pub(crate) fn intersection(self, other: Self) -> Option<Self> {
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
pub(crate) struct Extent {
    pub geometry: Bounds,
    pub painted: Bounds,
}

pub(crate) fn local_id(reference: &str) -> Option<&str> {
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

pub(crate) fn region(node: Node<'_, '_>) -> Option<Bounds> {
    let [x, y, width, height] = REGION.map(|name| number(node, name));
    let (width, height) = (width?, height?);
    (width > 0.0 && height > 0.0).then_some(Bounds::rect(x?, y?, width, height))
}

/// The nearest value a node or its ancestors give, as presentation attributes inherit.
pub(crate) fn inherited<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.ancestors().find_map(|node| node.attribute(name))
}

/// What a node paints, its own filter included. `None` when it holds something this
/// cannot bound.
pub(crate) fn extent(node: Node<'_, '_>, ids: &Ids<'_, '_>) -> Option<Extent> {
    let source = source(node, ids)?;
    match node.attribute("filter") {
        None | Some("none") => Some(source),
        Some(filter) => {
            let filter = *ids.get(local_id(filter)?)?;
            let region = filter_region(filter, source.geometry)?;
            // A filter paints nothing outside its region, and most of them nothing
            // farther from what they are given than their primitives reach.
            let painted = match filter_reach::reach(filter) {
                Some(reach) => source
                    .painted
                    .outset(reach)
                    .intersection(region)
                    .unwrap_or(region),
                None => region,
            };
            Some(Extent { painted, ..source })
        }
    }
}

/// What a node gives its own filter: the content it draws before that filter.
pub(crate) fn source(node: Node<'_, '_>, ids: &Ids<'_, '_>) -> Option<Extent> {
    if node.tag_name().name() != "g" {
        let geometry = shape(node)?;
        return Some(Extent {
            geometry,
            painted: geometry.outset(stroke_reach(node)?),
        });
    }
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
    all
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

pub(crate) fn filter_region(filter: Node<'_, '_>, geometry: Bounds) -> Option<Bounds> {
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
