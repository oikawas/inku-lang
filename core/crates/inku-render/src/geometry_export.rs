//! Optional read-only geometry boundary. The normal SVG path does not call it.

use inku_score::math::DetFloat;
use serde::Serialize;

use crate::affine::AffineTransform;
use crate::arrangement::{ArrangedCopy, ArrangementRequest, expand_arrangement};
use crate::checked_performance::resolve_checked_performance_with_resources_and_omissions;
use crate::cloudform::{CloudformRequest, generate_cloudform_contour, sample_closed_catmull_rom};
use crate::free_line::Obstacle;
use crate::geometry::{
    crescent_contour_points, open_line_with_variation, point_to_pixels, polygon_points,
    size_to_pixels,
};
use crate::mark_geometry::MarkGeometry;
use crate::marks::{MarkContext, free_line_centerline, free_line_obstacle, mark_style, style_dash};
use crate::performance::PerformanceRequest;
use crate::planning::instruction_anchor_on_canvas;
use crate::support::{DEFAULT_SUPPORT, support_for_ground};
use crate::types::*;
use inku_score::{
    HardResourcePolicy, OperationalResourceBudget, SavedScoreRelationDiagnostic,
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
    pub filled: bool,
    pub opacity: f64,
    pub dash: Vec<f64>,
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
}

/// Paint limits: one mark's SVG and all the marks' together.
const MARK_SVG_BYTES: usize = 2 * 1024 * 1024;
const TOTAL_SVG_BYTES: usize = 16 * 1024 * 1024;

/// What an isolated mark is painted from.
enum MarkPaint<'a> {
    /// The instruction itself, on the way the flat renderer gives it: the
    /// centerline of a connected line, and the marks a free line goes around.
    Instruction {
        line_centerline: Option<&'a [Point]>,
        obstacles: &'a [Obstacle],
    },
    /// The interior of a closed arc pair, already painted.
    Ready(crate::svg::Element),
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

fn mark_appearance(
    instruction: &Instruction,
    geometry: MarkGeometry,
    context: MarkContext<'_>,
    transform: AffineTransform,
    clips: &[Vec<[f64; 2]>],
    shape: Option<&GeometryShape>,
    paint: MarkPaint<'_>,
) -> Result<GeometryAppearance, String> {
    use crate::svg::{Document, Element, format_number};
    let unit = context.canvas.unit();
    let (x, y, width, height) = crate::surface_geometry::mark_bbox(
        geometry,
        instruction,
        MarkContext {
            geometry_transform: AffineTransform::identity(),
            ..context
        },
    )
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
    let fill_definitions = match paint {
        MarkPaint::Instruction { .. } => {
            crate::accepted_fills::definitions(instruction, geometry, context)
        }
        MarkPaint::Ready(_) => {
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
    let overridden = matches!(paint, MarkPaint::Ready(_));
    let mut mark = match paint {
        MarkPaint::Ready(mark) => mark,
        MarkPaint::Instruction {
            line_centerline,
            obstacles,
        } => crate::marks::render_instruction_with_line_centerline(
            instruction,
            geometry,
            context,
            line_centerline,
            obstacles,
        ),
    };
    if !overridden
        && let Some(surface) = crate::surfaces::render_surface(instruction, geometry, context)
    {
        let mut group = Element::new("g");
        group.push(mark);
        group.push(surface.group);
        mark = group;
        for definition in surface.definitions {
            document.push_definition_once(definition);
        }
    }
    if !overridden {
        let held = document.reference_definitions();
        mark = crate::ink_spread::wrap(mark, instruction, context, &[held.as_slice()]);
    }
    if context.use_filters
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
        mark = Element::new("g")
            .attr("filter", format!("url(#{id})"))
            .with_children(vec![mark.into()]);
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
    let svg = document.serialize();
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
    })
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
/// SVG per mark costs about 24 µs and 5 KB, and past about 3,200 marks the
/// 16 MiB appearance budget fails the whole scene. The other limits are the
/// same as [`export_geometry`]'s.
pub fn export_geometry_marks(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
) -> Result<GeometryScene, String> {
    export_scene(request, hard, budget, maximum_marks, Painting::None)
}

/// How much of each mark [`export_scene`] paints.
#[derive(Clone, Copy)]
enum Painting {
    None,
    Paper,
    Beyond(f64),
}

/// The marks' SVG bytes so far, and whether paint past the paper was left out.
#[derive(Default)]
struct PaintBytes {
    paper: usize,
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
        mark: impl Fn(CanvasSize) -> Result<GeometryAppearance, String>,
    ) -> Result<GeometryAppearance, String> {
        let mut appearance = mark(canvas)?;
        self.paper = self.paper.saturating_add(appearance.svg.len());
        if self.paper > TOTAL_SVG_BYTES {
            return Err("appearance_budget_exceeded".into());
        }
        let Some(reach) = reach else {
            return Ok(appearance);
        };
        let [x, y, width, height] = appearance.bounds.map(|v| v * canvas.unit());
        let [left, top, right, bottom] = canvas.paper();
        let on_paper = x < right && y < bottom && x + width > left && y + height > top;
        let inside = x >= left && y >= top && x + width <= right && y + height <= bottom;
        if on_paper && !inside && self.fits() {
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

    fn fits(&self) -> bool {
        self.paper.saturating_add(self.beyond) <= TOTAL_SVG_BYTES
    }
}

fn export_scene(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
    painting: Painting,
) -> Result<GeometryScene, String> {
    let with_appearance = !matches!(painting, Painting::None);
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
        Painting::None | Painting::Paper => None,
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
    let object_templates = plan
        .score
        .object_templates
        .iter()
        .map(|template| template.instruction_index)
        .collect::<std::collections::BTreeSet<_>>();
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
    // The Score's colours for the mixing of the media, as in 2D, for as long
    // as this export paints.
    let _media_palette = with_appearance.then(|| {
        crate::media::PaletteScope::enter(
            drawn_instructions
                .iter()
                .chain(
                    plan.score
                        .object_templates
                        .iter()
                        .flat_map(|template| template.body.instructions.iter()),
                )
                .map(|instruction| {
                    crate::palette::resolve_color(
                        instruction.color,
                        instruction.color_hint.as_deref(),
                        &colors,
                        &assignment,
                    )
                })
                .collect(),
        )
    });
    for (performed_index, (instruction, performed)) in ordered {
        if instruction.process.is_some() {
            scene.diagnostics.push(format!(
                "process_approximated:{}",
                performed.original_instruction_index
            ));
        }
        if process_of(performed_index, instruction) == Some(Process::Reserved)
            && !object_templates.contains(&performed.original_instruction_index)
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
        for (instance_index, copy) in copies.iter().enumerate() {
            let instruction = &copy.instruction;
            let geometry = MarkGeometry::of(instruction).map_err(|e| e.to_string())?;
            let context = MarkContext {
                canvas,
                clip_canvas: None,
                color_map: &colors,
                work_assignment: &assignment,
                render_seed: request.options.render_seed,
                instruction_seed_override: Some(performed.seed_override.unwrap_or_else(|| {
                    crate::determinism::instruction_seed(instruction, request.options.render_seed)
                })),
                instruction_index: performed.instruction_index,
                mark_index: instance_index,
                wild: request.options.wild,
                use_filters: false,
                profile: SvgProfile::Editable,
                support,
                geometry_transform: performed.transform.in_pixels(unit),
                oil_fill_pass_limit: 0,
                effects: copy.effects,
            };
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
            let shape = match geometry {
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
                        instruction_index: performed.instruction_index,
                        mark_index: instance_index,
                        variation: instruction.variation.as_ref(),
                        weight: instruction.weight,
                        point_count: 49,
                    });
                    GeometryShape::Contour {
                        points: points(sample_closed_catmull_rom(&controls, 3)),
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
            if point_count > 524_288 {
                return Err("geometry_budget_exceeded".into());
            }
            let appearance = if with_appearance {
                // Geometry requests use Editable, but this isolated raster is
                // the normal on-screen painter, including its material filters.
                let profile = SvgProfile::Display;
                Some(paint_bytes.paint(canvas, reach, |canvas| {
                    mark_appearance(
                        instruction,
                        geometry,
                        MarkContext {
                            canvas,
                            profile,
                            use_filters: matches!(profile, SvgProfile::Display | SvgProfile::Live),
                            oil_fill_pass_limit,
                            ..context
                        },
                        transform,
                        &clips,
                        Some(&shape),
                        MarkPaint::Instruction {
                            line_centerline: performed.line_centerline.as_deref(),
                            obstacles: &obstacles,
                        },
                    )
                })?)
            } else {
                None
            };
            // The mark's own line goes around the marks before it only.
            if let Some(obstacle) =
                free_line_obstacle(instruction, geometry, context, performed.transform)
            {
                obstacles.push(obstacle);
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
                filled: style.fill,
                opacity: if style.fill {
                    style.fill_opacity.unwrap_or(style.stroke_opacity)
                } else {
                    style.stroke_opacity
                },
                dash: if instruction.style == LineStyle::Solid {
                    vec![]
                } else {
                    style_dash(instruction.style, instruction.weight, 0.001)
                        .unwrap_or_default()
                        .split(',')
                        .filter_map(|s| s.parse::<f64>().ok())
                        .collect()
                },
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
                let display = |context| MarkContext {
                    canvas,
                    profile: SvgProfile::Display,
                    use_filters: true,
                    oil_fill_pass_limit,
                    ..context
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
                        MarkPaint::Ready(fill),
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
    if !paint_bytes.fits() {
        paint_bytes.omitted = true;
        for mark in &mut scene.marks {
            let pair = mark.pair_fill.as_mut().and_then(|f| f.appearance.as_mut());
            for appearance in mark.appearance.iter_mut().chain(pair) {
                appearance.beyond_svg = None;
            }
        }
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
        line_centerline: None,
        obstacles: &[],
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

    // Failure: an isolated brush fill points at a band tile (or, inside a closed
    // arc pair, at a mask) that its document lacks, and loses its streaks.
    #[test]
    fn isolated_fills_define_everything_they_point_at() {
        let arc = |center: [f64; 2], start: f64, end: f64| {
            serde_json::json!({
                "primitive": "arc", "center": center, "radius": 0.0833, "angle_start": start,
                "angle_end": end, "color": "green", "weight": "brush_thick",
            })
        };
        let mut follower = arc([0.5, 0.53], 143.13, 36.87);
        follower["filled"] = true.into();
        follower["relation"] = serde_json::json!({
            "type": "touching", "target_instruction_index": 0,
            "position_authority": "named_movable",
            "touching_constraints": {"dimensions_fixed": true, "direction_fixed": false},
        });
        let square = |weight: &str| {
            serde_json::json!({
                "primitive": "square", "position": [0.1, 0.1], "size": [0.2, 0.2],
                "color": "red", "filled": true, "weight": weight,
            })
        };
        let scene = process_scene(
            serde_json::json!([
                arc([0.5, 0.47], -143.13, -36.87),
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

    // Failure: a watercolour never mixes with the Score's other colours in 3D,
    // a reserve's colour joins them, or the colours stay after the export.
    #[test]
    fn isolated_media_mix_with_the_colours_of_the_score() {
        let wash = serde_json::json!({
            "primitive": "circle", "center": [0.5, 0.5], "radius": 0.2,
            "color": "blue", "filled": true, "weight": "watercolor",
        });
        let other = serde_json::json!({
            "primitive": "square", "position": [0.1, 0.1], "size": [0.2, 0.2],
            "color": "red", "filled": true, "weight": "chalk",
        });
        let mut reserved = other.clone();
        reserved["process"] = "reserved".into();
        let alone = process_scene(serde_json::json!([wash]), "0.25.0");
        let mixed = process_scene(serde_json::json!([wash, other]), "0.25.0");
        let unmixed = process_scene(serde_json::json!([wash, reserved]), "0.25.0");
        assert_ne!(appearance_svg(&alone, 0), appearance_svg(&mixed, 0));
        assert_eq!(appearance_svg(&alone, 0), appearance_svg(&unmixed, 0));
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
