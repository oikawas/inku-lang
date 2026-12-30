// Copyright 2018 the Resvg Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::OptionLog;

pub struct Context {
    pub max_bbox: tiny_skia::IntRect,
    /// inku: cut a group's layer to the pixmap it is drawn onto. Set only while
    /// a mask's content is drawn (INKU_PATCHES.md).
    pub clip_layers: bool,
    /// inku: cut a plain blur's layer to the pixmap it is drawn onto and the
    /// blur's reach. Set only for the content of a clipped group.
    pub cut_blurs: bool,
}

pub fn render_nodes(
    parent: &usvg::Group,
    ctx: &Context,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) {
    for node in parent.children() {
        render_node(node, ctx, transform, pixmap);
    }
}

pub fn render_node(
    node: &usvg::Node,
    ctx: &Context,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) {
    match node {
        usvg::Node::Group(group) => {
            render_group(group, ctx, transform, pixmap);
        }
        usvg::Node::Path(path) => {
            crate::path::render(
                path,
                tiny_skia::BlendMode::SourceOver,
                ctx,
                transform,
                pixmap,
            );
        }
        usvg::Node::Image(image) => {
            crate::image::render(image, transform, pixmap);
        }
        usvg::Node::Text(text) => {
            render_group(text.flattened(), ctx, transform, pixmap);
        }
    }
}

fn render_group(
    group: &usvg::Group,
    ctx: &Context,
    transform: tiny_skia::Transform,
    pixmap: &mut tiny_skia::PixmapMut,
) -> Option<()> {
    let transform = transform.pre_concat(group.transform());

    if !group.should_isolate() {
        render_nodes(group, ctx, transform, pixmap);
        return Some(());
    }

    let (sx, sy) = (
        transform.sx.hypot(transform.ky),
        transform.kx.hypot(transform.sy),
    );
    let filtered = !group.filters().is_empty();
    // inku: Skia (Chrome and the apps' screens) lays a turned layer's pixels on
    // the grid of the unturned space, and moves them when it turns them. See
    // INKU_PATCHES.md. A half turn is no turn to it: its sine, 0 there, is only
    // near 0 here.
    let turned = filtered && (transform.ky.abs() > sx * 1e-5 || transform.kx.abs() > sy * 1e-5);
    let rest = if filtered {
        let (tx, ty) = if turned {
            (transform.tx, transform.ty)
        } else {
            (0.0, 0.0)
        };
        tiny_skia::Transform::from_row(
            transform.sx / sx,
            transform.ky / sx,
            transform.kx / sy,
            transform.sy / sy,
            tx,
            ty,
        )
    } else {
        tiny_skia::Transform::identity()
    };
    let inv_rest = rest.invert()?;

    let max_bbox = ctx.max_bbox.to_rect().transform(inv_rest)?.round_out()?;
    // A filter can sample pixels beyond the target,
    // so a group with a filter on it, above it or below it keeps upstream's layer.
    let pixmap_rect = tiny_skia::IntRect::from_xywh(0, 0, pixmap.width(), pixmap.height());
    let target = if ctx.clip_layers && !has_filter(group) {
        pixmap_rect
    } else if let Some(blur) = plain_blur(group).filter(|_| ctx.cut_blurs) {
        let around = pixmap_rect?.to_rect().transform(inv_rest)?;
        let reach = blur_reach(blur, transform);
        tiny_skia::Rect::from_ltrb(
            around.left() - reach,
            around.top() - reach,
            around.right() + reach,
            around.bottom() + reach,
        )?
        .round_out()
    } else {
        None
    };
    let ctx = Context {
        max_bbox,
        clip_layers: ctx.clip_layers && group.filters().is_empty(),
        cut_blurs: group.clip_path().is_some()
            && group.filters().is_empty()
            && group.mask().is_none(),
    };
    let unturned = if turned {
        tiny_skia::Transform::from_scale(sx, sy)
    } else {
        inv_rest.pre_concat(transform)
    };
    let (layer, ibbox) = render_layer(group, &ctx, unturned, target)?;

    let paint = tiny_skia::Paint {
        shader: tiny_skia::Pattern::new(
            layer.as_ref(),
            tiny_skia::SpreadMode::Pad,
            tiny_skia::FilterQuality::Bilinear,
            group.opacity().get(),
            tiny_skia::Transform::from_translate(ibbox.x() as f32, ibbox.y() as f32),
        ),
        blend_mode: convert_blend_mode(group.blend_mode()),
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    let path = tiny_skia::PathBuilder::from_rect(ibbox.to_rect());
    pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, rest, None);

    Some(())
}

/// Whether drawing the group applies a filter, its masks included. An SVG image
/// counts as one: its filter regions are bounded by the size of the pixmap.
/// Patterns do not: a tile is drawn apart from the layer.
fn has_filter(group: &usvg::Group) -> bool {
    let mut mask = group.mask();
    while let Some(m) = mask {
        if has_filter(m.root()) {
            return true;
        }
        mask = m.mask();
    }

    !group.filters().is_empty()
        || group.children().iter().any(|node| match node {
            usvg::Node::Group(group) => has_filter(group),
            usvg::Node::Text(text) => has_filter(text.flattened()),
            usvg::Node::Image(image) => matches!(image.kind(), usvg::ImageKind::SVG(_)),
            usvg::Node::Path(_) => false,
        })
}

/// The blur of a group that is only that: its one filter is one `feGaussianBlur`
/// of the group itself, it has no clip and no mask, and it holds only paths.
fn plain_blur(group: &usvg::Group) -> Option<&usvg::filter::GaussianBlur> {
    let [filter] = group.filters() else {
        return None;
    };
    let [primitive] = filter.primitives() else {
        return None;
    };
    let usvg::filter::Kind::GaussianBlur(blur) = primitive.kind() else {
        return None;
    };
    let plain = *blur.input() == usvg::filter::Input::SourceGraphic
        && group.clip_path().is_none()
        && group.mask().is_none()
        && group
            .children()
            .iter()
            .all(|node| matches!(node, usvg::Node::Path(_)));
    plain.then_some(blur)
}

/// How far, in pixels, a layer's edge changes the blur inside it. The box blur
/// ends within 4 sigma + 5 px. The recursive blur below 2 px of sigma never
/// ends, but at 16 sigma + 8 px it is under the precision of its f64 sums.
fn blur_reach(blur: &usvg::filter::GaussianBlur, transform: tiny_skia::Transform) -> f32 {
    let (sx, sy) = transform.get_scale();
    let sigma = (blur.std_dev_x().get() * sx).max(blur.std_dev_y().get() * sy);
    16.0 * sigma + 8.0
}

/// Renders an isolated group into a new layer, returning it and its position.
/// With a `target` the layer covers no more than that rectangle.
fn render_layer(
    group: &usvg::Group,
    ctx: &Context,
    transform: tiny_skia::Transform,
    target: Option<tiny_skia::IntRect>,
) -> Option<(tiny_skia::Pixmap, tiny_skia::IntRect)> {
    let bbox = group.layer_bounding_box()?.transform(transform)?;

    let mut ibbox = if group.filters().is_empty() {
        // Convert group bbox into an integer one, expanding each side outwards by 2px
        // to make sure that anti-aliased pixels would not be clipped.
        tiny_skia::IntRect::from_xywh(
            (bbox.x().floor() as i32).checked_sub(2)?,
            (bbox.y().floor() as i32).checked_sub(2)?,
            (bbox.width().ceil() as u32).checked_add(4)?,
            (bbox.height().ceil() as u32).checked_add(4)?,
        )?
    } else {
        // The bounding box for groups with filters is special and should not be expanded by 2px,
        // because it's already acting as a clipping region.
        let bbox = tiny_skia::IntRect::from_xywh(
            bbox.x().floor() as i32,
            bbox.y().floor() as i32,
            bbox.width().ceil().max(1.0) as u32,
            bbox.height().ceil().max(1.0) as u32,
        )?;
        // Make sure our filter region is not bigger than 4x the canvas size.
        // This is required mainly to prevent huge filter regions that would tank the performance.
        // It should not affect the final result in any way.
        crate::geom::fit_to_rect(bbox, ctx.max_bbox)?
    };

    // Make sure our layer is not bigger than 4x the canvas size.
    // This is required to prevent huge layers.
    if group.filters().is_empty() {
        ibbox = crate::geom::fit_to_rect(ibbox, ctx.max_bbox)?;
    }

    if let Some(target) = target {
        ibbox = crate::geom::fit_to_rect(ibbox, target)?;
    }

    let shift_ts = {
        // Original shift.
        let mut dx = bbox.x();
        let mut dy = bbox.y();

        // Account for subpixel positioned layers.
        dx -= bbox.x() - ibbox.x() as f32;
        dy -= bbox.y() - ibbox.y() as f32;

        tiny_skia::Transform::from_translate(-dx, -dy)
    };

    let transform = shift_ts.pre_concat(transform);
    // inku: Express the canvas limit in the same coordinates as the child nodes.
    let ctx = &Context {
        max_bbox: ctx.max_bbox.translate(-ibbox.x(), -ibbox.y())?,
        ..*ctx
    };

    let mut sub_pixmap = tiny_skia::Pixmap::new(ibbox.width(), ibbox.height())
        .log_none(|| log::warn!("Failed to allocate a group layer for: {:?}.", ibbox))?;

    render_nodes(group, ctx, transform, &mut sub_pixmap.as_mut());

    if !group.filters().is_empty() {
        for filter in group.filters() {
            crate::filter::apply(filter, transform, &mut sub_pixmap);
        }
    }

    if let Some(clip_path) = group.clip_path() {
        crate::clip::apply(clip_path, transform, &mut sub_pixmap);
    }

    if let Some(mask) = group.mask() {
        crate::mask::apply(mask, ctx, transform, &mut sub_pixmap);
    }

    Some((sub_pixmap, ibbox))
}

pub fn convert_blend_mode(mode: usvg::BlendMode) -> tiny_skia::BlendMode {
    match mode {
        usvg::BlendMode::Normal => tiny_skia::BlendMode::SourceOver,
        usvg::BlendMode::Multiply => tiny_skia::BlendMode::Multiply,
        usvg::BlendMode::Screen => tiny_skia::BlendMode::Screen,
        usvg::BlendMode::Overlay => tiny_skia::BlendMode::Overlay,
        usvg::BlendMode::Darken => tiny_skia::BlendMode::Darken,
        usvg::BlendMode::Lighten => tiny_skia::BlendMode::Lighten,
        usvg::BlendMode::ColorDodge => tiny_skia::BlendMode::ColorDodge,
        usvg::BlendMode::ColorBurn => tiny_skia::BlendMode::ColorBurn,
        usvg::BlendMode::HardLight => tiny_skia::BlendMode::HardLight,
        usvg::BlendMode::SoftLight => tiny_skia::BlendMode::SoftLight,
        usvg::BlendMode::Difference => tiny_skia::BlendMode::Difference,
        usvg::BlendMode::Exclusion => tiny_skia::BlendMode::Exclusion,
        usvg::BlendMode::Hue => tiny_skia::BlendMode::Hue,
        usvg::BlendMode::Saturation => tiny_skia::BlendMode::Saturation,
        usvg::BlendMode::Color => tiny_skia::BlendMode::Color,
        usvg::BlendMode::Luminosity => tiny_skia::BlendMode::Luminosity,
        usvg::BlendMode::PlusLighter => tiny_skia::BlendMode::Plus,
    }
}

#[cfg(test)]
mod tests {

    // Derived from https://github.com/servo/servo/issues/42258.
    #[test]
    fn filter_bbox_outside_int_rect() {
        let svg = r#"<svg filter="url(#f)"><filter id="f" x="2em"><feFlood/></filter><path d="M0 0H1e8V1"/></svg>"#;
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).unwrap();
        let mut pixmap = tiny_skia::Pixmap::new(1, 1).unwrap();

        // Just make sure we don't panic.
        crate::render(
            &tree,
            tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );
    }
}
