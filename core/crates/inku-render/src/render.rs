//! Coarse portable render boundary, SVG orchestration, and render metadata.

use std::collections::BTreeSet;
use std::fmt;

use inku_score::math::DetFloat;

use crate::accepted_fills;
use crate::arrangement::{ArrangementRequest, expand_arrangement};
use crate::checked_performance::{
    CheckedPerformanceError, CheckedPerformanceWithResourcesError,
    resolve_checked_performance_with_cached_digest,
    resolve_checked_performance_with_resources_and_omissions,
    resolve_checked_performance_with_wild,
};
use crate::compat_clip::{ClipError, ClipLimits, ClipOptions, Cutter, cut_element_refs};
use crate::determinism::hash01;
use crate::effects::MarkEffects;
use crate::free_line::Obstacle;
use crate::ground::render_ground;
use crate::layers::render_presence_layer;
use crate::mark_geometry::MarkGeometry;
use crate::marks::{
    MarkContext, MarkError, free_line_obstacle, render_closed_arc_pair_fill, render_with_edge_mask,
};
use crate::materials::{performance_touch_filter, texture_filter};
use crate::palette::{default_color, work_color_assignment};
use crate::performance::PerformanceRequest;
use crate::process::{self, ReserveUnion};
pub use crate::render_fill_scopes::CompatFillClipPolicy;
use crate::render_fill_scopes::FillPaintForest;
use crate::support::{DEFAULT_SUPPORT, support_for_ground};
use crate::surface_geometry::mark_extent_bbox;
use crate::surfaces::render_surface;
use crate::svg::{Document, Element, format_number};
use crate::types::{
    Bleed, Canvas, CanvasFit, CanvasGroundSpec, CanvasSize, CanvasSpec, Instruction,
    InstructionMode, Primitive, Process, RenderMetadata, RenderOptions, RenderOutput,
    RenderRequest, Score, SurfaceTexture, SurfaceTextureMetadata, SvgProfile,
};
use crate::{RENDER_ENGINE_ID, RENDER_ENGINE_VERSION};

fn canvas_ground(score: &Score) -> Option<CanvasGroundSpec> {
    match &score.canvas {
        Canvas::Spec(canvas) => canvas
            .ground
            .as_ref()
            .filter(|ground| ground.material != crate::types::GroundMaterial::Plain)
            .cloned(),
        Canvas::Id(_) => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderError {
    Mark(MarkError),
    CheckedPerformance(CheckedPerformanceError),
    ResourceAuthority(inku_score::SavedScoreResourceError),
    /// The SVG holds a non-finite number (`NaN`, `inf`). `instruction_index`
    /// names the first instruction whose marks wrote one, when one did.
    NonFiniteSvg {
        instruction_index: Option<usize>,
    },
    /// The canvas size is not finite and positive.
    InvalidCanvas,
    /// A value that sets renderer work lies outside its `score.schema.json` range.
    InvalidScore(&'static str),
    /// One performed mark spans more than [`MAX_MARK_EXTENT`] canvas lengths.
    MarkTooLarge {
        instruction_index: usize,
    },
    /// The drawn marks and their definitions exceed the document's allowance.
    OutputTooLarge {
        allowed_bytes: usize,
    },
    SvgOutputTooLarge {
        limit_bytes: usize,
        measured: &'static str,
    },
}

impl RenderError {
    /// A checked performance that stopped, or the refusal of a Score whose
    /// digest cannot be named (it never passed the edition gate).
    fn from_checked_performance(error: CheckedPerformanceError) -> Self {
        if error
            .diagnostics
            .iter()
            .any(|d| d.reason == inku_score::ScoreExecutionReason::NonCanonicalScore)
        {
            Self::InvalidScore("non-canonical Score")
        } else {
            Self::CheckedPerformance(error)
        }
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mark(error) => error.fmt(formatter),
            Self::CheckedPerformance(error) => {
                write!(
                    formatter,
                    "checked performance stopped: {:?}",
                    error.diagnostics
                )
            }
            Self::ResourceAuthority(error) => {
                write!(formatter, "invalid Score resource authority: {error:?}")
            }
            Self::NonFiniteSvg {
                instruction_index: None,
            } => formatter.write_str("rendered SVG contains a non-finite value"),
            Self::NonFiniteSvg {
                instruction_index: Some(index),
            } => write!(
                formatter,
                "rendered SVG contains a non-finite value from instruction {index}"
            ),
            Self::InvalidCanvas => formatter
                .write_str("canvas size must be finite, positive and within the canvas bounds"),
            Self::InvalidScore(reason) => write!(formatter, "invalid Score: {reason}"),
            Self::MarkTooLarge { instruction_index } => write!(
                formatter,
                "a mark of instruction {instruction_index} spans more than \
                 {MAX_MARK_EXTENT} canvas lengths"
            ),
            Self::OutputTooLarge { allowed_bytes } => write!(
                formatter,
                "drawn marks exceed the output allowance of {allowed_bytes} bytes"
            ),
            Self::SvgOutputTooLarge {
                limit_bytes,
                measured,
            } => write!(
                formatter,
                "SVG output exceeds {limit_bytes} bytes ({measured})"
            ),
        }
    }
}

impl std::error::Error for RenderError {}

impl From<MarkError> for RenderError {
    fn from(value: MarkError) -> Self {
        Self::Mark(value)
    }
}

fn owns_surface(primitive: Primitive) -> bool {
    matches!(
        primitive,
        Primitive::Circle
            | Primitive::Ellipse
            | Primitive::Square
            | Primitive::Triangle
            | Primitive::Polygon
            | Primitive::Cloudform
    )
}

/// The longest version string a warning carries; a Score names any text.
const WARNED_VERSION_CHARS: usize = 32;

/// What to tell a host about the Score's `version`, when the render drew it as it
/// could: a version newer than this core reads (drawn by the latest edition), a
/// version no edition has, or a Score with fields newer than its version.
fn version_warning(score: &Score) -> Option<crate::types::RenderWarning> {
    use crate::types::RenderWarning;
    use inku_score::{ScoreEdition, ScoreVersionClass};
    let name: String = score.version.chars().take(WARNED_VERSION_CHARS).collect();
    match ScoreEdition::classify(&score.version) {
        ScoreVersionClass::Newer => Some(RenderWarning::NewerScoreVersion {
            name,
            ignored_fields: Vec::new(),
            omitted_instructions: Vec::new(),
            reason: None,
        }),
        ScoreVersionClass::Unsupported => Some(RenderWarning::UnsupportedScoreVersion {
            name,
            ignored_fields: Vec::new(),
        }),
        ScoreVersionClass::Known(_) => score.validate_schema_edition().err().map(|reason| {
            RenderWarning::ScoreVersionMismatch {
                name,
                reason: reason.to_owned(),
            }
        }),
    }
}

/// Set the `version` of a Score that stores a resource policy to the edition it
/// is drawn by, when its own cannot be read as it stands (it names no edition,
/// or one older than the fields the Score uses), and give back what to warn of
/// the version it said. The warning is made from the Score as it was sent.
///
/// A Score of this kind is performed by its recorded policy (the compact
/// contract), which a legacy edition does not read: it would stop, and a work
/// that a host can draw and warn of would be refused.
fn settle_version(score: &mut Score) -> Option<crate::types::RenderWarning> {
    let warning = version_warning(score);
    if matches!(
        warning,
        Some(
            crate::types::RenderWarning::UnsupportedScoreVersion { .. }
                | crate::types::RenderWarning::ScoreVersionMismatch { .. }
        )
    ) && let Some(edition) = score.edition_to_draw_by()
    {
        edition.as_str().clone_into(&mut score.version);
    }
    warning
}

/// Build the JSON-compatible render metadata carried beside the SVG.
#[must_use]
pub fn build_render_metadata(score: &Score, profile: SvgProfile) -> RenderMetadata {
    let templates = score
        .object_templates
        .iter()
        .map(|template| (template.instruction_index, template))
        .collect::<std::collections::BTreeMap<_, _>>();
    let visible_instructions = score
        .instructions
        .iter()
        .enumerate()
        .flat_map(|(index, instruction)| match templates.get(&index) {
            Some(template) => template
                .body
                .instructions
                .iter()
                .map(move |child| (index, child))
                .collect::<Vec<_>>(),
            None => vec![(index, instruction)],
        })
        .collect::<Vec<_>>();
    let render_surface_textures = visible_instructions
        .iter()
        .copied()
        .filter_map(|(instruction_index, instruction)| {
            let surface = instruction.surface.as_ref()?;
            ((instruction.is_outline_face() || owns_surface(instruction.primitive))
                && !matches!(
                    surface.texture,
                    SurfaceTexture::None | SurfaceTexture::Solid
                ))
            .then_some(SurfaceTextureMetadata {
                instruction_index,
                texture: surface.texture,
                density: surface.density,
                opacity: surface.opacity,
            })
        })
        .collect::<Vec<_>>();
    RenderMetadata {
        render_engine_id: RENDER_ENGINE_ID.to_owned(),
        render_engine_version: RENDER_ENGINE_VERSION.to_owned(),
        render_texture_version: "1".to_owned(),
        render_texture_profile: profile,
        texture_degraded: profile == SvgProfile::Compat
            && (!render_surface_textures.is_empty()
                || visible_instructions.iter().any(|(_, instruction)| {
                    // The media of Saijiki v3 draw plain lines and faces in Compat.
                    instruction.ink_spread.is_some()
                        || instruction.fade_within.is_some()
                        || crate::media::owns(instruction.weight)
                        // A scraped mark is cut by coarse bands there, without
                        // the knife's wavering edges and the residue lines.
                        || instruction.process == Some(Process::Scraped)
                })),
        render_canvas_ground: canvas_ground(score),
        render_surface_textures,
        execution: None,
        resource_execution: None,
        render_warnings: Vec::new(),
    }
}

fn safe_svg_id(value: &str) -> String {
    let mut safe = String::with_capacity(value.len());
    let mut separator = false;
    for character in value.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '-') {
            safe.push(character);
            separator = false;
        } else if !separator {
            safe.push('_');
            separator = true;
        }
    }
    let safe = safe.trim_matches(['.', '_', '-']);
    let safe = if safe.is_empty() { "item" } else { safe };
    if safe.starts_with(|character: char| character.is_ascii_alphabetic() || character == '_') {
        safe.to_owned()
    } else {
        format!("inku_{safe}")
    }
}

/// The box a process works in, in pixels, lines included. The box of a mark
/// without a group transform is unrotated by the mark's own rotation (it is
/// still to come as an SVG rotate), so it is turned here to where the mark
/// lies.
pub(crate) fn process_bbox(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Option<(f64, f64, f64, f64)> {
    let ends = |from, to| {
        (
            crate::marks::geometry_point(
                instruction,
                context,
                crate::geometry::point_to_pixels(from, context.canvas),
            ),
            crate::marks::geometry_point(
                instruction,
                context,
                crate::geometry::point_to_pixels(to, context.canvas),
            ),
        )
    };
    let unit = context.canvas.unit();
    let (x, y, width, height) = match geometry {
        _ if instruction.is_outline_face() => {
            crate::surface_geometry::shape_bbox(geometry, instruction, context)?
        }
        MarkGeometry::Line { from, to } => {
            let (from, to) = ends(from, to);
            process::open_bbox(from, to, false, unit)
        }
        MarkGeometry::FreeLine { from, to } => {
            let (from, to) = ends(from, to);
            process::open_bbox(from, to, true, unit)
        }
        _ => crate::surface_geometry::mark_bbox(geometry, instruction, context)?,
    };
    if !context.geometry_transform.is_identity() || instruction.rotation.is_none() {
        return Some((x, y, width, height));
    }
    let corners = [
        (x, y),
        (x + width, y),
        (x + width, y + height),
        (x, y + height),
    ]
    .map(|(px, py)| {
        crate::marks::rotated_instruction_point(
            instruction,
            context,
            crate::types::Point::new(px, py),
        )
    });
    let x0 = corners.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let y0 = corners.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let x1 = corners
        .iter()
        .map(|p| p.x)
        .fold(f64::NEG_INFINITY, f64::max);
    let y1 = corners
        .iter()
        .map(|p| p.y)
        .fold(f64::NEG_INFINITY, f64::max);
    Some((x0, y0, x1 - x0, y1 - y0))
}

/// A mask on a mark: an attribute of the mark's own element where that keeps
/// the mask in the canvas's space, and a group around it where the element is
/// rotated, is a line (Skia sizes a mask from a line's bounds, which it has
/// none), or already carries a mask.
fn masked(mark: Element, id: &str) -> Element {
    let reference = format!("url(#{id})");
    if mark.name() == "line"
        || mark.attribute("transform").is_some()
        || mark.attribute("mask").is_some()
    {
        let mut group = Element::new("g").attr("mask", reference);
        group.push(mark);
        group
    } else {
        mark.attr("mask", reference)
    }
}

/// The marks an instruction is drawn as: its arrangement's copies, or itself.
fn expanded_marks<'a>(
    instruction: &'a Instruction,
    effects: MarkEffects,
    placement_seed: Option<crate::types::Seed>,
    render_seed: Option<crate::types::Seed>,
    canvas: CanvasSize,
) -> Vec<(std::borrow::Cow<'a, Instruction>, MarkEffects)> {
    if instruction.arrangement.is_some() {
        expand_arrangement(ArrangementRequest {
            instruction,
            placement_seed,
            performance_seed: render_seed,
            canvas: Some(canvas),
        })
        .into_iter()
        .map(|copy| (std::borrow::Cow::Owned(copy.instruction), copy.effects))
        .collect()
    } else {
        vec![(std::borrow::Cow::Borrowed(instruction), effects)]
    }
}

/// The id of the one mask that leaves the reserves bare.
const RESERVE_MASK_ID: &str = "process-reserve";

fn instruction_id(instruction: &Instruction, index: usize) -> String {
    safe_svg_id(&format!(
        "instruction_{index:03}_{}_{}",
        instruction.primitive.as_str(),
        instruction.color.as_str()
    ))
}

fn mark_id(instruction: &Instruction, instruction_index: usize, mark_index: usize) -> String {
    safe_svg_id(&format!(
        "mark_{instruction_index:03}_{mark_index:03}_{}",
        instruction.primitive.as_str()
    ))
}

fn background_color(
    request: &RenderRequest,
    assignment: &std::collections::BTreeMap<String, String>,
) -> String {
    let name = request.score.background.as_str();
    assignment
        .get(name)
        .or_else(|| request.options.resolved_color_map.get(name))
        .cloned()
        .unwrap_or_else(|| default_color(request.score.background).to_owned())
}

fn background_rect(paper: CanvasSize, color: &str) -> Element {
    Element::new("rect")
        .attr("id", "background")
        .attr("x", "0")
        .attr("y", "0")
        .attr("width", format_number(paper.width))
        .attr("height", format_number(paper.height))
        .attr("fill", color)
}

/// The content canvas of a Score fitted into its paper (render engine 93): the
/// largest frame of the declared ratio, centred, with the paper's margins as
/// its bleed. `None` draws on the paper itself, as every other Score does.
pub(crate) fn fitted_canvas(score: &Score, paper: CanvasSize) -> Option<CanvasSize> {
    let Canvas::Spec(CanvasSpec {
        declared_ratio: Some(ratio),
        fit: Some(CanvasFit::Contain),
        ..
    }) = &score.canvas
    else {
        return None;
    };
    let ratio = f64::from(ratio.width_units) / f64::from(ratio.height_units);
    let (width, height) = if paper.width > paper.height * ratio {
        (paper.height * ratio, paper.height)
    } else {
        (paper.width, paper.width / ratio)
    };
    let bleed = Bleed {
        x: (paper.width - width) / 2.0,
        y: (paper.height - height) / 2.0,
    };
    (bleed.x > 0.0 || bleed.y > 0.0).then_some(CanvasSize {
        width,
        height,
        bleed,
    })
}

/// A fitted Score's content, moved from its frame's origin to the paper's.
pub(crate) fn on_paper(content: Element, canvas: CanvasSize) -> Element {
    if canvas.bleed.is_none() {
        return content;
    }
    let mut frame = Element::new("g").attr("id", "inku_fitted_frame").attr(
        "transform",
        format!(
            "translate({} {})",
            format_number(canvas.bleed.x),
            format_number(canvas.bleed.y)
        ),
    );
    frame.push(content);
    frame
}

fn document_metadata(profile: SvgProfile) -> (String, String) {
    match profile {
        SvgProfile::Editable => (
            "inku render (editable SVG)".to_owned(),
            "Generated by inku. Groups and IDs are included for vector editing.".to_owned(),
        ),
        SvgProfile::Compat => (
            "inku render (compat SVG)".to_owned(),
            "Generated by inku. Portable SVG output.".to_owned(),
        ),
        SvgProfile::Display => (
            "inku render (display SVG)".to_owned(),
            "Generated by inku. Portable SVG output.".to_owned(),
        ),
        SvgProfile::Live => (
            "inku render (live SVG)".to_owned(),
            "Generated by inku. Editable's groups and IDs with the display appearance, for performing the work in time.".to_owned(),
        ),
    }
}

/// The most canvas lengths one performed mark may span, after its group transform.
///
/// Fill and texture scanlines stop at 4,096 per layer, but each scanline makes
/// one stroke per span inside the contour, so a wash cloudform 4,096 canvases
/// tall drew 122,960 strokes (a 302 MB SVG). Saved marks span at most 1.7.
/// An open arc is measured by its swept stroke rather than its whole circle.
pub const MAX_MARK_EXTENT: f64 = 8.0;

/// Serialized bytes the drawn marks and their definitions may reach.
///
/// Every mark adds a share to a fixed base, so the limit grows with the marks
/// a host authorized. Saved works stay far below it: at most 7 MB over 12,798
/// renders, and the Server measures about 16 KB per mark.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OutputAllowance {
    per_mark: usize,
    allowed: usize,
    spent: usize,
}

impl Default for OutputAllowance {
    fn default() -> Self {
        Self::new(16 << 20, 64 << 10)
    }
}

impl OutputAllowance {
    const fn new(base: usize, per_mark: usize) -> Self {
        Self {
            per_mark,
            allowed: base,
            spent: 0,
        }
    }

    fn with_minimum_base(mut self, minimum: usize) -> Self {
        self.allowed = self.allowed.max(minimum);
        self
    }

    fn add_mark(&mut self) {
        self.allowed = self.allowed.saturating_add(self.per_mark);
    }

    fn spend<'a>(
        &mut self,
        elements: impl IntoIterator<Item = &'a Element>,
    ) -> Result<(), RenderError> {
        for element in elements {
            self.spent = self.spent.saturating_add(element.unescaped_len());
        }
        if self.spent > self.allowed {
            return Err(RenderError::OutputTooLarge {
                allowed_bytes: self.allowed,
            });
        }
        Ok(())
    }
}

/// Refuse a mark whose fills and textures would grow past any saved work.
fn check_mark_extent(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Result<(), RenderError> {
    let limit = MAX_MARK_EXTENT * context.canvas.unit();
    match mark_extent_bbox(geometry, instruction, context) {
        Some((_, _, width, height)) if !(width.abs() <= limit && height.abs() <= limit) => {
            Err(RenderError::MarkTooLarge {
                instruction_index: usize::try_from(context.instruction_index).unwrap_or(usize::MAX),
            })
        }
        _ => Ok(()),
    }
}

/// The longest side of a canvas a host may ask for, in pixels.
const MAX_CANVAS_SIDE: f64 = 1_000_000.0;
/// The most a canvas's long side may be of its short side.
const MAX_CANVAS_RATIO: f64 = 100.0;

/// Refuse a request whose canvas or Score values no host could have produced.
///
/// Both entry points check this before any expansion, because the work of
/// several texture and ground passes grows with these values.
fn validate_request(request: &RenderRequest) -> Result<(), RenderError> {
    if !request.score.object_templates.is_empty() {
        request
            .score
            .validate_schema_edition()
            .map_err(RenderError::InvalidScore)?;
    }
    let canvas = request.options.canvas;
    // Only a fitted Score sets a bleed; a host's paper has none.
    if !(canvas.width.is_finite()
        && canvas.height.is_finite()
        && canvas.width > 0.0
        && canvas.height > 0.0
        && canvas.bleed.is_none())
    {
        return Err(RenderError::InvalidCanvas);
    }
    // The paper's ground scatters a number of shapes in proportion to the long
    // side over the short one. A host's canvas is a registered format (at most
    // 5:1) a thousand pixels on its short side or so; these bounds stand far
    // above every such canvas and refuse one whose ground could not be held.
    let (long, short) = (
        canvas.width.max(canvas.height),
        canvas.width.min(canvas.height),
    );
    if long > MAX_CANVAS_SIDE || long / short > MAX_CANVAS_RATIO {
        return Err(RenderError::InvalidCanvas);
    }
    request
        .score
        .validate_work_ranges()
        .map_err(RenderError::InvalidScore)
}

/// The number of a mark's instruction in an object's drawing, apart from every
/// instruction of the Score. It seeds shapes, so its width is not the host's.
fn object_index(owner: usize, stride: usize, index: usize) -> Result<u64, RenderError> {
    (owner as u64)
        .checked_mul(stride as u64)
        .and_then(|first| first.checked_add(index as u64))
        .and_then(|index| index.checked_add(u64::MAX / 2))
        .ok_or(RenderError::InvalidScore(
            "object instruction index overflow",
        ))
}

/// What [`paint_object_body`] tells of a mark it draws.
type DrawnMark<'a> =
    dyn FnMut(&Instruction, MarkGeometry, MarkContext<'_>, Option<&[crate::types::Point]>) + 'a;

/// Paint one local template into an already performed box. The template's
/// geometry receives the box transform, while mark widths and texture scales
/// keep the work's short-side unit.
///
/// The body draws what the main route (`render_attempt`) draws for the same
/// instruction: a closed arc pair's ink spread goes on its fill alone, and a
/// free line turns away from every mark drawn before it, the body's and the
/// Score's (`obstacles`, in the pixels of the paper, shared with the main route).
///
/// `drawn` is told of every mark, with the contour its fill scope cuts it to, in
/// the pixels of the paper.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_object_body(
    template: &inku_score::ObjectTemplate,
    parent: &Instruction,
    containing: crate::affine::AffineTransform,
    options: &RenderOptions,
    assignment: &std::collections::BTreeMap<String, String>,
    support: crate::support::Support,
    owner_index: usize,
    copy_index: usize,
    child_stride: usize,
    clip_policy: Option<CompatFillClipPolicy>,
    material_definitions: &mut Vec<Element>,
    surface_definitions: &mut Vec<Element>,
    // The ids every object body of this drawing has written so far.
    used_ids: &mut BTreeSet<String>,
    allowance: &mut OutputAllowance,
    body_diagnostics: &mut Vec<inku_score::ScoreExecutionDiagnostic>,
    finalized_templates: &mut std::collections::BTreeMap<
        usize,
        (inku_score::FinalizedScore, String),
    >,
    obstacles: &mut Vec<Obstacle>,
    keeps_obstacles: bool,
    scoped_touch_filter: Option<&str>,
    drawn: &mut DrawnMark<'_>,
) -> Result<Element, RenderError> {
    let (canvas, box_transform) =
        crate::object_template::object_box_transform(parent, options.canvas, containing)
            .map_err(RenderError::InvalidScore)?;
    let seed = options.render_seed.unwrap_or(0);
    let digest = crate::determinism::seed_salt_index_digest(
        seed,
        "object-copy",
        ((owner_index as i128) << 64) | (copy_index as i128),
    );
    let copy_seed = i128::from(u64::from_be_bytes(
        digest[..8].try_into().expect("digest has eight bytes"),
    ));
    let body_request = PerformanceRequest {
        score: &template.body,
        performance_seed: Some(copy_seed),
        composition_seed: options.composition_seed,
        canvas: Some(canvas),
    };
    let performed = if let Some(policy) = &template.body.resource_policy {
        let result = if template.body.uses_compact_resource_contract() {
            if let std::collections::btree_map::Entry::Vacant(entry) =
                finalized_templates.entry(template.instruction_index)
            {
                let finalized = inku_score::finalize_saved_score_with_omitted_instructions(
                    &template.body,
                    &policy.hard_policy,
                    policy.operational_budget,
                    &[],
                )
                .map_err(RenderError::ResourceAuthority)?;
                let digest = inku_score::canonical_score_digest(&template.body).map_err(|_| {
                    RenderError::ResourceAuthority(inku_score::SavedScoreResourceError {
                        owner: inku_score::SavedScoreResourceOwner::Score,
                        reason: inku_score::SavedScoreResourceFailure::InvalidContract(
                            "non-canonical Score",
                        ),
                    })
                })?;
                entry.insert((finalized, digest));
            }
            let (finalized, digest) = &finalized_templates[&template.instruction_index];
            crate::checked_performance::resolve_finalized_performance(
                body_request,
                finalized,
                digest,
                options.wild,
            )
        } else {
            resolve_checked_performance_with_resources_and_omissions(
                body_request,
                options.error_policy,
                &policy.hard_policy,
                policy.operational_budget,
                &[],
                options.wild,
            )
        };
        result.map_err(|error| match error {
            CheckedPerformanceWithResourcesError::Resources(error) => {
                RenderError::ResourceAuthority(error)
            }
            CheckedPerformanceWithResourcesError::Performance(error) => {
                RenderError::from_checked_performance(error)
            }
        })
    } else {
        resolve_checked_performance_with_wild(body_request, options.error_policy, options.wild)
            .map_err(RenderError::from_checked_performance)
    };
    let performed =
        match performed {
            Ok(performed) => performed,
            Err(RenderError::CheckedPerformance(error))
                if options.error_policy == inku_score::ScoreErrorPolicy::OmitAndContinue
                    && error.diagnostics.iter().any(|d| {
                        d.reason == inku_score::ScoreExecutionReason::NoDrawableInstructions
                    }) =>
            {
                body_diagnostics.extend(error.diagnostics.into_iter().filter(|d| {
                    d.reason != inku_score::ScoreExecutionReason::NoDrawableInstructions
                }));
                return Ok(Element::new("g"));
            }
            Err(error) => return Err(error),
        };
    if let Some(execution) = &performed.execution {
        body_diagnostics.extend(execution.diagnostics.iter().cloned());
    }
    let profile = options.svg_profile;
    let use_filters = matches!(profile, SvgProfile::Display | SvgProfile::Live);
    let oil_fill_pass_limit = crate::fills::oil_fill_pass_limit(&performed.score.instructions);
    let mark_stride = performed
        .score
        .instructions
        .iter()
        .map(|item| {
            item.arrangement.as_ref().map_or(1_usize, |arrangement| {
                match (arrangement.layout, arrangement.rows, arrangement.cols) {
                    (crate::types::Layout::Grid, Some(rows), Some(cols)) => {
                        (rows as usize).saturating_mul(cols as usize)
                    }
                    _ => arrangement.count as usize,
                }
                .max(1)
            })
        })
        .max()
        .unwrap_or(1)
        .checked_add(1)
        .ok_or(RenderError::InvalidScore("object mark index overflow"))?;
    let mark_base = copy_index
        .checked_mul(mark_stride)
        .ok_or(RenderError::InvalidScore("object mark index overflow"))?;
    let mut group = Element::new("g");
    let mut scopes = performed.fill_scopes.clone();
    for scope in &mut scopes {
        scope.prepared_region = scope
            .prepared_region
            .transformed(box_transform)
            .map_err(|_| RenderError::InvalidScore("invalid object fill boundary"))?;
    }
    let mut forest =
        FillPaintForest::with_prefix(scopes.len(), format!("object_{owner_index}_{copy_index}_"));
    // The arcs of a closed pair whose fill carries the ink spread: the arcs are not
    // spread again (as in `render_attempt`).
    let mut closed_arc_pair_spread_marks = BTreeSet::new();
    let mut edges = crate::edges::EdgeRun::default();
    let repeated = performed.repeated_sources();
    for (performed_index, (instruction, body_entry)) in
        performed.performed_instructions().enumerate()
    {
        let mut instruction_group = Element::new("g");
        let body_transform = body_entry.transform.in_pixels(canvas.unit());
        let instruction_index =
            object_index(owner_index, child_stride, body_entry.instruction_index)?;
        let context = MarkContext {
            canvas,
            clip_canvas: Some(options.canvas),
            color_map: &options.resolved_color_map,
            work_assignment: assignment,
            render_seed: Some(copy_seed),
            instruction_seed_override: body_entry.seed_override,
            instruction_index,
            mark_index: mark_base,
            wild: options.wild,
            use_filters,
            profile,
            support,
            geometry_transform: box_transform.compose(body_transform),
            oil_fill_pass_limit,
            effects: body_entry.effects,
        };
        // An instruction without an arrangement is drawn as it is, borrowed.
        let expanded: Vec<(std::borrow::Cow<'_, Instruction>, MarkEffects)> =
            if instruction.arrangement.is_some() {
                expand_arrangement(ArrangementRequest {
                    instruction,
                    placement_seed: Some(copy_seed),
                    performance_seed: Some(copy_seed),
                    canvas: Some(canvas),
                })
                .into_iter()
                .map(|copy| (std::borrow::Cow::Owned(copy.instruction), copy.effects))
                .collect()
            } else {
                vec![(std::borrow::Cow::Borrowed(instruction), body_entry.effects)]
            };
        let geometry = MarkGeometry::of(instruction)?;
        check_mark_extent(geometry, instruction, context)?;
        if expanded.len() == 1
            && let Some(follower_index) = body_entry.closed_arc_pair_follower
            && let Some(follower) = performed.score.instructions.get(follower_index)
            && let Some(follower_entry) = performed.performed.get(follower_index)
            && follower.arrangement.is_none()
            && follower.mode_ == instruction.mode_
        {
            let follower_context = MarkContext {
                instruction_seed_override: follower_entry.seed_override,
                instruction_index: object_index(
                    owner_index,
                    child_stride,
                    follower_entry.instruction_index,
                )?,
                geometry_transform: box_transform
                    .compose(follower_entry.transform.in_pixels(canvas.unit())),
                effects: follower_entry.effects,
                ..context
            };
            let follower_geometry = MarkGeometry::of(follower)?;
            check_mark_extent(follower_geometry, follower, follower_context)?;
            if let Some(mut fill) =
                render_closed_arc_pair_fill(instruction, context, follower, follower_context)?
            {
                if follower.ink_spread.is_some() {
                    closed_arc_pair_spread_marks.insert(performed_index);
                    closed_arc_pair_spread_marks.insert(follower_index);
                }
                let before = material_definitions.len();
                material_definitions.extend(accepted_fills::closed_contour_definitions(
                    follower,
                    follower_geometry,
                    follower_context,
                ));
                name_apart(
                    &mut fill,
                    &mut material_definitions[before..],
                    &mut [],
                    surface_definitions,
                    used_ids,
                );
                allowance.spend(std::iter::once(&fill).chain(&material_definitions[before..]))?;
                instruction_group.push(fill);
            }
        }
        for (body_mark_index, copy) in expanded.iter().enumerate() {
            let _sway = crate::geometry::SwayScope::enter(
                options.canvas.unit(),
                box_transform.compose(body_transform),
                expanded.len() == 1 && !repeated.contains(&body_entry.original_instruction_index),
            );
            let instruction: &Instruction = &copy.0;
            let geometry = MarkGeometry::of(instruction)?;
            let context = MarkContext {
                mark_index: mark_base
                    .checked_add(body_mark_index)
                    .ok_or(RenderError::InvalidScore("object mark index overflow"))?,
                effects: copy.1,
                instruction_seed_override: Some(context.instruction_seed_override.unwrap_or_else(
                    || crate::determinism::instruction_seed(instruction, context.render_seed),
                )),
                ..context
            };
            let (face, context) = crate::marks::outline_transform(instruction, context);
            let instruction: &Instruction = &face;
            check_mark_extent(geometry, instruction, context)?;
            crate::mix::mark(geometry, instruction, context);
            drawn(
                instruction,
                geometry,
                context,
                body_entry
                    .fill_scope_index
                    .map(|scope| scopes[scope].prepared_region.contour()),
            );
            allowance.add_mark();
            let definitions_start = (material_definitions.len(), surface_definitions.len());
            material_definitions.extend(accepted_fills::definitions(
                instruction,
                geometry,
                context,
            ));
            let fade = crate::fade_within::Field::mask(
                instruction,
                geometry,
                context,
                body_entry.line_centerline.as_deref(),
                obstacles,
            );
            let mark = render_with_edge_mask(
                instruction,
                geometry,
                context,
                body_entry.line_centerline.as_deref(),
                obstacles,
                edges.mask(
                    body_entry.original_instruction_index,
                    instruction,
                    geometry,
                    context,
                ),
            );
            if keeps_obstacles
                && let Some(obstacle) = free_line_obstacle(
                    instruction,
                    geometry,
                    context,
                    context
                        .geometry_transform
                        .in_short_side_units(canvas.unit()),
                )
            {
                obstacles.push(obstacle);
            }
            let mut own_surface = Vec::new();
            let mark = if let Some(surface) = render_surface(instruction, geometry, context) {
                let mut combined = Element::new("g");
                combined.push(mark);
                combined.push(surface.group);
                crate::surfaces::extend_definitions(&mut own_surface, surface.definitions);
                combined
            } else {
                mark
            };
            let mark = crate::fade_within::apply(mark, fade, instruction, context, "mark");
            let mut mark = if closed_arc_pair_spread_marks.contains(&performed_index) {
                mark
            } else {
                crate::ink_spread::wrap(
                    mark,
                    instruction,
                    context,
                    &[
                        material_definitions.as_slice(),
                        surface_definitions.as_slice(),
                        own_surface.as_slice(),
                    ],
                )
            };
            name_apart(
                &mut mark,
                &mut material_definitions[definitions_start.0..],
                &mut own_surface,
                surface_definitions,
                used_ids,
            );
            crate::surfaces::extend_definitions(surface_definitions, own_surface);
            allowance.spend(
                std::iter::once(&mark)
                    .chain(&material_definitions[definitions_start.0..])
                    .chain(&surface_definitions[definitions_start.1..]),
            )?;
            instruction_group.push(mark);
        }
        if instruction.weight != crate::types::Weight::TechnicalPen
            && let Some(filter_id) = scoped_touch_filter
        {
            instruction_group.set_attr("filter", format!("url(#{filter_id})"));
        }
        if scopes.is_empty() {
            group.push(instruction_group);
        } else {
            forest.push(
                instruction_group,
                performed_index,
                body_entry.fill_scope_index,
                &scopes,
            );
        }
    }
    if !scopes.is_empty() {
        let clip_policy = clip_policy.unwrap_or_else(default_clip_policy);
        let existing_definitions = material_definitions
            .iter()
            .chain(surface_definitions.iter())
            .collect::<Vec<_>>();
        let mut definitions = Vec::new();
        let (paint, diagnostics, _) = forest.finish(
            &scopes,
            profile,
            &existing_definitions,
            &mut definitions,
            clip_policy,
            &performed.performed,
            Reveal {
                limit: None,
                hidden: &[],
            },
        );
        if !diagnostics.is_empty() {
            return Err(RenderError::InvalidScore(
                "object body fill clipping failed",
            ));
        }
        allowance.spend(definitions.iter())?;
        material_definitions.extend(definitions);
        for element in paint {
            group.push(element);
        }
    }
    Ok(group)
}

/// Two copies of a word can reach one mark number, so the second mark that
/// would define an id again takes a suffix, on the id and on its references.
/// A definition two marks share by design is equal in both and keeps its id.
fn name_apart(
    mark: &mut Element,
    material: &mut [Element],
    own_surface: &mut [Element],
    surface_definitions: &[Element],
    used_ids: &mut BTreeSet<String>,
) {
    let mut ids = BTreeSet::new();
    mark.collect_ids(&mut ids);
    for definition in material.iter().chain(own_surface.iter()) {
        definition.collect_ids(&mut ids);
    }
    let clash = ids
        .iter()
        .filter(|id| used_ids.contains(id.as_str()))
        .filter(|id| {
            own_surface
                .iter()
                .find(|definition| definition.attribute("id") == Some(id.as_str()))
                .is_none_or(|definition| !surface_definitions.contains(definition))
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    if !clash.is_empty() {
        let mut number = 1;
        while clash
            .iter()
            .any(|id| used_ids.contains(&format!("{id}-w{number}")))
        {
            number += 1;
        }
        let suffix = format!("-w{number}");
        mark.rename_ids(&clash, &suffix);
        for definition in material.iter_mut().chain(own_surface.iter_mut()) {
            definition.rename_ids(&clash, &suffix);
        }
        for id in &clash {
            ids.remove(id);
            ids.insert(format!("{id}{suffix}"));
        }
    }
    used_ids.extend(ids);
}

/// The weights whose texture filter a document defines once, when it draws with them.
pub(crate) const TEXTURE_FILTER_WEIGHTS: [crate::types::Weight; 6] = [
    crate::types::Weight::Pencil,
    crate::types::Weight::Crayon,
    crate::types::Weight::Chalk,
    crate::types::Weight::BrushThick,
    // The drypoint's (and the etching's) filter is written by no mark: the
    // general branch of `with_texture_filter` leaves it out (render engine 111).
    crate::types::Weight::BrushThin,
    crate::types::Weight::Pen,
];

/// The Compat cutting limits of an entry that receives no host authority.
pub(crate) fn default_clip_policy() -> CompatFillClipPolicy {
    CompatFillClipPolicy {
        tolerance_pixels: 0.1,
        limits: ClipLimits {
            max_nodes: 50_000,
            max_path_elements: 200_000,
            max_flattened_points: 200_000,
            max_work: 10_000_000,
            max_output_vertices: 200_000,
        },
    }
}

/// The most a Compat export may add to the SVG of one instruction's cuts: of
/// its scraping, and apart from it, of the reserves over it.
const CUT_GROWTH_LIMIT: i64 = 512 * 1024;

/// What the Compat cuts of one instruction's marks have left to spend, of its
/// scraping or of the reserves over it: the limits of the cut and the bytes
/// they may still add.
struct CutBudget {
    limits: ClipLimits,
    growth: i64,
}

impl CutBudget {
    fn new(limits: ClipLimits) -> Self {
        Self { limits, growth: 0 }
    }
}

/// Cut a mark with `cutter` if what is left of the budget pays for it, and
/// charge it. A cut that is refused (its estimate is over the budget, it is
/// not supported, or it would add too many bytes) charges nothing and numbers
/// nothing. `drawn_len` is the size the mark had before any cut.
#[allow(clippy::too_many_arguments)]
fn try_cut(
    element: &Element,
    cutter: &Cutter,
    definitions: &[&Element],
    id_prefix: &str,
    serial: &mut usize,
    tolerance: f64,
    drawn_len: usize,
    budget: &mut CutBudget,
) -> Result<Element, crate::types::CutKeptReason> {
    let mut trial = budget.limits;
    let mut trial_serial = *serial;
    let cut = cut_element_refs(
        element,
        cutter,
        definitions.iter().copied(),
        ClipOptions {
            tolerance,
            id_prefix,
            limits: trial,
        },
        &mut trial,
        &mut trial_serial,
    )
    .map_err(|error| cut_kept_reason(&error))?;
    let growth = cut.unescaped_len() as i64 - drawn_len as i64;
    if budget.growth + growth > CUT_GROWTH_LIMIT {
        return Err(crate::types::CutKeptReason::Bytes);
    }
    budget.limits = trial;
    budget.growth += growth;
    *serial = trial_serial;
    Ok(cut)
}

/// What the plain shape of a mark is drawn from when the reserves cannot be
/// cut out of the mark as drawn, and the bands of its scraping, which cut its
/// plain shape too.
struct PlainSource<'a> {
    geometry: MarkGeometry,
    instruction: &'a Instruction,
    context: MarkContext<'a>,
    bands: Option<Cutter>,
}

/// The second tier of a Compat cut (of a scraping or of the reserves): the
/// mark's plain shape as one path in its colour, with the opacity of `drawn`,
/// the mark as it was drawn. No grain and no bleed.
fn plain_mark(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
    drawn: &Element,
) -> Option<Element> {
    let outline = plain_outline(geometry, instruction, context)?;
    let colour = crate::palette::resolve_color(
        instruction.color,
        instruction.color_hint.as_deref(),
        context.color_map,
        context.work_assignment,
    );
    let mut plain = Element::new("path")
        .attr("d", crate::svg::closed_polyline_path(&outline))
        .attr("fill", colour);
    if let Some(opacity) = drawn.attribute("opacity") {
        plain.set_attr("opacity", opacity);
    }
    Some(plain)
}

/// The plain shape of a mark in pixels, for the second tier of a Compat cut:
/// the outline its surface fills, or for a line the centreline made as thick as
/// the line.
fn plain_outline(
    geometry: MarkGeometry,
    instruction: &Instruction,
    context: MarkContext<'_>,
) -> Option<Vec<crate::types::Point>> {
    if !instruction.is_outline_face()
        && let MarkGeometry::Line { from, to } | MarkGeometry::FreeLine { from, to } = geometry
    {
        let end = |point| {
            crate::marks::geometry_point(
                instruction,
                context,
                crate::geometry::point_to_pixels(point, context.canvas),
            )
        };
        let (from, to) = (end(from), end(to));
        let half = crate::marks::mark_width(instruction, context.canvas) / 2.0;
        let length = (to.x - from.x).dhypot(to.y - from.y);
        if length <= 0.0 || !length.is_finite() {
            return None;
        }
        let (nx, ny) = (
            -(to.y - from.y) / length * half,
            (to.x - from.x) / length * half,
        );
        return Some(vec![
            crate::types::Point::new(from.x + nx, from.y + ny),
            crate::types::Point::new(to.x + nx, to.y + ny),
            crate::types::Point::new(to.x - nx, to.y - ny),
            crate::types::Point::new(from.x - nx, from.y - ny),
        ]);
    }
    let mut contour = crate::surface_geometry::surface_contour(geometry, instruction, context)?;
    if context.geometry_transform.is_identity() {
        for point in &mut contour {
            *point = crate::marks::rotated_instruction_point(instruction, context, *point);
        }
    }
    Some(contour)
}

/// Which limit a failed Compat cut ran into.
fn cut_kept_reason(error: &ClipError) -> crate::types::CutKeptReason {
    use crate::types::CutKeptReason::{Nodes, Unsupported, Vertices, Work};
    match error {
        ClipError::LimitExceeded(name) => match *name {
            "nodes" | "tree depth" => Nodes,
            "path elements" | "stroke elements" | "flattened points" | "output vertices" => {
                Vertices
            }
            _ => Work,
        },
        _ => Unsupported,
    }
}

/// Absolute maxima for [`render`], the entry that receives no host authority.
///
/// Its hosts coerce a legacy Score to their own limits first. The Server lets
/// an administrator raise each limit to at most 100,000 (a typo guard), so
/// marks and instructions stop there. Anchors and groups stop at 4,096, the
/// Server's maximum for anchors and transform groups in new works, because
/// scheduling compares every pair of groups with their anchor lists. Only the
/// dimensions that legacy demand counts are bounded.
fn absolute_render_policy() -> inku_score::HardResourcePolicy {
    let maximum = inku_score::ResourceDemand {
        logical_objects: u64::MAX,
        primitive_marks: 100_000,
        object_templates: 100_000,
        maximum_per_template_primitive_marks: u64::MAX,
        maximum_resolved_count: u64::MAX,
        template_nodes: u64::MAX,
        anchor_instances: 4_096,
        transform_instances: 4_096,
        placement_instances: 4_096,
        fill_instances: 4_096,
    };
    inku_score::HardResourcePolicy {
        identity: "inku.render.absolute.v1".to_owned(),
        budget: inku_score::ResourceBudget { maximum },
    }
}

/// Render a canonical Score through the complete portable request boundary.
///
/// This entry takes no host resource authority. Its hosts coerce the Score to
/// their limits first, and it refuses only what no host limit allows (an
/// arrangement count of 4.3 billion kept it computing positions for more than
/// 20 minutes). Untrusted Scores go through [`render_with_resources`].
pub fn render(request: RenderRequest) -> Result<RenderOutput, RenderError> {
    render_with_allowance(request, OutputAllowance::default())
}

/// Render with a host's final SVG ceiling and minimum intermediate allowance.
/// This runtime value never changes the Score, options or metadata.
pub fn render_with_svg_limit(
    request: RenderRequest,
    max_svg_bytes: usize,
) -> Result<RenderOutput, RenderError> {
    let result = render_with_allowance(
        request,
        OutputAllowance::default().with_minimum_base(max_svg_bytes),
    );
    finish_svg_limit(result, max_svg_bytes)
}

/// Apply the final UTF-8 ceiling and identify an intermediate budget refusal.
pub fn finish_svg_limit(
    result: Result<RenderOutput, RenderError>,
    limit: usize,
) -> Result<RenderOutput, RenderError> {
    match result {
        Ok(output) => {
            check_svg_limit(&output.svg, limit)?;
            Ok(output)
        }
        Err(RenderError::OutputTooLarge { .. }) => Err(RenderError::SvgOutputTooLarge {
            limit_bytes: limit,
            measured: "intermediate",
        }),
        other => other,
    }
}

pub fn check_svg_limit(svg: &str, limit: usize) -> Result<(), RenderError> {
    if svg.len() > limit {
        Err(RenderError::SvgOutputTooLarge {
            limit_bytes: limit,
            measured: "final",
        })
    } else {
        Ok(())
    }
}

/// Structured refusal for limited binding entry points.
pub fn svg_limit_refusal(error: &RenderError) -> Option<serde_json::Value> {
    match error {
        RenderError::SvgOutputTooLarge {
            limit_bytes,
            measured,
        } => Some(serde_json::json!({
            "error": "svg_output_too_large", "limit_bytes": limit_bytes,
            "measured": measured, "message": error.to_string()
        })),
        _ => None,
    }
}

fn render_with_allowance(
    request: RenderRequest,
    allowance: OutputAllowance,
) -> Result<RenderOutput, RenderError> {
    validate_request(&request)?;
    let absolute = absolute_render_policy();
    inku_score::check_legacy_resource_demand(
        &request.score,
        &absolute,
        inku_score::OperationalResourceBudget(absolute.budget),
    )
    .map_err(RenderError::ResourceAuthority)?;
    render_impl(request, None, &[], allowance, None)
}

/// Render a typed Score with independently authorized resource policies.
/// The saved snapshot is checked against these authorities before expansion.
pub fn render_with_resources(
    request: RenderRequest,
    hard_policy: &inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip_policy: CompatFillClipPolicy,
) -> Result<RenderOutput, RenderError> {
    render_with_resources_and_allowance(
        request,
        hard_policy,
        operational_budget,
        clip_policy,
        OutputAllowance::default(),
        None,
        &[],
        None,
    )
}

/// Keep resource authority while allowing a host's final SVG ceiling to fit.
/// The minimum allowance is local to this call and is not a render identity.
pub fn render_with_resources_and_svg_limit(
    request: RenderRequest,
    hard_policy: &inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip_policy: CompatFillClipPolicy,
    max_svg_bytes: usize,
) -> Result<RenderOutput, RenderError> {
    render_with_resources_and_allowance(
        request,
        hard_policy,
        operational_budget,
        clip_policy,
        OutputAllowance::default().with_minimum_base(max_svg_bytes),
        None,
        &[],
        None,
    )
}

/// Render a saved Score, drawing nothing for the instructions in `hidden`.
///
/// The hidden instructions are performed with the rest, so every group, anchor
/// and relation that names one still holds; only their marks are left out. A
/// reader that could not read an instruction leaves a placeholder in its place
/// and hides it here. `max_svg_bytes` is the host's SVG ceiling, as in
/// [`render_with_resources_and_svg_limit`].
pub fn render_with_resources_hiding(
    request: RenderRequest,
    hard_policy: &inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip_policy: CompatFillClipPolicy,
    max_svg_bytes: Option<usize>,
    hidden: &[usize],
) -> Result<RenderOutput, RenderError> {
    let allowance = match max_svg_bytes {
        Some(maximum) => OutputAllowance::default().with_minimum_base(maximum),
        None => OutputAllowance::default(),
    };
    render_with_resources_and_allowance(
        request,
        hard_policy,
        operational_budget,
        clip_policy,
        allowance,
        None,
        hidden,
        None,
    )
}

/// One of the three pictures a work is split into while things of it are held:
/// what is painted before the first held mark, the held marks, and the rest.
/// Laid over each other in this order they make the whole picture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LayerPart {
    /// The background, the ground, and the marks painted before the first held one.
    Below,
    /// The held marks alone, on nothing.
    Held,
    /// The other marks painted after the first held one, the plate tone and the
    /// presence layer, on nothing.
    Above,
}

/// The instructions held and the part of the picture asked for.
#[derive(Clone, Copy)]
struct Layer<'a> {
    held: &'a [usize],
    part: LayerPart,
}

/// Render one part of a saved Score's picture, split at the instructions in
/// `held`. `hidden` is as in [`render_with_resources_hiding`]: those are in no part.
///
/// The parts follow the order the marks are painted in, in which carving comes
/// last. Every instruction counts as it does in the whole picture (the colours
/// mixed, the oil paint's passes, the reserves), so a part shows its marks as the
/// whole does. `None` when the part draws nothing; `Below` always draws.
#[allow(clippy::too_many_arguments)]
pub fn render_layer_with_resources(
    request: RenderRequest,
    hard_policy: &inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip_policy: CompatFillClipPolicy,
    max_svg_bytes: Option<usize>,
    hidden: &[usize],
    held: &[usize],
    part: LayerPart,
) -> Result<Option<RenderOutput>, RenderError> {
    let allowance = match max_svg_bytes {
        Some(maximum) => OutputAllowance::default().with_minimum_base(maximum),
        None => OutputAllowance::default(),
    };
    render_with_resources_and_allowance(
        request,
        hard_policy,
        operational_budget,
        clip_policy,
        allowance,
        None,
        hidden,
        Some(Layer { held, part }),
    )
    .map(|output| (!output.svg.is_empty()).then_some(output))
}

/// Render the full resolved Score while revealing only the first source instructions.
pub fn render_instruction_prefix_with_resources(
    request: RenderRequest,
    hard_policy: &inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip_policy: CompatFillClipPolicy,
    instruction_limit: usize,
) -> Result<RenderOutput, RenderError> {
    render_with_resources_and_allowance(
        request,
        hard_policy,
        operational_budget,
        clip_policy,
        OutputAllowance::default(),
        Some(instruction_limit),
        &[],
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_with_resources_and_allowance(
    request: RenderRequest,
    hard_policy: &inku_score::HardResourcePolicy,
    operational_budget: inku_score::OperationalResourceBudget,
    clip_policy: CompatFillClipPolicy,
    allowance: OutputAllowance,
    instruction_limit: Option<usize>,
    hidden: &[usize],
    layer: Option<Layer<'_>>,
) -> Result<RenderOutput, RenderError> {
    let mut request = request;
    let version_warning = settle_version(&mut request.score);
    validate_request(&request)?;
    let mut omitted = std::collections::BTreeMap::new();
    // The Score does not change between attempts, so what is computed from it
    // alone (its digest, its templates' finalized bodies) is kept for a retry.
    let mut digests = ScoreDigests {
        version_warning: Some(version_warning),
        ..ScoreDigests::default()
    };
    loop {
        let excluded = omitted.keys().copied().collect::<Vec<_>>();
        let mut output = render_attempt(
            request.clone(),
            Some((hard_policy, operational_budget, clip_policy)),
            &excluded,
            allowance,
            instruction_limit,
            hidden,
            layer,
            &mut digests,
        )?;
        let mut changed = false;
        if let Some(execution) = &mut output.metadata.execution {
            for diagnostic in &execution.diagnostics {
                if matches!(
                    diagnostic.reason,
                    inku_score::ScoreExecutionReason::FillClipUnsupported
                        | inku_score::ScoreExecutionReason::FillClipLimitExceeded
                ) && let std::collections::btree_map::Entry::Vacant(entry) =
                    omitted.entry(diagnostic.instruction_index)
                {
                    entry.insert(diagnostic.clone());
                    changed = true;
                }
            }
            if !changed {
                execution.diagnostics.extend(omitted.into_values());
                return Ok(output);
            }
        } else {
            return Ok(output);
        }
        // Each retry removes at least one complete atomic source/group. Reuse
        // the saved recipes and owner seeds to resolve relations without that
        // target, rather than leaving a prior translation toward missing paint.
    }
}

/// Perform the Score, draw every performed instruction, then assemble layers.
///
/// Performance resolves groups and relations first. Each performed
/// instruction then expands its arrangement and draws its marks; fill scopes
/// are clipped as a whole afterwards, with `omitted_instructions` excluded by
/// the caller's retry. Plate tone, presence and ground complete the layers,
/// and the document is serialized once. Every mark's extent is checked before
/// it is drawn, and what it draws is charged to `allowance`.
fn render_impl(
    request: RenderRequest,
    resources: Option<(
        &inku_score::HardResourcePolicy,
        inku_score::OperationalResourceBudget,
        CompatFillClipPolicy,
    )>,
    omitted_instructions: &[usize],
    allowance: OutputAllowance,
    instruction_limit: Option<usize>,
) -> Result<RenderOutput, RenderError> {
    render_attempt(
        request,
        resources,
        omitted_instructions,
        allowance,
        instruction_limit,
        &[],
        None,
        &mut ScoreDigests::default(),
    )
}

/// Which instructions a render shows: those before `limit`, and not the ones in
/// `hidden`. The others are performed all the same.
#[derive(Clone, Copy)]
pub(crate) struct Reveal<'a> {
    pub(crate) limit: Option<usize>,
    pub(crate) hidden: &'a [usize],
}

impl Reveal<'_> {
    pub(crate) fn shows(self, original_instruction_index: usize) -> bool {
        self.limit
            .is_none_or(|limit| original_instruction_index < limit)
            && !self.hidden.contains(&original_instruction_index)
    }
}

/// What the attempts of one render compute from the Score alone: the canonical
/// digest of the request's Score, and each compact object template's finalized
/// body with its digest (finalized with nothing omitted, so the body alone
/// decides it).
#[derive(Default)]
struct ScoreDigests {
    /// What to warn of the Score's version, when the render settled it before
    /// the attempts (`Some`); `None` reads it from the Score being drawn.
    version_warning: Option<Option<crate::types::RenderWarning>>,
    input: Option<String>,
    templates: std::collections::BTreeMap<usize, (inku_score::FinalizedScore, String)>,
}

/// With `layer`, only that part is drawn; its SVG is empty when it draws nothing.
#[allow(clippy::too_many_arguments)]
fn render_attempt(
    mut request: RenderRequest,
    resources: Option<(
        &inku_score::HardResourcePolicy,
        inku_score::OperationalResourceBudget,
        CompatFillClipPolicy,
    )>,
    omitted_instructions: &[usize],
    mut allowance: OutputAllowance,
    instruction_limit: Option<usize>,
    hidden: &[usize],
    layer: Option<Layer<'_>>,
    digests: &mut ScoreDigests,
) -> Result<RenderOutput, RenderError> {
    let reveal = Reveal {
        limit: instruction_limit,
        hidden,
    };
    let invalid_colors =
        crate::palette::sanitize_color_map(&mut request.options.resolved_color_map);
    // The paper keeps the document, background and ground; a fitted Score's
    // marks are drawn in its frame's canvas from here on.
    let paper = request.options.canvas;
    if let Some(frame) = fitted_canvas(&request.score, paper) {
        request.options.canvas = frame;
    }
    let profile = request.options.svg_profile;
    let assignment = work_color_assignment(
        &request.options.resolved_color_map,
        request.options.render_seed,
        request.options.catalog_id.as_deref(),
    );
    let background = background_color(&request, &assignment);
    let performance_request = PerformanceRequest {
        score: &request.score,
        performance_seed: request.options.render_seed,
        composition_seed: request.options.composition_seed,
        canvas: Some(request.options.canvas),
    };
    let mut performance = match resources {
        Some((hard, operational, _)) => resolve_checked_performance_with_cached_digest(
            performance_request,
            request.options.error_policy,
            hard,
            operational,
            omitted_instructions,
            request.options.wild,
            &mut digests.input,
        )
        .map_err(|error| match error {
            CheckedPerformanceWithResourcesError::Resources(error) => {
                RenderError::ResourceAuthority(error)
            }
            CheckedPerformanceWithResourcesError::Performance(error) => {
                RenderError::from_checked_performance(error)
            }
        }),
        None => resolve_checked_performance_with_wild(
            performance_request,
            request.options.error_policy,
            request.options.wild,
        )
        .map_err(RenderError::from_checked_performance),
    }?;
    let ground = canvas_ground(&performance.score);
    let support = ground.as_ref().map_or(DEFAULT_SUPPORT, |ground| {
        support_for_ground(ground.material)
    });
    // The making processes (相の筆). An arc of a closed pair drops its word, and
    // the pair is drawn as it is without it.
    let compat = profile == SvgProfile::Compat;
    let mut process_warnings: Vec<crate::types::RenderWarning> = Vec::new();
    let mut pair_dropped = BTreeSet::new();
    for (leader, follower) in process::arc_pairs_dropping_process(&performance) {
        pair_dropped.insert(leader);
        pair_dropped.insert(follower);
        let performed = &performance.performed[leader];
        if reveal.shows(performed.original_instruction_index) {
            let named = if performance.score.instructions[leader].process.is_some() {
                performed.original_instruction_index
            } else {
                performance.performed[follower].original_instruction_index
            };
            process_warnings.push(crate::types::RenderWarning::ProcessDroppedOnArcPair {
                instruction_index: named,
            });
        }
    }
    let process_of = |performed_index: usize, instruction: &Instruction| {
        process::effective(instruction, pair_dropped.contains(&performed_index))
    };
    // The reserves (塗り残し) are drawn nowhere, so the four whole-work scans
    // (the colours mixed, the oil paint's passes, the print's plate tone and
    // the texture filters) pass over every other instruction.
    let scanned_instructions: std::borrow::Cow<'_, [Instruction]> = if performance
        .score
        .instructions
        .iter()
        .enumerate()
        .any(|(index, instruction)| process_of(index, instruction) == Some(Process::Reserved))
    {
        std::borrow::Cow::Owned(
            performance
                .score
                .instructions
                .iter()
                .enumerate()
                .filter(|(index, instruction)| {
                    process_of(*index, instruction) != Some(Process::Reserved)
                })
                .map(|(_, instruction)| instruction.clone())
                .collect(),
        )
    } else {
        std::borrow::Cow::Borrowed(performance.score.instructions.as_slice())
    };
    let oil_fill_pass_limit = crate::fills::oil_fill_pass_limit(&scanned_instructions);
    let _mix = crate::mix::Scope::enter(
        request.options.canvas.unit(),
        scanned_instructions.iter().chain(
            performance
                .score
                .object_templates
                .iter()
                .flat_map(|t| t.body.instructions.iter()),
        ),
    );
    let mut ordered = performance
        .performed_instructions()
        .enumerate()
        .collect::<Vec<_>>();
    // Carve marks remove paint, so they follow every additive mark. The sort is
    // stable, so each part keeps its performed order.
    ordered.sort_by_key(|(_, (instruction, _))| instruction.mode_ == InstructionMode::Carve);
    // A reserve cuts the marks of every part, so the reserves are gathered by
    // what the whole picture shows and the marks by what this part does.
    let whole = reveal;
    let outside: Vec<usize>;
    let reveal = match layer {
        None => reveal,
        Some(layer) => {
            let originals = || {
                ordered
                    .iter()
                    .map(|(_, (_, performed))| performed.original_instruction_index)
            };
            let first = originals()
                .position(|index| layer.held.contains(&index))
                .unwrap_or(ordered.len());
            outside = originals()
                .enumerate()
                .filter(|(at, index)| {
                    let part = match layer.held.contains(index) {
                        true => LayerPart::Held,
                        false if *at < first => LayerPart::Below,
                        false => LayerPart::Above,
                    };
                    part != layer.part
                })
                .map(|(_, index)| index)
                .chain(hidden.iter().copied())
                .collect();
            Reveal {
                limit: instruction_limit,
                hidden: &outside,
            }
        }
    };
    let draws_paper = layer.is_none_or(|layer| layer.part == LayerPart::Below);
    let draws_top = layer.is_none_or(|layer| layer.part == LayerPart::Above);
    let placement_seed = request
        .options
        .composition_seed
        .or(request.options.render_seed);
    let structured = profile != SvgProfile::Display;
    let mut content = Element::new("g").attr("id", "layer_10_content");
    let has_fill_scopes = !performance.fill_scopes.is_empty();
    let mut fill_forest = FillPaintForest::new(performance.fill_scopes.len());
    let mut scoped_touch_filter = None;
    let use_filters = matches!(profile, SvgProfile::Display | SvgProfile::Live);
    let has_technical_pen = scanned_instructions
        .iter()
        .chain(
            performance
                .score
                .object_templates
                .iter()
                .flat_map(|template| template.body.instructions.iter()),
        )
        .any(|instruction| instruction.weight == crate::types::Weight::TechnicalPen);
    let has_other_tool =
        performance
            .score
            .instructions
            .iter()
            .enumerate()
            .any(|(index, instruction)| {
                instruction.weight != crate::types::Weight::TechnicalPen
                    && !performance
                        .score
                        .object_templates
                        .iter()
                        .any(|template| template.instruction_index == index)
            })
            || performance
                .score
                .object_templates
                .iter()
                .flat_map(|template| template.body.instructions.iter())
                .any(|instruction| instruction.weight != crate::types::Weight::TechnicalPen);
    let mut material_definitions = Vec::new();
    if use_filters {
        for weight in TEXTURE_FILTER_WEIGHTS {
            if scanned_instructions
                .iter()
                .chain(
                    performance
                        .score
                        .object_templates
                        .iter()
                        .flat_map(|template| template.body.instructions.iter()),
                )
                .any(|instruction| crate::marks::drawn_as(instruction.weight) == weight)
                && let Some(filter) = texture_filter(weight, request.options.canvas)
            {
                material_definitions.push(filter);
            }
        }
        if let Some(seed) = request.options.render_seed
            && (!has_technical_pen || has_other_tool)
        {
            if profile == SvgProfile::Live || has_technical_pen {
                // A host draws each instruction group on its own, and a group
                // drawn alone does not inherit its ancestors' filters.
                let (filter_id, filter) = performance_touch_filter(seed, request.options.canvas);
                scoped_touch_filter = Some(filter_id);
                material_definitions.push(filter);
            } else {
                let (filter_id, filter) = performance_touch_filter(seed, request.options.canvas);
                if has_fill_scopes {
                    scoped_touch_filter = Some(filter_id.clone());
                } else {
                    content.set_attr("filter", format!("url(#{filter_id})"));
                }
                material_definitions.push(filter);
            }
        }
    }
    if profile != SvgProfile::Compat {
        for weight in accepted_fills::BRUSH_TILE_WEIGHTS {
            if scanned_instructions
                .iter()
                .chain(
                    performance
                        .score
                        .object_templates
                        .iter()
                        .flat_map(|template| template.body.instructions.iter()),
                )
                .any(|instruction| accepted_fills::uses_brush_tile(instruction, weight))
                && let Some(tile) = accepted_fills::brush_tile_definition(weight)
            {
                material_definitions.push(tile);
            }
        }
    }
    let mut surface_definitions = Vec::new();
    let object_templates = request
        .score
        .object_templates
        .iter()
        .map(|template| (template.instruction_index, template))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut object_ids = BTreeSet::new();
    let child_stride = request
        .score
        .object_templates
        .iter()
        .map(|item| item.body.instructions.len())
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(RenderError::InvalidScore("object index overflow"))?;
    let mut closed_arc_pair_spread_marks = BTreeSet::new();
    let mut first_non_finite = None;
    // The boxes of the marks drawn so far that are not lines: each free line
    // turns away from those drawn before it (I-715). Only a Score with a free
    // line keeps them, so every other work draws as before.
    let keeps_obstacles = performance.score.uses_free_line()
        || performance
            .score
            .object_templates
            .iter()
            .any(|template| template.body.uses_free_line());
    let mut obstacles: Vec<Obstacle> = Vec::new();
    let mut object_diagnostics = Vec::new();
    // The reserves that are shown, melted into one mask (PRODUCT-PLAN 5-2).
    // Hidden reserves (past a frame's limit) are not gathered: no definition
    // and no reference of theirs is written.
    let mut reserve_first: Option<usize> = None;
    let mut reserve_used = false;
    let (reserve, reserve_too_complex): (Option<ReserveUnion>, bool) = {
        let mut contours = Vec::new();
        let mut nonzero = Vec::new();
        let mut owners = Vec::new();
        for (performed_index, (instruction, performed)) in ordered.iter() {
            if process_of(*performed_index, instruction) != Some(Process::Reserved)
                || !whole.shows(performed.original_instruction_index)
            {
                continue;
            }
            reserve_first.get_or_insert(performed.original_instruction_index);
            for (mark_index, copy) in expanded_marks(
                instruction,
                performed.effects,
                placement_seed,
                request.options.render_seed,
                request.options.canvas,
            )
            .iter()
            .enumerate()
            {
                let single: &Instruction = &copy.0;
                let geometry = MarkGeometry::of(single)?;
                let context = MarkContext {
                    canvas: request.options.canvas,
                    clip_canvas: None,
                    color_map: &request.options.resolved_color_map,
                    work_assignment: &assignment,
                    render_seed: request.options.render_seed,
                    instruction_seed_override: Some(performed.seed_override.unwrap_or_else(|| {
                        crate::determinism::instruction_seed(single, request.options.render_seed)
                    })),
                    instruction_index: performed.instruction_index as u64,
                    mark_index,
                    wild: request.options.wild,
                    use_filters,
                    profile,
                    support,
                    geometry_transform: performed
                        .transform
                        .in_pixels(request.options.canvas.unit()),
                    oil_fill_pass_limit,
                    effects: copy.1,
                };
                let (face, context) = crate::marks::outline_transform(single, context);
                let single: &Instruction = &face;
                if let Some(mut contour) =
                    crate::surface_geometry::stated_contour(geometry, single, context)
                {
                    if context.geometry_transform.is_identity() {
                        for point in &mut contour {
                            *point =
                                crate::marks::rotated_instruction_point(single, context, *point);
                        }
                    }
                    contours.push(contour);
                    nonzero.push(single.is_outline_face());
                    owners.push(performed.original_instruction_index);
                }
            }
        }
        let (reserve, too_complex) = ReserveUnion::from_contours(&contours, &nonzero);
        // One warning for each cluster of reserves that could not be melted,
        // naming the first of them.
        for &contour in &too_complex {
            process_warnings.push(crate::types::RenderWarning::ProcessReserveTooComplex {
                instruction_index: owners[contour],
            });
        }
        (reserve, !too_complex.is_empty())
    };
    let reserve_region = process::mask_region(request.options.canvas.paper());
    // A Display export has no instruction groups; a work with a reserve groups
    // each instruction's marks, so the mask can go on the ones it meets.
    let display_group = (reserve.is_some() || has_technical_pen) && !structured && !has_fill_scopes;
    let mut scrape_warned = BTreeSet::new();
    // What a Compat cut of the scraped marks of one instruction has spent: one
    // budget for all of its marks, its copies and its takes.
    let mut scrape_budgets: std::collections::BTreeMap<usize, CutBudget> =
        std::collections::BTreeMap::new();
    let mut scrape_kept_warned = BTreeSet::new();
    let mut covers_warned = BTreeSet::new();
    // A Compat export has no masks: it cuts the paint itself, within the
    // limits the host gave its fill clipping (or the defaults).
    let cut_policy = resources
        .map(|(_, _, clip)| clip)
        .unwrap_or_else(default_clip_policy);
    let reserve_cutter = if compat {
        reserve.as_ref().map(ReserveUnion::cutter)
    } else {
        None
    };
    // What the Compat cuts of the reserves out of one instruction's marks have
    // spent: one budget for all of its marks, its copies and its takes, apart
    // from the budget of its scraping.
    let mut reserve_budgets: std::collections::BTreeMap<usize, CutBudget> =
        std::collections::BTreeMap::new();
    let mut reserve_kept_warned = BTreeSet::new();
    // A mark had the reserves cut out of its plain shape (tier 2).
    let mut reserve_plain_used = false;
    // In Display, keep each continuous run of other tools under one filter.
    // A reserve mask stays inside that run, so it is applied before displacement.
    let segmented_display = has_technical_pen && !structured && !has_fill_scopes;
    let mut touch_segment: Option<Element> = None;
    let mut edges = crate::edges::EdgeRun::default();
    let repeated = performance.repeated_sources();
    for (performed_index, (instruction, performed)) in ordered {
        let visible = reveal.shows(performed.original_instruction_index);
        let instruction_index = performed.instruction_index;
        if process_of(performed_index, instruction) == Some(Process::Reserved)
            && !object_templates.contains_key(&performed.original_instruction_index)
        {
            // A reserve leaves its place bare: no mark and no group.
            continue;
        }
        let non_finite_before = crate::svg::non_finite_writes();
        let instruction_seed_override = performed.seed_override;
        let instruction_transform = performed.transform;
        let fill_scope = performed.fill_scope_index;
        let line_centerline = performed.line_centerline.as_deref();
        // An instruction without an arrangement is drawn as it is, borrowed.
        let expanded = expanded_marks(
            instruction,
            performed.effects,
            placement_seed,
            request.options.render_seed,
            request.options.canvas,
        );
        let mut instruction_group = Element::new("g");
        if structured {
            instruction_group.set_attr("id", instruction_id(instruction, instruction_index));
        }
        // For each child of the group in a Compat export with reserves, what
        // its plain shape is drawn from (a mark), or nothing (a pair's fill or
        // an object's body).
        let mut plain_sources: Vec<Option<PlainSource<'_>>> = Vec::new();
        // The box the instruction's marks fill, for the reserves' mask.
        let mut group_box: Option<(f64, f64, f64, f64)> = None;
        let mut group_unknown = false;
        if expanded.len() == 1
            && let Some(follower_performed_index) = performed.closed_arc_pair_follower
            && let Some(follower) = performance.score.instructions.get(follower_performed_index)
            && let Some(follower_performed) = performance.performed.get(follower_performed_index)
            && follower.arrangement.is_none()
            && follower.mode_ == instruction.mode_
            && follower_performed.fill_scope_index == fill_scope
        {
            let first_context = MarkContext {
                canvas: request.options.canvas,
                clip_canvas: None,
                color_map: &request.options.resolved_color_map,
                work_assignment: &assignment,
                render_seed: request.options.render_seed,
                instruction_seed_override,
                instruction_index: instruction_index as u64,
                mark_index: 0,
                wild: request.options.wild,
                use_filters,
                profile,
                support,
                geometry_transform: instruction_transform.in_pixels(request.options.canvas.unit()),
                oil_fill_pass_limit,
                effects: performed.effects,
            };
            let follower_context = MarkContext {
                instruction_seed_override: follower_performed.seed_override,
                instruction_index: follower_performed.instruction_index as u64,
                geometry_transform: follower_performed
                    .transform
                    .in_pixels(request.options.canvas.unit()),
                effects: follower_performed.effects,
                ..first_context
            };
            // Both extents are checked before either Arc is drawn. An Arc
            // missing a field has no extent to check; drawing refuses it.
            for (arc, arc_context) in [(instruction, first_context), (follower, follower_context)] {
                if let Ok(geometry) = MarkGeometry::of(arc) {
                    check_mark_extent(geometry, arc, arc_context)?;
                }
            }
            if let Some(fill) =
                render_closed_arc_pair_fill(instruction, first_context, follower, follower_context)?
            {
                if follower.ink_spread.is_some() {
                    closed_arc_pair_spread_marks.insert(performed_index);
                    closed_arc_pair_spread_marks.insert(follower_performed_index);
                }
                let definitions_start = material_definitions.len();
                // The pair fill has read the follower's Arc, so its geometry is there.
                material_definitions.extend(accepted_fills::closed_contour_definitions(
                    follower,
                    MarkGeometry::of(follower)?,
                    follower_context,
                ));
                allowance.spend(
                    std::iter::once(&fill).chain(&material_definitions[definitions_start..]),
                )?;
                group_unknown = true;
                if structured || has_fill_scopes || display_group {
                    instruction_group.push(fill);
                    if reserve_cutter.is_some() {
                        plain_sources.push(None);
                    }
                } else if visible {
                    content.push(fill);
                }
            }
        }
        for (mark_index, copy) in expanded.iter().enumerate() {
            let _sway = crate::geometry::SwayScope::enter(
                request.options.canvas.unit(),
                instruction_transform,
                expanded.len() == 1 && !repeated.contains(&performed.original_instruction_index),
            );
            let single: &Instruction = &copy.0;
            if let Some(template) = object_templates.get(&performed.original_instruction_index) {
                let mut body_diagnostics = Vec::new();
                let body = paint_object_body(
                    template,
                    single,
                    instruction_transform.in_pixels(request.options.canvas.unit()),
                    &request.options,
                    &assignment,
                    support,
                    instruction_index,
                    mark_index,
                    child_stride,
                    resources.map(|(_, _, clip)| clip),
                    &mut material_definitions,
                    &mut surface_definitions,
                    &mut object_ids,
                    &mut allowance,
                    &mut body_diagnostics,
                    &mut digests.templates,
                    &mut obstacles,
                    keeps_obstacles,
                    if has_technical_pen
                        && template
                            .body
                            .instructions
                            .iter()
                            .any(|i| i.weight == crate::types::Weight::TechnicalPen)
                    {
                        scoped_touch_filter.as_deref()
                    } else {
                        None
                    },
                    &mut |_, _, _, _| {},
                )?;
                if visible {
                    for mut diagnostic in body_diagnostics {
                        diagnostic.instruction_index = performed.original_instruction_index;
                        diagnostic.anchor_index = None;
                        diagnostic.dependency_instruction_index = None;
                        if !object_diagnostics.contains(&diagnostic) {
                            object_diagnostics.push(diagnostic);
                        }
                    }
                }
                group_unknown = true;
                if structured || has_fill_scopes || display_group {
                    instruction_group.push(body);
                    if reserve_cutter.is_some() {
                        plain_sources.push(None);
                    }
                } else if visible {
                    content.push(body);
                }
                continue;
            }
            // Refuse a mark missing a field its primitive requires.
            let geometry = MarkGeometry::of(single)?;
            let process = process_of(performed_index, single);
            let takes = if process == Some(Process::Restated) {
                process::TAKES
            } else {
                1
            };
            let mut take_marks = Vec::with_capacity(usize::from(takes));
            let mut first_context = None;
            for take in 0..takes {
                let context = MarkContext {
                    canvas: request.options.canvas,
                    clip_canvas: None,
                    color_map: &request.options.resolved_color_map,
                    work_assignment: &assignment,
                    render_seed: request.options.render_seed,
                    instruction_seed_override: Some(instruction_seed_override.unwrap_or_else(
                        || {
                            crate::determinism::instruction_seed(
                                single,
                                request.options.render_seed,
                            )
                        },
                    )),
                    instruction_index: instruction_index as u64,
                    mark_index,
                    wild: request.options.wild,
                    use_filters,
                    profile,
                    support,
                    geometry_transform: instruction_transform
                        .in_pixels(request.options.canvas.unit()),
                    oil_fill_pass_limit,
                    effects: MarkEffects { take, ..copy.1 },
                };
                let (face, context) = crate::marks::outline_transform(single, context);
                let single: &Instruction = &face;
                check_mark_extent(geometry, single, context)?;
                if take == 0 {
                    crate::mix::mark(geometry, single, context);
                }
                allowance.add_mark();
                let definitions_start = (material_definitions.len(), surface_definitions.len());
                material_definitions.extend(accepted_fills::definitions(single, geometry, context));
                let fade = crate::fade_within::Field::mask(
                    single,
                    geometry,
                    context,
                    line_centerline,
                    &obstacles,
                );
                let base_mark = render_with_edge_mask(
                    single,
                    geometry,
                    context,
                    line_centerline,
                    &obstacles,
                    edges.mask(
                        performed.original_instruction_index,
                        single,
                        geometry,
                        context,
                    ),
                );
                if keeps_obstacles
                    && take == 0
                    && let Some(obstacle) =
                        free_line_obstacle(single, geometry, context, instruction_transform)
                {
                    obstacles.push(obstacle);
                }
                let mark = if let Some(surface) = render_surface(single, geometry, context) {
                    let mut combined = Element::new("g");
                    combined.push(base_mark);
                    combined.push(surface.group);
                    crate::surfaces::extend_definitions(
                        &mut surface_definitions,
                        surface.definitions,
                    );
                    combined
                } else {
                    base_mark
                };
                let mark = crate::fade_within::apply(mark, fade, single, context, "mark");
                let mut mark = if closed_arc_pair_spread_marks.contains(&performed_index) {
                    mark
                } else {
                    crate::ink_spread::wrap(
                        mark,
                        single,
                        context,
                        &[
                            material_definitions.as_slice(),
                            surface_definitions.as_slice(),
                        ],
                    )
                };
                allowance.spend(
                    std::iter::once(&mark)
                        .chain(&material_definitions[definitions_start.0..])
                        .chain(&surface_definitions[definitions_start.1..]),
                )?;
                if take > 0 {
                    // A later take defines nothing its first take defined: every
                    // id it writes gets the take's number.
                    let mut ids = BTreeSet::new();
                    mark.collect_ids(&mut ids);
                    for definition in material_definitions[definitions_start.0..]
                        .iter()
                        .chain(&surface_definitions[definitions_start.1..])
                    {
                        definition.collect_ids(&mut ids);
                    }
                    let suffix = format!("-t{take}");
                    mark.rename_ids(&ids, &suffix);
                    for definition in &mut material_definitions[definitions_start.0..] {
                        definition.rename_ids(&ids, &suffix);
                    }
                    for definition in &mut surface_definitions[definitions_start.1..] {
                        definition.rename_ids(&ids, &suffix);
                    }
                    let size = process_bbox(geometry, single, context)
                        .map_or(0.0, |(_, _, width, height)| width.min(height));
                    let offset = process::take_offset(
                        take,
                        context.shape_seed_for(single),
                        request.options.canvas.unit(),
                        size,
                    );
                    let mut moved = Element::new("g").attr(
                        "transform",
                        format!(
                            "translate({} {})",
                            format_number(offset.x),
                            format_number(offset.y)
                        ),
                    );
                    moved.push(mark);
                    mark = moved;
                }
                first_context.get_or_insert(context);
                take_marks.push(mark);
            }
            let context = first_context.expect("a mark has one take at least");
            let mut mark = if takes > 1 {
                let mut group = Element::new("g");
                for take_mark in take_marks {
                    let mut layer =
                        Element::new("g").attr("opacity", format_number(process::TAKE_OPACITY));
                    layer.push(take_mark);
                    group.push(layer);
                }
                group
            } else {
                take_marks.pop().expect("one take")
            };
            let mark_box = if reserve.is_some() || process == Some(Process::Scraped) {
                process_bbox(geometry, single, context)
            } else {
                None
            };
            // The bands that cut this mark in a Compat export, which also cut
            // its plain shape if the reserves need it.
            let mut scrape_cutter: Option<Cutter> = None;
            if process == Some(Process::Scraped)
                && let Some(bbox) = mark_box
            {
                let seed = context.shape_seed_for(single);
                let unit = request.options.canvas.unit();
                let id = format!("process-scrape-{instruction_index}-{mark_index}");
                let (mask, share) = process::scrape_mask(&id, bbox, seed, reserve_region, unit);
                if compat {
                    // The mask is only measured; the bands cut the paint.
                    if visible {
                        let outlines = process::compat_scrape_outlines(bbox, seed, unit);
                        let cutter = Cutter::new(outlines);
                        let budget = scrape_budgets
                            .entry(performed.original_instruction_index)
                            .or_insert_with(|| CutBudget::new(cut_policy.limits));
                        let definitions = material_definitions
                            .iter()
                            .chain(surface_definitions.iter())
                            .collect::<Vec<_>>();
                        // The mark as drawn, else its plain outline in its colour.
                        let mut result = try_cut(
                            &mark,
                            &cutter,
                            &definitions,
                            &id,
                            &mut 0,
                            cut_policy.tolerance_pixels,
                            mark.unescaped_len(),
                            budget,
                        );
                        // Tier 2: its plain outline, in its colour.
                        if result.is_err() {
                            result = match plain_mark(geometry, single, context, &mark) {
                                Some(plain) => try_cut(
                                    &plain,
                                    &cutter,
                                    &definitions,
                                    &format!("{id}-plain"),
                                    &mut 0,
                                    cut_policy.tolerance_pixels,
                                    mark.unescaped_len(),
                                    budget,
                                ),
                                None => Err(crate::types::CutKeptReason::Unsupported),
                            };
                        }
                        drop(definitions);
                        match result {
                            Ok(cut) => {
                                allowance.spend(std::iter::once(&cut))?;
                                mark = cut;
                                scrape_cutter = Some(cutter);
                            }
                            Err(reason) => {
                                // Tier 3: drawn whole, once said.
                                if scrape_kept_warned.insert(performed.original_instruction_index) {
                                    process_warnings.push(
                                        crate::types::RenderWarning::ProcessScrapeKept {
                                            instruction_index: performed.original_instruction_index,
                                            reason,
                                        },
                                    );
                                }
                            }
                        }
                    }
                } else {
                    allowance.spend(std::iter::once(&mask))?;
                    material_definitions.push(mask);
                    mark = masked(mark, &id);
                }
                if process::residue_is_small(share)
                    && scrape_warned.insert(performed.original_instruction_index)
                {
                    process_warnings.push(crate::types::RenderWarning::ProcessScrapeResidueSmall {
                        instruction_index: performed.original_instruction_index,
                    });
                }
            }
            if reserve.is_some() {
                match (mark_box, group_box) {
                    (Some(found), Some(joined)) => {
                        let x0 = found.0.min(joined.0);
                        let y0 = found.1.min(joined.1);
                        let x1 = (found.0 + found.2).max(joined.0 + joined.2);
                        let y1 = (found.1 + found.3).max(joined.1 + joined.3);
                        group_box = Some((x0, y0, x1 - x0, y1 - y0));
                    }
                    (Some(found), None) if !group_unknown => group_box = Some(found),
                    (None, _) => group_unknown = true,
                    _ => {}
                }
            }
            if structured || has_fill_scopes || display_group {
                if structured {
                    mark.set_attr("id", mark_id(single, instruction_index, mark_index));
                }
                instruction_group.push(mark);
                if reserve_cutter.is_some() {
                    plain_sources.push(Some(PlainSource {
                        geometry,
                        instruction: single,
                        context,
                        bands: scrape_cutter,
                    }));
                }
            } else if visible {
                content.push(mark);
            }
        }
        // The reserves' mask goes on this instruction's group, and only where
        // the group's box meets the reserves' box.
        if let Some(union) = &reserve
            && (group_unknown
                || group_box
                    .is_some_and(|bbox| union.meets(bbox, request.options.canvas.unit() * 0.03)))
        {
            if !group_unknown
                && let Some(bbox) = group_box
                && union.covered_share(bbox) > process::COVERED_SHARE_CEILING
                && covers_warned.insert(performed.original_instruction_index)
            {
                process_warnings.push(crate::types::RenderWarning::ProcessReserveCovers {
                    instruction_index: performed.original_instruction_index,
                });
            }
            reserve_used = true;
            if let Some(cutter) = &reserve_cutter {
                // A Compat export has no mask: the reserves are cut out of the
                // paint of each mark of the group, in three tiers within one
                // budget for the instruction. Nothing is left out.
                if visible {
                    let id = format!("process-reserve-{instruction_index}");
                    let original = performed.original_instruction_index;
                    let budget = reserve_budgets
                        .entry(original)
                        .or_insert_with(|| CutBudget::new(cut_policy.limits));
                    // The paint servers the cuts write are numbered through the
                    // group, as one cut of the whole group numbers them.
                    let mut serial = 0_usize;
                    let shell = std::mem::replace(&mut instruction_group, Element::new("g"));
                    let attributes = shell.attributes().to_vec();
                    let children = shell.into_children();
                    let mut cut_children = Vec::with_capacity(children.len());
                    // Each element child was recorded with its source.
                    let mut sources = plain_sources.drain(..);
                    for child in children {
                        let crate::svg::Node::Element(child) = child else {
                            cut_children.push(child);
                            continue;
                        };
                        let source = sources.next().flatten();
                        let definitions = material_definitions
                            .iter()
                            .chain(surface_definitions.iter())
                            .collect::<Vec<_>>();
                        // Tier 1: the mark as drawn.
                        let mut tier = 1_u8;
                        let mut result = try_cut(
                            &child,
                            cutter,
                            &definitions,
                            &id,
                            &mut serial,
                            cut_policy.tolerance_pixels,
                            child.unescaped_len(),
                            budget,
                        );
                        // Tier 2: its plain outline in its colour, with its
                        // scraping's bands if it was scraped.
                        if result.is_err()
                            && let Some(source) = &source
                            && let Some(mut plain) = plain_mark(
                                source.geometry,
                                source.instruction,
                                source.context,
                                &child,
                            )
                        {
                            tier = 2;
                            if let Some(mark_id) = child.attribute("id") {
                                plain.set_attr("id", mark_id);
                            }
                            let joined;
                            let plain_cutter = match &source.bands {
                                Some(bands) => {
                                    joined = cutter.joined(bands);
                                    &joined
                                }
                                None => cutter,
                            };
                            result = try_cut(
                                &plain,
                                plain_cutter,
                                &definitions,
                                &format!("{id}-plain"),
                                &mut serial,
                                cut_policy.tolerance_pixels,
                                child.unescaped_len(),
                                budget,
                            );
                        }
                        drop(definitions);
                        match result {
                            Ok(cut) => {
                                allowance.spend(std::iter::once(&cut))?;
                                reserve_plain_used |= tier == 2;
                                cut_children.push(crate::svg::Node::Element(cut));
                            }
                            Err(reason) => {
                                // Tier 3: drawn without the hole, once said.
                                if reserve_kept_warned.insert(original) {
                                    process_warnings.push(
                                        crate::types::RenderWarning::ProcessReserveKept {
                                            instruction_index: original,
                                            reason,
                                        },
                                    );
                                }
                                cut_children.push(crate::svg::Node::Element(child));
                            }
                        }
                    }
                    let mut group = Element::new("g");
                    for (key, value) in attributes {
                        group.set_attr(key, value);
                    }
                    instruction_group = group.with_children(cut_children);
                }
            } else {
                instruction_group.set_attr("mask", format!("url(#{RESERVE_MASK_ID})"));
            }
        }
        if display_group && visible && !has_technical_pen {
            let group = std::mem::replace(&mut instruction_group, Element::new("g"));
            if group.attribute("mask").is_some() {
                content.push(group);
            } else {
                for child in group.into_children() {
                    content.push(child);
                }
            }
        }
        if !segmented_display
            && (has_fill_scopes || structured || has_technical_pen)
            && let Some(filter_id) = &scoped_touch_filter
            && (object_templates.contains_key(&performed.original_instruction_index)
                || instruction.weight != crate::types::Weight::TechnicalPen)
            && !(has_technical_pen
                && object_templates
                    .get(&performed.original_instruction_index)
                    .is_some_and(|template| {
                        template
                            .body
                            .instructions
                            .iter()
                            .any(|i| i.weight == crate::types::Weight::TechnicalPen)
                    }))
        {
            instruction_group.set_attr("filter", format!("url(#{filter_id})"));
        }
        if segmented_display && visible {
            let template_has_pen = object_templates
                .get(&performed.original_instruction_index)
                .is_some_and(|template| {
                    template
                        .body
                        .instructions
                        .iter()
                        .any(|i| i.weight == crate::types::Weight::TechnicalPen)
                });
            let is_pen = if object_templates.contains_key(&performed.original_instruction_index) {
                template_has_pen
            } else {
                instruction.weight == crate::types::Weight::TechnicalPen
            };
            if is_pen {
                if let Some(segment) = touch_segment.take() {
                    content.push(segment);
                }
                content.push(instruction_group);
            } else if let Some(filter_id) = &scoped_touch_filter {
                let segment = touch_segment.get_or_insert_with(|| {
                    Element::new("g").attr("filter", format!("url(#{filter_id})"))
                });
                segment.push(instruction_group);
            } else {
                content.push(instruction_group);
            }
        } else if has_fill_scopes {
            fill_forest.push(
                instruction_group,
                performed_index,
                fill_scope,
                &performance.fill_scopes,
            );
        } else if (structured || has_technical_pen) && visible {
            content.push(instruction_group);
        }
        if first_non_finite.is_none() && crate::svg::non_finite_writes() != non_finite_before {
            first_non_finite = Some(instruction_index);
        }
    }
    if let Some(segment) = touch_segment {
        content.push(segment);
    }
    if let Some(union) = &reserve
        && reserve_used
        && !compat
    {
        let mask = union.mask(RESERVE_MASK_ID, reserve_region);
        allowance.spend(std::iter::once(&mask))?;
        material_definitions.push(mask);
    }
    if !reserve_used
        && !reserve_too_complex
        && let Some(first) = reserve_first
    {
        process_warnings.push(crate::types::RenderWarning::ProcessReserveUnused {
            instruction_index: first,
        });
    }
    if has_fill_scopes {
        let (_, _, clip_policy) =
            resources.expect("typed fill requires explicit resource authority");
        let existing_definitions = material_definitions
            .iter()
            .chain(surface_definitions.iter())
            .collect::<Vec<_>>();
        let mut definitions = Vec::new();
        let (paint, diagnostics, omitted) = fill_forest.finish(
            &performance.fill_scopes,
            profile,
            &existing_definitions,
            &mut definitions,
            clip_policy,
            &performance.performed,
            reveal,
        );
        material_definitions.extend(definitions);
        for element in paint {
            content.push(element);
        }
        if let Some(execution) = &mut performance.execution {
            execution.diagnostics.extend(diagnostics);
            // `omitted` is the ascending keys of a `BTreeMap`, so it is searched
            // by halves.
            if !omitted.is_empty() {
                execution
                    .rendered_instruction_indices
                    .retain(|index| omitted.binary_search(index).is_err());
            }
        }
    }
    let is_print = ground
        .as_ref()
        .is_some_and(|ground| ground.material == crate::types::GroundMaterial::Mezzotint)
        || scanned_instructions
            .iter()
            .chain(
                performance
                    .score
                    .object_templates
                    .iter()
                    .flat_map(|template| template.body.instructions.iter()),
            )
            .any(|instruction| {
                matches!(
                    crate::marks::drawn_as(instruction.weight),
                    crate::types::Weight::Burin | crate::types::Weight::Drypoint
                )
            });
    if (instruction_limit != Some(0)
        || ground
            .as_ref()
            .is_some_and(|ground| ground.material == crate::types::GroundMaterial::Mezzotint))
        && is_print
        && draws_top
        && let Some(seed) = request.options.render_seed
    {
        // The plate covers a fitted frame's paper (render engine 93).
        let [x0, y0, x1, y1] = request.options.canvas.paper();
        let mut plate_tone = Element::new("rect")
            .attr("id", "layer_15_plate_tone")
            .attr("x", format_number(x0))
            .attr("y", format_number(y0))
            .attr("width", format_number(x1 - x0))
            .attr("height", format_number(y1 - y0))
            .attr("fill", "#111111")
            .attr(
                "opacity",
                format_number(0.02 + hash01(0, seed, "plate-tone") * 0.04),
            );
        // Display's whole-content touch also moves the plate tone at the canvas
        // edges, except when the touch goes on each instruction group of a fill.
        if profile == SvgProfile::Live
            && !has_fill_scopes
            && let Some(filter_id) = &scoped_touch_filter
        {
            plate_tone.set_attr("filter", format!("url(#{filter_id})"));
        }
        content.push(plate_tone);
    }
    let presence = if instruction_limit == Some(0) || !draws_top {
        None
    } else {
        render_presence_layer(&performance.score, request.options.canvas, &assignment)
    };
    if !draws_paper && presence.is_none() && content.children().is_empty() {
        return Ok(RenderOutput {
            svg: String::new(),
            metadata: build_render_metadata(&request.score, profile),
        });
    }
    let ground = ground
        .as_ref()
        .filter(|_| draws_paper)
        .and_then(|ground| render_ground(ground, paper, &background, request.options.render_seed));
    // The ground's group and definitions are moved into the document, not copied.
    let (ground_definitions, ground_group) = match ground {
        Some(ground) => (ground.definitions, Some(ground.group)),
        None => (Vec::new(), None),
    };
    let mut document = Document::new(paper);
    for definition in material_definitions {
        document.push_definition(definition);
    }
    for definition in ground_definitions {
        document.push_definition(definition);
    }
    for definition in surface_definitions {
        document.push_definition(definition);
    }
    if structured {
        let (title, description) = document_metadata(profile);
        let mut title_node = Element::new("title");
        title_node.push_text(title);
        document.push(title_node);
        let mut description_node = Element::new("desc");
        description_node.push_text(description);
        document.push(description_node);
        let mut metadata = Element::new("metadata").attr("id", "inku_metadata");
        metadata.push_text(format!(
            "{{\"generator\":\"inku\",\"svg_profile\":\"{}\"}}",
            match profile {
                SvgProfile::Display => "display",
                SvgProfile::Editable => "editable",
                SvgProfile::Compat => "compat",
                SvgProfile::Live => "live",
            }
        ));
        document.push(metadata);
        let mut artboard = Element::new("g").attr("id", "inku_artboard");
        if draws_paper {
            let mut background_layer = Element::new("g").attr("id", "layer_00_background");
            background_layer.push(background_rect(paper, &background));
            artboard.push(background_layer);
        }
        if let Some(group) = ground_group {
            artboard.push(group);
        }
        artboard.push(on_paper(content, request.options.canvas));
        let mut presence_content = Element::new("g").attr("id", "layer_20_presence");
        if let Some(presence) = presence {
            presence_content.push(presence);
        }
        artboard.push(on_paper(presence_content, request.options.canvas));
        document.push(artboard);
    } else {
        if draws_paper {
            document.push(background_rect(paper, &background));
        }
        if let Some(group) = ground_group {
            document.push(group);
        }
        if let Some(presence) = presence {
            content.push(presence);
        }
        document.push(on_paper(content, request.options.canvas));
    }
    let svg = document.serialize();
    // A non-finite f64 prints as `NaN`, `inf` or `-inf`. No element name, id or
    // class contains either word, and host colors are hex, so a match is a number.
    // The whole text is searched because a few numbers (a hatch spacing in a
    // class name) are written without `write_number`, which counts them.
    if svg
        .as_bytes()
        .windows(3)
        .any(|bytes| bytes == b"NaN" || bytes == b"inf")
    {
        return Err(RenderError::NonFiniteSvg {
            instruction_index: first_non_finite,
        });
    }
    // `request.score` is not changed while drawing, so it is read in place.
    let mut metadata = build_render_metadata(&request.score, profile);
    // A mark drawn in its plain shape to cut the reserves out lost its grain.
    metadata.texture_degraded |= reserve_plain_used;
    let version = match &digests.version_warning {
        Some(settled) => settled.clone(),
        None => version_warning(&request.score),
    };
    metadata.render_warnings = version
        .into_iter()
        .chain(
            invalid_colors
                .into_iter()
                .map(|name| crate::types::RenderWarning::InvalidColor { name }),
        )
        .chain(process_warnings)
        .collect();
    let rendered_instruction_indices = performance.original_instruction_indices();
    if let Some(demand) = performance.resource_demand {
        use crate::types::{
            RenderResourceExecution, RenderResourceFailure, RenderResourceOmission,
        };
        use inku_score::SavedScoreResourceFailure;
        let omissions = performance
            .resource_diagnostics
            .into_iter()
            .map(|diagnostic| {
                let failure = match diagnostic.failure {
                    SavedScoreResourceFailure::BudgetExceeded(exceeded) => {
                        RenderResourceFailure::BudgetExceeded { exceeded }
                    }
                    SavedScoreResourceFailure::ArithmeticOverflow(dimension) => {
                        RenderResourceFailure::ArithmeticOverflow { dimension }
                    }
                    reason => {
                        return Err(RenderError::ResourceAuthority(
                            inku_score::SavedScoreResourceError {
                                owner: diagnostic.cause_owner,
                                reason,
                            },
                        ));
                    }
                };
                Ok(RenderResourceOmission {
                    owner: diagnostic.owner,
                    cause_owner: diagnostic.cause_owner,
                    failure,
                    disposition: diagnostic.disposition,
                })
            })
            .collect::<Result<Vec<_>, RenderError>>()?;
        metadata.resource_execution = Some(RenderResourceExecution {
            accounting_id: inku_score::RESOURCE_ACCOUNTING_ID.to_owned(),
            demand,
            omissions,
            relation_omissions: performance.relation_diagnostics,
        });
    }
    if !object_diagnostics.is_empty() {
        let execution = match &mut performance.execution {
            Some(execution) => execution,
            slot @ None => slot.insert(inku_score::ScoreExecutionSummary {
                input_score_digest: inku_score::canonical_score_digest(&request.score)
                    .map_err(|_| RenderError::InvalidScore("non-canonical Score"))?,
                diagnostics: Vec::new(),
                rendered_instruction_indices,
            }),
        };
        execution.diagnostics.extend(object_diagnostics);
    }
    metadata.execution = performance.execution;
    Ok(RenderOutput { svg, metadata })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{CanvasSize, RenderOptions};

    /// The paper's ground grows with the canvas's long side over its short one,
    /// so a canvas no registered format makes is refused before any drawing;
    /// the widest format (47:20) and the tallest (1:5) still draw.
    #[test]
    fn a_canvas_far_past_every_format_is_refused() {
        let request = |width: f64, height: f64| RenderRequest {
            score: serde_json::from_value(serde_json::json!({"instructions": [
                {"primitive":"circle", "center":[0.5,0.5], "radius":0.1, "color":"red"}
            ]}))
            .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(width, height),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(17),
                composition_seed: None,
                wild: false,
                error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
            },
        };
        for (width, height) in [(1000.0, 1000.0), (2350.0, 1000.0), (200.0, 1000.0)] {
            assert!(validate_request(&request(width, height)).is_ok());
        }
        for (width, height) in [
            (1_000_000.0, 1000.0),
            (1000.0, 5.0),
            (2_000_000.0, 2_000_000.0),
        ] {
            assert!(matches!(
                validate_request(&request(width, height)),
                Err(RenderError::InvalidCanvas)
            ));
        }
    }

    /// The parts are split in painting order, in which a carve is last whatever
    /// its place in the Score, and a reserve cuts the marks of every part.
    fn whole_and_second_layer(instructions: serde_json::Value) -> (String, String) {
        layers_at_version(instructions, "0.25.0")
    }

    fn layers_at_version(instructions: serde_json::Value, version: &str) -> (String, String) {
        let request = RenderRequest {
            score: serde_json::from_value(
                serde_json::json!({"version":version,"instructions":instructions}),
            )
            .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000., 1000.),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Editable,
                render_seed: Some(17),
                composition_seed: None,
                wild: false,
                error_policy: Default::default(),
            },
        };
        let draw = |layer| {
            render_attempt(
                request.clone(),
                None,
                &[],
                OutputAllowance::default(),
                None,
                &[],
                layer,
                &mut ScoreDigests::default(),
            )
            .unwrap()
            .svg
        };
        let whole = draw(None);
        let held = draw(Some(Layer {
            held: &[1],
            part: LayerPart::Held,
        }));
        (whole, held)
    }

    #[test]
    fn small_triangle_keeps_its_sway_when_selected() {
        let t = serde_json::json!({"primitive":"triangle","position":[0.4,0.4],"size":[0.02,0.02],"filled":true,"weight":"gouache","color":"blue","variation":{"quality":"perlin","frequency":"medium","amplitude":"fine","dimensions":["position_x","position_y"]}});
        let (whole, held) = whole_and_second_layer(serde_json::json!([
            {"primitive":"circle","center":[0.1,0.1],"radius":0.05,"weight":"pen","color":"red"},t
        ]));
        let d = whole
            .split_once("class=\"solid-base-fill-v1\"")
            .unwrap()
            .0
            .rsplit_once(" d=\"")
            .unwrap()
            .1
            .split('"')
            .next()
            .unwrap();
        assert!(held.contains(d));
    }

    #[test]
    fn a_selected_wash_keeps_the_sway_of_the_hidden_face() {
        let (whole, held) = whole_and_second_layer(serde_json::json!([
            {"primitive":"circle","center":[0.5,0.5],"radius":0.2,"filled":true,"weight":"pen","color":"red",
             "variation":{"amplitude":"fine","frequency":"medium","quality":"perlin","dimensions":["position_x","position_y"]}},
            {"primitive":"circle","center":[0.5,0.5],"radius":0.2,"filled":true,"weight":"watercolor","color":"blue"}
        ]));
        let mask = whole
            .split_once("<clipPath id=\"wc-clip")
            .unwrap()
            .1
            .split_once("</clipPath>")
            .unwrap()
            .0;
        assert!(held.contains(mask));
        assert!(!held.contains("instruction_000_circle_red"));
    }

    #[test]
    fn curved_bands_and_open_paths_mix_at_the_bend_only() {
        use serde_json::json;
        let rim = "stroke=\"#87385f\"";
        // Only the blooms count. The lower pen itself also has a red fill.
        let red_blooms = |svg: &str| {
            svg.split("<ellipse ")
                .skip(1)
                .filter(|e| e.split('>').next().unwrap().contains("fill=\"#a2342a\""))
                .count()
        };
        let band = json!({"primitive":"line","from":[0.2,0.7],"to":[0.8,0.7],"path":[[0.2,0.7],[0.5,0.25],[0.8,0.7]],"weight":"pen","color":"red","stroke_width":[0.1,0.1]});
        for filled in [true, false] {
            let mut lower = band.clone();
            if !filled {
                lower.as_object_mut().unwrap().remove("stroke_width");
            }
            for (y, bend) in [(0.7, false), (0.25, true)] {
                let wash = json!({"primitive":"circle","center":[0.5,y],"radius":0.04,"weight":"watercolor","color":"blue","filled":true});
                let (whole, held) = layers_at_version(json!([lower, wash]), "0.28.0");
                for svg in [whole, held] {
                    assert_eq!(svg.contains(rim), bend);
                    assert_eq!(red_blooms(&svg), if bend && filled { 3 } else { 0 });
                }
            }
        }
        let mut upper = band;
        upper["weight"] = "watercolor".into();
        upper["color"] = "blue".into();
        for (y, bend) in [(0.7, false), (0.25, true)] {
            let disk = json!({"primitive":"circle","center":[0.5,y],"radius":0.14,"weight":"pen","color":"red","filled":true});
            let (_, held) = layers_at_version(json!([disk, upper]), "0.28.0");
            assert_eq!(held.contains(rim), bend);
            assert_eq!(red_blooms(&held), if bend { 3 } else { 0 });
        }
    }

    #[test]
    fn a_band_leaves_its_hole_unpainted_for_mixing() {
        use serde_json::json;
        let band = json!({"primitive":"line","from":[0.2,0.2],"to":[0.2,0.2],"path":[[0.2,0.2],[0.8,0.2],[0.8,0.8],[0.2,0.8],[0.2,0.2]],"weight":"pen","color":"red","stroke_width":[0.08,0.08]});
        let wash = json!({"primitive":"circle","center":[0.5,0.5],"radius":0.1,"weight":"watercolor","color":"blue","filled":true});
        let (_, held) = layers_at_version(json!([band, wash]), "0.28.0");
        assert!(!held.contains("stroke=\"#87385f\""));
        assert!(!held.contains("fill=\"#a2342a\""));
    }

    #[test]
    fn a_selected_wash_still_mixes_with_the_hidden_face() {
        let (whole, held) = whole_and_second_layer(serde_json::json!([
            {"primitive":"circle","center":[0.45,0.5],"radius":0.14,"filled":true,"weight":"pen","color":"red"},
            {"primitive":"circle","center":[0.5,0.5],"radius":0.14,"filled":true,"weight":"watercolor","color":"blue"}
        ]));
        assert!(!held.contains("instruction_000_circle_red"));
        let blooms = |s: &str| {
            s.split("<ellipse ")
                .skip(1)
                .filter(|t| t.split('>').next().unwrap().contains("fill=\"#a2342a\""))
                .count()
        };
        assert_eq!(blooms(&whole), 3);
        assert_eq!(blooms(&held), 3);
    }

    #[test]
    fn a_layer_keeps_the_cut_from_the_hidden_lower_face() {
        let disk = |x| serde_json::json!({"primitive":"circle","center":[x,0.5],"radius":0.08,"filled":true,"weight":"gouache","color":"blue"});
        let (whole, held) = whole_and_second_layer(serde_json::json!([disk(0.45), disk(0.55)]));
        let mask = whole
            .split_once("<mask ")
            .unwrap()
            .1
            .split_once("</mask>")
            .unwrap()
            .0;
        assert!(held.contains(mask));
        assert_eq!(held.matches("contour-stroke-v1").count(), 1);
    }

    #[test]
    fn layers_split_in_painting_order_and_keep_the_reserves() {
        let square = |x: f64, extra: serde_json::Value| {
            let mut mark = serde_json::json!({"primitive": "square", "position": [x, 0.4],
                "size": [0.2, 0.2], "filled": true, "color": "red"});
            mark.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            mark
        };
        let plain = serde_json::json!({});
        let request = RenderRequest {
            score: serde_json::from_value(serde_json::json!({"version": "0.25.0", "instructions": [
                square(0.1, serde_json::json!({"mode": "carve"})),
                square(0.1, plain.clone()),
                square(0.4, plain.clone()),
                square(0.7, plain),
                {"primitive": "circle", "center": [0.5, 0.5], "radius": 0.05, "process": "reserved"}
            ]}))
            .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Editable,
                render_seed: Some(17),
                composition_seed: Some(37),
                wild: false,
                error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
            },
        };
        let part = |held: &[usize], part| {
            render_attempt(
                request.clone(),
                None,
                &[],
                OutputAllowance::default(),
                None,
                &[],
                Some(Layer { held, part }),
                &mut ScoreDigests::default(),
            )
            .unwrap()
            .svg
        };
        let shown = |svg: &str| {
            (0..5)
                .filter(|index| svg.contains(&format!("id=\"instruction_{index:03}_square_")))
                .collect::<Vec<_>>()
        };
        let whole = render_impl(request.clone(), None, &[], OutputAllowance::default(), None)
            .unwrap()
            .svg;
        assert_eq!(shown(&whole), [0, 1, 2, 3], "{whole}");
        assert_eq!(shown(&part(&[2], LayerPart::Below)), [1]);
        let held = part(&[2], LayerPart::Held);
        assert_eq!(shown(&held), [2]);
        assert!(held.contains(&format!("url(#{RESERVE_MASK_ID})")));
        assert!(!held.contains("layer_00_background"));
        assert_eq!(shown(&part(&[2], LayerPart::Above)), [0, 3]);
        // A held reserve paints nothing, and still cuts the marks under it.
        assert!(part(&[4], LayerPart::Held).is_empty());
        assert!(part(&[4], LayerPart::Below).contains(&format!("url(#{RESERVE_MASK_ID})")));
    }

    #[test]
    fn instruction_prefix_keeps_the_resolved_marks_and_final_bytes() {
        let request = RenderRequest {
            score: serde_json::from_value(serde_json::json!({"instructions": [
                {"primitive":"circle", "center":[0.25,0.5], "radius":0.1, "color":"red"},
                {"primitive":"circle", "center":[0.75,0.5], "radius":0.1, "color":"blue"}
            ]}))
            .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(17),
                composition_seed: Some(37),
                wild: false,
                error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
            },
        };
        let full = render_impl(request.clone(), None, &[], OutputAllowance::default(), None)
            .unwrap()
            .svg;
        let final_frame = render_impl(
            request.clone(),
            None,
            &[],
            OutputAllowance::default(),
            Some(2),
        )
        .unwrap()
        .svg;
        let first = render_impl(
            request.clone(),
            None,
            &[],
            OutputAllowance::default(),
            Some(1),
        )
        .unwrap()
        .svg;
        let ground = render_impl(request, None, &[], OutputAllowance::default(), Some(0))
            .unwrap()
            .svg;
        assert_eq!(full, final_frame);
        assert_ne!(ground, first);
        assert_ne!(first, full);
        let first_content = first.split("id=\"layer_10_content\"").nth(1).unwrap();
        let first_mark = first_content
            .split('>')
            .nth(1)
            .unwrap()
            .split("</g>")
            .next()
            .unwrap();
        assert!(full.contains(first_mark));
    }

    #[test]
    fn ground_only_mezzotint_frame_keeps_its_plate_tone() {
        let request = RenderRequest {
            score: serde_json::from_value(serde_json::json!({"canvas":{"aspect":"square","ground":{"material":"mezzotint","tone":"warm","grain":"medium"}},"instructions":[]})).unwrap(),
            options: RenderOptions { resolved_color_map: Default::default(), catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0), canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display, render_seed: Some(17), composition_seed: None,
                wild: false, error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue },
        };
        let ordinary = render_impl(request.clone(), None, &[], OutputAllowance::default(), None)
            .unwrap()
            .svg;
        let frame = render_impl(request, None, &[], OutputAllowance::default(), Some(0))
            .unwrap()
            .svg;
        assert!(frame.contains("layer_15_plate_tone"));
        assert_eq!(ordinary, frame);
    }

    #[test]
    fn object_body_is_painted_as_marks_inside_the_performed_box() {
        let parent: Instruction = serde_json::from_value(
            serde_json::json!({"primitive":"square","position":[0.2,0.65],"size":[0.2,0.1]}),
        )
        .unwrap();
        let body: Score =
            serde_json::from_value(serde_json::json!({"version":"0.22.0","instructions":[
                {"primitive":"line","from":[0.0,0.5],"to":[1.0,0.5],"color":"green"},
                {"primitive":"line","from":[0.5,0.0],"to":[0.5,1.0],"color":"red"}
            ]}))
            .unwrap();
        let template = inku_score::ObjectTemplate {
            instruction_index: 0,
            aspect: [2, 1],
            body: Box::new(body),
        };
        let request = RenderRequest {
            score: serde_json::from_value(serde_json::json!({"version":"0.9.0","instructions":[]}))
                .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(17),
                composition_seed: Some(37),
                wild: false,
                error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
            },
        };
        let mut definitions = Vec::new();
        let mut surfaces = Vec::new();
        let mut allowance = OutputAllowance::default();
        let body = paint_object_body(
            &template,
            &parent,
            crate::affine::AffineTransform::identity(),
            &request.options,
            &Default::default(),
            DEFAULT_SUPPORT,
            0,
            0,
            3,
            None,
            &mut definitions,
            &mut surfaces,
            &mut Default::default(),
            &mut allowance,
            &mut Vec::new(),
            &mut Default::default(),
            &mut Vec::new(),
            false,
            None,
            &mut |_, _, _, _| {},
        )
        .unwrap();
        assert_eq!(body.children().len(), 2);
        let mut document = Document::new(request.options.canvas);
        document.push(body);
        let svg = document.serialize();
        assert!(svg.contains("200") && svg.contains("650"), "{svg}");
        assert!(!svg.contains("<rect"), "{svg}");
        let mut request = request;
        request.score.version = "0.23.0".into();
        request.score.instructions.push(parent);
        request.score.object_templates.push(template);
        let rendered = render_impl(request, None, &[], OutputAllowance::default(), None).unwrap();
        assert_eq!(rendered.svg.matches("<rect").count(), 1, "{}", rendered.svg);
        assert!(
            rendered.svg.contains("<line") || rendered.svg.contains("<path"),
            "{}",
            rendered.svg
        );
    }

    #[test]
    fn rectangular_object_transforms_keep_members_outside_the_box() {
        for aspect in [[1, 2], [2, 1]] {
            for (rotation, translation) in [(30.0, 0.0), (0.0, 0.05), (0.0, 2.0)] {
                let body: Score = serde_json::from_value(serde_json::json!({"version":"0.22.0","instructions":[
                    {"primitive":"line","from":[0.3,0.5],"to":[0.7,0.5],"color":"red"}
                ],"transform_groups":[{"start":0,"end":1,"rotation_degrees":rotation,"translate_x":translation,"fixed_position_indices":[0]}]})).unwrap();
                let mut score: Score =
                    serde_json::from_value(serde_json::json!({"version":"0.23.0","instructions":[
                        {"primitive":"line","from":[0.1,0.1],"to":[0.2,0.1]},
                        {"primitive":"square","position":[0.3,0.3],"size":[0.2,0.2]}
                    ]}))
                    .unwrap();
                score.object_templates.push(inku_score::ObjectTemplate {
                    instruction_index: 1,
                    aspect,
                    body: Box::new(body),
                });
                let output = render(RenderRequest {
                    score,
                    options: RenderOptions {
                        resolved_color_map: Default::default(),
                        catalog_id: None,
                        canvas: CanvasSize::new(1000.0, 1000.0),
                        canvas_aspect_id: "square".into(),
                        svg_profile: SvgProfile::Display,
                        render_seed: Some(17),
                        composition_seed: Some(37),
                        wild: false,
                        error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
                    },
                })
                .unwrap();
                let diagnostics = output
                    .metadata
                    .execution
                    .as_ref()
                    .map(|s| s.diagnostics.as_slice())
                    .unwrap_or(&[]);
                assert!(diagnostics.is_empty(), "{diagnostics:?}");
                assert!(output.svg.matches("<path").count() >= 2, "{}", output.svg);
            }
        }
    }

    #[test]
    fn object_body_texture_appears_in_render_metadata() {
        let body: Score =
            serde_json::from_value(serde_json::json!({"version":"0.22.0","instructions":[
                {"primitive":"circle","center":[0.5,0.5],"radius":0.2,"surface":{"texture":"grain"}}
            ]}))
            .unwrap();
        let mut score: Score =
            serde_json::from_value(serde_json::json!({"version":"0.23.0","instructions":[
                {"primitive":"square","position":[0.3,0.3],"size":[0.2,0.2]}
            ]}))
            .unwrap();
        score.object_templates.push(inku_score::ObjectTemplate {
            instruction_index: 0,
            aspect: [1, 1],
            body: Box::new(body),
        });
        let metadata = build_render_metadata(&score, SvgProfile::Compat);
        assert!(metadata.texture_degraded);
        assert_eq!(metadata.render_surface_textures.len(), 1);
        assert_eq!(metadata.render_surface_textures[0].instruction_index, 0);
        assert_eq!(
            metadata.render_surface_textures[0].texture,
            SurfaceTexture::Grain
        );
    }

    #[test]
    fn object_box_size_does_not_scale_stroke_width() {
        let template = inku_score::ObjectTemplate { instruction_index: 0, aspect: [1, 1], body: Box::new(serde_json::from_value(serde_json::json!({"version":"0.22.0","instructions":[
            {"primitive":"line","from":[0.2,0.5],"to":[0.8,0.5],"color":"green","weight":"computer"}
        ]})).unwrap()) };
        let request = RenderRequest {
            score: serde_json::from_value(serde_json::json!({"version":"0.9.0","instructions":[]}))
                .unwrap(),
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(17),
                composition_seed: Some(37),
                wild: false,
                error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
            },
        };
        let paint = |size: f64| {
            let parent: Instruction = serde_json::from_value(
                serde_json::json!({"primitive":"square","position":[0.2,0.2],"size":[size,size]}),
            )
            .unwrap();
            let body = paint_object_body(
                &template,
                &parent,
                crate::affine::AffineTransform::identity(),
                &request.options,
                &Default::default(),
                DEFAULT_SUPPORT,
                0,
                0,
                2,
                None,
                &mut Vec::new(),
                &mut Vec::new(),
                &mut Default::default(),
                &mut OutputAllowance::default(),
                &mut Vec::new(),
                &mut Default::default(),
                &mut Vec::new(),
                false,
                None,
                &mut |_, _, _, _| {},
            )
            .unwrap();
            let mut doc = Document::new(request.options.canvas);
            doc.push(body);
            doc.serialize()
        };
        let small = paint(0.2);
        let large = paint(0.5);
        let width = |svg: &str| {
            svg.split("class=\"raster-bleed\"")
                .nth(1)
                .unwrap()
                .split("width=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_owned()
        };
        assert_eq!(width(&small), width(&large));
        assert_ne!(small, large);
    }

    #[test]
    fn object_copy_material_ids_are_distinct_from_each_other_and_ordinary_marks() {
        let body: Score = serde_json::from_value(serde_json::json!({"version":"0.22.0","instructions":[
            {"primitive":"circle","center":[0.5,0.5],"radius":0.2,"color":"green","filled":true,"weight":"pencil"}
        ]})).unwrap();
        let mut score: Score = serde_json::from_value(serde_json::json!({"version":"0.23.0","instructions":[
            {"primitive":"square","position":[0.3,0.3],"size":[0.2,0.2],"arrangement":{"count":3,"layout":"horizontal"}},
            {"primitive":"circle","center":[0.5,0.8],"radius":0.1,"filled":true,"weight":"pencil"}
        ]})).unwrap();
        score.object_templates.push(inku_score::ObjectTemplate {
            instruction_index: 0,
            aspect: [1, 1],
            body: Box::new(body),
        });
        let request = RenderRequest {
            score,
            options: RenderOptions {
                resolved_color_map: Default::default(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".into(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(17),
                composition_seed: Some(37),
                wild: false,
                error_policy: inku_score::ScoreErrorPolicy::OmitAndContinue,
            },
        };
        let output = render(request.clone()).unwrap();
        let mut older = request.clone();
        older.score.version = "0.22.0".into();
        assert!(matches!(render(older), Err(RenderError::InvalidScore(_))));
        let ids = output
            .svg
            .split(" id=\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect::<Vec<_>>();
        let unique = ids.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), unique.len(), "duplicate SVG IDs: {ids:?}");
        let mut printed = request;
        printed.score.object_templates[0].body.instructions[0].weight = crate::types::Weight::Burin;
        assert!(render(printed).unwrap().svg.contains("layer_15_plate_tone"));
    }

    #[test]
    fn transformed_object_ink_is_clipped_against_the_work_paper() {
        let colors = std::collections::BTreeMap::new();
        let instruction: Instruction =
            serde_json::from_value(serde_json::json!({"primitive":"line"})).unwrap();
        let context = MarkContext {
            canvas: CanvasSize::new(1000.0, 2000.0),
            clip_canvas: Some(CanvasSize::new(2000.0, 1000.0)),
            color_map: &colors,
            work_assignment: &colors,
            render_seed: Some(1),
            instruction_seed_override: None,
            instruction_index: 0,
            mark_index: 0,
            wild: false,
            use_filters: false,
            profile: SvgProfile::Display,
            support: DEFAULT_SUPPORT,
            geometry_transform: crate::affine::AffineTransform::translation(
                crate::types::Point::new(1.0, 0.0),
            ),
            oil_fill_pass_limit: 1,
            effects: Default::default(),
        };
        assert!(crate::marks::reaches_canvas(
            &instruction,
            context,
            crate::types::Point::new(1700.0, 400.0),
            crate::types::Point::new(1800.0, 500.0),
            1.0
        ));
    }

    #[test]
    fn svg_limit_runtime_base_admits_bytes_a_lower_fixed_base_refuses() {
        let mark = Element::new("path").attr("d", "x".repeat(1_200));
        let mut old = OutputAllowance::new(1_000, 10);
        old.add_mark();
        assert!(matches!(
            old.spend([&mark]),
            Err(RenderError::OutputTooLarge { .. })
        ));

        let mut raised = OutputAllowance::new(1_000, 10).with_minimum_base(2_000);
        raised.add_mark();
        raised.spend([&mark]).unwrap();
        assert_eq!(raised.allowed, 2_010);
        assert_eq!(raised.per_mark, old.per_mark);
        assert_eq!(
            OutputAllowance::default()
                .with_minimum_base(32 << 20)
                .allowed,
            32 << 20
        );
    }

    #[test]
    fn svg_limit_runtime_base_never_lowers_the_default_allowance() {
        let normal = OutputAllowance::default();
        let mut lower = normal.with_minimum_base(1 << 20);
        assert_eq!(lower.allowed, normal.allowed);
        lower.add_mark();
        assert_eq!(lower.allowed, normal.allowed + normal.per_mark);
    }

    #[test]
    fn svg_limit_keeps_accepted_render_bytes_and_metadata() {
        let request: RenderRequest = serde_json::from_value(serde_json::json!({
            "score": {"version": "0.9.0", "instructions": []},
            "options": {"resolved_color_map": {}, "catalog_id": null,
                "canvas": {"width": 1000.0, "height": 1000.0},
                "canvas_aspect_id": "square", "svg_profile": "display",
                "render_seed": 7, "composition_seed": null, "wild": false},
        }))
        .unwrap();
        let normal = render(request.clone()).unwrap();
        let raised = render_with_svg_limit(request.clone(), 32 << 20).unwrap();
        let exact = render_with_svg_limit(request.clone(), normal.svg.len()).unwrap();
        assert_eq!(normal, raised);
        assert_eq!(normal, exact);
        assert!(matches!(
            render_with_svg_limit(request, 1),
            Err(RenderError::SvgOutputTooLarge {
                limit_bytes: 1,
                measured: "final"
            })
        ));
    }

    #[test]
    fn svg_limit_maps_intermediate_refusal_to_requested_limit() {
        let error = finish_svg_limit(
            Err(RenderError::OutputTooLarge {
                allowed_bytes: 17_000_000,
            }),
            123,
        )
        .unwrap_err();
        let value = svg_limit_refusal(&error).unwrap();
        assert_eq!(value["error"], "svg_output_too_large");
        assert_eq!(value["limit_bytes"], 123);
        assert_eq!(value["measured"], "intermediate");
        assert!(value["message"].is_string());
    }

    #[test]
    fn marks_past_the_output_allowance_are_refused() {
        // Stands in for many marks within the extent limit that together would
        // draw hundreds of megabytes; a small allowance keeps the test fast.
        let request = RenderRequest {
            score: serde_json::from_str(
                r#"{"version":"0.9.0","instructions":[{"primitive":"circle",
                "center":[0.5,0.5],"radius":0.3,"filled":true}]}"#,
            )
            .expect("Score"),
            options: RenderOptions {
                resolved_color_map: std::collections::BTreeMap::new(),
                catalog_id: None,
                canvas: CanvasSize::new(1000.0, 1000.0),
                canvas_aspect_id: "square".to_owned(),
                svg_profile: SvgProfile::Display,
                render_seed: Some(7),
                composition_seed: None,
                wild: false,
                error_policy: Default::default(),
            },
        };
        let error =
            render_impl(request, None, &[], OutputAllowance::new(1_000, 10), None).unwrap_err();
        assert_eq!(
            error,
            RenderError::OutputTooLarge {
                allowed_bytes: 1_010
            }
        );
    }
}
