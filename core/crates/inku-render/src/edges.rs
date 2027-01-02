//! Closed hand marks share a contour between their paint, clips and edge.
use crate::geometry::STROKE_SAMPLE_MIN;
use crate::mark_geometry::MarkGeometry;
use crate::mark_paths::{cloudform_path, polygon_path, uses_hand_stroke};
use crate::marks::{MarkContext, mark_style, rotated_instruction_point};
use crate::svg::{Element, format_number};
use crate::types::{
    Instruction, InstructionMode, Point, Primitive, SurfaceIntensity, SurfaceTexture, SvgProfile,
    Weight,
};
use inku_score::math::DetFloat;

fn bounds(points: &[Point]) -> [f64; 4] {
    points.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |[l, t, r, b], p| [l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y)],
    )
}

pub(crate) fn outline_sides(points: &[Point]) -> (f64, f64) {
    let Some((_, angle, _)) = crate::brush_dir::moments(points) else {
        return sides(points);
    };
    let (s, c) = angle.dsin_cos();
    sides(
        &points
            .iter()
            .map(|p| Point::new(p.x * c + p.y * s, p.y * c - p.x * s))
            .collect::<Vec<_>>(),
    )
}

pub(crate) fn sides(points: &[Point]) -> (f64, f64) {
    let [l, t, r, b] = bounds(points);
    ((r - l).min(b - t), (r - l).max(b - t))
}

// A round of more points turns less than 3 degrees at each: no corner shows.
const CORNERED_SAMPLE_MAX: usize = 120;

/// Keep the samples, changing only the segments between them when the
/// sagitta of one segment exceeds half a pixel on a 1000-pixel page. The
/// segment is measured at the fewest samples of a hand line, so that the more
/// samples a large round has does not keep it straight. A drafting pen curves
/// only where a transform has already made a polygon of its round.
pub(crate) fn curved(i: &Instruction, c: MarkContext<'_>, points: &[Point]) -> bool {
    if !matches!(i.primitive, Primitive::Circle | Primitive::Ellipse) || points.len() < 3 {
        return false;
    }
    let long = sides(points).1;
    let bends = |samples: usize| {
        long * 0.5 * (1. - (std::f64::consts::PI / samples as f64).dcos())
            > c.canvas.unit() * 0.0005
    };
    let hand = uses_hand_stroke(i.weight);
    // The second rule only adds rounds: what bends by its own samples still does.
    hand && bends(points.len())
        || points.len() <= CORNERED_SAMPLE_MAX
            && (hand || !c.geometry_transform.is_identity())
            && bends(points.len().min(STROKE_SAMPLE_MIN))
}

pub(crate) fn path(points: &[Point], curve: bool) -> String {
    if curve {
        cloudform_path(points)
    } else {
        polygon_path(points)
    }
}

pub(crate) fn face_path(i: &Instruction, c: MarkContext<'_>, points: &[Point]) -> String {
    path(points, curved(i, c, points))
}

#[derive(PartialEq)]
struct Paint(String, Weight, SurfaceIntensity, f64, Option<f64>);

struct Face {
    owner: usize,
    bounds: [f64; 4],
    points: Vec<Point>,
    curve: bool,
}

/// Local to one painting (including one invocation of an object definition).
/// Remember faces even when a layer selection hides the earlier instructions.
#[derive(Default)]
pub(crate) struct EdgeRun {
    last: Option<(u64, Paint)>,
    faces: Vec<Face>,
    excluded_owner: Option<usize>,
}

impl EdgeRun {
    pub(crate) fn mask(
        &mut self,
        owner: usize,
        i: &Instruction,
        geometry: MarkGeometry,
        c: MarkContext<'_>,
    ) -> Option<Element> {
        if c.profile == SvgProfile::Compat
            || !uses_hand_stroke(i.weight)
            || crate::media::owns(i.weight)
            || !i.filled
            || i.fade_within.is_some()
            || i.mode_ != InstructionMode::Additive
            || i.surface_intensity == SurfaceIntensity::Faint
            || i.surface
                .as_ref()
                .is_some_and(|s| !matches!(s.texture, SurfaceTexture::None | SurfaceTexture::Solid))
        {
            self.last = None;
            self.faces.clear();
            return None;
        }
        let Some(mut points) = crate::surface_geometry::surface_contour(geometry, i, c) else {
            self.last = None;
            self.faces.clear();
            return None;
        };
        let style = mark_style(i, c);
        let paint = Paint(
            style.color,
            i.weight,
            i.surface_intensity,
            style.stroke_opacity,
            style.fill_opacity,
        );
        if !self.last.as_ref().is_some_and(|(index, key)| {
            (*index == c.instruction_index || index.checked_add(1) == Some(c.instruction_index))
                && *key == paint
        }) {
            self.faces.clear();
        }
        self.last = Some((c.instruction_index, paint));
        let curve = curved(i, c, &points);
        let local = bounds(&points);
        if c.geometry_transform.is_identity() {
            for p in &mut points {
                *p = rotated_instruction_point(i, c, *p);
            }
        }
        let here = bounds(&points);
        let previous = self.faces.iter().filter(|face| {
            let [l, t, r, b] = face.bounds;
            face.owner != owner && l < here[2] && r > here[0] && t < here[3] && b > here[1]
        });
        let mut holes = Element::new("g").attr("fill", "black");
        for face in previous {
            holes.push(Element::new("path").attr("d", path(&face.points, face.curve)));
        }
        // Avoid multiplying two long rows into a path per pair of copies.
        // The current row can still be cut by earlier, smaller rows.
        if c.effects.take == 0 && self.excluded_owner != Some(owner) {
            self.faces.push(Face {
                owner,
                bounds: here,
                points,
                curve,
            });
            if self.faces.iter().filter(|f| f.owner == owner).count() > 12 {
                self.faces.retain(|f| f.owner != owner);
                self.excluded_owner = Some(owner);
            }
        }
        if holes.children().is_empty() {
            return None;
        }
        // The affine painter bakes the rotation into the points. Only a
        // stand-alone mark still has a rotation outside the masked group.
        if c.geometry_transform.is_identity()
            && let Some(turn) = i.rotation.filter(|d| d.abs() >= 1e-9)
        {
            let pivot = crate::geometry::point_to_pixels(
                crate::planning::instruction_anchor_on_canvas(i, Some(c.canvas)),
                c.canvas,
            );
            holes.set_attr(
                "transform",
                format!(
                    "rotate({} {} {})",
                    format_number(-turn),
                    format_number(pivot.x),
                    format_number(pivot.y)
                ),
            );
        }
        let [l, t, r, b] = local;
        let pad = crate::marks::ink_reach(style.width, c.canvas);
        let region = |e: Element| {
            e.attr("x", format_number(l - pad))
                .attr("y", format_number(t - pad))
                .attr("width", format_number(r - l + 2. * pad))
                .attr("height", format_number(b - t + 2. * pad))
        };
        let id = format!(
            "edge-{}-{}-{}",
            c.instruction_index, c.mark_index, c.effects.take
        );
        let mut mask = region(
            Element::new("mask")
                .attr("maskUnits", "userSpaceOnUse")
                .attr("id", id),
        );
        mask.push(region(Element::new("rect")).attr("fill", "white"));
        mask.push(holes);
        Some(mask)
    }
}

pub(crate) fn masked(edge: Element, mask: &Element) -> Element {
    let mut group = Element::new("g");
    group.push(mask.clone());
    let mut cut =
        Element::new("g").attr("mask", format!("url(#{})", mask.attribute("id").unwrap()));
    cut.push(edge);
    group.push(cut);
    group
}

/// A strip between two banks laid along a round edge: near bank, then the far
/// bank backwards. Each bank is curved through its own samples.
pub(crate) fn band_path(band: &[Point], curve: bool) -> String {
    let half = band.len() / 2;
    if !curve || half < 3 || !band.len().is_multiple_of(2) {
        return polygon_path(band);
    }
    let n = format_number;
    let mut d = String::new();
    for (k, bank) in [&band[..half], &band[half..]].into_iter().enumerate() {
        d.push_str(&format!(
            "{} {} {}",
            if k == 0 { "M" } else { " L" },
            n(bank[0].x),
            n(bank[0].y)
        ));
        for i in 0..half - 1 {
            let (a, b, c, e) = (
                bank[i.saturating_sub(1)],
                bank[i],
                bank[i + 1],
                bank[(i + 2).min(half - 1)],
            );
            d.push_str(&format!(
                " C {} {} {} {} {} {}",
                n(b.x + (c.x - a.x) / 6.),
                n(b.y + (c.y - a.y) / 6.),
                n(c.x - (e.x - b.x) / 6.),
                n(c.y - (e.y - b.y) / 6.),
                n(c.x),
                n(c.y)
            ));
        }
    }
    d.push_str(" Z");
    d
}
