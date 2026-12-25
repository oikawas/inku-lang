//! How little each filter has to compute.
//!
//! Skia computes a filter over a whole box: the filter's region, or the element's
//! bounds grown by a part of them. Two habits of the core make those boxes far
//! larger than the paint. A brush fills a face with hundreds of thin strokes, each
//! filtered alone in a box that is mostly empty; and an ink spread computes the
//! whole canvas whatever spreads.
//!
//! - Neighbouring strokes of one paint under one touch are filtered once, together.
//!   The noise is laid in user space, so each is displaced exactly as before; only
//!   the soft edges where two strokes overlap are blended once instead of twice.
//! - A filter whose region is much larger than what it can paint is drawn inside a
//!   clip around that. The region itself stays, because the noise of a stitched
//!   turbulence depends on its size.

use std::ops::Range;

use roxmltree::{Document, Node};

use crate::bounds::{Bounds, Ids, MARGIN, filter_region, local_id, source};
use crate::check::SHAPES;
use crate::filter_reach::reach;

/// The primitives whose results for several strokes together are those for each:
/// they move or soften paint, and the noise only says where to.
const TOUCH_PRIMITIVES: &[&str] = &["feTurbulence", "feDisplacementMap", "feGaussianBlur"];

/// What would make a stroke's paint more than its shape in one colour.
const APART: &[&str] = &["transform", "opacity", "mask", "clip-path", "style"];

/// What paints a stroke; strokes filtered together have all of it in common.
const PAINT: &[&str] = &[
    "fill",
    "fill-opacity",
    "stroke",
    "stroke-opacity",
    "stroke-width",
];

/// A clip is written only when it leaves at most this part of the work,
const WORTHWHILE: f64 = 0.75;

/// and saves at least this part of the canvas: a clip has a small cost of its own.
const LEAST_SAVED: f64 = 0.01;

pub(crate) struct FilterEdits {
    /// Text to replace; an empty range inserts. In document order.
    pub edits: Vec<(Range<usize>, String)>,
    pub merged: usize,
    pub clipped: usize,
}

struct Filtered<'a, 'input> {
    first: Node<'a, 'input>,
    last: Node<'a, 'input>,
    region: Bounds,
    painted: Bounds,
}

pub(crate) fn lessened(
    document: &Document<'_>,
    ids: &Ids<'_, '_>,
    source_text: &str,
    canvas: f64,
) -> FilterEdits {
    let sheet = Bounds::rect(0.0, 0.0, canvas, canvas);
    let cost = |bounds: Bounds| bounds.intersection(sheet).map_or(0.0, Bounds::area);
    let mut out = FilterEdits {
        edits: Vec::new(),
        merged: 0,
        clipped: 0,
    };
    // An id no work has written.
    let mut prefix = "display-clip-".to_owned();
    while source_text.contains(&prefix) {
        prefix.push('-');
    }
    for parent in document.descendants().filter(Node::is_element) {
        let children: Vec<_> = parent.children().filter(Node::is_element).collect();
        let mut at = 0;
        while at < children.len() {
            let run = &children[at..at + run_length(&children[at..], ids)];
            at += run.len();
            let each: Vec<_> = run.iter().map(|node| filtered(*node, ids)).collect();
            let together = (run.len() > 1)
                .then(|| merge(run, ids))
                .flatten()
                .filter(|together| {
                    let apart: f64 = each.iter().flatten().map(|one| cost(one.region)).sum();
                    cost(together.region) <= apart
                });
            match together {
                Some(together) => {
                    out.merged += run.len();
                    let clip = clip(&together, canvas, cost, &prefix, &mut out.clipped);
                    let filter = run[0].attribute("filter").unwrap_or_default();
                    let (open, close) = clip.unwrap_or_default();
                    insert(
                        &mut out.edits,
                        together.first.range().start,
                        format!("{open}<g filter=\"{filter}\">"),
                    );
                    for node in run {
                        if let Some(attribute) = node.attribute_node("filter") {
                            out.edits.push((attribute.range(), String::new()));
                        }
                    }
                    insert(
                        &mut out.edits,
                        together.last.range().end,
                        format!("</g>{close}"),
                    );
                }
                None => {
                    for one in each.into_iter().flatten() {
                        if let Some((open, close)) =
                            clip(&one, canvas, cost, &prefix, &mut out.clipped)
                        {
                            insert(&mut out.edits, one.first.range().start, open);
                            insert(&mut out.edits, one.last.range().end, close.to_owned());
                        }
                    }
                }
            }
        }
    }
    out
}

fn insert(edits: &mut Vec<(Range<usize>, String)>, at: usize, text: String) {
    edits.push((at..at, text));
}

/// The clip to open before and close after, when it saves enough.
fn clip(
    one: &Filtered<'_, '_>,
    canvas: f64,
    cost: impl Fn(Bounds) -> f64,
    prefix: &str,
    count: &mut usize,
) -> Option<(String, &'static str)> {
    let around = one.painted.outset(canvas * MARGIN);
    let (now, before) = (cost(around), cost(one.region));
    if now > before * WORTHWHILE || before - now < canvas * canvas * LEAST_SAVED {
        return None;
    }
    *count += 1;
    let id = format!("{prefix}{count}");
    let Bounds {
        left,
        top,
        right,
        bottom,
    } = around;
    let (width, height) = (right - left, bottom - top);
    Some((
        format!(
            "<clipPath id=\"{id}\"><rect x=\"{left}\" y=\"{top}\" width=\"{width}\" height=\"{height}\"/></clipPath><g clip-path=\"url(#{id})\">"
        ),
        "</g>",
    ))
}

/// A filtered element whose paint can be bounded in its parent's units.
fn filtered<'a, 'input>(node: Node<'a, 'input>, ids: &Ids<'_, '_>) -> Option<Filtered<'a, 'input>> {
    if node.has_attribute("transform") {
        return None;
    }
    let filter = *ids.get(local_id(node.attribute("filter")?)?)?;
    let source = source(node, ids)?;
    Some(Filtered {
        first: node,
        last: node,
        region: filter_region(filter, source.geometry)?,
        painted: source.painted.outset(reach(filter)?),
    })
}

/// How many of the first elements are strokes one filter can draw together; at least 1.
fn run_length(nodes: &[Node<'_, '_>], ids: &Ids<'_, '_>) -> usize {
    if !whole_stroke(nodes[0], ids) {
        return 1;
    }
    let alike = |node: &Node<'_, '_>| {
        node.attribute("filter") == nodes[0].attribute("filter")
            && PAINT
                .iter()
                .all(|name| node.attribute(*name) == nodes[0].attribute(*name))
            && whole_stroke(*node, ids)
    };
    1 + nodes[1..].iter().take_while(|node| alike(node)).count()
}

/// A shape in one paint under a touch whose own region cuts nothing of it.
fn whole_stroke(node: Node<'_, '_>, ids: &Ids<'_, '_>) -> bool {
    if !SHAPES.contains(&node.tag_name().name())
        || APART.iter().any(|name| node.has_attribute(*name))
    {
        return false;
    }
    let touch = node
        .attribute("filter")
        .and_then(local_id)
        .and_then(|id| ids.get(id))
        .is_some_and(|filter| {
            filter.children().filter(Node::is_element).all(|primitive| {
                TOUCH_PRIMITIVES.contains(&primitive.tag_name().name())
                    && !primitive.has_attribute("stitchTiles")
            })
        });
    touch && filtered(node, ids).is_some_and(|one| one.region.contains(one.painted))
}

fn merge<'a, 'input>(run: &[Node<'a, 'input>], ids: &Ids<'_, '_>) -> Option<Filtered<'a, 'input>> {
    let filter = *ids.get(local_id(run[0].attribute("filter")?)?)?;
    let all = run
        .iter()
        .map(|node| source(*node, ids))
        .reduce(|all, one| {
            let (mut all, one) = (all?, one?);
            all.geometry = all.geometry.union(one.geometry);
            all.painted = all.painted.union(one.painted);
            Some(all)
        })??;
    Some(Filtered {
        first: run[0],
        last: run[run.len() - 1],
        region: filter_region(filter, all.geometry)?,
        painted: all.painted.outset(reach(filter)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds;

    const TOUCH: &str = r#"<filter id="t" x="-20%" y="-20%" width="140%" height="140%"><feTurbulence type="fractalNoise" result="n"/><feDisplacementMap in="SourceGraphic" in2="n" scale="4"/><feGaussianBlur stdDeviation="1"/></filter>"#;

    /// `content` as rewritten on a canvas 640 wide (a margin of 10), and the counts.
    fn rewritten(content: &str) -> (String, usize, usize) {
        let svg = format!("<svg><defs>{TOUCH}</defs>{content}</svg>");
        let document = Document::parse(&svg).unwrap();
        let mut out = lessened(&document, &bounds::ids(&document), &svg, 640.0);
        out.edits.sort_by_key(|(range, _)| (range.start, range.end));
        let (mut text, mut at) = (String::new(), 0);
        for (range, new) in out.edits {
            text.push_str(&svg[at..range.start]);
            text.push_str(&new);
            at = range.end;
        }
        text.push_str(&svg[at..]);
        Document::parse(&text).expect("still a document");
        let body = text[text.find("</defs>").unwrap() + 7..text.len() - 6].to_owned();
        (body, out.merged, out.clipped)
    }

    #[test]
    fn strokes_of_one_paint_are_filtered_together() {
        let (body, merged, clipped) = rewritten(
            r##"<path d="M 0 0 L 100 100" fill="#123" filter="url(#t)"/><path d="M 10 0 L 110 100" fill="#123" filter="url(#t)"/>"##,
        );
        assert_eq!((merged, clipped), (2, 0));
        assert_eq!(
            body,
            r##"<g filter="url(#t)"><path d="M 0 0 L 100 100" fill="#123" /><path d="M 10 0 L 110 100" fill="#123" /></g>"##
        );
    }

    #[test]
    fn strokes_that_differ_stay_apart() {
        let first = r##"<path d="M 0 0 L 100 100" fill="#123" filter="url(#t)"/>"##;
        for second in [
            // Another colour, a transform of its own, no touch, something between.
            r##"<path d="M 10 0 L 110 100" fill="#456" filter="url(#t)"/>"##,
            r##"<path d="M 10 0 L 110 100" fill="#123" filter="url(#t)" transform="scale(2)"/>"##,
            r##"<path d="M 10 0 L 110 100" fill="#123"/>"##,
            r##"<path d="M 0 0 L 9 9"/><path d="M 10 0 L 110 100" fill="#123" filter="url(#t)"/>"##,
            // Flat: its own region cuts the touch, as a shared one would not.
            r##"<path d="M 10 0 L 110 4" fill="#123" filter="url(#t)"/>"##,
        ] {
            let content = format!("{first}{second}");
            assert_eq!(rewritten(&content), (content.clone(), 0, 0), "{second}");
        }
    }

    #[test]
    fn strokes_far_apart_are_not_worth_one_filter() {
        let (_, merged, _) = rewritten(
            r##"<path d="M 0 0 L 50 50" fill="#123" filter="url(#t)"/><path d="M 580 580 L 630 630" fill="#123" filter="url(#t)"/>"##,
        );
        assert_eq!(merged, 0);
    }

    #[test]
    fn a_filter_over_the_canvas_is_clipped_to_what_it_paints() {
        let spread = r#"<filter id="s" filterUnits="userSpaceOnUse" x="0" y="0" width="640" height="640"><feMorphology in="SourceAlpha" operator="dilate" radius="5"/></filter>"#;
        let (body, merged, clipped) = rewritten(&format!(
            r##"{spread}<g filter="url(#s)"><line x1="100" y1="100" x2="200" y2="100" stroke="#123" stroke-width="2"/></g>"##
        ));
        assert_eq!((merged, clipped), (0, 1));
        assert_eq!(
            body[spread.len()..],
            *r##"<clipPath id="display-clip-1"><rect x="81" y="81" width="138" height="38"/></clipPath><g clip-path="url(#display-clip-1)"><g filter="url(#s)"><line x1="100" y1="100" x2="200" y2="100" stroke="#123" stroke-width="2"/></g></g>"##
        );
    }
}
