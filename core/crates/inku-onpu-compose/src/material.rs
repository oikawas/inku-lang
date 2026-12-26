//! The material (素材): what a saved work gives the composer (PLAN §4).
//!
//! The material is read from the saved Score, the drawn geometry of that Score
//! (`export_geometry_marks`, no painting) and the chunks of the DDL's title
//! lines. Everything is an integer or a name: positions on a 1/1024 grid, so
//! a small change of the drawing or of a screen's pixels does not move the
//! music. The material is JSON and is the fixture of the composer's tests.

use std::collections::BTreeMap;

use inku_render::geometry_export::{GeometryScene, export_geometry_marks};
use inku_render::support::support_for_ground;
use inku_render::types::RenderRequest;
use inku_score::{
    Canvas, CarveDepth, GroundMaterial, HardResourcePolicy, Instruction, InstructionMode,
    MirrorBodyRef, OperationalResourceBudget, Process, Relation, RelationType,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ComposeError;
use crate::chunks::{WorkChunks, work_chunks};
use crate::geometry::{color_names_by_hex, material_mark, score_only_marks};
use crate::tables::MappingAsset;
use inku_onpu::DecimalSeed;

pub const MATERIAL_SCHEMA: &str = "inku.onpu.material.v1";
/// The drawn marks asked of the geometry export (the 3D view's value).
pub const MAXIMUM_EXPORTED_MARKS: usize = 4096;
/// The marks one instruction keeps; more are thinned evenly by instance.
pub const MAXIMUM_MARKS_PER_INSTRUCTION: usize = 64;

/// The saved work, in the form `render_saved` takes, with the DDL added.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnpuFromWorkInput {
    pub request: RenderRequest,
    pub hard_policy: HardResourcePolicy,
    pub operational_budget: OperationalResourceBudget,
    /// The renderer's clip policy; accepted for the same shape as
    /// `render_saved`, not read.
    #[serde(default)]
    pub clip: Option<Value>,
    #[serde(default)]
    pub ddl: Option<String>,
    /// `ja` or `en`; read from the DDL's script when absent.
    #[serde(default)]
    pub language: Option<String>,
    /// The Macro definitions the work was drawn with (its saved config's
    /// `definitions`), for compiling the DDL again to read its chunks.
    #[serde(default)]
    pub macro_definitions: Vec<Value>,
    /// The DDL document's Macro locks (its saved `macro_locks`).
    #[serde(default)]
    pub macro_locks: Vec<MacroLockInput>,
}

/// One Macro lock of the DDL document. A saved lock may carry more (its
/// aliases); only the identity is read.
#[derive(Clone, Debug, Deserialize)]
pub struct MacroLockInput {
    pub qualified_name: String,
    pub version: String,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnpuMaterial {
    pub schema: String,
    pub score_digest: String,
    pub render_engine_version: String,
    pub seed: DecimalSeed,
    /// The ground material, plain read as paper.
    pub ground: String,
    pub absorb_milli: u32,
    pub tooth_milli: u32,
    pub background: String,
    /// Width : height of the canvas, reduced to terms of 9 or less.
    pub canvas_ratio: [u32; 2],
    pub presence: Option<MaterialPresence>,
    pub instructions: Vec<MaterialInstruction>,
    /// Mirror pairs `[target, follower]` between instructions.
    pub mirrors: Vec<[u32; 2]>,
    /// `ddl`, `no_title`, `ddl_mismatch` or `no_ddl` ([`crate::chunks`]).
    pub chunk_source: String,
    pub diagnostics: Vec<String>,
    /// I-778 Plan 3 gaze path & symmetry analysis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaze_structure: Option<crate::gaze::GazeStructure>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialPresence {
    pub kind: String,
    pub intensity: String,
    pub symmetry: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialInstruction {
    pub index: u32,
    pub chunk: Option<u16>,
    /// `performed`, `score_only` or `reserved`.
    pub geometry: String,
    pub primitive: String,
    pub arc_form: Option<String>,
    pub sides: Option<u32>,
    /// The tool, the six older tools read as their successors.
    pub weight: String,
    pub thinness: Option<String>,
    pub style: String,
    pub color: String,
    pub color_cycle: Vec<String>,
    pub filled: bool,
    pub surface: Option<MaterialSurface>,
    pub intensity: String,
    pub process: Option<String>,
    /// `light`, `half` or `bright` for a carved instruction.
    pub carve: Option<String>,
    pub variation: Option<MaterialVariation>,
    pub ink_spread: bool,
    pub layout: Option<String>,
    pub path: Option<String>,
    pub rhythm_spacing: Option<String>,
    pub fade: Option<String>,
    pub density: Option<String>,
    pub count: u32,
    pub rows: Option<u32>,
    pub cols: Option<u32>,
    pub relation: Option<MaterialRelation>,
    pub marks: Vec<MaterialMark>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialSurface {
    pub texture: String,
    pub density_milli: u32,
    pub scale_milli: u32,
    pub direction: String,
    pub spacing_gradient: String,
    pub tone_steps: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialVariation {
    pub amplitude: String,
    pub frequency: String,
    pub quality: String,
    pub dimensions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialRelation {
    pub kind: String,
    pub target: Option<u32>,
}

/// One drawn mark on the 1/1024 grid of the canvas (y down).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialMark {
    pub x_q: u16,
    pub y_q: u16,
    /// The diagonal of the mark's box in short-side units × 1024, at most 4096.
    pub size_q: u16,
    /// The Score colour the mark was drawn in.
    pub color: String,
    /// OKLab lightness and chroma × 1000 of the drawn colour (0 when unknown).
    pub lightness_milli: u16,
    pub chroma_milli: u16,
    /// The first and last points `[x0, y0, x1, y1]` of an open drawn path
    /// (a line, an arc, a free line) on the same grid as `x_q`/`y_q`, in the
    /// order it was drawn. Absent for closed shapes and Score-only marks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_q: Option<[u16; 4]>,
    /// The two axes of a drawn ellipse (horizontal radius axis first) in
    /// short-side units × 1024, written only when they differ on that grid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axes_q: Option<[u16; 2]>,
}

/// The name a Score stores for an enum value.
pub(crate) fn name_of<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        _ => String::new(),
    }
}

/// `round(x · 1000)` for a non-negative quantity, kept in `u32`.
pub(crate) fn milli(value: f64) -> u32 {
    if value.is_finite() && value > 0.0 {
        (value * 1000.0).round().min(f64::from(u32::MAX)) as u32
    } else {
        0
    }
}

/// Width : height reduced by continued fractions to the last convergent
/// whose terms are both 9 or less (golden 1618:1000 → 8:5, wide → 7:3).
#[must_use]
pub fn small_ratio(width: f64, height: f64) -> [u32; 2] {
    let (mut a, mut b) = (
        width.round().max(1.0) as u64,
        height.round().max(1.0) as u64,
    );
    let (mut p0, mut q0, mut p1, mut q1) = (0_u64, 1_u64, 1_u64, 0_u64);
    let mut best = [1, 1];
    while b != 0 {
        let term = a / b;
        let (p2, q2) = (term * p1 + p0, term * q1 + q0);
        if p2 > 9 || q2 > 9 {
            break;
        }
        if p2 >= 1 {
            best = [p2 as u32, q2 as u32];
        }
        (p0, q0, p1, q1) = (p1, q1, p2, q2);
        (a, b) = (b, a % b);
    }
    best
}

/// The geometry error's code (the text before any `:`).
fn error_code(error: &str) -> &str {
    error.split(':').next().unwrap_or(error).trim()
}

/// PLAN §4: a saved work → its material.
pub fn material_from_work(
    input: &OnpuFromWorkInput,
    mapping: &MappingAsset,
) -> Result<OnpuMaterial, ComposeError> {
    material_from_work_with_limit(input, mapping, MAXIMUM_EXPORTED_MARKS)
}

/// [`material_from_work`] with the drawn geometry it was read from (none when
/// the export failed), for a song to be written from the same marks.
pub fn material_and_scene(
    input: &OnpuFromWorkInput,
    mapping: &MappingAsset,
) -> Result<(OnpuMaterial, Option<GeometryScene>), ComposeError> {
    read_work(input, mapping, MAXIMUM_EXPORTED_MARKS)
}

/// [`material_from_work`] asking the geometry export for at most
/// `maximum_marks` marks (the tests make it fail on purpose).
pub fn material_from_work_with_limit(
    input: &OnpuFromWorkInput,
    mapping: &MappingAsset,
    maximum_marks: usize,
) -> Result<OnpuMaterial, ComposeError> {
    read_work(input, mapping, maximum_marks).map(|(material, _)| material)
}

fn read_work(
    input: &OnpuFromWorkInput,
    mapping: &MappingAsset,
    maximum_marks: usize,
) -> Result<(OnpuMaterial, Option<GeometryScene>), ComposeError> {
    let score = &input.request.score;
    let options = &input.request.options;
    let score_digest = inku_score::canonical_score_digest(score)
        .map_err(|error| ComposeError::score_unreadable(error.to_string()))?;
    let mut diagnostics = Vec::new();

    let material = match &score.canvas {
        Canvas::Spec(spec) => spec.ground.as_ref().map(|ground| ground.material),
        Canvas::Id(_) => None,
    }
    .unwrap_or(GroundMaterial::Paper);
    let support = support_for_ground(material);
    let ground = mapping
        .ground_alias
        .get(&name_of(&material))
        .cloned()
        .ok_or_else(|| ComposeError::internal("ground missing from the mapping"))?;

    let scene = match export_geometry_marks(
        &input.request,
        &input.hard_policy,
        input.operational_budget,
        maximum_marks,
    ) {
        Ok(scene) => Some(scene),
        Err(error) => {
            diagnostics.push(format!("geometry_fallback:{}", error_code(&error)));
            None
        }
    };

    let WorkChunks {
        chunks,
        source: chunk_source,
        mismatch,
    } = work_chunks(input);
    if let Some(reason) = mismatch {
        diagnostics.push(format!("chunk_mismatch:{reason}"));
    }

    let names_by_hex = color_names_by_hex(
        &options.resolved_color_map,
        options.render_seed,
        options.catalog_id.as_deref(),
    );
    let mut instructions = Vec::with_capacity(score.instructions.len());
    for (index, instruction) in score.instructions.iter().enumerate() {
        let reserved = instruction.process == Some(Process::Reserved);
        let marks = if reserved {
            None
        } else {
            scene.as_ref().map(|scene| {
                drawn_marks(scene, index, instruction, &names_by_hex, &mut diagnostics)
            })
        };
        let (geometry, marks) = match (reserved, marks) {
            (true, _) => ("reserved", Vec::new()),
            (false, Some(marks)) if !marks.is_empty() => ("performed", marks),
            (false, found) => {
                if scene.is_some() && found.is_some() {
                    diagnostics.push(format!("geometry_missing:{index}"));
                }
                (
                    "score_only",
                    score_only_marks(instruction, &options.resolved_color_map),
                )
            }
        };
        instructions.push(material_instruction(
            index,
            chunks.get(index).copied().flatten(),
            geometry,
            instruction,
            marks,
            mapping,
        )?);
    }

    let mut mirrors = Vec::new();
    for mirror in &score.mirror_relations {
        match (&mirror.target, &mirror.follower) {
            (
                MirrorBodyRef::Instruction {
                    instruction_index: target,
                },
                MirrorBodyRef::Instruction {
                    instruction_index: follower,
                },
            ) => mirrors.push([*target as u32, *follower as u32]),
            _ => diagnostics.push("mirror_not_between_instructions".into()),
        }
    }

    let background_name = name_of(&score.background);
    let canvas_ratio = small_ratio(options.canvas.width, options.canvas.height);
    let presence = score.presence.as_ref().map(|presence| MaterialPresence {
        kind: name_of(&presence.kind),
        intensity: name_of(&presence.intensity),
        symmetry: name_of(&presence.symmetry),
    });

    // Position-independent seed source (Question D): excludes marks (positions/sizes), geometry, chunk, diagnostics, chunk_source, gaze_structure.
    #[derive(Serialize)]
    struct SeedInstruction<'a> {
        index: u32,
        primitive: &'a str,
        arc_form: &'a Option<String>,
        sides: Option<u32>,
        weight: &'a str,
        thinness: &'a Option<String>,
        style: &'a str,
        color: &'a str,
        color_cycle: &'a [String],
        filled: bool,
        surface: &'a Option<MaterialSurface>,
        intensity: &'a str,
        process: &'a Option<String>,
        carve: &'a Option<String>,
        variation: &'a Option<MaterialVariation>,
        ink_spread: bool,
        layout: &'a Option<String>,
        path: &'a Option<String>,
        rhythm_spacing: &'a Option<String>,
        fade: &'a Option<String>,
        density: &'a Option<String>,
        count: u32,
        rows: Option<u32>,
        cols: Option<u32>,
        relation: &'a Option<MaterialRelation>,
    }
    #[derive(Serialize)]
    struct SeedSource<'a> {
        background: &'a str,
        ground: &'a str,
        canvas_ratio: [u32; 2],
        presence: &'a Option<MaterialPresence>,
        mirrors: &'a [[u32; 2]],
        instructions: Vec<SeedInstruction<'a>>,
    }
    let seed_source = SeedSource {
        background: &background_name,
        ground: &ground,
        canvas_ratio,
        presence: &presence,
        mirrors: &mirrors,
        instructions: instructions
            .iter()
            .map(|i| SeedInstruction {
                index: i.index,
                primitive: &i.primitive,
                arc_form: &i.arc_form,
                sides: i.sides,
                weight: &i.weight,
                thinness: &i.thinness,
                style: &i.style,
                color: &i.color,
                color_cycle: &i.color_cycle,
                filled: i.filled,
                surface: &i.surface,
                intensity: &i.intensity,
                process: &i.process,
                carve: &i.carve,
                variation: &i.variation,
                ink_spread: i.ink_spread,
                layout: &i.layout,
                path: &i.path,
                rhythm_spacing: &i.rhythm_spacing,
                fade: &i.fade,
                density: &i.density,
                count: i.count,
                rows: i.rows,
                cols: i.cols,
                relation: &i.relation,
            })
            .collect(),
    };
    let seed_source_bytes = crate::digest::canonical_json_bytes(&seed_source)
        .map_err(|error| ComposeError::internal(error.to_string()))?;
    let seed_source_digest = crate::digest::domain_separated_digest(
        crate::digest::SEED_SOURCE_DOMAIN_V2,
        &seed_source_bytes,
    );
    let seed = crate::digest::onpu_seed_v2(
        &seed_source_digest,
        options.render_seed,
        options.composition_seed,
    );

    let gaze_structure = scene
        .as_ref()
        .and_then(|s| crate::gaze::analyze_gaze_structure(s, score, &instructions, &mirrors));

    let material = OnpuMaterial {
        schema: MATERIAL_SCHEMA.into(),
        score_digest,
        render_engine_version: inku_render::RENDER_ENGINE_VERSION.into(),
        seed: DecimalSeed(seed),
        ground,
        absorb_milli: milli(support.absorb),
        tooth_milli: milli(support.tooth),
        background: background_name,
        canvas_ratio,
        presence,
        instructions,
        mirrors,
        chunk_source: chunk_source.into(),
        diagnostics,
        gaze_structure,
    };
    Ok((material, scene))
}

/// The drawn marks of one instruction, in performed and instance order,
/// thinned evenly by instance to [`MAXIMUM_MARKS_PER_INSTRUCTION`].
fn drawn_marks(
    scene: &GeometryScene,
    index: usize,
    instruction: &Instruction,
    names_by_hex: &BTreeMap<String, String>,
    diagnostics: &mut Vec<String>,
) -> Vec<MaterialMark> {
    let mut marks: Vec<_> = scene
        .marks
        .iter()
        .filter(|mark| mark.source_index == index)
        .collect();
    marks.sort_by_key(|mark| (mark.performed_index, mark.instance_index));
    let total = marks.len();
    if total > MAXIMUM_MARKS_PER_INSTRUCTION {
        marks = (0..MAXIMUM_MARKS_PER_INSTRUCTION)
            .map(|k| marks[k * total / MAXIMUM_MARKS_PER_INSTRUCTION])
            .collect();
        diagnostics.push(format!("marks_thinned:{index}:{total}"));
    }
    let fallback = name_of(&instruction.color);
    marks
        .into_iter()
        .map(|mark| material_mark(mark, scene.canvas, names_by_hex, &fallback))
        .collect()
}

/// The instruction a relation is to: the Score's target, else, without an
/// anchor, the shape before it (two before for `between`), as the drawing
/// reads an older Score's relation (`legacy_target`).
fn relation_target(index: usize, relation: &Relation) -> Option<usize> {
    relation.target_instruction_index.or_else(|| {
        if relation.target_anchor_index.is_some() {
            return None;
        }
        index.checked_sub(if relation.kind == RelationType::Between {
            2
        } else {
            1
        })
    })
}

fn material_instruction(
    index: usize,
    chunk: Option<u16>,
    geometry: &str,
    instruction: &Instruction,
    marks: Vec<MaterialMark>,
    mapping: &MappingAsset,
) -> Result<MaterialInstruction, ComposeError> {
    let arrangement = instruction.arrangement.as_ref();
    let weight = mapping
        .weight_alias
        .get(&name_of(&instruction.weight))
        .cloned()
        .ok_or_else(|| ComposeError::internal("tool missing from the mapping"))?;
    Ok(MaterialInstruction {
        index: index as u32,
        chunk,
        geometry: geometry.into(),
        primitive: name_of(&instruction.primitive),
        arc_form: instruction.arc_form.as_ref().map(name_of),
        sides: instruction.sides.map(|sides| sides as u32),
        weight,
        thinness: instruction.thinness.as_ref().map(name_of),
        style: name_of(&instruction.style),
        color: name_of(&instruction.color),
        color_cycle: arrangement
            .map(|arrangement| arrangement.color_cycle.iter().map(name_of).collect())
            .unwrap_or_default(),
        filled: instruction.filled,
        surface: instruction.surface.as_ref().map(|surface| MaterialSurface {
            texture: name_of(&surface.texture),
            density_milli: milli(surface.density),
            scale_milli: milli(surface.scale),
            direction: name_of(&surface.direction),
            spacing_gradient: name_of(&surface.spacing_gradient),
            tone_steps: surface.tone_steps,
        }),
        intensity: name_of(&instruction.surface_intensity),
        process: instruction.process.as_ref().map(name_of),
        carve: (instruction.mode_ == InstructionMode::Carve)
            .then(|| name_of(&instruction.carve_depth.unwrap_or(CarveDepth::Half))),
        variation: instruction
            .variation
            .as_ref()
            .map(|variation| MaterialVariation {
                amplitude: name_of(&variation.amplitude),
                frequency: name_of(&variation.frequency),
                quality: name_of(&variation.quality),
                dimensions: variation.dimensions.iter().map(name_of).collect(),
            }),
        ink_spread: instruction.ink_spread.is_some(),
        layout: arrangement.map(|arrangement| name_of(&arrangement.layout)),
        path: arrangement.map(|arrangement| name_of(&arrangement.path)),
        rhythm_spacing: arrangement.map(|arrangement| name_of(&arrangement.rhythm_spacing)),
        fade: arrangement.map(|arrangement| name_of(&arrangement.fade)),
        density: arrangement.map(|arrangement| name_of(&arrangement.density)),
        count: arrangement.map_or(1, |arrangement| arrangement.count),
        rows: arrangement.and_then(|arrangement| arrangement.rows),
        cols: arrangement.and_then(|arrangement| arrangement.cols),
        relation: instruction
            .relation
            .as_ref()
            .map(|relation| MaterialRelation {
                kind: name_of(&relation.kind),
                target: relation_target(index, relation).map(|target| target as u32),
            }),
        marks,
    })
}
