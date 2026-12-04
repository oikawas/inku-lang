//! The painted bounding box of a drawn [`Element`] tree, in the tree's own
//! user space (render engine 105).
//!
//! The box is a safe over-estimate: it holds every pixel the tree can paint
//! (stroke, child filter regions, clip-paths in user space) and drops what only
//! narrows the painting (masks, opacity). Anything the walk cannot bound (a
//! `use`, text, an image, an unknown element, a reference that does not
//! resolve, a number that does not parse) makes the answer `None`, and the
//! caller keeps its wider region. The walk follows the shape reading of
//! `compat_clip` and does not change it.

use std::collections::BTreeMap;

use kurbo::{Affine, BezPath, Shape};

use crate::svg::{Element, Node};

/// Why a tree's box could not be worked out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unbounded {
    UnknownElement,
    TextNode,
    BadNumber,
    BadTransform,
    BadPath,
    UnresolvedReference,
    UnsupportedFilter,
    UnsupportedClip,
    UnsupportedStyle,
    NoBounds,
    TooDeep,
}

/// An axis-aligned box `[x0, y0, x1, y1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Rect {
    fn union(self, other: Self) -> Self {
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    fn intersect(self, other: Self) -> Option<Self> {
        let result = Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        };
        (result.x0 <= result.x1 && result.y0 <= result.y1).then_some(result)
    }

    fn grow(self, dx: f64, dy: f64) -> Self {
        Self {
            x0: self.x0 - dx,
            y0: self.y0 - dy,
            x1: self.x1 + dx,
            y1: self.y1 + dy,
        }
    }

    fn transformed(self, transform: Affine) -> Self {
        let corners = [
            (self.x0, self.y0),
            (self.x1, self.y0),
            (self.x1, self.y1),
            (self.x0, self.y1),
        ]
        .map(|corner| transform * kurbo::Point::from(corner));
        let mut result = Self {
            x0: corners[0].x,
            y0: corners[0].y,
            x1: corners[0].x,
            y1: corners[0].y,
        };
        for corner in &corners[1..] {
            result.x0 = result.x0.min(corner.x);
            result.y0 = result.y0.min(corner.y);
            result.x1 = result.x1.max(corner.x);
            result.y1 = result.y1.max(corner.y);
        }
        result
    }

    fn is_finite(self) -> bool {
        [self.x0, self.y0, self.x1, self.y1]
            .iter()
            .all(|v| v.is_finite())
    }
}

fn join(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.union(b)),
        (a, None) => a,
        (None, b) => b,
    }
}

/// The stroke facts that inherit down the tree.
#[derive(Clone, Copy)]
struct Pen {
    painted: bool,
    width: f64,
    miter: bool,
    miter_limit: f64,
}

impl Pen {
    const DEFAULT: Self = Self {
        painted: false,
        width: 1.0,
        miter: true,
        miter_limit: 4.0,
    };

    fn inherit(self, element: &Element) -> Result<Self, Unbounded> {
        let mut result = self;
        for (key, value) in element.attributes() {
            match key.as_str() {
                "stroke" => result.painted = value != "none",
                "stroke-width" => {
                    result.width = number(value)?;
                    if result.width < 0.0 {
                        return Err(Unbounded::BadNumber);
                    }
                }
                "stroke-linejoin" => result.miter = value == "miter" || value == "miter-clip",
                "stroke-miterlimit" => result.miter_limit = number(value)?.max(1.0),
                _ => {}
            }
        }
        Ok(result)
    }

    /// How far a stroke reaches past the path, in the path's own units: half
    /// the width, more for a miter join (up to the limit) and a square cap
    /// (the half diagonal).
    fn reach(self) -> f64 {
        if !self.painted || self.width <= 0.0 {
            return 0.0;
        }
        let factor = if self.miter {
            self.miter_limit.max(std::f64::consts::SQRT_2)
        } else {
            std::f64::consts::SQRT_2
        };
        self.width * 0.5 * factor
    }
}

struct Walk<'a> {
    /// Filters and clip-paths of the tree itself, by id.
    local: BTreeMap<&'a str, &'a Element>,
    /// Definitions the caller holds outside the tree.
    outside: &'a [&'a [Element]],
}

impl<'a> Walk<'a> {
    fn find(&self, id: &str) -> Option<&'a Element> {
        self.local.get(id).copied().or_else(|| {
            self.outside
                .iter()
                .flat_map(|list| list.iter())
                .rev()
                .find(|element| element.attribute("id") == Some(id))
        })
    }

    fn collect(&mut self, element: &'a Element, depth: usize) -> Result<(), Unbounded> {
        if depth > 128 {
            return Err(Unbounded::TooDeep);
        }
        if matches!(element.name(), "filter" | "clipPath")
            && let Some(id) = element.attribute("id")
        {
            self.local.insert(id, element);
        }
        for node in element.children() {
            if let Node::Element(child) = node {
                self.collect(child, depth + 1)?;
            }
        }
        Ok(())
    }
}

/// What one element paints, in the element's parent space, and the geometry
/// box (no stroke) an `objectBoundingBox` unit reads.
struct Out {
    geometry: Option<Rect>,
    painted: Option<Rect>,
}

/// The box of what `element` paints: `[x0, y0, x1, y1]` in its own space
/// (the space its `transform` attribute maps into). `definitions` are the
/// reusable definitions the caller holds outside the tree, searched for a
/// child's filter or clip-path the tree does not define itself.
pub(crate) fn element_bounds(
    element: &Element,
    definitions: &[&[Element]],
) -> Result<[f64; 4], Unbounded> {
    let mut walk = Walk {
        local: BTreeMap::new(),
        outside: definitions,
    };
    walk.collect(element, 0)?;
    // The root's own transform is part of the answer: the caller's filter sits
    // on a wrapper without one, in the space the root's parent would be.
    let out = walk.visit(element, Pen::DEFAULT, 0)?;
    let painted = out.painted.ok_or(Unbounded::NoBounds)?;
    if !painted.is_finite() {
        return Err(Unbounded::BadNumber);
    }
    Ok([painted.x0, painted.y0, painted.x1, painted.y1])
}

impl Walk<'_> {
    fn visit(&self, element: &Element, inherited: Pen, depth: usize) -> Result<Out, Unbounded> {
        if depth > 128 {
            return Err(Unbounded::TooDeep);
        }
        let name = element.name();
        if matches!(name, "defs" | "title" | "desc" | "metadata") {
            return Ok(Out {
                geometry: None,
                painted: None,
            });
        }
        if element.attribute("style").is_some()
            || element.attribute("vector-effect").is_some()
            || element.attributes().iter().any(|(key, value)| {
                (key.starts_with("marker") && value != "none")
                    || (key == "display" && value == "none")
            })
        {
            return Err(Unbounded::UnsupportedStyle);
        }
        let pen = inherited.inherit(element)?;
        let own = transform(element.attribute("transform"))?;

        // Content in the element's own space, before its filter and clip.
        let (geometry, mut painted) = if name == "g" {
            let (mut geometry, mut painted) = (None, None);
            for node in element.children() {
                match node {
                    Node::Text(_) => return Err(Unbounded::TextNode),
                    Node::Element(child) => {
                        let out = self.visit(child, pen, depth + 1)?;
                        geometry = join(geometry, out.geometry);
                        painted = join(painted, out.painted);
                    }
                }
            }
            (geometry, painted)
        } else {
            if !element.children().is_empty() {
                return Err(Unbounded::UnknownElement);
            }
            let geometry = shape_box(element)?;
            let reach = pen.reach();
            let painted = geometry.map(|rect| rect.grow(reach, reach));
            (geometry, painted)
        };
        if let Some(value) = element.attribute("filter")
            && value != "none"
        {
            let filter = self.reference(value, "filter")?;
            let region = filter_region(filter, geometry)?;
            painted = join(painted, region);
        }
        if let Some(value) = element.attribute("clip-path")
            && value != "none"
        {
            let clip = self.reference(value, "clipPath")?;
            if let Some(region) = self.clip_region(clip)? {
                painted = painted.and_then(|rect| rect.intersect(region));
            }
        }

        // Boxes so far are in the element's own space, stroke reach included
        // (a stroke's reach is a circle there, which the box holds); one
        // mapping through the transform takes them to the parent's space.
        let map = |rect: Option<Rect>| rect.map(|rect| rect.transformed(own));
        Ok(Out {
            geometry: map(geometry),
            painted: map(painted),
        })
    }

    fn reference(&self, value: &str, kind: &str) -> Result<&Element, Unbounded> {
        let id = value
            .trim()
            .strip_prefix("url(")
            .and_then(|rest| rest.strip_suffix(')'))
            .map(|rest| rest.trim().trim_matches(|c| c == '"' || c == '\''))
            .and_then(|rest| rest.strip_prefix('#'))
            .ok_or(if kind == "filter" {
                Unbounded::UnsupportedFilter
            } else {
                Unbounded::UnsupportedClip
            })?;
        let element = self.find(id).ok_or(Unbounded::UnresolvedReference)?;
        if element.name() != kind {
            return Err(Unbounded::UnresolvedReference);
        }
        Ok(element)
    }

    /// The area a user-space clip-path keeps, in the clipped element's space;
    /// `None` for an `objectBoundingBox` clip-path, which is not used to cut.
    fn clip_region(&self, clip: &Element) -> Result<Option<Rect>, Unbounded> {
        match clip.attribute("clipPathUnits") {
            Some("objectBoundingBox") => return Ok(None),
            None | Some("userSpaceOnUse") => {}
            Some(_) => return Err(Unbounded::UnsupportedClip),
        }
        let own = transform(clip.attribute("transform"))?;
        let mut region = None;
        for node in clip.children() {
            let Node::Element(child) = node else {
                return Err(Unbounded::TextNode);
            };
            region = join(region, clip_child_box(child, 0)?);
        }
        // An empty clip-path keeps nothing; its box is empty.
        Ok(Some(region.map(|rect| rect.transformed(own)).unwrap_or(
            Rect {
                x0: 0.0,
                y0: 0.0,
                x1: -1.0,
                y1: -1.0,
            },
        )))
    }
}

fn clip_child_box(element: &Element, depth: usize) -> Result<Option<Rect>, Unbounded> {
    if depth > 128 {
        return Err(Unbounded::TooDeep);
    }
    let own = transform(element.attribute("transform"))?;
    let rect = if element.name() == "g" {
        // Not a valid clipPath child; read it anyway rather than guess.
        let mut region = None;
        for node in element.children() {
            let Node::Element(child) = node else {
                return Err(Unbounded::TextNode);
            };
            region = join(region, clip_child_box(child, depth + 1)?);
        }
        region
    } else {
        if !element.children().is_empty() {
            return Err(Unbounded::UnknownElement);
        }
        shape_box(element)?
    };
    Ok(rect.map(|rect| rect.transformed(own)))
}

/// The region a filter keeps, in the filtered element's space.
fn filter_region(filter: &Element, geometry: Option<Rect>) -> Result<Option<Rect>, Unbounded> {
    let attribute = |name: &str| filter.attribute(name);
    match attribute("filterUnits") {
        Some("userSpaceOnUse") => {
            let value = |name: &str| -> Result<f64, Unbounded> {
                number(attribute(name).ok_or(Unbounded::UnsupportedFilter)?)
            };
            let (x, y) = (value("x")?, value("y")?);
            let (width, height) = (value("width")?, value("height")?);
            if width < 0.0 || height < 0.0 {
                return Err(Unbounded::BadNumber);
            }
            Ok(Some(Rect {
                x0: x,
                y0: y,
                x1: x + width,
                y1: y + height,
            }))
        }
        None | Some("objectBoundingBox") => {
            let Some(geometry) = geometry else {
                // No box: the element is not drawn through this filter.
                return Ok(None);
            };
            let fraction = |name: &str, default: f64| -> Result<f64, Unbounded> {
                match attribute(name) {
                    None => Ok(default),
                    Some(text) => match text.trim().strip_suffix('%') {
                        Some(percent) => Ok(number(percent)? / 100.0),
                        None => number(text),
                    },
                }
            };
            let (fx, fy) = (fraction("x", -0.1)?, fraction("y", -0.1)?);
            let (fw, fh) = (fraction("width", 1.2)?, fraction("height", 1.2)?);
            let (w, h) = (geometry.x1 - geometry.x0, geometry.y1 - geometry.y0);
            if fw < 0.0 || fh < 0.0 {
                return Err(Unbounded::BadNumber);
            }
            Ok(Some(Rect {
                x0: geometry.x0 + fx * w,
                y0: geometry.y0 + fy * h,
                x1: geometry.x0 + (fx + fw) * w,
                y1: geometry.y0 + (fy + fh) * h,
            }))
        }
        Some(_) => Err(Unbounded::UnsupportedFilter),
    }
}

/// The geometry box of one shape element, without any stroke, in its own
/// space (its `transform` is not applied).
fn shape_box(element: &Element) -> Result<Option<Rect>, Unbounded> {
    let value = |key: &str, default: Option<f64>| -> Result<f64, Unbounded> {
        match element.attribute(key) {
            Some(text) => number(text),
            None => default.ok_or(Unbounded::BadNumber),
        }
    };
    let from_box = |x0: f64, y0: f64, x1: f64, y1: f64| Ok(Some(Rect { x0, y0, x1, y1 }));
    match element.name() {
        "path" => {
            let data = element.attribute("d").ok_or(Unbounded::BadPath)?;
            let path = BezPath::from_svg(data).map_err(|_| Unbounded::BadPath)?;
            if path.elements().is_empty() {
                return Ok(None);
            }
            let bounds = path.bounding_box();
            from_box(bounds.x0, bounds.y0, bounds.x1, bounds.y1)
        }
        "polygon" | "polyline" => {
            let coordinates = numbers(element.attribute("points").ok_or(Unbounded::BadNumber)?)?;
            if coordinates.len() % 2 != 0 {
                return Err(Unbounded::BadNumber);
            }
            let mut result: Option<Rect> = None;
            for point in coordinates.as_chunks::<2>().0 {
                let rect = Rect {
                    x0: point[0],
                    y0: point[1],
                    x1: point[0],
                    y1: point[1],
                };
                result = join(result, Some(rect));
            }
            Ok(result)
        }
        "line" => {
            let (x1, y1) = (value("x1", Some(0.0))?, value("y1", Some(0.0))?);
            let (x2, y2) = (value("x2", Some(0.0))?, value("y2", Some(0.0))?);
            from_box(x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2))
        }
        "rect" => {
            let (x, y) = (value("x", Some(0.0))?, value("y", Some(0.0))?);
            let (width, height) = (value("width", None)?, value("height", None)?);
            if width < 0.0 || height < 0.0 {
                return Err(Unbounded::BadNumber);
            }
            if width > 0.0 && height > 0.0 {
                from_box(x, y, x + width, y + height)
            } else {
                Ok(None)
            }
        }
        "circle" | "ellipse" => {
            let (cx, cy) = (value("cx", Some(0.0))?, value("cy", Some(0.0))?);
            let (rx, ry) = if element.name() == "circle" {
                let r = value("r", None)?;
                (r, r)
            } else {
                (value("rx", None)?, value("ry", None)?)
            };
            if rx < 0.0 || ry < 0.0 {
                return Err(Unbounded::BadNumber);
            }
            if rx > 0.0 && ry > 0.0 {
                from_box(cx - rx, cy - ry, cx + rx, cy + ry)
            } else {
                Ok(None)
            }
        }
        _ => Err(Unbounded::UnknownElement),
    }
}

fn transform(value: Option<&str>) -> Result<Affine, Unbounded> {
    let Some(value) = value else {
        return Ok(Affine::IDENTITY);
    };
    let t: svgtypes::Transform = value.parse().map_err(|_| Unbounded::BadTransform)?;
    let affine = Affine::new([t.a, t.b, t.c, t.d, t.e, t.f]);
    if !affine.as_coeffs().iter().all(|v| v.is_finite()) {
        return Err(Unbounded::BadTransform);
    }
    Ok(affine)
}

fn number(value: &str) -> Result<f64, Unbounded> {
    let number: f64 = value.trim().parse().map_err(|_| Unbounded::BadNumber)?;
    if number.is_finite() {
        Ok(number)
    } else {
        Err(Unbounded::BadNumber)
    }
}

fn numbers(value: &str) -> Result<Vec<f64>, Unbounded> {
    svgtypes::NumberListParser::from(value)
        .map(|n| {
            n.map_err(|_| Unbounded::BadNumber).and_then(|v| {
                if v.is_finite() {
                    Ok(v)
                } else {
                    Err(Unbounded::BadNumber)
                }
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: [f64; 4], expected: [f64; 4]) {
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1.0e-6, "{actual:?} != {expected:?}");
        }
    }

    fn path(d: &str) -> Element {
        Element::new("path").attr("d", d)
    }

    #[test]
    fn rotated_and_matrix_transforms_map_the_box() {
        let rotated = path("M0 0 L10 0 L10 4 L0 4 Z").attr("transform", "rotate(90)");
        close(
            element_bounds(&rotated, &[]).unwrap(),
            [-4.0, 0.0, 0.0, 10.0],
        );
        let matrix = Element::new("rect")
            .attr("width", "10")
            .attr("height", "4")
            .attr("transform", "matrix(2 0 0 3 5 7)");
        close(
            element_bounds(&matrix, &[]).unwrap(),
            [5.0, 7.0, 25.0, 19.0],
        );
    }

    #[test]
    fn stroke_width_is_inherited_and_scaled() {
        let mut group = Element::new("g")
            .attr("stroke", "black")
            .attr("stroke-width", "4")
            .attr("stroke-linejoin", "round")
            .attr("transform", "scale(2)");
        group.push(Element::new("line").attr("x2", "10"));
        // A round join and a butt cap still reach half the width (the box is
        // the square cap's, so it holds the half diagonal).
        let [x0, y0, x1, y1] = element_bounds(&group, &[]).unwrap();
        let reach = 2.0 * std::f64::consts::SQRT_2 * 2.0;
        close([x0, y0, x1, y1], [-reach, -reach, 20.0 + reach, reach]);
        let unpainted = Element::new("g").attr("stroke-width", "4");
        let mut unpainted = unpainted;
        unpainted.push(Element::new("line").attr("x2", "10"));
        close(
            element_bounds(&unpainted, &[]).unwrap(),
            [0.0, 0.0, 10.0, 0.0],
        );
    }

    #[test]
    fn defs_do_not_count() {
        let mut group = Element::new("g");
        let mut defs = Element::new("defs");
        defs.push(
            Element::new("rect")
                .attr("width", "900")
                .attr("height", "900"),
        );
        group.push(defs);
        group.push(path("M1 1 L3 3"));
        close(element_bounds(&group, &[]).unwrap(), [1.0, 1.0, 3.0, 3.0]);
    }

    #[test]
    fn user_space_clip_path_cuts_by_intersection() {
        let mut clip = Element::new("clipPath").attr("id", "c");
        clip.push(Element::new("rect").attr("width", "5").attr("height", "5"));
        let mut group = Element::new("g");
        let mut defs = Element::new("defs");
        defs.push(clip);
        group.push(defs);
        group.push(path("M0 0 L20 20").attr("clip-path", "url(#c)"));
        close(element_bounds(&group, &[]).unwrap(), [0.0, 0.0, 5.0, 5.0]);
        let mut by_box = Element::new("clipPath")
            .attr("id", "b")
            .attr("clipPathUnits", "objectBoundingBox");
        by_box.push(
            Element::new("rect")
                .attr("width", "0.1")
                .attr("height", "0.1"),
        );
        let mut group = Element::new("g");
        let mut defs = Element::new("defs");
        defs.push(by_box);
        group.push(defs);
        group.push(path("M0 0 L20 20").attr("clip-path", "url(#b)"));
        close(element_bounds(&group, &[]).unwrap(), [0.0, 0.0, 20.0, 20.0]);
    }

    #[test]
    fn child_filter_regions_widen_the_box() {
        let mut percent = Element::new("filter").attr("id", "p");
        percent.push(Element::new("feFlood"));
        let mut space = Element::new("filter")
            .attr("id", "s")
            .attr("filterUnits", "userSpaceOnUse")
            .attr("x", "-5")
            .attr("y", "-5")
            .attr("width", "50")
            .attr("height", "30");
        space.push(Element::new("feFlood"));
        let mut group = Element::new("g");
        let mut defs = Element::new("defs");
        defs.push(percent);
        defs.push(space);
        group.push(defs);
        group.push(path("M0 0 L10 10").attr("filter", "url(#p)"));
        close(
            element_bounds(&group, &[]).unwrap(),
            [-1.0, -1.0, 11.0, 11.0],
        );
        let mut group = Element::new("g");
        let held = [Element::new("filter")
            .attr("id", "s")
            .attr("filterUnits", "userSpaceOnUse")
            .attr("x", "-5")
            .attr("y", "-5")
            .attr("width", "50")
            .attr("height", "30")];
        group.push(path("M0 0 L10 10").attr("filter", "url(#s)"));
        close(
            element_bounds(&group, &[held.as_slice()]).unwrap(),
            [-5.0, -5.0, 45.0, 25.0],
        );
    }

    #[test]
    fn what_cannot_be_bounded_is_none() {
        for element in [
            Element::new("use"),
            Element::new("text"),
            Element::new("image"),
            path("M0 0 L1 1").attr("filter", "url(#missing)"),
            path("M0 0 L1 1").attr("transform", "rotate(x)"),
            path("M0 0 L1 1").attr("style", "filter:blur(3px)"),
            path("nonsense"),
        ] {
            assert!(element_bounds(&element, &[]).is_err(), "{element:?}");
        }
        let mut with_text = Element::new("g");
        with_text.push_text("hello");
        assert!(element_bounds(&with_text, &[]).is_err());
    }
}
