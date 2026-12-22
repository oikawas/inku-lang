//! Optional read-only geometry boundary. The normal SVG path does not call it.

use inku_score::math::DetFloat;
use serde::Serialize;

use crate::affine::AffineTransform;
use crate::arrangement::{ArrangedCopy, ArrangementRequest, expand_arrangement};
use crate::checked_performance::resolve_checked_performance_with_resources_and_omissions;
use crate::cloudform::{CloudformRequest, generate_cloudform_contour, sample_closed_catmull_rom};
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
    pub bounds: [f64; 4],
    pub center: [f64; 2],
}

fn mark_appearance(
    instruction: &Instruction,
    geometry: MarkGeometry,
    context: MarkContext<'_>,
    transform: AffineTransform,
    clips: &[Vec<[f64; 2]>],
    shape: Option<&GeometryShape>,
    paint_override: Option<crate::svg::Element>,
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
    for definition in crate::accepted_fills::definitions(instruction, geometry, context) {
        document.push_definition(definition);
    }
    let overridden = paint_override.is_some();
    let mut mark = match paint_override {
        Some(mark) => mark,
        None => {
            crate::marks::render_instruction(instruction, context).map_err(|e| e.to_string())?
        }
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
    if svg.len() > 2 * 1024 * 1024 {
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
    export_scene(request, hard, budget, maximum_marks, true)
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
    export_scene(request, hard, budget, maximum_marks, false)
}

fn export_scene(
    request: &RenderRequest,
    hard: &HardResourcePolicy,
    budget: OperationalResourceBudget,
    maximum_marks: usize,
    with_appearance: bool,
) -> Result<GeometryScene, String> {
    let paper = request.options.canvas;
    let paper_unit = paper.unit();
    if !paper_unit.is_finite() || paper_unit <= 0.0 {
        return Err("invalid_canvas".into());
    }
    let frame = crate::render::fitted_canvas(&request.score, paper);
    let canvas = frame.unwrap_or(paper);
    let unit = canvas.unit();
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
    let mut appearance_bytes = 0usize;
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
    // A reserve is drawn nowhere, so the oil paint's passes, as in 2D, count
    // every other instruction.
    let oil_fill_pass_limit = if plan
        .score
        .instructions
        .iter()
        .enumerate()
        .any(|(index, instruction)| process_of(index, instruction) == Some(Process::Reserved))
    {
        crate::fills::oil_fill_pass_limit(
            &plan
                .score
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
        crate::fills::oil_fill_pass_limit(&plan.score.instructions)
    };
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
            if let Some(obstacle) =
                free_line_obstacle(instruction, geometry, context, performed.transform)
            {
                obstacles.push(obstacle);
            }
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
                let appearance = mark_appearance(
                    instruction,
                    geometry,
                    MarkContext {
                        profile,
                        use_filters: matches!(profile, SvgProfile::Display | SvgProfile::Live),
                        oil_fill_pass_limit,
                        ..context
                    },
                    transform,
                    &clips,
                    Some(&shape),
                    None,
                )?;
                appearance_bytes = appearance_bytes.saturating_add(appearance.svg.len());
                if appearance_bytes > 16 * 1024 * 1024 {
                    return Err("appearance_budget_exceeded".into());
                }
                Some(appearance)
            } else {
                None
            };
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
            let display = |context| MarkContext {
                profile: SvgProfile::Display,
                use_filters: true,
                oil_fill_pass_limit,
                ..context
            };
            let first_context = display(*first_context);
            let second_context = display(*second_context);
            if let Some(paint) = crate::marks::render_closed_arc_pair_fill(
                first_instruction,
                first_context,
                second_instruction,
                second_context,
            )
            .map_err(|e| e.to_string())?
            {
                let [a, b, c, d, e, f] = second.transform;
                let appearance = mark_appearance(
                    second_instruction,
                    MarkGeometry::of(second_instruction).map_err(|e| e.to_string())?,
                    second_context,
                    AffineTransform { a, b, c, d, e, f },
                    &scene.marks[first_index].clips,
                    None,
                    Some(paint),
                )?;
                appearance_bytes = appearance_bytes.saturating_add(appearance.svg.len());
                if appearance_bytes > 16 * 1024 * 1024 {
                    return Err("appearance_budget_exceeded".into());
                }
                pair_appearance = Some(appearance);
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
            None,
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
            None,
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
                None,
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
            None,
        )
        .unwrap();
        let second = mark_appearance(
            &instruction,
            geometry,
            context,
            AffineTransform::identity(),
            &[],
            None,
            None,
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

    fn process_scene(instructions: serde_json::Value, version: &str) -> GeometryScene {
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
        export_geometry(&request, &hard, OperationalResourceBudget(budget), 16).unwrap()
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
}
