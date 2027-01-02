//! Optional read-only geometry boundary. The normal SVG path does not call it.

use inku_score::math::DetFloat;
use serde::Serialize;

use crate::affine::AffineTransform;
use crate::arrangement::{ArrangedCopy, ArrangementRequest, expand_arrangement};
use crate::checked_performance::resolve_checked_performance_with_resources_and_omissions;
use crate::cloudform::{CloudformRequest, generate_cloudform_contour, sample_closed_catmull_rom};
use crate::effects::MarkEffects;
use crate::free_line::Obstacle;
use crate::geometry::{
    crescent_contour_points, open_line_with_variation, point_to_pixels, polygon_points,
    size_to_pixels,
};
use crate::mark_geometry::MarkGeometry;
use crate::mark_paths::drawn_line;
use crate::marks::{
    MarkContext, free_line_centerline, free_line_obstacle, mark_style,
    render_instruction_with_line_centerline, style_dash,
};
use crate::performance::{PerformanceRequest, PerformedInstruction};
use crate::planning::instruction_anchor_on_canvas;
use crate::support::{DEFAULT_SUPPORT, support_for_ground};
use crate::types::*;
use inku_score::{
    HardResourcePolicy, ObjectTemplate, OperationalResourceBudget, SavedScoreRelationDiagnostic,
    SavedScoreResourceOwner, ScoreExecutionDiagnostic,
};

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GeometryShape {
    Round { center: [f64; 2], radii: [f64; 2] },
    Contour { points: Vec<[f64; 2]> },
    Path { points: Vec<[f64; 2]> },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeometryMark {
    pub source_index: usize,
    pub performed_index: usize,
    pub instance_index: usize,
    pub primitive: Primitive,
    pub shape: GeometryShape,
    /// Canvas-space affine, applied once after the local shape.
    pub transform: [f64; 6],
    pub color: String,
    pub width: f64,
    /// Endpoint diameters for tapered strokes. Width remains the mean.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<[f64; 2]>,
    pub filled: bool,
    pub opacity: f64,
    /// The lengths of a broken line's dashes and gaps in turn, in canvas
    /// units, for a reader that breaks the shape itself. Empty where the paint
    /// carries the gaps (a hand tool's `appearance`).
    pub dash: Vec<f64>,
    /// Where the painted dashes of an open hand-drawn stroke lie on `shape`, as
    /// shares of its length (0 to 1). A stroke too short to break has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dash_spans: Vec<[f64; 2]>,
    pub weight: Weight,
    pub clips: Vec<Vec<[f64; 2]>>,
    pub pair_fill: Option<GeometryPairFill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<GeometryAppearance>,
}

/// An isolated mark rendered by the existing 2D painter. Bounds use canvas units.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeometryAppearance {
    pub svg: String,
    /// The same mark on wider paper, in the same bounds: only with
    /// [`export_geometry_beyond_paper`], and only for a mark whose bounds cross
    /// the paper's edge. `svg` is the paint inside the paper; this one is for
    /// outside it, since a wider paper moves the spread's noise slightly.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beyond_svg: Option<String>,
    pub bounds: [f64; 4],
    pub center: [f64; 2],
    /// Only for an instruction that places an object's local drawing: `svg` is
    /// that drawing, `bounds` holds all of it, and the mark's shape is the box it
    /// was placed in, which 2D does not draw. This is what `bounds` would be for
    /// the box itself; a reader of where the marks stand keeps to it, since the
    /// drawing may leave its box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_box: Option<[f64; 4]>,
    /// Only for a free line that an object's drawing before it sends another way
    /// than the box of that object would: `bounds` as they would be going around
    /// the box. A reader of where the marks stand keeps to it, as to `object_box`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boxed_bounds: Option<[f64; 4]>,
}

impl GeometryAppearance {
    /// An object whose drawing is not shown: nothing is painted, and its box
    /// still tells a reader where it stands.
    fn without_drawing(object_box: [f64; 4]) -> Self {
        let [x, y, width, height] = object_box;
        let blank = crate::svg::Document::new(CanvasSize::new(width, height));
        Self {
            svg: blank.serialize(),
            beyond_svg: None,
            bounds: object_box,
            center: [x + width / 2.0, y + height / 2.0],
            object_box: Some(object_box),
            boxed_bounds: None,
        }
    }
}

/// Paint limits: one mark's SVG, and all the marks' together. An object's
/// drawing is many marks, so it has only the second, after the other marks.
/// More points than this in all the shapes and clips are not given out.
const MAXIMUM_POINTS: usize = 524_288;
const MARK_SVG_BYTES: usize = 2 * 1024 * 1024;
const TOTAL_SVG_BYTES: usize = 16 * 1024 * 1024;

/// What an isolated mark is painted from.
enum MarkPaint<'a> {
    /// The instruction itself, on the way the flat renderer gives it: the
    /// centerline of a connected line, and the marks a free line goes around.
    Instruction {
        edge_mask: Option<&'a crate::svg::Element>,
        line_centerline: Option<&'a [Point]>,
        obstacles: &'a [Obstacle],
        /// Whether the mark takes its own ink spread. The arcs of a closed pair
        /// whose interior has the spread do not, as in 2D.
        spread: bool,
    },
    /// The interior of a closed arc pair, already painted, and the tool of the
    /// pair's first arc: the flat renderer draws the interior with that arc.
    PairFill {
        fill: crate::svg::Element,
        leader: Weight,
    },
}

impl MarkPaint<'_> {
    /// Whether the hand's touch moves the paint. As in 2D, it leaves whatever
    /// is drawn with a technical pen alone.
    fn is_touched(&self, instruction: &Instruction) -> bool {
        let tool = match self {
            Self::Instruction { .. } => instruction.weight,
            Self::PairFill { leader, .. } => *leader,
        };
        tool != Weight::TechnicalPen
    }
}

/// `canvas` on paper that reaches `reach` pixels further on each side.
fn wider_paper(canvas: CanvasSize, reach: f64) -> CanvasSize {
    CanvasSize {
        bleed: Bleed {
            x: canvas.bleed.x + reach,
            y: canvas.bleed.y + reach,
        },
        ..canvas
    }
}

/// A mark's own box on the paper as x, y, width and height, and the wider one its
/// paint needs, in pixels.
fn mark_bounds(
    instruction: &Instruction,
    geometry: MarkGeometry,
    context: MarkContext<'_>,
    transform: AffineTransform,
    shape: Option<&GeometryShape>,
) -> Result<([f64; 4], [f64; 4]), String> {
    let unit = context.canvas.unit();
    // A ring is exported as its path, already turned, not as the round it was.
    let boxed = crate::surface_geometry::mark_bbox(
        geometry,
        instruction,
        MarkContext {
            // A painted path is already in page coordinates and exports an
            // identity matrix. Keep its baked transform for the paint bounds.
            geometry_transform: if instruction.is_outline_face() {
                context.geometry_transform
            } else {
                AffineTransform::identity()
            },
            ..context
        },
    )
    .filter(|_| instruction.ring_width().is_none());
    let (x, y, width, height) = boxed
        .or_else(|| {
            let points = match shape? {
                GeometryShape::Path { points } | GeometryShape::Contour { points } => points,
                GeometryShape::Round { .. } => return None,
            };
            let x = points
                .iter()
                .map(|p| p[0] * unit)
                .fold(f64::INFINITY, f64::min);
            let y = points
                .iter()
                .map(|p| p[1] * unit)
                .fold(f64::INFINITY, f64::min);
            let width = points
                .iter()
                .map(|p| p[0] * unit)
                .fold(f64::NEG_INFINITY, f64::max)
                - x;
            let height = points
                .iter()
                .map(|p| p[1] * unit)
                .fold(f64::NEG_INFINITY, f64::max)
                - y;
            Some((x, y, width, height))
        })
        .ok_or("invalid_mark_appearance")?;
    let corners = [
        (x, y),
        (x + width, y),
        (x + width, y + height),
        (x, y + height),
    ]
    .map(|(x, y)| transform.apply(Point::new(x / unit, y / unit)));
    let x = corners
        .iter()
        .map(|p| p.x * unit)
        .fold(f64::INFINITY, f64::min);
    let y = corners
        .iter()
        .map(|p| p.y * unit)
        .fold(f64::INFINITY, f64::min);
    let width = corners
        .iter()
        .map(|p| p.x * unit)
        .fold(f64::NEG_INFINITY, f64::max)
        - x;
    let height = corners
        .iter()
        .map(|p| p.y * unit)
        .fold(f64::NEG_INFINITY, f64::max)
        - y;
    // Keep the brush fringe and contour variation outside the nominal ellipse.
    let padding = (crate::marks::mark_style(instruction, context).width * 8.0)
        .max(crate::mark_paths::amplitude(instruction, context.canvas) * 2.0)
        .max(width.max(height) * 0.15)
        .max(unit * 0.01);
    let bounds = [
        x - padding,
        y - padding,
        width + padding * 2.0,
        height + padding * 2.0,
    ];
    if bounds.iter().any(|v| !v.is_finite()) || bounds[2] <= 0.0 || bounds[3] <= 0.0 {
        return Err("invalid_mark_appearance_bounds".into());
    }
    Ok(([x, y, width, height], bounds))
}

fn mark_appearance(
    instruction: &Instruction,
    geometry: MarkGeometry,
    context: MarkContext<'_>,
    transform: AffineTransform,
    clips: &[Vec<[f64; 2]>],
    shape: Option<&GeometryShape>,
    paint: MarkPaint<'_>,
) -> Result<GeometryAppearance, String> {
    use crate::svg::{Document, Element};
    let unit = context.canvas.unit();
    let ([x, y, width, height], bounds) =
        mark_bounds(instruction, geometry, context, transform, shape)?;
    let mut document = Document::new(CanvasSize::new(bounds[2], bounds[3]));
    if context.use_filters
        && let Some(filter) = crate::materials::texture_filter(instruction.weight, context.canvas)
    {
        document.push_definition(filter);
    }
    if context.profile != SvgProfile::Compat
        && crate::fills::is_noncomputer_solid_fill(instruction)
        && instruction.weight != Weight::OilPaint
        && !crate::accepted_fills::active(instruction)
    {
        let (id, seed) = crate::fills::solid_mottle_filter_id(instruction, context);
        document.push_definition(crate::fills::solid_mottle_filter(&id, seed));
    }
    let touched = paint.is_touched(instruction);
    let fill_definitions = match paint {
        MarkPaint::Instruction { .. } => {
            crate::accepted_fills::definitions(instruction, geometry, context)
        }
        MarkPaint::PairFill { .. } => {
            crate::accepted_fills::closed_contour_definitions(instruction, geometry, context)
        }
    };
    for definition in fill_definitions {
        document.push_definition(definition);
    }
    // The band tile the brush fills point at, which the flat renderer defines
    // once for its whole document.
    if context.profile != SvgProfile::Compat {
        for weight in crate::accepted_fills::BRUSH_TILE_WEIGHTS {
            if crate::accepted_fills::uses_brush_tile(instruction, weight)
                && let Some(tile) = crate::accepted_fills::brush_tile_definition(weight)
            {
                document.push_definition(tile);
            }
        }
    }
    let mark = match paint {
        MarkPaint::PairFill { fill, .. } => fill,
        MarkPaint::Instruction {
            edge_mask,
            line_centerline,
            obstacles,
            spread,
        } => {
            let mut mark = crate::marks::render_with_edge_mask(
                instruction,
                geometry,
                context,
                line_centerline,
                obstacles,
                edge_mask.cloned(),
            );
            if let Some(surface) = crate::surfaces::render_surface(instruction, geometry, context) {
                let mut group = Element::new("g");
                group.push(mark);
                group.push(surface.group);
                mark = group;
                for definition in surface.definitions {
                    document.push_definition_once(definition);
                }
            }
            let fade = crate::fade_within::Field::mask(
                instruction,
                geometry,
                context,
                line_centerline,
                obstacles,
            );
            mark = crate::fade_within::apply(mark, fade, instruction, context, "mark");
            if spread {
                let held = document.reference_definitions();
                mark = crate::ink_spread::wrap(mark, instruction, context, &[held.as_slice()]);
            }
            mark
        }
    };
    let touch = if touched { Touch::Whole } else { Touch::None };
    let svg = finish_appearance(document, mark, touch, bounds, clips, context);
    if svg.len() > MARK_SVG_BYTES {
        return Err("appearance_budget_exceeded".into());
    }
    let center = match geometry {
        MarkGeometry::Circle { center, .. } | MarkGeometry::Ellipse { center, .. } => {
            let center = point_to_pixels(center, context.canvas);
            transform.apply(Point::new(center.x / unit, center.y / unit))
        }
        _ => Point::new((x + width / 2.0) / unit, (y + height / 2.0) / unit),
    };
    Ok(GeometryAppearance {
        svg,
        beyond_svg: None,
        bounds: bounds.map(|v| v / unit),
        center: [center.x, center.y],
        object_box: None,
        boxed_bounds: None,
    })
}

/// How the hand's touch reaches an isolated mark's paint.
#[derive(Clone, Copy)]
enum Touch {
    None,
    /// The whole paint goes through its filter.
    Whole,
    /// The paint names the filter itself, where it is not a technical pen's.
    Inside,
}

/// Give the paint its touch, its clips and the paper's edge, on a document that
/// begins at `bounds`.
fn finish_appearance(
    mut document: crate::svg::Document,
    mut mark: crate::svg::Element,
    touch: Touch,
    bounds: [f64; 4],
    clips: &[Vec<[f64; 2]>],
    context: MarkContext<'_>,
) -> String {
    use crate::svg::{Element, format_number};
    let unit = context.canvas.unit();
    if !matches!(touch, Touch::None)
        && context.use_filters
        && let Some(seed) = context.render_seed
    {
        let (id, mut filter) = crate::materials::performance_touch_filter(seed, context.canvas);
        // Noise depends on canvas coordinates only, so the canvas-wide
        // region narrows to this mark's bounds without moving the touch.
        let canvas = context.canvas;
        let left = bounds[0].max(-0.02 * canvas.width - canvas.bleed.x);
        let top = bounds[1].max(-0.02 * canvas.height - canvas.bleed.y);
        let right = (bounds[0] + bounds[2]).min(1.02 * canvas.width + canvas.bleed.x);
        let bottom = (bounds[1] + bounds[3]).min(1.02 * canvas.height + canvas.bleed.y);
        if right > left && bottom > top {
            filter.set_attr("x", format_number(left));
            filter.set_attr("y", format_number(top));
            filter.set_attr("width", format_number(right - left));
            filter.set_attr("height", format_number(bottom - top));
        }
        document.push_definition(filter);
        if matches!(touch, Touch::Whole) {
            mark = Element::new("g")
                .attr("filter", format!("url(#{id})"))
                .with_children(vec![mark.into()]);
        }
    }
    // Each fill scope and the canvas crop operate in final canvas coordinates.
    for (index, contour) in clips.iter().enumerate() {
        let id = format!("appearance-clip-{index}");
        let mut definition = Element::new("clipPath")
            .attr("id", &id)
            .attr("clipPathUnits", "userSpaceOnUse");
        definition.push(
            Element::new("polygon").attr(
                "points",
                contour
                    .iter()
                    .map(|p| {
                        format!(
                            "{},{}",
                            format_number(p[0] * unit),
                            format_number(p[1] * unit)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        );
        document.push_definition(definition);
        mark = Element::new("g")
            .attr("clip-path", format!("url(#{id})"))
            .with_children(vec![mark.into()]);
    }
    let mut crop = Element::new("clipPath")
        .attr("id", "appearance-canvas")
        .attr("clipPathUnits", "userSpaceOnUse");
    let [left, top, right, bottom] = context.canvas.paper();
    let mut paper_crop = Element::new("rect")
        .attr("width", format_number(right - left))
        .attr("height", format_number(bottom - top));
    if !context.canvas.bleed.is_none() {
        paper_crop.set_attr("x", format_number(left));
        paper_crop.set_attr("y", format_number(top));
    }
    crop.push(paper_crop);
    document.push_definition(crop);
    mark = Element::new("g")
        .attr("clip-path", "url(#appearance-canvas)")
        .with_children(vec![mark.into()]);
    document.push(
        Element::new("g")
            .attr(
                "transform",
                format!(
                    "translate({} {})",
                    format_number(-bounds[0]),
                    format_number(-bounds[1])
                ),
            )
            .with_children(vec![mark.into()]),
    );
    document.serialize()
}

/// The object templates of a Score, and what their drawings share.
struct ObjectPainter<'a> {
    templates: std::collections::BTreeMap<usize, &'a ObjectTemplate>,
    /// As in 2D: what separates the instructions of one drawing from another's.
    child_stride: usize,
    /// The options 2D draws the work on screen with.
    options: RenderOptions,
    finalized: std::collections::BTreeMap<usize, (inku_score::FinalizedScore, String)>,
}

impl ObjectPainter<'_> {
    /// Paint an object's local drawing into its box, as the flat renderer does.
    ///
    /// `obstacles` are the marks before it, and gain the drawing's own.
    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        parent: &Instruction,
        context: MarkContext<'_>,
        clips: &[Vec<[f64; 2]>],
        original_index: usize,
        object_box: [f64; 4],
        obstacles: &mut Vec<Obstacle>,
        recovered: &mut bool,
    ) -> Result<GeometryAppearance, String> {
        use crate::render::{OutputAllowance, TEXTURE_FILTER_WEIGHTS, paint_object_body};
        let template = self.templates[&original_index];
        let unit = context.canvas.unit();
        let drawn = &template.body.instructions;
        let has_pen = drawn.iter().any(|i| i.weight == Weight::TechnicalPen);
        let has_other = drawn.iter().any(|i| i.weight != Weight::TechnicalPen);
        let mut definitions = TEXTURE_FILTER_WEIGHTS
            .into_iter()
            .filter(|weight| {
                drawn
                    .iter()
                    .any(|i| crate::marks::drawn_as(i.weight) == *weight)
            })
            .filter_map(|weight| crate::materials::texture_filter(weight, context.canvas))
            .collect::<Vec<_>>();
        for weight in crate::accepted_fills::BRUSH_TILE_WEIGHTS {
            if drawn
                .iter()
                .any(|i| crate::accepted_fills::uses_brush_tile(i, weight))
                && let Some(tile) = crate::accepted_fills::brush_tile_definition(weight)
            {
                definitions.push(tile);
            }
        }
        let touch = match (has_other, has_pen) {
            (false, _) => Touch::None,
            (true, false) => Touch::Whole,
            (true, true) => Touch::Inside,
        };
        let touch_id = context
            .render_seed
            .filter(|_| matches!(touch, Touch::Inside))
            .map(|seed| crate::materials::performance_touch_filter(seed, context.canvas).0);
        let mut surfaces = Vec::new();
        let mut diagnostics = Vec::new();
        let mut extent: Option<[f64; 4]> = None;
        let paint = paint_object_body(
            template,
            parent,
            context.geometry_transform,
            &RenderOptions {
                canvas: context.canvas,
                ..self.options.clone()
            },
            context.work_assignment,
            context.support,
            context.instruction_index as usize,
            context.mark_index,
            self.child_stride,
            None,
            &mut definitions,
            &mut surfaces,
            &mut Default::default(),
            &mut OutputAllowance::default(),
            &mut diagnostics,
            &mut self.finalized,
            obstacles,
            true,
            touch_id.as_deref(),
            &mut |instruction, geometry, context, region| {
                extent = joined(
                    extent,
                    body_mark_extent(instruction, geometry, context, region),
                );
            },
        )
        .map_err(|error| error.to_string())?;
        *recovered |= !diagnostics.is_empty();
        // A drawing whose every mark was left out has only its box.
        let bounds = extent.map_or(
            object_box.map(|v| v * unit),
            |[left, top, right, bottom]| [left, top, right - left, bottom - top],
        );
        if bounds.iter().any(|v| !v.is_finite()) || bounds[2] <= 0.0 || bounds[3] <= 0.0 {
            return Err("invalid_mark_appearance_bounds".into());
        }
        let mut document = crate::svg::Document::new(CanvasSize::new(bounds[2], bounds[3]));
        for definition in definitions.into_iter().chain(surfaces) {
            document.push_definition(definition);
        }
        let svg = finish_appearance(document, paint, touch, bounds, clips, context);
        Ok(GeometryAppearance {
            svg,
            beyond_svg: None,
            bounds: bounds.map(|v| v / unit),
            center: [
                (bounds[0] + bounds[2] / 2.0) / unit,
                (bounds[1] + bounds[3] / 2.0) / unit,
            ],
            object_box: Some(object_box),
            boxed_bounds: None,
        })
    }
}

/// The left, top, right and bottom of both boxes.
fn joined(a: Option<[f64; 4]>, b: Option<[f64; 4]>) -> Option<[f64; 4]> {
    match (a, b) {
        (Some(a), Some(b)) => Some([
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]),
        (a, b) => a.or(b),
    }
}

/// The left, top, right and bottom of the room one mark of an object's drawing
/// needs, in pixels of the paper: with the fringe [`mark_bounds`] leaves, and
/// within the fill region that cuts it. None when the region leaves nothing.
fn body_mark_extent(
    instruction: &Instruction,
    geometry: MarkGeometry,
    context: MarkContext<'_>,
    region: Option<&[Point]>,
) -> Option<[f64; 4]> {
    // An open arc by its stroke: the circle of a nearly straight one is huge.
    let (x, y, width, height) = if matches!(geometry, MarkGeometry::Arc(_)) {
        crate::surface_geometry::mark_extent_bbox(geometry, instruction, context)
    } else {
        crate::render::process_bbox(geometry, instruction, context)
    }?;
    let padding = (mark_style(instruction, context).width * 8.0)
        .max(
            crate::mark_paths::amplitude_for_length(
                instruction,
                context.canvas,
                width.dhypot(height),
            ) * 2.0,
        )
        .max(width.max(height) * 0.15)
        .max(context.canvas.unit() * 0.01);
    let mut extent = [
        x - padding,
        y - padding,
        x + width + padding,
        y + height + padding,
    ];
    if let Some(region) = region {
        // The touch still moves the cut edge.
        let edge = context.canvas.unit() * 0.01;
        for (side, value) in extent.iter_mut().enumerate() {
            let along = region.iter().map(|p| if side % 2 == 0 { p.x } else { p.y });
            *value = if side < 2 {
                value.max(along.fold(f64::INFINITY, f64::min) - edge)
            } else {
                value.min(along.fold(f64::NEG_INFINITY, f64::max) + edge)
            };
        }
    }
    (extent[0] < extent[2] && extent[1] < extent[3]).then_some(extent)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeometryPairFill {
    pub points: Vec<[f64; 2]>,
    pub source_index: usize,
    pub color: String,
    pub opacity: f64,
    pub performed_index: usize,
    pub instance_index: usize,
    pub appearance: Option<GeometryAppearance>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeometryScene {
    pub canvas: [f64; 2],
    pub background: String,
    pub ground: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence_svg: Option<String>,
    pub marks: Vec<GeometryMark>,
    pub diagnostics: Vec<String>,
    pub recoveries: Vec<GeometryRecovery>,
}

/// Keep the shared performance's recovery decisions alongside the visible marks.
/// A recovered relation does not imply that its source geometry was omitted.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GeometryRecovery {
    ResourceOmitted {
        owner: SavedScoreResourceOwner,
        cause_owner: SavedScoreResourceOwner,
        reason: String,
    },
    RelationOmitted {
        #[serde(flatten)]
        diagnostic: SavedScoreRelationDiagnostic,
    },
    Execution {
        #[serde(flatten)]
        diagnostic: ScoreExecutionDiagnostic,
    },
}

/// Sample a single independent stroke in paper fractions, including its ends.
/// A transformed or clipped stroke needs the full scene and is not a reference.
#[must_use]
pub fn reference_path(scene: &GeometryScene, canvas: CanvasSize) -> Option<Vec<[f64; 2]>> {
    let [mark] = scene.marks.as_slice() else {
        return None;
    };
    if !mark.clips.is_empty() || mark.transform != [1., 0., 0., 1., 0., 0.] {
        return None;
    }
    let GeometryShape::Path { points } = &mark.shape else {
        return None;
    };
    if points.len() < 2 {
        return None;
    }
    let coords: Vec<_> = points.iter().map(|p| Point::new(p[0], p[1])).collect();
    let unit = canvas.unit();
    Some(
        inku_score::polyline::centers(&coords, 5)
            .into_iter()
            .map(|p| [p.x * unit / canvas.width, p.y * unit / canvas.height])
            .collect(),
    )
}

/// The same performed geometry the renderer uses to resolve adjacent shapes.
pub struct JointGeometry {
    pub bounds: crate::planning::Bounds,
    pub anchor: Point,
    pub ends: Option<(Point, Point)>,
    pub primitive: Primitive,
    outline: Option<Vec<Point>>,
    ordinal: usize,
}

/// Resolve the work once, preserving the source positions and performance ordinals.
pub fn joint_geometry(
    score: &Score,
    canvas: CanvasSize,
    seed: Option<Seed>,
    composition: Option<Seed>,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    wild: bool,
) -> Option<Vec<(usize, JointGeometry)>> {
    let plan = resolve_checked_performance_with_resources_and_omissions(
        PerformanceRequest {
            score,
            performance_seed: seed,
            composition_seed: composition,
            canvas: Some(canvas),
        },
        ScoreErrorPolicy::Stop,
        hard,
        budget,
        &[],
        wild,
    )
    .ok()?;
    let transform = AffineTransform::identity();
    plan.performed_instructions()
        .enumerate()
        .map(|(ordinal, (i, p))| {
            let bounds =
                crate::affine_geometry::bounds(i, seed, ordinal, Some(canvas), None, transform)?;
            let anchor = crate::geometry::point_to_short_side_units(
                instruction_anchor_on_canvas(i, Some(canvas)),
                Some(canvas),
            );
            let ends = crate::affine_geometry::endpoints(i, Some(canvas), transform)
                .map(|(a, b, _, _)| (a, b));
            let outline = crate::affine_geometry::closed_outline(i, Some(canvas), transform);
            Some((
                p.original_instruction_index,
                JointGeometry {
                    bounds,
                    anchor,
                    ends,
                    primitive: i.primitive,
                    outline,
                    ordinal,
                },
            ))
        })
        .collect()
}

impl JointGeometry {
    pub fn include(&mut self, other: &Self) {
        self.bounds.min.x = self.bounds.min.x.min(other.bounds.min.x);
        self.bounds.min.y = self.bounds.min.y.min(other.bounds.min.y);
        self.bounds.max.x = self.bounds.max.x.max(other.bounds.max.x);
        self.bounds.max.y = self.bounds.max.y.max(other.bounds.max.y);
    }
    pub fn joint_translation(
        &self,
        prior: &Self,
        kind: RelationType,
        canvas: CanvasSize,
        seed: Seed,
        verify: bool,
    ) -> Option<Point> {
        use crate::joint_relation as joint;
        let paper = crate::planning::Bounds {
            min: Point::new(0., 0.),
            max: crate::geometry::point_to_short_side_units(Point::new(1., 1.), Some(canvas)),
        };
        let inside = joint::inside_region(prior.primitive, prior.bounds);
        if kind == RelationType::Connected {
            let start = self.ends.map_or(self.anchor, |v| v.0);
            let target = if let Some(outline) = &prior.outline {
                joint::nearest_on_outline(outline, start)?
            } else {
                prior.ends?.1
            };
            let d = Point::new(target.x - start.x, target.y - start.y);
            return (!verify || d.x.dhypot(d.y) <= 1e-6).then_some(d);
        }
        if verify {
            return joint::accepts(kind, self.bounds, prior.bounds, inside, Point::new(0., 0.))
                .then_some(Point::new(0., 0.));
        }
        joint::preferred(
            kind,
            self.bounds,
            prior.bounds,
            inside,
            prior.primitive,
            paper,
            seed,
            self.ordinal,
        )
    }
}

fn xy(point: Point, unit: f64) -> [f64; 2] {
    [point.x / unit, point.y / unit]
}

fn matrix(transform: AffineTransform) -> [f64; 6] {
    [
        transform.a,
        transform.b,
        transform.c,
        transform.d,
        transform.e,
        transform.f,
    ]
}

/// Resolve the existing performance and expose its geometry in short-side units.
/// Retain independently drawable content, with the same recovery decisions as 2D.
pub fn export_geometry(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
) -> Result<GeometryScene, String> {
    export_scene(request, hard, budget, maximum_marks, Painting::Paper)
}

/// [`export_geometry`] with each mark cut by the paper's edge also painted past
/// it, into [`GeometryAppearance::beyond_svg`]. `reach` is how far, in short
/// sides of the paper. Everything else is the same as [`export_geometry`]'s.
///
/// The paint past the edge never fails a scene: a mark whose own is over the
/// limit goes without, and past the total limit every mark does. Either adds
/// the diagnostic `beyond_paper_omitted`.
pub fn export_geometry_beyond_paper(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
    reach: f64,
) -> Result<GeometryScene, String> {
    if !reach.is_finite() || reach <= 0.0 {
        return Err("invalid_beyond_paper".into());
    }
    export_scene(
        request,
        hard,
        budget,
        maximum_marks,
        Painting::Beyond(reach),
    )
}

/// [`export_geometry`] without painting each mark: the same marks, shapes,
/// transforms, colours and recoveries, with every `appearance` left `None`.
///
/// For readers of the drawn positions only (the Onpu material): an isolated
/// SVG per mark costs about 24 µs and 5 KB, about 10 KB for a gouache fill, and
/// past about 1,660 of those the 16 MiB appearance budget fails the whole scene. The other limits are the
/// same as [`export_geometry`]'s.
pub fn export_geometry_marks(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
) -> Result<GeometryScene, String> {
    export_scene(request, hard, budget, maximum_marks, Painting::None)
}

/// [`export_geometry_marks`] with each straight line where the hand drew it: it
/// can sway from the line the Score asks for by a tenth of the paper. The other
/// shapes stay within a hundredth, and are the same.
///
/// For a reader of what is under a finger. The other readers keep to the asked
/// line, as does a line that would pass the limit of points.
pub fn export_geometry_drawn_marks(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
) -> Result<GeometryScene, String> {
    export_scene(request, hard, budget, maximum_marks, Painting::DrawnLines)
}

/// How much of each mark [`export_scene`] paints.
#[derive(Clone, Copy)]
enum Painting {
    None,
    /// None, with the straight lines where the hand drew them.
    DrawnLines,
    Paper,
    Beyond(f64),
}

/// The marks' SVG bytes so far, and whether paint past the paper was left out.
#[derive(Default)]
struct PaintBytes {
    paper: usize,
    /// The objects' drawings, which give way to the other marks.
    objects: usize,
    beyond: usize,
    omitted: bool,
}

impl PaintBytes {
    /// Paint one mark on its own canvas and, when it crosses the paper's edge
    /// and `reach` (in pixels) asks for it, on the wider paper too.
    fn paint(
        &mut self,
        canvas: CanvasSize,
        reach: Option<f64>,
        mut mark: impl FnMut(CanvasSize) -> Result<GeometryAppearance, String>,
    ) -> Result<GeometryAppearance, String> {
        let mut appearance = mark(canvas)?;
        let bytes = appearance.svg.len();
        if appearance.object_box.is_some() {
            if self.drawn().saturating_add(bytes) > TOTAL_SVG_BYTES {
                return Err("appearance_budget_exceeded".into());
            }
            self.objects += bytes;
        } else {
            self.paper = self.paper.saturating_add(bytes);
            if self.paper > TOTAL_SVG_BYTES {
                return Err("appearance_budget_exceeded".into());
            }
        }
        let Some(reach) = reach else {
            return Ok(appearance);
        };
        let [x, y, width, height] = appearance.bounds.map(|v| v * canvas.unit());
        let [left, top, right, bottom] = canvas.paper();
        let on_paper = x < right && y < bottom && x + width > left && y + height > top;
        let inside = x >= left && y >= top && x + width <= right && y + height <= bottom;
        if on_paper && !inside && !self.fits() {
            self.omitted = true;
        } else if on_paper && !inside {
            match mark(wider_paper(canvas, reach)) {
                Ok(wide) => {
                    self.beyond = self.beyond.saturating_add(wide.svg.len());
                    appearance.beyond_svg = Some(wide.svg);
                }
                Err(_) => self.omitted = true,
            }
        }
        Ok(appearance)
    }

    fn drawn(&self) -> usize {
        self.paper.saturating_add(self.objects)
    }

    fn fits(&self) -> bool {
        self.drawn().saturating_add(self.beyond) <= TOTAL_SVG_BYTES
    }

    /// Past the total limit every mark goes without the paint past the paper,
    /// so that no part of the picture stops at the edge while the rest goes on.
    /// Then the last objects go without their drawings until the rest fits. Gives
    /// the instructions of those.
    fn keep_within_limit(&mut self, marks: &mut [GeometryMark]) -> Vec<usize> {
        let mut undrawn = Vec::new();
        if self.fits() {
            return undrawn;
        }
        self.omitted |= self.beyond > 0;
        for mark in marks.iter_mut() {
            let pair = mark.pair_fill.as_mut().and_then(|f| f.appearance.as_mut());
            for appearance in mark.appearance.iter_mut().chain(pair) {
                appearance.beyond_svg = None;
            }
        }
        for mark in marks.iter_mut().rev() {
            if self.drawn() <= TOTAL_SVG_BYTES {
                break;
            }
            if let Some(appearance) = &mut mark.appearance
                && let Some(object_box) = appearance.object_box
            {
                self.objects = self.objects.saturating_sub(appearance.svg.len());
                *appearance = GeometryAppearance::without_drawing(object_box);
                undrawn.push(mark.source_index);
            }
        }
        undrawn
    }
}

fn export_scene(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
    painting: Painting,
) -> Result<GeometryScene, String> {
    let with_appearance = matches!(painting, Painting::Paper | Painting::Beyond(_));
    let paper = request.options.canvas;
    let paper_unit = paper.unit();
    if !paper_unit.is_finite() || paper_unit <= 0.0 {
        return Err("invalid_canvas".into());
    }
    let frame = crate::render::fitted_canvas(&request.score, paper);
    let canvas = frame.unwrap_or(paper);
    let unit = canvas.unit();
    let reach = match painting {
        Painting::Beyond(reach) => Some(reach * paper_unit),
        Painting::None | Painting::DrawnLines | Painting::Paper => None,
    };
    request
        .score
        .validate_work_ranges()
        .map_err(|e| format!("invalid_score_range: {e}"))?;
    let plan = resolve_checked_performance_with_resources_and_omissions(
        PerformanceRequest {
            score: &request.score,
            performance_seed: request.options.render_seed,
            composition_seed: request.options.composition_seed,
            canvas: Some(canvas),
        },
        ScoreErrorPolicy::Stop,
        hard,
        budget,
        &[],
        request.options.wild,
    )
    .map_err(|e| format!("score_execution: {e:?}"))?;
    let mut colors = request.options.resolved_color_map.clone();
    let invalid_colors = crate::palette::sanitize_color_map(&mut colors);
    let assignment = crate::palette::work_color_assignment(
        &colors,
        request.options.render_seed,
        request.options.catalog_id.as_deref(),
    );
    let background = crate::palette::resolve_color(
        crate::ground::shown_background(&plan.score).unwrap_or(plan.score.background),
        None,
        &colors,
        &assignment,
    );
    let ground = match &plan.score.canvas {
        Canvas::Spec(spec) => spec
            .ground
            .as_ref()
            .filter(|g| g.material != GroundMaterial::Plain),
        Canvas::Id(_) => None,
    };
    let support = ground
        .as_ref()
        .map_or(DEFAULT_SUPPORT, |g| support_for_ground(g.material));
    let mut recoveries = Vec::new();
    for diagnostic in &plan.resource_diagnostics {
        recoveries.push(GeometryRecovery::ResourceOmitted {
            owner: diagnostic.owner.clone(),
            cause_owner: diagnostic.cause_owner.clone(),
            reason: format!("{:?}", diagnostic.failure),
        });
    }
    for diagnostic in &plan.relation_diagnostics {
        recoveries.push(GeometryRecovery::RelationOmitted {
            diagnostic: diagnostic.clone(),
        });
    }
    if let Some(execution) = &plan.execution {
        recoveries.extend(
            execution
                .diagnostics
                .iter()
                .cloned()
                .map(|diagnostic| GeometryRecovery::Execution { diagnostic }),
        );
    }
    let mut scene = GeometryScene {
        canvas: [paper.width / paper_unit, paper.height / paper_unit],
        background,
        ground: ground.is_some(),
        presence_svg: crate::layers::render_presence_layer(&plan.score, canvas, &assignment).map(
            |layer| {
                let mut document = crate::svg::Document::new(paper);
                document.push(crate::render::on_paper(layer, canvas));
                document.serialize()
            },
        ),
        marks: Vec::new(),
        diagnostics: Vec::new(),
        recoveries,
    };
    if let Some(svg) = &scene.presence_svg {
        if svg.len() > 256 * 1024 {
            return Err("presence_budget_exceeded".into());
        }
        scene.diagnostics.push("presence_layer_as_plane".into());
    }
    if !invalid_colors.is_empty() {
        scene.diagnostics.push("invalid_color_defaulted".into());
    }
    if ground.is_some() {
        scene
            .diagnostics
            .push("ground_material_approximated".into());
    }
    let mut ordered = plan
        .performed_instructions()
        .enumerate()
        .collect::<Vec<_>>();
    ordered.sort_by_key(|(_, (i, _))| i.mode_ == InstructionMode::Carve);
    let mut obstacles = Vec::new();
    // The same with each object's box in place of its drawing, from the first one on.
    let mut boxed_obstacles: Option<Vec<Obstacle>> = None;
    let mut point_count = 0;
    let mut paint_bytes = PaintBytes::default();
    let mut arc_appearances = std::collections::BTreeMap::new();
    // The making processes (相の筆) are drawn on flat paper only. In 3D a
    // scraped mark keeps its whole paint, a reserve is not built, and a
    // restated mark is one mark; each instruction naming one is noted once.
    // An arc of a closed pair drops its word, as in 2D, and the pair is built
    // as it is without it.
    let pair_dropped = crate::process::arc_pairs_dropping_process(&plan)
        .into_iter()
        .flat_map(|(leader, follower)| [leader, follower])
        .collect::<std::collections::BTreeSet<_>>();
    let process_of = |performed_index: usize, instruction: &Instruction| {
        crate::process::effective(instruction, pair_dropped.contains(&performed_index))
    };
    let mut objects = ObjectPainter {
        templates: request
            .score
            .object_templates
            .iter()
            .map(|template| (template.instruction_index, template))
            .collect(),
        child_stride: request
            .score
            .object_templates
            .iter()
            .map(|template| template.body.instructions.len())
            .max()
            .unwrap_or(0)
            + 1,
        options: RenderOptions {
            resolved_color_map: colors.clone(),
            svg_profile: SvgProfile::Display,
            // What the drawing cannot perform is left out, as on screen.
            error_policy: ScoreErrorPolicy::OmitAndContinue,
            ..request.options.clone()
        },
        finalized: Default::default(),
    };
    // A reserve is drawn nowhere, so the oil paint's passes and the media's
    // colours, as in 2D, are read from every other instruction.
    let drawn_instructions = if plan
        .score
        .instructions
        .iter()
        .enumerate()
        .any(|(index, instruction)| process_of(index, instruction) == Some(Process::Reserved))
    {
        std::borrow::Cow::Owned(
            plan.score
                .instructions
                .iter()
                .enumerate()
                .filter(|(index, instruction)| {
                    process_of(*index, instruction) != Some(Process::Reserved)
                })
                .map(|(_, instruction)| instruction.clone())
                .collect::<Vec<_>>(),
        )
    } else {
        std::borrow::Cow::Borrowed(plan.score.instructions.as_slice())
    };
    let oil_fill_pass_limit = crate::fills::oil_fill_pass_limit(&drawn_instructions);
    // The drawn lines alone are still held to the faces before them (I-865).
    let _faces = matches!(painting, Painting::DrawnLines).then(crate::face_lines::Scope::enter);
    let _mix = with_appearance.then(|| {
        crate::mix::Scope::enter(
            canvas.unit(),
            drawn_instructions.iter().chain(
                plan.score
                    .object_templates
                    .iter()
                    .flat_map(|t| t.body.instructions.iter()),
            ),
        )
    });
    let context_of = |instruction: &Instruction,
                      performed: &PerformedInstruction,
                      mark_index: usize,
                      effects: MarkEffects| MarkContext {
        canvas,
        clip_canvas: None,
        color_map: &colors,
        work_assignment: &assignment,
        render_seed: request.options.render_seed,
        instruction_seed_override: Some(performed.seed_override.unwrap_or_else(|| {
            crate::determinism::instruction_seed(instruction, request.options.render_seed)
        })),
        instruction_index: performed.instruction_index as u64,
        mark_index,
        wild: request.options.wild,
        use_filters: false,
        profile: SvgProfile::Editable,
        support,
        geometry_transform: performed.transform.in_pixels(unit),
        oil_fill_pass_limit: 0,
        effects,
    };
    // Geometry requests use Editable, but an isolated raster is the normal
    // on-screen painter, including its material filters.
    fn displayed(context: MarkContext<'_>, oil_fill_pass_limit: usize) -> MarkContext<'_> {
        MarkContext {
            profile: SvgProfile::Display,
            use_filters: true,
            oil_fill_pass_limit,
            ..context
        }
    }
    // The arcs of a closed pair whose interior carries the ink spread.
    let mut pair_spread_marks = std::collections::BTreeSet::new();
    let mut pair_positions = std::collections::BTreeMap::new();
    let mut edges = crate::edges::EdgeRun::default();
    let repeated = plan.repeated_sources();
    for (performed_index, (instruction, performed)) in ordered {
        if instruction.process.is_some() {
            scene.diagnostics.push(format!(
                "process_approximated:{}",
                performed.original_instruction_index
            ));
        }
        if process_of(performed_index, instruction) == Some(Process::Reserved)
            && !objects
                .templates
                .contains_key(&performed.original_instruction_index)
        {
            continue;
        }
        let copies = if instruction.arrangement.is_some() {
            expand_arrangement(ArrangementRequest {
                instruction,
                placement_seed: request
                    .options
                    .composition_seed
                    .or(request.options.render_seed),
                performance_seed: request.options.render_seed,
                canvas: Some(canvas),
            })
        } else {
            vec![ArrangedCopy {
                instruction: instruction.clone(),
                effects: performed.effects,
            }]
        };
        if scene.marks.len().saturating_add(copies.len()) > maximum_marks {
            return Err("object_budget_exceeded".into());
        }
        let before_pair = crate::mix::checkpoint();
        if with_appearance
            && copies.len() == 1
            && let Some(follower_index) = performed.closed_arc_pair_follower
            && let Some(follower) = plan.score.instructions.get(follower_index)
            && let Some(follower_performed) = plan.performed.get(follower_index)
            && (follower.ink_spread.is_some() || crate::mix::active())
            && follower.arrangement.is_none()
            && follower.mode_ == instruction.mode_
            && follower_performed.fill_scope_index == performed.fill_scope_index
            && crate::marks::render_closed_arc_pair_fill(
                instruction,
                displayed(
                    context_of(instruction, performed, 0, performed.effects),
                    oil_fill_pass_limit,
                ),
                follower,
                displayed(
                    context_of(follower, follower_performed, 0, follower_performed.effects),
                    oil_fill_pass_limit,
                ),
            )
            .map_err(|e| e.to_string())?
            .is_some()
        {
            pair_positions.insert(performed_index, before_pair);
            if follower.ink_spread.is_some() {
                pair_spread_marks.extend([performed_index, follower_index]);
            }
        }
        for (instance_index, copy) in copies.iter().enumerate() {
            let _sway = crate::geometry::SwayScope::enter(
                unit,
                performed.transform,
                with_appearance
                    && copies.len() == 1
                    && !repeated.contains(&performed.original_instruction_index),
            );
            let instruction = &copy.instruction;
            let geometry = MarkGeometry::of(instruction).map_err(|e| e.to_string())?;
            let context = context_of(instruction, performed, instance_index, copy.effects);
            let (face, context) = crate::marks::outline_transform(instruction, context);
            let instruction: &Instruction = &face;
            if instruction.primitive == Primitive::Arc && instruction.arc_form.is_none() {
                arc_appearances.insert(
                    (performed_index, instance_index),
                    (instruction.clone(), context),
                );
            }
            let style = mark_style(instruction, context);
            if let Some((_, _, width, height)) =
                crate::surface_geometry::mark_extent_bbox(geometry, instruction, context)
                && !(width.abs() <= crate::render::MAX_MARK_EXTENT * unit
                    && height.abs() <= crate::render::MAX_MARK_EXTENT * unit)
            {
                return Err("mark_extent_exceeded".into());
            }
            let pivot = point_to_pixels(
                instruction_anchor_on_canvas(instruction, Some(canvas)),
                canvas,
            );
            let rotation = AffineTransform::around(
                Point::new(pivot.x / unit, pivot.y / unit),
                1.0,
                1.0,
                instruction.rotation.unwrap_or(0.0),
                Point::new(0.0, 0.0),
            );
            let mut transform = performed.transform.compose(rotation);
            let points = |p: Vec<Point>| p.into_iter().map(|p| xy(p, unit)).collect::<Vec<_>>();
            let ring = instruction
                .ring_width()
                .and_then(|_| crate::marks::ring_line(instruction, geometry, context));
            let mut shape = match geometry {
                // A ring (I-875) is a path with a width, as a wide line is.
                _ if ring.is_some() => {
                    transform = AffineTransform::identity();
                    GeometryShape::Path {
                        points: points(ring.unwrap_or_default()),
                    }
                }
                _ if instruction.is_outline_face() => {
                    transform = AffineTransform::identity();
                    GeometryShape::Contour {
                        points: points(
                            crate::surface_geometry::stated_contour(geometry, instruction, context)
                                .unwrap_or_default(),
                        ),
                    }
                }
                MarkGeometry::Circle { center, radius } => GeometryShape::Round {
                    center: xy(point_to_pixels(center, canvas), unit),
                    radii: [radius, radius],
                },
                MarkGeometry::Ellipse { center, size } => GeometryShape::Round {
                    center: xy(point_to_pixels(center, canvas), unit),
                    radii: [size.x / 2.0, size.y / 2.0],
                },
                MarkGeometry::Square { position, size }
                | MarkGeometry::Triangle { position, size } => {
                    let p = point_to_pixels(position, canvas);
                    let size = size_to_pixels(size, canvas);
                    let vertices = if instruction.primitive == Primitive::Triangle {
                        vec![
                            Point::new(p.x, p.y + size.y),
                            Point::new(p.x + size.x, p.y + size.y),
                            Point::new(p.x + size.x / 2.0, p.y),
                        ]
                    } else {
                        vec![
                            p,
                            Point::new(p.x + size.x, p.y),
                            Point::new(p.x + size.x, p.y + size.y),
                            Point::new(p.x, p.y + size.y),
                        ]
                    };
                    GeometryShape::Contour {
                        points: points(vertices),
                    }
                }
                MarkGeometry::Polygon {
                    center,
                    radius,
                    sides,
                } => GeometryShape::Contour {
                    points: points(polygon_points(
                        point_to_pixels(center, canvas),
                        radius * unit,
                        sides,
                        0.0,
                    )),
                },
                MarkGeometry::Crescent { center, size } => GeometryShape::Contour {
                    points: points(crescent_contour_points(
                        point_to_pixels(center, canvas),
                        size_to_pixels(size, canvas),
                        24,
                    )),
                },
                MarkGeometry::Cloudform { center, size } => {
                    let controls = generate_cloudform_contour(CloudformRequest {
                        center: point_to_pixels(center, canvas),
                        size: size_to_pixels(size, canvas),
                        performance_seed: Some(context.seed_for(instruction)),
                        instruction_index: if performed.effects.shared_hand {
                            0
                        } else {
                            performed.instruction_index as u64
                        },
                        mark_index: if performed.effects.shared_hand {
                            0
                        } else {
                            instance_index
                        },
                        variation: instruction.variation.as_ref(),
                        weight: instruction.weight,
                        point_count: 49,
                    });
                    GeometryShape::Contour {
                        points: points(sample_closed_catmull_rom(&controls, 3)),
                    }
                }
                MarkGeometry::Line { from, to } | MarkGeometry::FreeLine { from, to }
                    if instruction.path.is_some() =>
                {
                    // The path is drawn in place of the straight ends.
                    transform = AffineTransform::identity();
                    GeometryShape::Path {
                        points: points(crate::band::simplify(
                            &crate::marks::stated_centerline(
                                instruction,
                                from,
                                to,
                                context,
                                &obstacles,
                            ),
                            unit * 0.0003,
                        )),
                    }
                }
                MarkGeometry::FreeLine { from, to } => {
                    transform = AffineTransform::identity();
                    GeometryShape::Path {
                        points: points(
                            free_line_centerline(instruction, from, to, context, &obstacles).0,
                        ),
                    }
                }
                MarkGeometry::Line { from, to } => {
                    let line = if let Some(path) = &performed.line_centerline {
                        transform = AffineTransform::identity();
                        path.iter()
                            .map(|p| Point::new(p.x * unit, p.y * unit))
                            .collect()
                    } else if let Some(variation) = instruction
                        .variation
                        .as_ref()
                        .filter(|v| crate::determinism::needs_path_variation(v))
                    {
                        open_line_with_variation(
                            point_to_pixels(from, canvas),
                            point_to_pixels(to, canvas),
                            variation,
                            context.seed_for(instruction),
                            crate::mark_paths::amplitude(instruction, canvas),
                            canvas,
                        )
                    } else {
                        vec![point_to_pixels(from, canvas), point_to_pixels(to, canvas)]
                    };
                    GeometryShape::Path {
                        points: points(line),
                    }
                }
                MarkGeometry::Arc(arc) => {
                    transform = AffineTransform::identity();
                    GeometryShape::Path {
                        points: points(crate::marks::export_arc_centerline(
                            instruction,
                            arc,
                            context,
                        )),
                    }
                }
            };
            let mut clips = Vec::new();
            let mut scope = performed.fill_scope_index;
            while let Some(index) = scope {
                let fill = &plan.fill_scopes[index];
                clips.push(
                    fill.prepared_region
                        .contour()
                        .iter()
                        .map(|p| xy(*p, unit))
                        .collect(),
                );
                scope = fill.parent_scope_index;
                if clips.len() > 32 {
                    return Err("clip_depth_exceeded".into());
                }
            }
            point_count += match &shape {
                GeometryShape::Round { .. } => 1,
                GeometryShape::Contour { points } | GeometryShape::Path { points } => points.len(),
            };
            point_count += clips.iter().map(Vec::len).sum::<usize>();
            if point_count > MAXIMUM_POINTS {
                return Err("geometry_budget_exceeded".into());
            }
            let is_object = objects
                .templates
                .contains_key(&performed.original_instruction_index);
            if matches!(painting, Painting::DrawnLines) && !is_object {
                crate::face_lines::remember(geometry, instruction, context);
            }
            if matches!(painting, Painting::DrawnLines)
                && !instruction.is_outline_face()
                && !is_object
                && matches!(geometry, MarkGeometry::Line { .. })
            {
                // Only the line is read: the plainest paint will do.
                let context = MarkContext {
                    profile: SvgProfile::Compat,
                    ..context
                };
                let connected = performed.line_centerline.as_deref();
                let line = drawn_line::recorded(|| {
                    render_instruction_with_line_centerline(
                        instruction,
                        geometry,
                        context,
                        connected,
                        &obstacles,
                    );
                });
                if line.len() > 1 && point_count + line.len() <= MAXIMUM_POINTS {
                    point_count += line.len();
                    // The painter turns a line that stands alone after the hand
                    // has drawn it; the others are drawn where they stand.
                    if !context.geometry_transform.is_identity() {
                        transform = AffineTransform::identity();
                    }
                    shape = GeometryShape::Path {
                        points: points(line),
                    };
                }
            }
            let mut dash_spans = Vec::new();
            let appearance = if with_appearance && is_object {
                boxed_obstacles.get_or_insert_with(|| obstacles.clone());
                let shown = displayed(context, oil_fill_pass_limit);
                let (_, object_box) = mark_bounds(instruction, geometry, shown, transform, None)?;
                let object_box = object_box.map(|v| v / unit);
                // The paint past the paper goes around the same marks before it.
                let mut after = None;
                let mut recovered = false;
                let before_body = crate::mix::checkpoint();
                let painted = paint_bytes.paint(canvas, reach, |canvas| {
                    if after.is_some() {
                        crate::mix::replay(Some(before_body));
                    }
                    let mut around = obstacles.clone();
                    let painted = objects.paint(
                        instruction,
                        MarkContext { canvas, ..shown },
                        &clips,
                        performed.original_instruction_index,
                        object_box,
                        &mut around,
                        &mut recovered,
                    );
                    // Also when it is not shown: 2D has it there.
                    after.get_or_insert(around);
                    painted
                });
                obstacles = after.unwrap_or_default();
                crate::mix::replay(None);
                // The drawing alone gives way, never the rest of the scene.
                let what = match (&painted, recovered) {
                    (Err(_), _) => Some("object_drawing_omitted"),
                    (Ok(_), true) => Some("object_drawing_recovered"),
                    (Ok(_), false) => None,
                };
                if let Some(what) = what {
                    scene
                        .diagnostics
                        .push(format!("{what}:{}", performed.original_instruction_index));
                }
                Some(painted.unwrap_or_else(|_| GeometryAppearance::without_drawing(object_box)))
            } else if with_appearance {
                crate::mix::mark(geometry, instruction, context);
                let edge_mask = edges.mask(
                    performed.original_instruction_index,
                    instruction,
                    geometry,
                    displayed(context, oil_fill_pass_limit),
                );
                let mut appearance = paint_bytes.paint(canvas, reach, |canvas| {
                    let (appearance, spans) = crate::broken_line::spans::recorded(|| {
                        mark_appearance(
                            instruction,
                            geometry,
                            MarkContext {
                                canvas,
                                ..displayed(context, oil_fill_pass_limit)
                            },
                            transform,
                            &clips,
                            Some(&shape),
                            MarkPaint::Instruction {
                                edge_mask: edge_mask.as_ref(),
                                line_centerline: performed.line_centerline.as_deref(),
                                obstacles: &obstacles,
                                spread: !pair_spread_marks.contains(&performed_index),
                            },
                        )
                    });
                    // The paint past the paper has its dashes at the same places.
                    if dash_spans.is_empty() {
                        dash_spans = spans;
                    }
                    appearance
                })?;
                if !instruction.is_outline_face()
                    && let MarkGeometry::FreeLine { from, to } = geometry
                    && let Some(boxed) = &boxed_obstacles
                {
                    let (path, _) = free_line_centerline(instruction, from, to, context, boxed);
                    let shape = GeometryShape::Path {
                        points: points(path),
                    };
                    let context = displayed(context, oil_fill_pass_limit);
                    let (_, bounds) =
                        mark_bounds(instruction, geometry, context, transform, Some(&shape))?;
                    let bounds = bounds.map(|v| v / unit);
                    appearance.boxed_bounds = (bounds != appearance.bounds).then_some(bounds);
                }
                Some(appearance)
            } else {
                None
            };
            // The mark's own line goes around the marks before it only. A painted
            // object has left its drawing's marks there, as in 2D, not its box.
            if let Some(obstacle) =
                free_line_obstacle(instruction, geometry, context, performed.transform)
            {
                if !(with_appearance && is_object) {
                    obstacles.push(obstacle);
                }
                if let Some(boxed) = &mut boxed_obstacles {
                    boxed.push(obstacle);
                }
            }
            // These name what a 3D view without the painted mark loses; the
            // marks-only reader asked for no painting.
            if with_appearance && instruction.variation.is_some() && appearance.is_none() {
                scene.diagnostics.push("variation_approximated".into());
            }
            if with_appearance
                && appearance.is_none()
                && (instruction.surface.is_some()
                    || instruction.ink_spread.is_some()
                    || !instruction.weight.is_geometric_pen())
            {
                scene.diagnostics.push("tool_material_approximated".into());
            }
            scene.marks.push(GeometryMark {
                source_index: performed.original_instruction_index,
                performed_index,
                instance_index,
                primitive: instruction.primitive,
                shape,
                transform: matrix(transform),
                color: style.color,
                width: style.width / unit,
                stroke_width: instruction.stroke_width.filter(|[a, b]| a != b),
                filled: style.fill || instruction.is_outline_face(),
                opacity: if style.fill {
                    style.fill_opacity.unwrap_or(style.stroke_opacity)
                } else {
                    style.stroke_opacity
                },
                dash: if instruction.style == LineStyle::Solid {
                    vec![]
                } else if crate::broken_line::cuts(instruction) {
                    if appearance.is_some() {
                        vec![]
                    } else {
                        crate::broken_line::lengths(instruction.style, style.width / unit * 1000.0)
                            .into_iter()
                            .map(|length| length / 1000.0)
                            .collect()
                    }
                } else {
                    style_dash(instruction.style, instruction.weight, 0.001)
                        .unwrap_or_default()
                        .split(',')
                        .filter_map(|s| s.parse::<f64>().ok())
                        .collect()
                },
                dash_spans,
                weight: instruction.weight,
                clips,
                pair_fill: None,
                appearance,
            });
        }
    }
    // The two strokes keep their identities; the closed interior belongs to
    // their leader and records the follower as a second source.
    for (leader, performed) in plan.performed.iter().enumerate() {
        let Some(follower) = performed.closed_arc_pair_follower else {
            continue;
        };
        let Some(first_index) = scene.marks.iter().position(|m| m.performed_index == leader) else {
            continue;
        };
        let Some(second) = scene.marks.iter().find(|m| m.performed_index == follower) else {
            continue;
        };
        let instruction = &plan.score.instructions[follower];
        if !crate::accepted_fills::solid_fill(instruction) {
            continue;
        }
        let (
            GeometryShape::Path { points: first },
            GeometryShape::Path {
                points: second_points,
            },
        ) = (&scene.marks[first_index].shape, &second.shape)
        else {
            return Err("unsupported_closed_arc_pair".into());
        };
        if first.len() < 2 || second_points.len() < 2 {
            return Err("invalid_closed_arc_pair".into());
        }
        let distance = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).dhypot(a[1] - b[1]);
        let same = distance(first[0], second_points[0])
            + distance(*first.last().unwrap(), *second_points.last().unwrap());
        let opposite = distance(first[0], *second_points.last().unwrap())
            + distance(*first.last().unwrap(), second_points[0]);
        let mut boundary = second_points.clone();
        if same <= opposite {
            boundary.reverse();
        }
        let mut contour = first.clone();
        contour.extend(boundary.into_iter().skip(1));
        let mut pair_appearance = None;
        if with_appearance
            && let (
                Some((first_instruction, first_context)),
                Some((second_instruction, second_context)),
            ) = (
                arc_appearances.get(&(leader, scene.marks[first_index].instance_index)),
                arc_appearances.get(&(follower, second.instance_index)),
            )
        {
            let [a, b, c, d, e, f] = second.transform;
            let transform = AffineTransform { a, b, c, d, e, f };
            let geometry = MarkGeometry::of(second_instruction).map_err(|e| e.to_string())?;
            let paint = |canvas| {
                crate::mix::replay(pair_positions.get(&leader).copied());
                let display = |context| MarkContext {
                    canvas,
                    ..displayed(context, oil_fill_pass_limit)
                };
                crate::marks::render_closed_arc_pair_fill(
                    first_instruction,
                    display(*first_context),
                    second_instruction,
                    display(*second_context),
                )
                .map(|fill| fill.map(|fill| (fill, display(*second_context))))
                .map_err(|e| e.to_string())
            };
            if paint(canvas)?.is_some() {
                pair_appearance = Some(paint_bytes.paint(canvas, reach, |canvas| {
                    let (fill, context) = paint(canvas)?.ok_or("unsupported_closed_arc_pair")?;
                    mark_appearance(
                        second_instruction,
                        geometry,
                        context,
                        transform,
                        &scene.marks[first_index].clips,
                        None,
                        MarkPaint::PairFill {
                            fill,
                            leader: first_instruction.weight,
                        },
                    )
                })?);
            }
        }
        let fill = GeometryPairFill {
            points: contour,
            source_index: second.source_index,
            color: second.color.clone(),
            opacity: second.opacity,
            performed_index: second.performed_index,
            instance_index: second.instance_index,
            appearance: pair_appearance,
        };
        scene.marks[first_index].pair_fill = Some(fill);
    }
    if scene.marks.is_empty() && !scene.ground && scene.presence_svg.is_none() {
        return Err("no_drawable_content".into());
    }
    for index in paint_bytes.keep_within_limit(&mut scene.marks) {
        scene
            .diagnostics
            .push(format!("object_drawing_omitted:{index}"));
    }
    if paint_bytes.omitted {
        scene.diagnostics.push("beyond_paper_omitted".into());
    }
    if let Some(frame) = frame {
        place_fitted_marks_on_paper(&mut scene.marks, frame, paper_unit);
    }
    scene.diagnostics.sort();
    scene.diagnostics.dedup();
    Ok(scene)
}

fn place_fitted_marks_on_paper(marks: &mut [GeometryMark], frame: CanvasSize, paper_unit: f64) {
    let scale = frame.unit() / paper_unit;
    let offset = [frame.bleed.x / paper_unit, frame.bleed.y / paper_unit];
    let local = |[x, y]: [f64; 2]| [x * scale, y * scale];
    let on_paper = |[x, y]: [f64; 2]| [x * scale + offset[0], y * scale + offset[1]];
    let place_appearance = |appearance: &mut GeometryAppearance| {
        let [x, y, width, height] = appearance.bounds;
        let [x, y] = on_paper([x, y]);
        appearance.bounds = [x, y, width * scale, height * scale];
        appearance.center = on_paper(appearance.center);
        for bounds in [&mut appearance.object_box, &mut appearance.boxed_bounds]
            .into_iter()
            .flatten()
        {
            let [x, y, width, height] = *bounds;
            let [x, y] = on_paper([x, y]);
            *bounds = [x, y, width * scale, height * scale];
        }
    };
    for mark in marks {
        match &mut mark.shape {
            GeometryShape::Round { center, radii } => {
                *center = local(*center);
                *radii = local(*radii);
            }
            GeometryShape::Contour { points } | GeometryShape::Path { points } => {
                for point in points {
                    *point = local(*point);
                }
            }
        }
        let [.., x, y] = mark.transform;
        [mark.transform[4], mark.transform[5]] = on_paper([x, y]);
        mark.width *= scale;
        if let Some(widths) = &mut mark.stroke_width {
            *widths = widths.map(|width| width * scale);
        }
        for dash in &mut mark.dash {
            *dash *= scale;
        }
        for point in mark.clips.iter_mut().flatten() {
            *point = on_paper(*point);
        }
        if let Some(appearance) = &mut mark.appearance {
            place_appearance(appearance);
        }
        if let Some(fill) = &mut mark.pair_fill {
            for point in &mut fill.points {
                *point = on_paper(*point);
            }
            if let Some(appearance) = &mut fill.appearance {
                place_appearance(appearance);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    const OWN_PAINT: MarkPaint<'static> = MarkPaint::Instruction {
        edge_mask: None,
        line_centerline: None,
        obstacles: &[],
        spread: true,
    };

    // Failure: outlined rounds receive extra latitude/longitude bands in 3D.
    #[test]
    fn outlined_rounds_export_the_single_painted_outline() {
        let score: Score = serde_json::from_str(r#"{
            "version":"0.1.0","canvas":"square","background":"white","instructions":[
                {"primitive":"circle","center":[0.3,0.5],"radius":0.12,"filled":false,"weight":"rotring"},
                {"primitive":"ellipse","center":[0.7,0.5],"size":[0.2,0.1],"filled":false,"weight":"rotring"},
                {"primitive":"point","center":[0.5,0.8],"radius":0.002,"filled":true,"weight":"rotring"}
            ]}"#).unwrap();
        let request = RenderRequest {
            score,
            options: RenderOptions {
                resolved_color_map: BTreeMap::new(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Editable,
                render_seed: Some(163717),
                composition_seed: None,
                wild: false,
                error_policy: ScoreErrorPolicy::Stop,
            },
        };
        let budget = inku_score::ResourceBudget {
            maximum: inku_score::ResourceDemand {
                logical_objects: 16,
                primitive_marks: 16,
                object_templates: 16,
                maximum_per_template_primitive_marks: 16,
                maximum_resolved_count: 16,
                template_nodes: 16,
                anchor_instances: 16,
                transform_instances: 16,
                placement_instances: 16,
                fill_instances: 16,
            },
        };
        let hard = HardResourcePolicy {
            identity: "round-appearance-test".into(),
            budget,
        };
        let scene =
            export_geometry(&request, &hard, OperationalResourceBudget(budget), 16).unwrap();
        assert_eq!(scene.marks.len(), 3);
        assert!(!scene.marks[0].filled && !scene.marks[1].filled);
        assert_eq!(
            scene.marks[0]
                .appearance
                .as_ref()
                .unwrap()
                .svg
                .matches("<circle")
                .count(),
            1
        );
        assert_eq!(
            scene.marks[1]
                .appearance
                .as_ref()
                .unwrap()
                .svg
                .matches("<ellipse")
                .count(),
            1
        );
        assert!(scene.marks[2].appearance.is_some());
    }

    // Failure: square filters and line brushwork never reach the 3D texture.
    #[test]
    fn isolated_square_and_line_keep_the_display_filters() {
        let colors = BTreeMap::from([("red".into(), "#bf3221".into())]);
        let assignment = BTreeMap::new();
        let context = MarkContext {
            canvas: CanvasSize::new(1000.0, 1000.0),
            clip_canvas: None,
            color_map: &colors,
            work_assignment: &assignment,
            render_seed: Some(163717),
            instruction_seed_override: None,
            instruction_index: 4,
            mark_index: 0,
            wild: false,
            use_filters: true,
            profile: SvgProfile::Display,
            support: DEFAULT_SUPPORT,
            geometry_transform: AffineTransform::identity(),
            oil_fill_pass_limit: 16,
            effects: Default::default(),
        };
        let square: Instruction = serde_json::from_str(
            r#"{"primitive":"square","position":[0.3,0.3],"size":[0.2,0.2],"color":"red","filled":true,"weight":"chalk"}"#,
        ).unwrap();
        let painted = mark_appearance(
            &square,
            MarkGeometry::of(&square).unwrap(),
            context,
            AffineTransform::identity(),
            &[],
            None,
            OWN_PAINT,
        )
        .unwrap();
        assert!(painted.svg.contains("feTurbulence"));
        assert!(painted.svg.contains("filter="));
        assert!(painted.svg.contains("#bf3221"));
        assert!(!painted.svg.contains("layer_00_background"));
        let line: Instruction = serde_json::from_str(
            r#"{"primitive":"line","from":[0.1,0.5],"to":[0.9,0.5],"color":"red","weight":"brush_thin"}"#,
        ).unwrap();
        let shape = GeometryShape::Path {
            points: vec![[0.1, 0.5], [0.9, 0.5]],
        };
        let painted = mark_appearance(
            &line,
            MarkGeometry::of(&line).unwrap(),
            context,
            AffineTransform::identity(),
            &[],
            Some(&shape),
            OWN_PAINT,
        )
        .unwrap();
        assert!(painted.svg.contains("#bf3221"));
        assert!(painted.bounds[2] > 0.8 && painted.bounds[3] > 0.0);
    }

    // Failure: a small mark's 3D texture filters noise across the whole canvas.
    #[test]
    fn touch_filter_region_is_the_mark_bounds_within_the_canvas_region() {
        let colors = BTreeMap::from([("red".into(), "#bf3221".into())]);
        let assignment = BTreeMap::new();
        let context = MarkContext {
            canvas: CanvasSize::new(1000.0, 1000.0),
            clip_canvas: None,
            color_map: &colors,
            work_assignment: &assignment,
            render_seed: Some(163717),
            instruction_seed_override: None,
            instruction_index: 4,
            mark_index: 0,
            wild: false,
            use_filters: true,
            profile: SvgProfile::Display,
            support: DEFAULT_SUPPORT,
            geometry_transform: AffineTransform::identity(),
            oil_fill_pass_limit: 16,
            effects: Default::default(),
        };
        let region = |svg: &str| -> [f64; 4] {
            let start = svg.find("<filter id=\"performance_touch_").unwrap();
            let tag = &svg[start..start + svg[start..].find('>').unwrap()];
            ["x", "y", "width", "height"].map(|name| {
                let key = format!(" {name}=\"");
                let from = tag.find(&key).unwrap() + key.len();
                tag[from..from + tag[from..].find('"').unwrap()]
                    .parse()
                    .unwrap()
            })
        };
        for (json, clipped) in [
            (
                r#"{"primitive":"square","position":[0.3,0.3],"size":[0.2,0.2],"color":"red","filled":true,"weight":"chalk"}"#,
                false,
            ),
            (
                r#"{"primitive":"square","position":[0.95,0.95],"size":[0.2,0.2],"color":"red","filled":true,"weight":"chalk"}"#,
                true,
            ),
        ] {
            let square: Instruction = serde_json::from_str(json).unwrap();
            let painted = mark_appearance(
                &square,
                MarkGeometry::of(&square).unwrap(),
                context,
                AffineTransform::identity(),
                &[],
                None,
                OWN_PAINT,
            )
            .unwrap();
            let b = painted.bounds.map(|v| v * 1000.0);
            let left = b[0].max(-20.0);
            let top = b[1].max(-20.0);
            let right = (b[0] + b[2]).min(1020.0);
            let bottom = (b[1] + b[3]).min(1020.0);
            assert_eq!(clipped, right < b[0] + b[2] || bottom < b[1] + b[3]);
            let actual = region(&painted.svg);
            for (actual, expected) in actual.iter().zip([left, top, right - left, bottom - top]) {
                assert!((actual - expected).abs() < 1e-3, "{actual} != {expected}");
            }
        }
    }

    // Failure: the saved work's dense oil circle becomes an ideal, uniform ball.
    #[test]
    fn round_appearance_keeps_isolated_dense_oil_passes() {
        let instruction: Instruction = serde_json::from_str(
            r#"{"primitive":"circle","center":[0.5,0.5],"radius":0.12,"color":"red","filled":true,"style":"solid","weight":"oil_paint","surface_intensity":"dense"}"#,
        ).unwrap();
        let colors = BTreeMap::from([("red".into(), "#bf3221".into())]);
        let assignment = BTreeMap::new();
        let context = MarkContext {
            canvas: CanvasSize::new(1000.0, 1000.0),
            clip_canvas: None,
            color_map: &colors,
            work_assignment: &assignment,
            render_seed: Some(163717),
            instruction_seed_override: None,
            instruction_index: 4,
            mark_index: 0,
            wild: false,
            use_filters: true,
            profile: SvgProfile::Display,
            support: DEFAULT_SUPPORT,
            geometry_transform: AffineTransform::identity(),
            oil_fill_pass_limit: crate::fills::oil_fill_pass_limit(std::slice::from_ref(
                &instruction,
            )),
            effects: Default::default(),
        };
        let geometry = MarkGeometry::of(&instruction).unwrap();
        let first = mark_appearance(
            &instruction,
            geometry,
            context,
            AffineTransform::identity(),
            &[],
            None,
            OWN_PAINT,
        )
        .unwrap();
        let second = mark_appearance(
            &instruction,
            geometry,
            context,
            AffineTransform::identity(),
            &[],
            None,
            OWN_PAINT,
        )
        .unwrap();
        assert_eq!(first.svg, second.svg);
        assert_eq!(first.center, [0.5, 0.5]);
        assert!(first.bounds[0] < 0.38 && first.bounds[0] + first.bounds[2] > 0.62);
        assert!(first.svg.matches("oil-paint-body-v1").count() > 10);
        assert!(first.svg.contains("#bf3221"));
        assert!(!first.svg.contains("<circle"));
        assert!(!first.svg.contains("href="));
        assert!(!first.svg.contains("<image"));
        assert!(!first.svg.contains("layer_00_background"));
        assert!(first.svg.len() < 2 * 1024 * 1024);
    }

    fn scene_request(
        instructions: serde_json::Value,
        version: &str,
    ) -> (RenderRequest, HardResourcePolicy, OperationalResourceBudget) {
        let score: Score = serde_json::from_value(serde_json::json!({
            "version": version,
            "canvas": "square",
            "background": "white",
            "instructions": instructions,
        }))
        .unwrap();
        let request = RenderRequest {
            score,
            options: RenderOptions {
                resolved_color_map: BTreeMap::new(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Editable,
                render_seed: Some(163717),
                composition_seed: None,
                wild: false,
                error_policy: ScoreErrorPolicy::Stop,
            },
        };
        let budget = inku_score::ResourceBudget {
            maximum: inku_score::ResourceDemand {
                logical_objects: 64,
                primitive_marks: 64,
                object_templates: 64,
                maximum_per_template_primitive_marks: 64,
                maximum_resolved_count: 64,
                template_nodes: 64,
                anchor_instances: 64,
                transform_instances: 64,
                placement_instances: 64,
                fill_instances: 64,
            },
        };
        let hard = HardResourcePolicy {
            identity: "process-geometry-test".into(),
            budget,
        };
        (request, hard, OperationalResourceBudget(budget))
    }

    fn process_scene(instructions: serde_json::Value, version: &str) -> GeometryScene {
        let (request, hard, budget) = scene_request(instructions, version);
        export_geometry(&request, &hard, budget, 16).unwrap()
    }

    // Failure: the 3D geometry scrapes, reserves or restates a mark it can only
    // draw on flat paper, or says nothing of the word it set aside.
    #[test]
    fn processes_are_approximated_with_one_note_each() {
        let other = serde_json::json!({
            "primitive": "square", "position": [0.35, 0.35], "size": [0.3, 0.3],
            "color": "red", "filled": true, "weight": "chalk",
        });
        for (process, primitive) in [
            (
                "scraped",
                serde_json::json!({"primitive": "square", "position": [0.2, 0.2], "size": [0.4, 0.4], "color": "blue", "filled": true, "weight": "gouache"}),
            ),
            (
                "reserved",
                serde_json::json!({"primitive": "ellipse", "center": [0.5, 0.5], "size": [0.3, 0.2], "filled": true}),
            ),
            (
                "restated",
                serde_json::json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.2, "color": "blue", "filled": true, "weight": "watercolor"}),
            ),
        ] {
            let mut named = primitive.clone();
            named["process"] = process.into();
            let with = process_scene(serde_json::json!([named, other]), "0.25.0");
            let without = process_scene(serde_json::json!([primitive, other]), "0.24.0");
            assert_eq!(with.diagnostics, ["process_approximated:0"], "{process}");
            assert!(without.diagnostics.is_empty(), "{process}");
            let marks = |scene: &GeometryScene, source: usize| {
                scene
                    .marks
                    .iter()
                    .filter(|mark| mark.source_index == source)
                    .map(|mark| serde_json::to_value(mark).unwrap())
                    .collect::<Vec<_>>()
            };
            // The other instruction is built as it is without the word.
            assert_eq!(marks(&with, 1), marks(&without, 1), "{process}");
            match process {
                // A reserve is not built.
                "reserved" => assert!(marks(&with, 0).is_empty()),
                // A scraped mark keeps its whole paint, and a restated mark
                // is one mark at its own opacity: the mark, its painted
                // appearance included, is the one built without the word.
                _ => {
                    assert_eq!(marks(&with, 0).len(), 1, "{process}");
                    assert_eq!(marks(&with, 0), marks(&without, 0), "{process}");
                }
            }
        }
    }

    fn appearance_svg(scene: &GeometryScene, mark: usize) -> &str {
        &scene.marks[mark].appearance.as_ref().unwrap().svg
    }

    /// The ids a document points at and does not define.
    fn dangling(svg: &str) -> Vec<&str> {
        ["url(#", "href=\"#"]
            .iter()
            .flat_map(|reference| svg.split(reference).skip(1))
            .map(|rest| rest.split([')', '"']).next().unwrap())
            .filter(|id| !svg.contains(&format!("id=\"{id}\"")))
            .collect()
    }

    /// The whole element whose opening tag starts at `start`.
    fn element_at(svg: &str, start: usize) -> &str {
        let mut depth = 0;
        for (at, _) in svg[start..].match_indices('<') {
            let end = start + at + svg[start + at..].find('>').unwrap() + 1;
            let tag = &svg[start + at..end];
            if tag.starts_with("</") {
                depth -= 1;
            } else if !tag.ends_with("/>") {
                depth += 1;
            }
            if depth == 0 {
                return &svg[start..end];
            }
        }
        panic!("an element without an end");
    }

    /// The definition `id` names. The touch's region is left out: an isolated
    /// mark narrows it to its own bounds.
    fn definition(svg: &str, id: &str) -> String {
        let named = svg
            .find(&format!(" id=\"{id}\""))
            .unwrap_or_else(|| panic!("no definition {id}"));
        let element = element_at(svg, svg[..named].rfind('<').unwrap());
        if !id.starts_with("performance_touch_") {
            return element.into();
        }
        let (tag, rest) = element.split_once('>').unwrap();
        let tag = tag
            .split(' ')
            .filter(|part| {
                !["x=", "y=", "width=", "height="]
                    .iter()
                    .any(|name| part.starts_with(name))
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!("{tag}>{rest}")
    }

    /// Whether the element at `at` lies inside one that the hand's touch moves.
    fn is_touched_at(svg: &str, at: usize) -> bool {
        let mut open = Vec::new();
        for tag in svg[..at].split('<').skip(1) {
            if tag.starts_with('/') {
                open.pop();
            } else if tag.contains('>') && !tag.starts_with('?') && !tag.contains("/>") {
                open.push(tag);
            }
        }
        open.iter()
            .any(|tag| tag.contains("filter=\"url(#performance_touch_"))
    }

    /// Every painted mark and pair interior is an element of the 2D picture,
    /// touched or not as there, and all it points at is defined as there.
    fn assert_paint_is_in_the_flat_picture(
        name: &str,
        (request, hard, budget): (RenderRequest, HardResourcePolicy, OperationalResourceBudget),
    ) -> GeometryScene {
        let scene = export_geometry(&request, &hard, budget, 16).unwrap();
        let mut request = request;
        request.options.svg_profile = SvgProfile::Display;
        let flat = crate::render::render_with_resources(
            request,
            &hard,
            budget,
            crate::render::CompatFillClipPolicy {
                tolerance_pixels: 0.1,
                limits: crate::compat_clip::ClipLimits {
                    max_nodes: 1000,
                    max_path_elements: 10_000,
                    max_flattened_points: 10_000,
                    max_work: 100_000,
                    max_output_vertices: 10_000,
                },
            },
        )
        .unwrap()
        .svg;
        for (index, mark) in scene.marks.iter().enumerate() {
            let pair = mark.pair_fill.as_ref().and_then(|f| f.appearance.as_ref());
            for (part, appearance) in [("mark", mark.appearance.as_ref()), ("interior", pair)] {
                let Some(svg) = appearance.map(|a| a.svg.as_str()) else {
                    continue;
                };
                let label = format!("{name}: {part} {index}");
                let body = svg.rfind("clip-path=\"url(#appearance-canvas)\"").unwrap();
                let mut at = body + svg[body..].find('<').unwrap();
                let mut references = Vec::new();
                if svg[at..].starts_with("<g filter=\"url(#performance_touch_") {
                    let id = svg[at..].split(['#', ')']).nth(1).unwrap();
                    references.push(id.to_owned());
                    at += 1 + svg[at + 1..].find('<').unwrap();
                }
                let element = element_at(svg, at);
                let place = flat
                    .find(element)
                    .unwrap_or_else(|| panic!("{label} is not in 2D: {element}"));
                assert_eq!(
                    !references.is_empty(),
                    is_touched_at(&flat, place),
                    "{label}"
                );
                let pointed = |svg: &str| {
                    ["url(#", "href=\"#"]
                        .iter()
                        .flat_map(|reference| svg.split(reference).skip(1))
                        .map(|rest| rest.split([')', '"']).next().unwrap().to_owned())
                        .collect::<Vec<_>>()
                };
                references.extend(pointed(element));
                let mut seen = std::collections::BTreeSet::new();
                while let Some(id) = references.pop() {
                    if seen.insert(id.clone()) {
                        let own = definition(svg, &id);
                        assert_eq!(own, definition(&flat, &id), "{label}: {id}");
                        references.extend(pointed(&own));
                    }
                }
            }
        }
        scene
    }

    /// Two arcs that close a lens over `center`, each with its own tool.
    fn closed_pair(center: [f64; 2], tools: [&str; 2], spread: bool) -> [serde_json::Value; 2] {
        let arc = |side: f64, weight: &str| {
            let mut arc = serde_json::json!({
                "primitive": "arc", "center": [center[0], center[1] + 0.03 * side],
                "radius": 0.0833, "angle_start": 143.13 * side, "angle_end": 36.87 * side,
                "color": "green", "weight": weight,
            });
            if spread {
                arc["ink_spread"] = "bleed".into();
            }
            arc
        };
        let mut follower = arc(1.0, tools[1]);
        follower["filled"] = true.into();
        follower["relation"] = serde_json::json!({
            "type": "touching", "target_instruction_index": 0,
            "position_authority": "named_movable",
            "touching_constraints": {"dimensions_fixed": true, "direction_fixed": false},
        });
        [arc(-1.0, tools[0]), follower]
    }

    // Failure: a mark's paint in 3D is not the paint 2D gives it: another
    // colour mix, course, spread or tremor, or a definition it lacks.
    #[test]
    fn isolated_edges_keep_the_earlier_face_mask() {
        let disk = |x| serde_json::json!({"primitive":"circle","center":[x,0.5],"radius":0.08,"filled":true,"weight":"gouache","color":"blue"});
        let scene = assert_paint_is_in_the_flat_picture(
            "overlap",
            scene_request(serde_json::json!([disk(0.45), disk(0.55)]), "0.27.0"),
        );
        for (index, mark) in scene.marks.iter().enumerate() {
            assert_eq!(
                mark.appearance
                    .as_ref()
                    .unwrap()
                    .svg
                    .contains("mask=\"url(#edge-"),
                index == 1
            );
        }
    }

    #[test]
    fn tiny_shapes_keep_their_painted_contour_in_3d() {
        let mut t = serde_json::json!({"primitive":"triangle","position":[0.4,0.4],"size":[0.02,0.02],"filled":true,"weight":"gouache","color":"blue","variation":{"quality":"perlin","frequency":"medium","amplitude":"fine","dimensions":["position_x","position_y"]}});
        assert_paint_is_in_the_flat_picture(
            "small",
            scene_request(serde_json::json!([t]), "0.25.0"),
        );
        t["size"] = serde_json::json!([0.2, 0.2]);
        assert_paint_is_in_the_flat_picture("small in box", object_request([0.5, 0.5], vec![t]));
    }

    #[test]
    fn fade_covers_the_part_beyond_the_paper() {
        let (request, hard, budget) = scene_request(
            serde_json::json!([{"primitive":"square","position":[0.9,0.4],"size":[0.2,0.2],"color":"red","filled":true,"weight":"computer","fade_within":"right_to_left"}]),
            "0.29.0",
        );
        let wide = export_geometry_beyond_paper(&request, &hard, budget, 16, 0.75).unwrap();
        let svg = wide.marks[0]
            .appearance
            .as_ref()
            .unwrap()
            .beyond_svg
            .as_ref()
            .unwrap();
        assert!(
            svg.contains("fade-linear-") && svg.contains("x1=\"1100\"") && dangling(svg).is_empty()
        );
    }

    #[test]
    fn fades_are_kept_in_isolated_paint_and_large_knife_fits() {
        for weight in ["computer", "painting_knife"] {
            let mark = serde_json::json!({"primitive":"square","position":[0.01,0.01],"size":[0.98,0.98],"weight":weight,"color":"red","filled":true,"fade_within":"left_to_right"});
            let scene = assert_paint_is_in_the_flat_picture(
                weight,
                scene_request(serde_json::json!([mark]), "0.29.0"),
            );
            let svg = &scene.marks[0].appearance.as_ref().unwrap().svg;
            eprintln!("{weight} appearance {} bytes", svg.len());
            assert!(svg.len() < super::MARK_SVG_BYTES);
            assert_eq!(svg.contains("fade-linear-"), weight == "computer");
        }
        let child = serde_json::json!({"primitive":"square","position":[0.1,0.1],"size":[0.8,0.8],"weight":"computer","color":"red","rotation":90.0,"filled":true,"fade_within":"left_to_right"});
        let (mut request, hard, budget) = object_request([0.5, 0.5], vec![child]);
        request.score.version = "0.29.0".into();
        request.score.object_templates[0].body.version = "0.29.0".into();
        let scene = assert_paint_is_in_the_flat_picture("turned child", (request, hard, budget));
        assert!(
            scene
                .marks
                .iter()
                .filter_map(|m| m.appearance.as_ref())
                .any(|p| p.svg.contains("fade-linear-") && p.svg.contains("matrix("))
        );
    }
    #[test]
    fn isolated_wash_mixes_with_a_curved_band() {
        let scene = assert_paint_is_in_the_flat_picture(
            "band",
            scene_request(
                serde_json::json!([
                    {"primitive":"line","from":[0.2,0.7],"to":[0.8,0.7],"path":[[0.2,0.7],[0.5,0.25],[0.8,0.7]],"weight":"pen","color":"red","stroke_width":[0.1,0.1]},
                    {"primitive":"circle","center":[0.5,0.25],"radius":0.04,"weight":"watercolor","color":"blue","filled":true}
                ]),
                "0.28.0",
            ),
        );
        assert!(
            scene.marks[1]
                .appearance
                .as_ref()
                .unwrap()
                .svg
                .contains("fill=\"#a2342a\"")
        );
    }

    #[test]
    fn only_tapered_strokes_export_endpoint_widths() {
        for primitive in ["line", "free_line"] {
            for curved in [false, true] {
                for width in [None, Some([0.03, 0.03]), Some([0.03, 0.24])] {
                    let mut mark = serde_json::json!({"primitive":primitive,"from":[0.2,0.7],
                        "to":[0.8,0.7],"weight":"pen","color":"red"});
                    if curved {
                        mark["path"] = serde_json::json!([[0.2, 0.7], [0.5, 0.25], [0.8, 0.7]]);
                    }
                    if let Some(width) = width {
                        mark["stroke_width"] = serde_json::json!(width);
                    }
                    let (request, hard, budget) =
                        scene_request(serde_json::json!([mark]), "0.28.0");
                    let scene = export_geometry(&request, &hard, budget, 16).unwrap();
                    let json = serde_json::to_value(&scene.marks[0]).unwrap();
                    if width == Some([0.03, 0.24]) {
                        assert_eq!(json["strokeWidth"], serde_json::json!([0.03, 0.24]));
                        assert!((scene.marks[0].width - 0.135).abs() < 1e-9);
                    } else {
                        assert!(json.get("strokeWidth").is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn a_rotated_painted_loop_exports_one_filled_contour_in_page_coordinates() {
        let mark = serde_json::json!({"primitive":"line","from":[0.2,0.4],"to":[0.8,0.6],
            "path":[[0.2,0.4],[0.8,0.4],[0.8,0.6],[0.2,0.6],[0.2,0.4]],"filled":true,
            "rotation":90,"weight":"gouache","color":"red","fade_within":"left_to_right"});
        let (request, hard, budget) = scene_request(serde_json::json!([mark]), "0.30.0");
        let scene = export_geometry(&request, &hard, budget, 16).unwrap();
        let m = &scene.marks[0];
        assert!(m.filled);
        let GeometryShape::Contour { points } = &m.shape else {
            panic!("painted face")
        };
        assert!(points.iter().all(|[x, _]| (0.399..=0.601).contains(x)));
        assert!(points.iter().any(|p| p[1] < 0.21));
        assert_eq!(m.transform, [1., 0., 0., 1., 0., 0.]);
        let [left, top, width, height] = m.appearance.as_ref().unwrap().bounds;
        assert!(points.iter().all(|[x,y]|(left..=left+width).contains(x)&&(top..=top+height).contains(y)));
    }

    #[test]
    fn a_path_keeps_its_bend_and_its_whole_paint() {
        for primitive in ["line", "free_line"] {
            for width in [None, Some([0.02, 0.02])] {
                let mut mark = serde_json::json!({"primitive":primitive,"from":[0.2,0.7],"to":[0.8,0.7],
                    "path":[[0.2,0.7],[0.5,0.25],[0.8,0.7]],"weight":"gouache","color":"red"});
                if let Some(width) = width {
                    mark["stroke_width"] = serde_json::json!(width);
                }
                let (request, hard, budget) = scene_request(serde_json::json!([mark]), "0.28.0");
                let scene = export_geometry(&request, &hard, budget, 16).unwrap();
                let GeometryShape::Path { points } = &scene.marks[0].shape else {
                    panic!("a path")
                };
                let top = points.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
                assert!(top < 0.26, "{primitive} {width:?}: {top}");
                let [_, y, _, h] = scene.marks[0].appearance.as_ref().unwrap().bounds;
                assert!(y < top && y + h > 0.7, "{primitive} {width:?}");
            }
        }
    }

    #[test]
    fn isolated_wash_follows_the_underpainting() {
        let lower = serde_json::json!({"primitive":"circle","center":[0.5,0.5],"radius":0.2,"weight":"gouache","color":"red","filled":true,
             "variation":{"amplitude":"fine","frequency":"medium","quality":"perlin","dimensions":["position_x","position_y"]}});
        let top = serde_json::json!({"primitive":"ellipse","center":[0.5,0.5],"size":[0.4,0.4],"weight":"watercolor","color":"blue","filled":true});
        assert_paint_is_in_the_flat_picture(
            "wash",
            scene_request(serde_json::json!([lower, top]), "0.25.0"),
        );
    }

    #[test]
    fn isolated_mix_uses_only_paint_below_the_wash() {
        let scene = assert_paint_is_in_the_flat_picture(
            "underpainting",
            scene_request(
                serde_json::json!([
                    {"primitive":"circle","center":[0.45,0.5],"radius":0.14,"filled":true,"weight":"pen","color":"red"},
                    {"primitive":"circle","center":[0.5,0.5],"radius":0.14,"filled":true,"weight":"watercolor","color":"blue"},
                    {"primitive":"circle","center":[0.5,0.5],"radius":0.14,"filled":true,"weight":"pen","color":"green"}
                ]),
                "0.25.0",
            ),
        );
        assert_eq!(
            appearance_svg(&scene, 1)
                .matches("fill=\"#a2342a\"")
                .count(),
            3
        );
    }

    #[test]
    fn isolated_paint_is_the_paint_of_the_flat_picture() {
        let square = |weight: &str| {
            serde_json::json!({
                "primitive": "square", "position": [0.1, 0.1], "size": [0.2, 0.2],
                "color": "red", "filled": true, "weight": weight,
            })
        };
        let free_line = |weight: &str| {
            serde_json::json!({
                "primitive": "free_line", "from": [0.05, 0.2], "to": [0.9, 0.25],
                "color": "blue", "weight": weight,
            })
        };
        let wash = serde_json::json!({
            "primitive": "circle", "center": [0.7, 0.7], "radius": 0.15,
            "color": "blue", "filled": true, "weight": "watercolor", "ink_spread": "bleed",
        });
        let pair = |tools, spread| {
            let [leader, follower] = closed_pair([0.5, 0.5], tools, spread);
            serde_json::json!([leader, follower, square("chalk")])
        };
        for (name, instructions) in [
            (
                "technical pen",
                serde_json::json!([square("technical_pen"), free_line("technical_pen")]),
            ),
            (
                "technical pen among others",
                serde_json::json!([square("chalk"), free_line("technical_pen"), wash]),
            ),
            (
                "gouache",
                serde_json::json!([square("gouache"), square("brush_thick")]),
            ),
            ("watercolour", serde_json::json!([square("chalk"), wash])),
            (
                "free line",
                serde_json::json!([square("pen"), free_line("brush_thin"), wash]),
            ),
            ("pair", pair(["brush_thick"; 2], false)),
            ("spread pair", pair(["brush_thick"; 2], true)),
            ("spread oil pair", pair(["oil_paint"; 2], true)),
            ("watercolour pair", pair(["watercolor"; 2], false)),
            ("spread watercolour pair", pair(["watercolor"; 2], true)),
            ("oil pastel pair", pair(["oil_pastel"; 2], false)),
            ("painting knife pair", pair(["painting_knife"; 2], false)),
            ("etching pair", pair(["etching"; 2], false)),
            ("technical pen pair", pair(["technical_pen"; 2], true)),
            ("technical pen first", pair(["technical_pen", "pen"], true)),
            ("technical pen second", pair(["pen", "technical_pen"], true)),
        ] {
            let scene =
                assert_paint_is_in_the_flat_picture(name, scene_request(instructions, "0.24.0"));
            assert_eq!(
                name.contains("pair") || name.contains("first") || name.contains("second"),
                scene.marks[0]
                    .pair_fill
                    .as_ref()
                    .is_some_and(|f| f.appearance.is_some()),
                "{name}"
            );
        }
    }

    fn placed(
        mut instruction: serde_json::Value,
        anchor: serde_json::Value,
        owner: serde_json::Value,
        domain: [f64; 2],
    ) -> serde_json::Value {
        instruction["arrangement"] = serde_json::json!({"count": 1, "resolved": {
            "ordinal_scheme": "source_member_then_instance_v1", "first_instance_ordinal": 0,
            "owner": owner, "count_origin": {"kind": "omitted_default"},
            "anchor": anchor, "recipe": {"kind": "place"}, "domain": domain,
        }});
        instruction
    }

    /// A box with a local drawing, centred at `center`, then a free line that has
    /// to go around the drawing.
    fn object_request(
        center: [f64; 2],
        body: Vec<serde_json::Value>,
    ) -> (RenderRequest, HardResourcePolicy, OperationalResourceBudget) {
        let on_paper = |instruction, index, point: [f64; 2]| {
            placed(
                instruction,
                serde_json::json!({"kind": "numeric", "point": point}),
                serde_json::json!({"kind": "source_instruction", "instruction_index": index}),
                [1.0, 1.0],
            )
        };
        let (mut request, hard, budget) = scene_request(
            serde_json::json!([
                on_paper(
                    serde_json::json!({
                    "primitive":"square","position":[center[0]-0.05,center[1]-0.2],"size":[0.1,0.4],
                    "filled":true,"color":"black","weight":"pen","rotation":25.0}),
                    0,
                    center
                ),
                on_paper(
                    serde_json::json!({
                    "primitive":"free_line","from":[0.1,0.5],"to":[0.9,0.5],
                    "color":"black","weight":"pen"}),
                    1,
                    [0.5, 0.5]
                ),
            ]),
            "0.27.0",
        );
        let body = body
            .into_iter()
            .enumerate()
            .map(|(index, instruction)| {
                placed(
                    instruction,
                    serde_json::json!({"kind": "numeric", "point": [0.5, 0.5]}),
                    serde_json::json!({"kind": "source_instruction", "instruction_index": index}),
                    [1.0, 4.0],
                )
            })
            .collect::<Vec<_>>();
        let policy = serde_json::json!({
            "accounting_id": "inku.resource-accounting.v1",
            "hard_policy": hard, "operational_budget": budget,
        });
        request.score.object_templates = serde_json::from_value(serde_json::json!([{
            "instruction_index": 0, "aspect": [1, 4],
            "body": {"version":"0.27.0","canvas":"square","background":"white",
                "instructions":body,"resource_policy":policy},
        }]))
        .unwrap();
        request.score.resource_policy = Some(serde_json::from_value(policy).unwrap());
        (request, hard, budget)
    }

    #[test]
    fn an_object_is_painted_as_its_local_drawing() {
        let pen = serde_json::json!({"primitive":"line","from":[0.5,-1.5],"to":[0.5,2.0],
            "color":"black","weight":"technical_pen"});
        let wash = serde_json::json!({"primitive":"circle","center":[0.5,0.2],"radius":0.2,
            "filled":true,"color":"blue","weight":"watercolor"});
        let brush = serde_json::json!({"primitive":"line","from":[0.2,0.8],"to":[0.8,0.8],
            "color":"red","weight":"brush_thin"});
        for (name, body) in [
            ("pen", vec![pen.clone()]),
            ("soft", vec![wash.clone(), brush.clone()]),
            ("mixed", vec![pen, wash, brush]),
        ] {
            let parts = object_request([0.5, 0.5], body);
            let mut plain = parts.0.clone();
            plain.score.object_templates.clear();
            let boxed = export_geometry(&plain, &parts.1, parts.2, 16).unwrap();
            let bare = export_geometry_marks(&parts.0, &parts.1, parts.2, 16).unwrap();
            let scene = assert_paint_is_in_the_flat_picture(name, parts);

            let [object, line] = &scene.marks[..] else {
                panic!("{name}");
            };
            let paint = object.appearance.as_ref().unwrap();
            assert!(dangling(&paint.svg).is_empty(), "{name}");
            // The shape stays the box, and so does where a reader finds the mark.
            assert_eq!(
                serde_json::to_value(&object.shape).unwrap(),
                serde_json::to_value(&bare.marks[0].shape).unwrap()
            );
            assert_eq!(
                paint.object_box,
                Some(boxed.marks[0].appearance.as_ref().unwrap().bounds),
                "{name}"
            );
            let other = line.appearance.as_ref().unwrap();
            assert!(!serde_json::to_string(other).unwrap().contains("objectBox"));
            if name != "soft" {
                // The stem is taller than its box, which the paint has to hold.
                let turn = 25_f64.to_radians();
                let (x, y) = (0.5 - 0.6 * turn.dsin(), 0.5 + 0.6 * turn.dcos());
                assert!(paint.bounds[0] < x && paint.bounds[1] + paint.bounds[3] > y);
            }
        }
    }

    // Failure: a line that goes around a drawing changes the composed music, which
    // has always known the box.
    #[test]
    fn a_line_after_an_object_keeps_the_bounds_the_box_gives_it() {
        let mut moved = 0;
        for y in [0.35, 0.4, 0.45, 0.55, 0.6, 0.65] {
            let (mut request, hard, budget) = object_request(
                [0.5, 0.5],
                vec![serde_json::json!(
                    {"primitive":"circle","center":[0.5,0.5],"radius":0.4,"color":"black","weight":"pen"}
                )],
            );
            let line = &mut request.score.instructions[1];
            line.from_ = Some(Point::new(0.1, y));
            line.to = Some(Point::new(0.9, y));
            let drawn = export_geometry(&request, &hard, budget, 16).unwrap();
            request.score.object_templates.clear();
            let boxed = export_geometry(&request, &hard, budget, 16).unwrap();
            let [line, boxed] = [&drawn, &boxed].map(|s| s.marks[1].appearance.as_ref().unwrap());
            assert_eq!(
                line.boxed_bounds.unwrap_or(line.bounds),
                boxed.bounds,
                "{y}"
            );
            assert_eq!(line.boxed_bounds.is_some(), line.bounds != boxed.bounds);
            moved += usize::from(line.boxed_bounds.is_some());
        }
        assert!(moved > 0);
    }

    // Failure: one heavy drawing refuses the whole scene, or comes back as the box.
    #[test]
    fn a_drawing_too_large_is_left_out_alone() {
        let slab = |k: usize| {
            serde_json::json!({"primitive":"square","position":[-3.0 + 0.1 * k as f64,-1.0],
            "size":[6.0,6.0],"filled":true,"color":"red","weight":"painting_knife"})
        };
        let paint = |count| {
            let (request, hard, budget) =
                object_request([0.5, 0.5], (0..count).map(slab).collect());
            export_geometry(&request, &hard, budget, 16).unwrap()
        };
        let shown = paint(8);
        let drawing = shown.marks[0].appearance.as_ref().unwrap();
        assert!(drawing.svg.len() > MARK_SVG_BYTES && shown.diagnostics.is_empty());

        let left_out = paint(60);
        let [object, line] = &left_out.marks[..] else {
            panic!();
        };
        let blank = object.appearance.as_ref().unwrap();
        assert_eq!(left_out.diagnostics, ["object_drawing_omitted:0"]);
        assert!(!blank.svg.contains("<g") && !blank.svg.contains("<rect"));
        assert_eq!(blank.object_box, drawing.object_box);
        assert_eq!(Some(blank.bounds), blank.object_box);
        assert!(line.appearance.as_ref().unwrap().svg.contains("<path"));
    }

    // Failure: drawings take the room of the marks after them.
    #[test]
    fn drawings_give_way_to_the_other_marks() {
        let (request, hard, budget) = object_request(
            [0.5, 0.5],
            vec![serde_json::json!(
                {"primitive":"circle","center":[0.5,0.5],"radius":0.4,"color":"black","weight":"pen"}
            )],
        );
        let scene = export_geometry(&request, &hard, budget, 16).unwrap();
        let canvas = CanvasSize::new(1000.0, 1000.0);
        let megabytes = |count: usize| "x".repeat(count << 20);
        let mut bytes = PaintBytes::default();
        let mut marks = Vec::new();
        for (index, (object, size)) in [(true, 5), (true, 5), (true, 5), (true, 5), (false, 2)]
            .into_iter()
            .chain([(false, 2); 3])
            .enumerate()
        {
            let mut mark = scene.marks[usize::from(!object)].clone();
            mark.source_index = index;
            let mut appearance = mark.appearance.take().unwrap();
            appearance.svg = megabytes(size);
            let painted = bytes.paint(canvas, None, |_| Ok(appearance.clone()));
            // Three of the four fit while nothing else is known.
            assert_eq!(painted.is_ok(), index != 3);
            mark.appearance = painted.ok();
            marks.push(mark);
        }
        // Eight megabytes of other marks leave room for one drawing.
        assert_eq!(bytes.keep_within_limit(&mut marks), [2, 1]);
        let lengths = marks
            .iter()
            .filter_map(|mark| mark.appearance.as_ref())
            .map(|appearance| appearance.svg.len() >> 20)
            .collect::<Vec<_>>();
        assert_eq!(lengths, [5, 0, 0, 2, 2, 2, 2]);
        assert!(!bytes.omitted);
    }

    #[test]
    fn an_object_s_paint_goes_on_past_the_paper() {
        let (request, hard, budget) = object_request(
            [0.02, 0.5],
            vec![serde_json::json!(
                {"primitive":"circle","center":[0.5,0.5],"radius":0.4,"color":"black","weight":"pen"}
            )],
        );
        let scene = export_geometry_beyond_paper(&request, &hard, budget, 16, 0.75).unwrap();
        let near = export_geometry(&request, &hard, budget, 16).unwrap();
        assert!(
            scene.marks[0]
                .appearance
                .as_ref()
                .unwrap()
                .beyond_svg
                .is_some()
        );
        // Painting it again does not put the drawing in the free line's way twice.
        assert_eq!(
            scene.marks[1].appearance.as_ref().unwrap().svg,
            near.marks[1].appearance.as_ref().unwrap().svg
        );
    }

    // Failure: an isolated brush fill points at a band tile (or, inside a closed
    // arc pair, at a mask) that its document lacks, and loses its streaks.
    #[test]
    fn isolated_fills_define_everything_they_point_at() {
        let [leader, follower] = closed_pair([0.5, 0.5], ["brush_thick"; 2], false);
        let square = |weight: &str| {
            serde_json::json!({
                "primitive": "square", "position": [0.1, 0.1], "size": [0.2, 0.2],
                "color": "red", "filled": true, "weight": weight,
            })
        };
        let scene = process_scene(
            serde_json::json!([
                leader,
                follower,
                square("gouache"),
                square("brush_thin"),
                square("chalk"),
            ]),
            "0.24.0",
        );
        for mark in 0..scene.marks.len() {
            let svg = appearance_svg(&scene, mark);
            assert_eq!(dangling(svg), Vec::<&str>::new(), "mark {mark}");
        }
        assert!(appearance_svg(&scene, 2).contains("id=\"brush-tile-"));
        let pair = scene.marks[0].pair_fill.as_ref().expect("a closed pair");
        let pair = &pair.appearance.as_ref().unwrap().svg;
        assert!(pair.contains("-mask)") && dangling(pair).is_empty());
    }

    #[test]
    fn isolated_media_ignore_later_paint_and_earlier_reserves() {
        let wash = serde_json::json!({
            "primitive": "circle", "center": [0.5, 0.5], "radius": 0.2,
            "color": "blue", "filled": true, "weight": "watercolor",
        });
        let other = serde_json::json!({
            "primitive": "square", "position": [0.25, 0.25], "size": [0.5, 0.5],
            "color": "red", "filled": true, "weight": "chalk",
        });
        let mut reserved = other.clone();
        reserved["process"] = "reserved".into();
        let alone = process_scene(serde_json::json!([wash]), "0.25.0");
        let later = process_scene(serde_json::json!([wash, other]), "0.25.0");
        let unmixed = process_scene(serde_json::json!([reserved, wash]), "0.25.0");
        assert_eq!(appearance_svg(&alone, 0), appearance_svg(&later, 0));
        let under = process_scene(serde_json::json!([other, wash]), "0.25.0");
        assert!(appearance_svg(&under, 1).contains("fill=\"#a2342a\""));
        assert!(!appearance_svg(&unmixed, 0).contains("fill=\"#a2342a\""));
        assert_eq!(
            appearance_svg(&alone, 0),
            appearance_svg(&process_scene(serde_json::json!([wash]), "0.25.0"), 0)
        );
    }

    // Failure: the painted free line ignores the marks before it, or a line that
    // others connect to is painted without its fixed centerline, so that the
    // paint leaves both the 2D picture and the mark's own tube.
    #[test]
    fn isolated_lines_are_painted_on_their_own_centerlines() {
        let (mut request, hard, budget) = scene_request(
            serde_json::json!([
                {"primitive": "circle", "center": [0.5, 0.5], "radius": 0.12, "weight": "rotring"},
                {"primitive": "free_line", "from": [0.2, 0.5], "to": [0.8, 0.5], "weight": "rotring"},
                {"primitive": "line", "from": [0.2, 0.8], "to": [0.8, 0.8], "weight": "rotring",
                 "variation": {"quality": "wave", "dimensions": ["position_y"]}},
                {"primitive": "point", "center": [0.4, 0.4], "radius": 0.01, "weight": "rotring",
                 "relation": {"type": "connected", "target_instruction_index": 2,
                              "target_endpoint": "end", "position_authority": "named_movable"}},
            ]),
            "0.24.0",
        );
        // A group that turns and stretches the line, whose fixed centerline
        // already has both.
        request.score.transform_groups = serde_json::from_value(serde_json::json!([
            {"start": 2, "end": 3, "rotation_degrees": 27, "scale_x": 1.35, "scale_y": 0.68}
        ]))
        .unwrap();
        let scene = export_geometry(&request, &hard, budget, 16).unwrap();
        for mark in [1, 2] {
            let GeometryShape::Path { points } = &scene.marks[mark].shape else {
                panic!("a line has a path");
            };
            let svg = appearance_svg(&scene, mark);
            for point in [&points[points.len() / 3], &points[points.len() / 2]] {
                let [x, y] = point.map(|v| crate::svg::format_number(v * 1000.0));
                assert!(
                    svg.contains(&format!("{x} {y}")) || svg.contains(&format!("{x},{y}")),
                    "mark {mark}: {x} {y} in {svg}"
                );
            }
        }
    }

    // Failure: a face on the paper's edges shows past the paper in 3D, or its
    // shape grows with its paint.
    #[test]
    fn a_face_that_fills_the_paper_stays_on_it_in_3d() {
        let instructions = serde_json::json!([{
            "primitive": "square", "position": [0.0, 0.0], "size": [1.0, 1.0],
            "color": "red", "filled": true, "weight": "pen",
        }]);
        let (request, hard, budget) = scene_request(instructions, "0.24.0");
        let scene = export_geometry_beyond_paper(&request, &hard, budget, 16, 0.75).unwrap();
        let mark = &scene.marks[0];
        let GeometryShape::Contour { points } = &mark.shape else {
            panic!("a square has a contour");
        };
        assert!(points.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
        let appearance = mark.appearance.as_ref().unwrap();
        // Its paint is cut to the paper.
        let crop = definition(&appearance.svg, "appearance-canvas");
        assert!(crop.contains(r#"width="1000" height="1000""#), "{crop}");
        assert!(appearance.svg.contains("-25"));
        // The view past the paper has the face as stated.
        let beyond = appearance.beyond_svg.as_ref().expect("it reaches the edge");
        assert!(!beyond.contains("-25 ") && !beyond.contains("1025"));
    }

    // Failure: asking for the paint past the paper changes the picture inside
    // it, gives a mark that ends at the edge anyway, or adds a field unasked.
    #[test]
    fn paint_beyond_the_paper_is_added_only_where_a_mark_crosses_its_edge() {
        let square = |x: f64, weight: &str| {
            serde_json::json!({
                "primitive": "square", "position": [x, 0.4], "size": [0.2, 0.2],
                "color": "red", "filled": true, "weight": weight,
            })
        };
        let instructions = serde_json::json!([
            square(0.4, "chalk"),
            square(0.9, "chalk"),
            square(1.5, "chalk"),
            square(0.9, "gouache"),
        ]);
        let (request, hard, budget) = scene_request(instructions, "0.24.0");
        let plain = export_geometry(&request, &hard, budget, 16).unwrap();
        assert!(!serde_json::to_string(&plain).unwrap().contains("beyondSvg"));
        for reach in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(export_geometry_beyond_paper(&request, &hard, budget, 16, reach).is_err());
        }
        let mut wide = export_geometry_beyond_paper(&request, &hard, budget, 16, 0.75).unwrap();
        let beyond = wide
            .marks
            .iter_mut()
            .map(|mark| mark.appearance.as_mut().unwrap().beyond_svg.take())
            .collect::<Vec<_>>();
        assert_eq!(
            serde_json::to_value(&wide).unwrap(),
            serde_json::to_value(&plain).unwrap()
        );
        assert_eq!(
            beyond.iter().map(Option::is_some).collect::<Vec<_>>(),
            [false, true, false, true]
        );
        for svg in beyond.iter().flatten() {
            assert!(svg.contains(r#"width="2500" height="2500" x="-750" y="-750""#));
            assert!(dangling(svg).is_empty());
        }
    }

    // Failure: a work held in a frame, or the interior of a closed pair, has no
    // paint past the paper, or has it at another distance.
    #[test]
    fn paint_beyond_the_paper_reaches_pairs_and_framed_works() {
        for framed in [false, true] {
            let (mut request, hard, budget) = scene_request(
                serde_json::json!(closed_pair([0.0, 0.5], ["brush_thick"; 2], true)),
                "0.24.0",
            );
            if framed {
                request.score.canvas = serde_json::from_value(serde_json::json!({
                    "aspect": "square", "fit": "contain",
                    "declared_ratio": {"width_units": 16, "height_units": 9},
                }))
                .unwrap();
            }
            let plain = export_geometry(&request, &hard, budget, 16).unwrap();
            let mut wide = export_geometry_beyond_paper(&request, &hard, budget, 16, 0.75).unwrap();
            // The rectangle a mark's paint is cut to.
            let crop = |svg: &str| {
                let crop = definition(svg, "appearance-canvas");
                ["x", "y", "width", "height"].map(|name| {
                    crop.split_once(&format!(" {name}=\""))
                        .map_or(0.0, |(_, value)| {
                            value.split('"').next().unwrap().parse::<f64>().unwrap()
                        })
                })
            };
            let mut painted = 0;
            for mark in &mut wide.marks {
                let pair = mark.pair_fill.as_mut().and_then(|f| f.appearance.as_mut());
                for appearance in mark.appearance.iter_mut().chain(pair) {
                    let beyond = appearance.beyond_svg.take().expect("it crosses the edge");
                    let [x, y, width, height] = crop(&appearance.svg);
                    assert_eq!(
                        crop(&beyond),
                        [x - 750.0, y - 750.0, width + 1500.0, height + 1500.0],
                        "framed {framed}"
                    );
                    assert!(dangling(&beyond).is_empty());
                    painted += 1;
                }
            }
            assert_eq!(painted, 3);
            assert_eq!(
                serde_json::to_value(&wide).unwrap(),
                serde_json::to_value(&plain).unwrap()
            );
        }
    }

    // Failure: past the total limit some marks, or the interiors of pairs, keep
    // the paint past the paper and the rest stop at the edge.
    #[test]
    fn paint_beyond_the_paper_is_dropped_from_every_mark_and_pair_at_once() {
        let (request, hard, budget) = scene_request(
            serde_json::json!(closed_pair([0.0, 0.5], ["pen"; 2], false)),
            "0.24.0",
        );
        let scene = export_geometry_beyond_paper(&request, &hard, budget, 16, 0.75).unwrap();
        let count = |marks: &[GeometryMark]| {
            serde_json::to_string(marks)
                .unwrap()
                .matches("beyondSvg")
                .count()
        };
        for (beyond, kept) in [(TOTAL_SVG_BYTES - 1, 3), (TOTAL_SVG_BYTES, 0)] {
            let mut marks = scene.marks.clone();
            let mut bytes = PaintBytes {
                paper: 1,
                objects: 0,
                beyond,
                omitted: false,
            };
            bytes.keep_within_limit(&mut marks);
            assert_eq!((count(&marks), bytes.omitted), (kept, kept == 0));
            assert!(marks.iter().all(|mark| mark.appearance.is_some()));
        }
    }

    // Failure: the extra paint takes the whole scene over the limit and a work
    // that was shown in 3D is refused.
    #[test]
    fn paint_beyond_the_paper_never_fails_a_mark() {
        let canvas = CanvasSize::new(1000.0, 1000.0);
        let appearance = |bytes: usize| GeometryAppearance {
            svg: "x".repeat(bytes),
            beyond_svg: None,
            bounds: [0.9, 0.4, 0.2, 0.2],
            center: [1.0, 0.5],
            object_box: None,
            boxed_bounds: None,
        };
        let mut bytes = PaintBytes::default();
        let painted = bytes.paint(canvas, Some(750.0), |canvas| {
            if canvas.bleed.is_none() {
                Ok(appearance(8))
            } else {
                Err("appearance_budget_exceeded".into())
            }
        });
        assert!(painted.unwrap().beyond_svg.is_none() && bytes.omitted);
        let mut bytes = PaintBytes::default();
        for _ in 0..12 {
            bytes
                .paint(canvas, Some(750.0), |_| Ok(appearance(1024 * 1024)))
                .unwrap();
        }
        assert!(!bytes.fits() && bytes.beyond < TOTAL_SVG_BYTES);
    }
}
