//! How far past its source a filter can paint.

use std::collections::HashMap;

use roxmltree::Node;

use crate::rewrite::plain_number;

/// Skia and Chrome both blur with boxes that end within three deviations.
const BLUR_DEVIATIONS: f64 = 3.0;

/// The distance, in the filtered element's units, or `None` when the filter may paint
/// its whole region (a flood or a noise nothing cuts to the source) or has something
/// this does not read.
pub(crate) fn reach(filter: Node<'_, '_>) -> Option<f64> {
    if filter.attribute("primitiveUnits") == Some("objectBoundingBox") {
        return None;
    }
    let mut results: HashMap<&str, Option<f64>> = HashMap::new();
    let mut last = Some(0.0);
    for primitive in filter.children().filter(Node::is_element) {
        // A primitive given its own region may cut, but never paint farther.
        let input = |name: &str| match primitive.attribute(name) {
            None => last,
            Some("SourceGraphic" | "SourceAlpha") => Some(0.0),
            Some(result) => results.get(result).copied().flatten(),
        };
        let number = |name, default| match primitive.attribute(name) {
            Some(value) => plain_number(value),
            None => Some(default),
        };
        let farther = |one: Option<f64>, other: Option<f64>| Some(one?.max(other?));
        last = match primitive.tag_name().name() {
            "feDisplacementMap" => add(input("in"), number("scale", 0.0)?.abs() / 2.0),
            "feGaussianBlur" => add(
                input("in"),
                largest(primitive, "stdDeviation", 0.0)? * BLUR_DEVIATIONS,
            ),
            "feMorphology" => add(
                input("in"),
                match primitive.attribute("operator") {
                    Some("dilate") => largest(primitive, "radius", 0.0)?,
                    _ => 0.0,
                },
            ),
            "feOffset" => add(
                input("in"),
                number("dx", 0.0)?.abs().max(number("dy", 0.0)?.abs()),
            ),
            "feColorMatrix" if keeps_empty(primitive) => input("in"),
            "feComposite" => match primitive.attribute("operator") {
                Some("in") => match (input("in"), input("in2")) {
                    (Some(one), Some(other)) => Some(one.min(other)),
                    (one, other) => one.or(other),
                },
                Some("out") => input("in"),
                Some("atop") => input("in2"),
                Some("arithmetic") if number("k4", 0.0)? > 0.0 => None,
                _ => farther(input("in"), input("in2")),
            },
            "feMerge" => primitive
                .children()
                .filter(Node::is_element)
                .map(|node| match node.attribute("in") {
                    Some("SourceGraphic" | "SourceAlpha") => Some(0.0),
                    Some(result) => results.get(result).copied().flatten(),
                    None => last,
                })
                .try_fold(0.0, |all: f64, one| Some(all.max(one?))),
            _ => None,
        };
        if let Some(result) = primitive.attribute("result") {
            results.insert(result, last);
        }
    }
    last
}

fn add(reach: Option<f64>, by: f64) -> Option<f64> {
    reach.map(|reach| reach + by)
}

fn largest(node: Node<'_, '_>, name: &str, default: f64) -> Option<f64> {
    match node.attribute(name) {
        None => Some(default),
        Some(value) => value
            .split([' ', ','])
            .filter(|part| !part.is_empty())
            .map(plain_number)
            .try_fold(default, |all: f64, one| Some(all.max(one?))),
    }
}

/// Whether a colour matrix leaves transparent pixels transparent: it adds no alpha.
fn keeps_empty(matrix: Node<'_, '_>) -> bool {
    match matrix.attribute("type") {
        None | Some("matrix") => matrix
            .attribute("values")
            .and_then(|values| {
                values
                    .split([' ', ',', '\n'])
                    .filter(|part| !part.is_empty())
                    .nth(19)
                    .and_then(plain_number)
            })
            .is_some_and(|added| added <= 0.0),
        Some("saturate" | "hueRotate") => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    fn of(primitives: &str) -> Option<f64> {
        let svg = format!("<filter>{primitives}</filter>");
        reach(Document::parse(&svg).unwrap().root_element())
    }

    #[test]
    fn a_touch_reaches_its_displacement_and_blur() {
        let touch = r#"<feTurbulence result="noise"/><feDisplacementMap in="SourceGraphic" in2="noise" scale="4"/>"#;
        assert_eq!(of(touch), Some(2.0));
        assert_eq!(
            of(&format!(r#"{touch}<feGaussianBlur stdDeviation="1"/>"#)),
            Some(5.0)
        );
    }

    #[test]
    fn a_colour_cut_to_the_source_stays_near_it() {
        let ink = r#"<feMorphology in="SourceAlpha" operator="dilate" radius="4" result="wide"/>
            <feFlood result="colour"/><feComposite in="colour" in2="wide" operator="in" result="ink"/>
            <feMerge><feMergeNode in="ink"/><feMergeNode in="SourceGraphic"/></feMerge>"#;
        assert_eq!(of(ink), Some(4.0));
    }

    #[test]
    fn what_may_fill_the_region_has_no_reach() {
        for primitives in [
            "<feFlood/>",
            "<feTurbulence/>",
            r#"<feFlood result="f"/><feMerge><feMergeNode in="SourceGraphic"/><feMergeNode in="f"/></feMerge>"#,
            r#"<feColorMatrix in="SourceGraphic" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0.5"/>"#,
            r#"<feComposite in="SourceGraphic" in2="SourceGraphic" operator="arithmetic" k4="1"/>"#,
            "<feImage/>",
        ] {
            assert_eq!(of(primitives), None, "{primitives}");
        }
    }
}
