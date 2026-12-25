//! How little of the canvas each mask has to cover.
//!
//! A tool's fill writes its mask nine canvases large, whatever it fills. Skia opens
//! two layers over a mask's region for every use, so a work of many small filled
//! shapes drew most of the canvas twice for each one. Nothing outside the masked
//! content is ever seen, so the region can end around that content.
//!
//! Content that cannot be bounded keeps its mask as written.

use std::collections::HashMap;
use std::ops::Range;

use roxmltree::Document;

use crate::bounds::{Bounds, Ids, MARGIN, REGION, extent, local_id, region};

/// Only a region ending up under this part of the canvas's square is worth the edit:
/// a work has few larger ones, so they cost little, and moving a layer's edge can
/// round large soft surfaces a level or two differently.
const WORTHWHILE: f64 = 0.25;

/// The attribute values to replace so that each mask ends around what it masks.
pub(crate) fn tightened(
    document: &Document<'_>,
    ids: &Ids<'_, '_>,
    canvas: f64,
) -> Vec<(Range<usize>, String)> {
    // Every use of a mask, in the coordinates of the masked element itself.
    let mut uses: HashMap<&str, Option<Bounds>> = HashMap::new();
    for node in document.descendants() {
        let Some(id) = node.attribute("mask").and_then(local_id) else {
            continue;
        };
        let content = extent(node, ids).map(|extent| extent.painted);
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
        if tight == written || tight.area() > canvas * canvas * WORTHWHILE {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds;

    const MASK: &str = r#"<mask id="m" maskUnits="userSpaceOnUse" x="-1000" y="-1000" width="3000" height="3000"><rect x="-1000" y="-1000" width="3000" height="3000" fill="white"/></mask>"#;

    /// The region the mask of `content` is given on a canvas 640 wide (a margin of 10).
    fn tight(content: &str) -> Option<Vec<f64>> {
        let svg = format!("<svg><defs>{MASK}</defs>{content}</svg>");
        let document = Document::parse(&svg).unwrap();
        let mut edits = tightened(&document, &bounds::ids(&document), 640.0);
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
            Some(vec![87.0, 90.0, 66.0, 40.0])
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
