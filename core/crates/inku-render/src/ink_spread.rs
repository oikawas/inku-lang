//! Independent outward ink spread applied to the final performed mark.

use sha2::{Digest, Sha256};

use crate::determinism::turbulence_seed;
use crate::element_bounds::element_bounds;
use crate::marks::{MarkContext, mark_style};
use crate::svg::{Element, format_number};
use crate::types::{InkSpread, Instruction, SvgProfile};

fn identity(instruction: &Instruction, context: MarkContext<'_>) -> (String, u32) {
    let material = format!(
        "{}:{}:{}:ink-spread",
        context.seed_for(instruction),
        context.instruction_index,
        context.mark_index
    );
    let digest = Sha256::digest(material.as_bytes());
    let seed = u32::from_le_bytes(digest[..4].try_into().expect("four digest bytes"));
    (
        format!(
            "ink-spread-{:03}-{:03}-{seed:08x}",
            context.instruction_index, context.mark_index
        ),
        seed,
    )
}

/// How far the halo reaches past the mark: the displacement (1.6), the
/// dilation (4.2) and four deviations of the blur (3.2), all times `scale`.
const REACH: f64 = 9.0;

/// The filter's region as `[x, y, width, height]`: the paper grown by 12 units,
/// cut to what the mark's painted box and the halo can reach (render engine
/// 105). A mark whose box is not known keeps the paper region.
fn region(mark: &Element, context: MarkContext<'_>, definitions: &[&[Element]]) -> [f64; 4] {
    let scale = context.canvas.unit() / 1000.0;
    let extent = 12.0 * scale;
    // A fitted frame's region is its paper (render engine 93).
    let [x0, y0, x1, y1] = context.canvas.paper();
    let paper = [
        x0 - extent,
        y0 - extent,
        (x1 - x0) + extent * 2.0,
        (y1 - y0) + extent * 2.0,
    ];
    let Ok([bx0, by0, bx1, by1]) = element_bounds(mark, definitions) else {
        return paper;
    };
    // The margin of `Region::around` in media.rs.
    let grow = REACH * scale + 2.0 + context.canvas.unit() * 0.002;
    let (left, top) = ((x0 - extent).max(bx0 - grow), (y0 - extent).max(by0 - grow));
    let (right, bottom) = ((x1 + extent).min(bx1 + grow), (y1 + extent).min(by1 + grow));
    if !(left < right && top < bottom) {
        return paper;
    }
    if left == x0 - extent && top == y0 - extent && right == x1 + extent && bottom == y1 + extent {
        return paper;
    }
    [left, top, right - left, bottom - top]
}

/// The turbulence's base frequency on each axis, as render engine 104's
/// stitched noise had it when drawn at one pixel per unit (render engine 105).
///
/// Engine 104 wrote `stitchTiles="stitch"`, and resvg takes the stitch tile
/// from the filter's region (`filter/mod.rs:362-373`, `:997`) and moves each
/// base frequency to a whole number of periods over that tile
/// (`turbulence.rs:261-262`, `adjusted_frequency` at `:277-288`). Engine 105
/// shrinks the region, which would move the tile and so the noise. The noise
/// is written instead without stitching and with the frequency the 104 region
/// gave: the tile is that region (the paper grown by 12 units) as resvg's
/// integer box at one pixel per unit, a width of `ceil` of the `f32` width. At
/// that size the picture is the 104 one; it no longer depends on the size the
/// picture is drawn at, which 104's did. (A stitch's wrap never acts while the
/// tile starts at the paper's edge, so the frequency is all there is to keep.)
fn noise_frequency(base: f64, tile: [f64; 2]) -> [f64; 2] {
    // resvg reads the attribute as an `f32`.
    let base = f64::from(base as f32);
    tile.map(|extent| {
        let extent = f64::from((extent as f32).ceil().max(1.0));
        if base.abs() < 1.0e-12 {
            return base;
        }
        let low = (extent * base).floor() / extent;
        let high = (extent * base).ceil() / extent;
        if base / low < high / base { low } else { high }
    })
}

/// A frequency written with nine decimals, trailing zeros dropped.
fn frequency_text(value: f64) -> String {
    let text = format!("{value:.9}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn filter(
    instruction: &Instruction,
    context: MarkContext<'_>,
    identifier: &str,
    seed: u32,
    region: [f64; 4],
) -> Element {
    let scale = context.canvas.unit() / 1000.0;
    let mut filter = Element::new("filter")
        .attr("id", identifier)
        .attr("filterUnits", "userSpaceOnUse")
        .attr("primitiveUnits", "userSpaceOnUse")
        .attr("x", format_number(region[0]))
        .attr("y", format_number(region[1]))
        .attr("width", format_number(region[2]))
        .attr("height", format_number(region[3]))
        .attr("color-interpolation-filters", "sRGB");
    let [x0, y0, x1, y1] = context.canvas.paper();
    let grown = 24.0 * scale;
    let base: f64 = format_number(0.026 / scale.max(1.0e-9))
        .parse()
        .expect("a formatted number");
    let [frequency_x, frequency_y] = noise_frequency(base, [(x1 - x0) + grown, (y1 - y0) + grown]);
    filter.push(
        Element::new("feTurbulence")
            .attr("type", "fractalNoise")
            .attr(
                "baseFrequency",
                format!(
                    "{} {}",
                    frequency_text(frequency_x),
                    frequency_text(frequency_y)
                ),
            )
            .attr("numOctaves", "2")
            .attr("seed", turbulence_seed(seed).to_string())
            .attr("result", "inkSpreadNoise"),
    );
    filter.push(
        Element::new("feDisplacementMap")
            .attr("in", "SourceAlpha")
            .attr("in2", "inkSpreadNoise")
            .attr("scale", format_number(3.2 * scale))
            .attr("xChannelSelector", "R")
            .attr("yChannelSelector", "G")
            .attr("result", "inkSpreadDisplaced"),
    );
    filter.push(
        Element::new("feMorphology")
            .attr("in", "inkSpreadDisplaced")
            .attr("operator", "dilate")
            .attr("radius", format_number(4.2 * scale))
            .attr("result", "inkSpreadExpanded"),
    );
    filter.push(
        Element::new("feComposite")
            .attr("in", "inkSpreadExpanded")
            .attr("in2", "SourceAlpha")
            .attr("operator", "out")
            .attr("result", "inkSpreadOuter"),
    );
    filter.push(
        Element::new("feGaussianBlur")
            .attr("in", "inkSpreadOuter")
            .attr("stdDeviation", format_number(0.8 * scale))
            .attr("result", "inkSpreadSoft"),
    );
    filter.push(
        Element::new("feFlood")
            .attr("flood-color", mark_style(instruction, context).color)
            .attr("flood-opacity", "0.3")
            .attr("result", "inkSpreadColor"),
    );
    filter.push(
        Element::new("feComposite")
            .attr("in", "inkSpreadColor")
            .attr("in2", "inkSpreadSoft")
            .attr("operator", "in")
            .attr("result", "inkSpreadInk"),
    );
    let mut merge = Element::new("feMerge");
    merge.push(Element::new("feMergeNode").attr("in", "inkSpreadInk"));
    merge.push(Element::new("feMergeNode").attr("in", "SourceGraphic"));
    filter.push(merge);
    filter
}

/// Adds a deterministic halo without changing performed geometry or mark count.
/// `definitions` are the reusable definitions the caller holds outside `mark`,
/// where a child's filter or clip-path may be defined.
pub(crate) fn wrap(
    mark: Element,
    instruction: &Instruction,
    context: MarkContext<'_>,
    definitions: &[&[Element]],
) -> Element {
    if instruction.ink_spread != Some(InkSpread::Bleed) || context.profile == SvgProfile::Compat {
        return mark;
    }
    let (identifier, seed) = identity(instruction, context);
    let region = region(&mark, context, definitions);
    let mut defs = Element::new("defs");
    defs.push(filter(instruction, context, &identifier, seed, region));
    let mut painted = Element::new("g")
        .attr("class", "ink-spread-paint-v1")
        .attr("filter", format!("url(#{identifier})"));
    painted.push(mark);
    let mut group = Element::new("g").attr("class", "ink-spread-v1");
    group.push(defs);
    group.push(painted);
    group
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_frequency_matches_the_stitched_one_of_engine_104() {
        // A 1000 x 1000 paper: the region is 1024 wide, and 0.026 * 1024 =
        // 26.6 periods moves to 27 (27 / 1024), the value the stitched tile
        // gave in the check against engine 104.
        let [x, y] = noise_frequency(0.026, [1024.0, 1024.0]);
        assert_eq!(frequency_text(x), "0.026367188");
        assert_eq!(frequency_text(y), "0.026367188");
        // The axes are separate: 0.026 * 1224 = 31.8 moves to 32.
        let [x, y] = noise_frequency(0.026, [1024.0, 1224.0]);
        assert_eq!(frequency_text(x), "0.026367188");
        assert_eq!(
            frequency_text(y),
            format!("{:.9}", 32.0 / 1224.0).trim_end_matches('0')
        );
    }
}
