//! The things of a drawn work a finger can take hold of: which one is under a
//! point, and what moves with it (action `grab_map`).

use std::collections::{BTreeMap, BTreeSet};

use inku_ddl::ddl_title_name;
use inku_render::geometry_export::{GeometryMark, GeometryShape, export_geometry_drawn_marks};
use inku_render::types::RenderRequest;
use inku_score::math::DetFloat;
use inku_score::{
    HardResourcePolicy, Instruction, MirrorBodyRef, OperationalResourceBudget, Score,
    ScoreSourceOwner,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Composition, Doc, Paper, Readings, Refusal, paper_of, refuse, titled_source};
use crate::description_composition::composed_thing_titles;
use crate::description_laws::{center, sentence_box, union};
use crate::machine::PipelineConfig;

/// A mark is touched directly inside its fill, or this share of the finger's
/// reach from its line.
const DIRECT_REACH: f64 = 0.3;
/// A thing over this share of the paper is taken only where nothing smaller is
/// near, and takes nothing along.
const LARGE_THING: f64 = 0.5;
/// More marks than this are not read; the sentences' boxes stand for them.
const MAXIMUM_MARKS: usize = 20_000;

/// What moves with a held thing (the trial's "recommended 0.6"): a sentence
/// with this share of its box inside the held box,
const FOLLOWER_INSIDE: f64 = 0.6;
/// no larger than this share of the paper,
const FOLLOWER_AREA: f64 = 0.25;
/// and smaller than the held box, or up to this many times it (a shadow, an
/// outline) when their centers are near:
const COMPANION_AREA: f64 = 1.3;
/// within this share of the held box's width and height.
const COMPANION_CENTER: f64 = 0.25;
/// A line's box is as wide as this at least when areas are compared.
const THINNEST_BOX: f64 = 0.004;

/// The input of a saved render, as `render_saved_svg_limited` takes it.
#[derive(Deserialize)]
struct RenderInput {
    request: SavedRequest,
    hard_policy: HardResourcePolicy,
    operational_budget: OperationalResourceBudget,
    #[serde(rename = "clip")]
    _clip: serde::de::IgnoredAny,
}

#[derive(Deserialize)]
struct SavedRequest {
    score: Value,
    /// Read apart: a tagged request cannot carry its 128-bit seeds.
    options: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GrabMapRequest {
    config: PipelineConfig,
    ddl: String,
    #[serde(default)]
    own_record: Option<Value>,
    #[serde(default)]
    inherited_record: Option<Value>,
    #[serde(default)]
    derivation_kind: Option<String>,
    render: RenderInput,
    #[serde(default)]
    point: Option<[f64; 2]>,
    #[serde(default)]
    reach: Option<f64>,
}

/// Sentences that move as one: their lines (without title and blank lines) and
/// their instructions in the saved Score, their box, and how far it can go on
/// each axis (canvas fractions).
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Piece {
    lines: BTreeSet<usize>,
    instructions: BTreeSet<usize>,
    #[serde(rename = "box")]
    area: [f64; 4],
    dx: [f64; 2],
    dy: [f64; 2],
}

/// A thing of the work: a chunk, or a sentence of a work without chunks.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Unit {
    id: usize,
    title: Option<String>,
    thing: Option<u64>,
    text: String,
    alone: Option<Piece>,
    together: Option<Piece>,
    /// Why it cannot be held, when it cannot.
    reason: Option<&'static str>,
}

/// How far a box can go along one axis without leaving the canvas further.
pub(super) fn room(low: f64, high: f64) -> [f64; 2] {
    [(0.0 - low).min(0.0), (1.0 - high).max(0.0)]
}

/// The saved Score, or an invalid request.
pub(super) fn read_score(score: &Value) -> Result<(Score, Vec<usize>), Refusal> {
    let read = inku_score::read_saved_score_value(score.clone())
        .map_err(|error| refuse("invalid_request", error.to_string()))?;
    let hidden = read.omitted_instructions.iter().map(|item| item.index);
    Ok((read.score, hidden.collect()))
}

/// Each sentence of a work with its box and its instructions in the saved Score,
/// and the sentences the Score ties into one thing.
pub(super) struct Sentences {
    pub(super) boxes: Vec<Option<[f64; 4]>>,
    pub(super) instructions: Vec<Vec<usize>>,
    /// The first sentence of the thing each one belongs to.
    thing: Vec<usize>,
}

impl Sentences {
    pub(super) fn of(doc: &Doc, paper: Paper, score: &Score) -> Self {
        let sources = source_lines(doc, paper);
        let owners: Vec<Vec<usize>> = score
            .instructions
            .iter()
            .map(|instruction| owner_lines(instruction, &sources))
            .collect();
        let mut instructions = vec![Vec::new(); doc.lines.len()];
        for (index, lines) in owners.iter().enumerate() {
            for line in lines {
                instructions[*line].push(index);
            }
        }
        let mut thing: Vec<usize> = (0..doc.lines.len()).collect();
        for tie in ties(score) {
            let lines: Vec<usize> = tie
                .into_iter()
                .filter_map(|index| owners.get(index))
                .flatten()
                .map(|line| thing[*line])
                .collect();
            if let Some(first) = lines.iter().min().copied() {
                for owner in &mut thing {
                    if lines.contains(owner) {
                        *owner = first;
                    }
                }
            }
        }
        Self {
            boxes: doc
                .lines
                .iter()
                .map(|line| {
                    paper
                        .parse(line)
                        .map(|numbers| sentence_box(&numbers, paper.units))
                })
                .collect(),
            instructions,
            thing,
        }
    }

    /// The lines with every line tied to one of them.
    pub(super) fn tied(&self, lines: impl IntoIterator<Item = usize>) -> BTreeSet<usize> {
        let things: BTreeSet<usize> = lines.into_iter().map(|line| self.thing[line]).collect();
        (0..self.thing.len())
            .filter(|line| things.contains(&self.thing[*line]))
            .collect()
    }

    pub(super) fn instructions_of(&self, lines: &BTreeSet<usize>) -> BTreeSet<usize> {
        lines
            .iter()
            .flat_map(|line| &self.instructions[*line])
            .copied()
            .collect()
    }

    pub(super) fn box_of(&self, lines: &BTreeSet<usize>) -> Option<[f64; 4]> {
        union(lines.iter().filter_map(|line| self.boxes[*line]))
    }

    fn piece(&self, lines: BTreeSet<usize>) -> Option<Piece> {
        let area = self.box_of(&lines)?;
        Some(Piece {
            instructions: self.instructions_of(&lines),
            lines,
            area,
            dx: room(area[0], area[2]),
            dy: room(area[1], area[3]),
        })
    }

    /// The held lines with the smaller things on them.
    fn with_followers(&self, held: &Piece) -> BTreeSet<usize> {
        let followers = (0..self.boxes.len()).filter(|line| {
            !held.lines.contains(line)
                && !self.instructions[*line].is_empty()
                && self.boxes[*line].is_some_and(|area| follows(area, held.area))
        });
        let followers: Vec<usize> = followers.collect();
        self.tied(held.lines.iter().copied().chain(followers))
    }
}

/// The line of each instruction the DDL reads, by its number in the reading.
fn source_lines(doc: &Doc, paper: Paper) -> Vec<Option<usize>> {
    let source = doc.titled(paper.language);
    let mut line_of = Vec::new();
    let mut next = 0;
    for line in source.split('\n') {
        let drawn = !line.trim().is_empty() && ddl_title_name(line).is_none();
        line_of.push(drawn.then_some(next));
        next += usize::from(drawn);
    }
    let Some(document) = paper.read.locks.clone().and_then(|locks| {
        inku_ddl::NormalizedDdlDocument::new(&source, paper.language, locks).ok()
    }) else {
        return Vec::new();
    };
    let compilation = inku_ddl::compile_typed_ddl(
        document,
        paper.definitions,
        None,
        crate::description_laws::LIMITS,
    );
    let Some(semantic) = compilation.semantic_document else {
        return Vec::new();
    };
    semantic
        .ast
        .instructions
        .iter()
        .map(|instruction| {
            let start = instruction.entity.head.source().span.start_byte;
            let line = source.as_bytes()[..start]
                .iter()
                .filter(|byte| **byte == b'\n')
                .count();
            line_of.get(line).copied().flatten()
        })
        .collect()
}

/// The lines an instruction of the Score was drawn for.
fn owner_lines(instruction: &Instruction, sources: &[Option<usize>]) -> Vec<usize> {
    let owner = instruction
        .arrangement
        .as_ref()
        .and_then(|arrangement| arrangement.resolved.as_ref())
        .map(|resolved| &resolved.owner);
    let indexes = match owner {
        None => &[][..],
        Some(ScoreSourceOwner::SourceInstruction { instruction_index }) => {
            std::slice::from_ref(instruction_index)
        }
        Some(ScoreSourceOwner::MacroEmit {
            source_instruction_index,
            ..
        }) => std::slice::from_ref(source_instruction_index),
        Some(ScoreSourceOwner::OrdinaryGroup {
            source_instruction_indices,
        }) => source_instruction_indices,
    };
    let lines: BTreeSet<usize> = indexes
        .iter()
        .filter_map(|index| sources.get(*index).copied().flatten())
        .collect();
    lines.into_iter().collect()
}

/// The sets of instructions the Score places together: a group, a mirrored
/// pair, and a mark with what it is placed on.
fn ties(score: &Score) -> Vec<Vec<usize>> {
    let mut ties: Vec<Vec<usize>> = Vec::new();
    ties.extend(
        score
            .placement_groups
            .iter()
            .map(|group| (group.start..group.end).collect()),
    );
    ties.extend(
        score
            .fill_groups
            .iter()
            .map(|group| (group.start..group.end).collect()),
    );
    ties.extend(
        score
            .transform_groups
            .iter()
            .map(|group| (group.start..group.end).collect()),
    );
    ties.extend(
        score
            .repetition_groups
            .iter()
            .map(|group| (group.member.start..group.member.end).collect()),
    );
    let body = |body: &MirrorBodyRef| match body {
        MirrorBodyRef::Instruction { instruction_index } => {
            Some(*instruction_index..instruction_index + 1)
        }
        MirrorBodyRef::RepetitionGroup {
            repetition_group_index,
        } => score
            .repetition_groups
            .get(*repetition_group_index)
            .map(|group| group.member.start..group.member.end),
        MirrorBodyRef::PlacementMember {
            placement_group_index,
            member_index,
        } => score
            .placement_groups
            .get(*placement_group_index)
            .and_then(|group| group.members.get(*member_index))
            .map(|member| member.start..member.end),
        MirrorBodyRef::PlacementGroup {
            placement_group_index,
        } => score
            .placement_groups
            .get(*placement_group_index)
            .map(|group| group.start..group.end),
    };
    ties.extend(score.mirror_relations.iter().map(|relation| {
        [&relation.target, &relation.follower]
            .into_iter()
            .filter_map(body)
            .flatten()
            .collect()
    }));
    for (index, instruction) in score.instructions.iter().enumerate() {
        if let Some(relation) = &instruction.relation
            && relation.target_anchor_index.is_none()
            && let Some(target) = relation
                .target_instruction_index
                .or_else(|| index.checked_sub(1))
        {
            ties.push(vec![target, index]);
        }
    }
    ties.extend((0..score.anchors.len()).map(|anchor| anchor_users(score, anchor)));
    ties
}

/// The instructions placed by an anchor point.
pub(super) fn anchor_users(score: &Score, anchor: usize) -> Vec<usize> {
    let related = score
        .instructions
        .iter()
        .enumerate()
        .filter(|(_, instruction)| {
            instruction
                .relation
                .as_ref()
                .is_some_and(|relation| relation.target_anchor_index == Some(anchor))
        })
        .map(|(index, _)| index);
    let members = score
        .placement_groups
        .iter()
        .flat_map(|group| &group.members)
        .chain(score.fill_groups.iter().flat_map(|group| &group.members))
        .chain(score.repetition_groups.iter().map(|group| &group.member))
        .filter(|member| member.anchor_indices.contains(&anchor))
        .flat_map(|member| member.start..member.end);
    let transformed = score
        .transform_groups
        .iter()
        .filter(|group| group.anchor_indices.contains(&anchor))
        .flat_map(|group| group.start..group.end);
    related.chain(members).chain(transformed).collect()
}

fn size(area: [f64; 4]) -> f64 {
    (area[2] - area[0]) * (area[3] - area[1])
}

/// The box, no thinner than [`THINNEST_BOX`] on either axis.
fn thickened(area: [f64; 4]) -> [f64; 4] {
    let axis = |low: f64, high: f64| {
        if high - low < THINNEST_BOX {
            let middle = (low + high) / 2.0;
            (middle - THINNEST_BOX / 2.0, middle + THINNEST_BOX / 2.0)
        } else {
            (low, high)
        }
    };
    let ((x0, x1), (y0, y1)) = (axis(area[0], area[2]), axis(area[1], area[3]));
    [x0, y0, x1, y1]
}

/// Whether a sentence's box moves with the held one.
fn follows(area: [f64; 4], held: [f64; 4]) -> bool {
    let (a, h) = (thickened(area), thickened(held));
    let shared =
        (a[2].min(h[2]) - a[0].max(h[0])).max(0.0) * (a[3].min(h[3]) - a[1].max(h[1])).max(0.0);
    let (at, of) = (center(area), center(held));
    let near = (at[0] - of[0]).abs() <= COMPANION_CENTER * (held[2] - held[0])
        && (at[1] - of[1]).abs() <= COMPANION_CENTER * (held[3] - held[1]);
    size(h) <= LARGE_THING
        && size(a) <= FOLLOWER_AREA
        && shared / size(a) >= FOLLOWER_INSIDE
        && (size(a) < size(h) || (near && size(a) <= COMPANION_AREA * size(h)))
}

/// The things of the work, in the order of the DDL.
fn units(
    doc: &Doc,
    paper: Paper,
    sentences: &Sentences,
    composition: Option<&Composition>,
) -> Vec<Unit> {
    let titles = composition.map(|composition| {
        composed_thing_titles(&composition.owners, &composition.things, paper.language)
    });
    let chunks = doc.units();
    let members: Vec<(Option<String>, Vec<usize>)> = if chunks.is_empty() {
        (0..doc.lines.len())
            .map(|line| (None, vec![line]))
            .collect()
    } else {
        chunks
            .into_iter()
            .map(|title| {
                let lines = doc.members(&title);
                (Some(title), lines)
            })
            .collect()
    };
    members
        .into_iter()
        .enumerate()
        .map(|(id, (title, own))| {
            let alone = sentences.piece(sentences.tied(own.iter().copied()));
            let reason = reason(doc, paper, sentences, &own, alone.as_ref());
            let alone = alone.filter(|_| reason.is_none());
            let together = alone
                .as_ref()
                .and_then(|alone| sentences.piece(sentences.with_followers(alone)));
            Unit {
                id,
                thing: title
                    .as_deref()
                    .and_then(|title| thing_titled(titles.as_ref(), title)),
                title,
                text: doc.lines[own[0]].clone(),
                alone,
                together,
                reason,
            }
        })
        .collect()
}

/// The composition record's thing with this title.
pub(super) fn thing_titled(titles: Option<&BTreeMap<u64, String>>, title: &str) -> Option<u64> {
    titles?
        .iter()
        .find(|(_, name)| name.as_str() == title)
        .map(|(number, _)| *number)
}

/// Why a thing cannot be held.
fn reason(
    doc: &Doc,
    paper: Paper,
    sentences: &Sentences,
    own: &[usize],
    alone: Option<&Piece>,
) -> Option<&'static str> {
    if own.iter().any(|line| paper.scene_word(&doc.lines[*line])) {
        return Some("scene_word");
    }
    if own
        .iter()
        .all(|line| sentences.instructions[*line].is_empty())
    {
        return Some("not_drawn");
    }
    let Some(alone) = alone.filter(|_| own.iter().all(|line| sentences.boxes[*line].is_some()))
    else {
        return Some("no_numeric_place");
    };
    let [x0, y0, x1, y1] = alone.area;
    if x0 <= 0.0 && y0 <= 0.0 && x1 >= 1.0 && y1 >= 1.0 {
        return Some("background");
    }
    (x1 - x0 > 1.0 || y1 - y0 > 1.0).then_some("too_large")
}

/// What the finger is on: how near each thing's marks come to it.
#[derive(Clone, Copy)]
struct Touch {
    /// Its nearest mark, in short-edge units.
    distance: f64,
    /// The place in the painting order of the last mark touched directly.
    direct: Option<usize>,
}

/// The thing under the finger: the smallest one touched directly, else the
/// nearest within reach, else a large one touched directly.
fn picked(
    units: &[Unit],
    marks: impl Iterator<Item = (usize, f64)>,
    reach: f64,
    owners: &BTreeMap<usize, usize>,
) -> Option<usize> {
    let mut touches: BTreeMap<usize, Touch> = BTreeMap::new();
    for (order, (owner, distance)) in marks.enumerate() {
        let Some(unit) = owners.get(&owner) else {
            continue;
        };
        let touch = touches.entry(*unit).or_insert(Touch {
            distance,
            direct: None,
        });
        touch.distance = touch.distance.min(distance);
        if distance <= reach * DIRECT_REACH {
            touch.direct = Some(order);
        }
    }
    let area = |unit: usize| {
        units[unit]
            .alone
            .as_ref()
            .map_or(f64::INFINITY, |alone| size(alone.area))
    };
    let direct = |large: bool| {
        touches
            .iter()
            .filter(|(unit, _)| (area(**unit) > LARGE_THING) == large)
            .filter_map(|(unit, touch)| Some((*unit, touch.direct?)))
            .min_by(|(a, at_a), (b, at_b)| area(*a).total_cmp(&area(*b)).then(at_b.cmp(at_a)))
            .map(|(unit, _)| unit)
    };
    direct(false)
        .or_else(|| {
            touches
                .iter()
                .filter(|(unit, touch)| area(**unit) <= LARGE_THING && touch.distance <= reach)
                .min_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance))
                .map(|(unit, _)| *unit)
        })
        .or_else(|| direct(true))
}

/// The thing each key (an instruction, or a line) takes hold of: the one it is
/// written in, else one it is tied to.
fn owners_of(
    units: &[Unit],
    keys: impl Fn(&Piece) -> &BTreeSet<usize>,
    own: impl Fn(usize) -> Vec<usize>,
) -> BTreeMap<usize, usize> {
    let mut owners = BTreeMap::new();
    for unit in units {
        for key in unit.alone.iter().flat_map(&keys) {
            owners.entry(*key).or_insert(unit.id);
        }
    }
    for unit in units.iter().filter(|unit| unit.alone.is_some()) {
        for key in own(unit.id) {
            owners.insert(key, unit.id);
        }
    }
    owners
}

fn segment_distance(at: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let share = if length > 0.0 {
        (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a[0] + share * dx - at[0]).dhypot(a[1] + share * dy - at[1])
}

fn encloses(contour: &[[f64; 2]], at: [f64; 2]) -> bool {
    let mut inside = false;
    for (index, a) in contour.iter().enumerate() {
        let b = contour[(index + 1) % contour.len()];
        if (a[1] > at[1]) != (b[1] > at[1])
            && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// How far a point is from a mark's paint, in short-edge units: zero inside a
/// fill or on a line's width. A mark cut away there by its fill's edge is not.
fn mark_distance(mark: &GeometryMark, filled: bool, at: [f64; 2]) -> f64 {
    if !mark.clips.iter().all(|clip| encloses(clip, at)) {
        return f64::INFINITY;
    }
    if let Some(fill) = &mark.pair_fill
        && encloses(&fill.points, at)
    {
        return 0.0;
    }
    let (points, closed) = match &mark.shape {
        GeometryShape::Round { center, radii } => (
            (0..48)
                .map(|step| {
                    let turn = f64::from(step) * std::f64::consts::TAU / 48.0;
                    [
                        center[0] + radii[0] * turn.dcos(),
                        center[1] + radii[1] * turn.dsin(),
                    ]
                })
                .collect(),
            true,
        ),
        GeometryShape::Contour { points } => (points.clone(), true),
        GeometryShape::Path { points } => (points.clone(), false),
    };
    let [a, b, c, d, e, f] = mark.transform;
    let points: Vec<[f64; 2]> = points
        .into_iter()
        .map(|[x, y]| [a * x + c * y + e, b * x + d * y + f])
        .collect();
    if closed && filled && encloses(&points, at) {
        return 0.0;
    }
    let mut distance = points
        .windows(2)
        .map(|pair| segment_distance(at, pair[0], pair[1]))
        .fold(f64::INFINITY, f64::min);
    if let (Some(first), Some(last)) = (points.first(), points.last())
        && (closed || points.len() == 1)
    {
        distance = distance.min(segment_distance(at, *last, *first));
    }
    (distance - mark.width / 2.0).max(0.0)
}

fn box_distance(area: [f64; 4], units: [f64; 2], at: [f64; 2]) -> f64 {
    let axis = |low: f64, high: f64, at: f64| (low - at).max(at - high).max(0.0);
    axis(area[0] * units[0], area[2] * units[0], at[0]).dhypot(axis(
        area[1] * units[1],
        area[3] * units[1],
        at[1],
    ))
}

pub(super) fn grab_map(request: GrabMapRequest) -> Result<Value, Refusal> {
    let score = &request.render.request.score;
    if super::fitted(request.derivation_kind.as_deref(), score) {
        return Err(refuse("fitted", "the work is fitted onto another paper"));
    }
    let options = serde_json::from_value(request.render.request.options)
        .map_err(|error| refuse("invalid_request", error.to_string()))?;
    let composition = super::record_of(
        request.own_record.as_ref(),
        request.inherited_record.as_ref(),
    )?;
    let (score, hidden) = read_score(score)?;
    let read = Readings::of(&request.config.definitions);
    let (paper, _) = paper_of(&request.config, &read)?;
    let doc = Doc::of(&titled_source(
        &request.ddl,
        composition.as_ref(),
        paper.language,
    ));
    let sentences = Sentences::of(&doc, paper, &score);
    let units = units(&doc, paper, &sentences, composition.as_ref());
    let picked = request.point.and_then(|[x, y]| {
        let at = [x * paper.units[0], y * paper.units[1]];
        let reach = request.reach.unwrap_or(0.0);
        let own_lines = |id: usize| match &units[id].title {
            Some(title) => doc.members(title),
            None => vec![id],
        };
        // An object's body is drawn in its square, and a texture covers its
        // shape: neither shape is a fill, but both are painted inside.
        let painted: BTreeSet<usize> = score
            .object_templates
            .iter()
            .map(|template| template.instruction_index)
            .chain(
                score
                    .instructions
                    .iter()
                    .enumerate()
                    .filter(|(_, instruction)| instruction.surface.is_some())
                    .map(|(index, _)| index),
            )
            .collect();
        let scene = export_geometry_drawn_marks(
            &RenderRequest { score, options },
            &request.render.hard_policy,
            request.render.operational_budget,
            MAXIMUM_MARKS,
        );
        match scene {
            Ok(scene) => {
                let owners = owners_of(
                    &units,
                    |piece| &piece.instructions,
                    |id| {
                        let lines = own_lines(id).into_iter();
                        lines
                            .flat_map(|line| sentences.instructions[line].clone())
                            .collect()
                    },
                );
                let marks = scene
                    .marks
                    .iter()
                    .filter(|mark| !hidden.contains(&mark.source_index))
                    .map(|mark| {
                        let filled = mark.filled || painted.contains(&mark.source_index);
                        (mark.source_index, mark_distance(mark, filled, at))
                    });
                picked(&units, marks, reach, &owners)
            }
            Err(_) => {
                let owners = owners_of(&units, |piece| &piece.lines, own_lines);
                let boxes = sentences
                    .boxes
                    .iter()
                    .enumerate()
                    .filter_map(|(line, area)| {
                        Some((line, box_distance((*area)?, paper.units, at)))
                    });
                picked(&units, boxes, reach, &owners)
            }
        }
    });
    Ok(json!({"picked": picked, "units": units}))
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::chunk_moves_json;
    use super::*;
    use inku_ddl::ResolvedInstructionLanguage;

    /// A flower on its shadow, snow over the whole paper, and a thin line.
    pub(crate) const CAMELLIA: &str = "画面比1:1。\n背景を青で埋める。\n\n「影」\n\
        画面の横0.52、縦0.52の位置に、幅0.32、高さ0.32の灰の水彩の塗りの楕円を1個置く。\n\n「椿」\n\
        画面の横0.5、縦0.5の位置に、直径0.3の赤のガッシュの塗りの円を1個置く。\n\
        画面の横0.5、縦0.5の位置に、直径0.08の黄のガッシュの塗りの円を1個置く。\n\n「雪」\n\
        「空」（横0〜1、縦0〜1）に、直径0.02の白のガッシュの塗りの円を30個散らす。\n\n「枝」\n\
        画面の横0.1、縦0.8から横0.9、縦0.8まで、黒のペンの細い線を1本引く。";

    pub(crate) fn config() -> PipelineConfig {
        let mut config = crate::focused_flow::config();
        config.language = ResolvedInstructionLanguage::Ja;
        config
    }

    pub(crate) fn ask(request: &Value) -> Value {
        serde_json::from_slice(&chunk_moves_json(&serde_json::to_vec(request).unwrap())).unwrap()
    }

    /// The Score the DDL is drawn as.
    pub(crate) fn drawn(config: &PipelineConfig, ddl: &str) -> Value {
        let document =
            crate::recompose::document(ddl, config.language, &config.definitions).unwrap();
        let result = crate::core_boundary::compile_with_resources(
            document,
            &config.definitions,
            &config.compiler,
        )
        .unwrap();
        serde_json::to_value(result.score().unwrap()).unwrap()
    }

    pub(crate) fn render_input(config: &PipelineConfig, score: &Value) -> Value {
        json!({
            "request": {"score": score, "options": {"resolved_color_map": {}, "catalog_id": null,
                "canvas": {"width": 1000.0, "height": 1000.0}, "canvas_aspect_id": "square",
                "svg_profile": "display", "render_seed": 7, "composition_seed": null,
                "wild": false}},
            "hard_policy": config.compiler.hard_resource_policy,
            "operational_budget": config.compiler.operational_resource_budget,
            "clip": {},
        })
    }

    fn map(ddl: &str, point: Option<[f64; 2]>) -> Value {
        let config = config();
        let score = drawn(&config, ddl);
        let answer = ask(&json!({"action": "grab_map", "config": config, "ddl": ddl,
            "render": render_input(&config, &score), "point": point, "reach": 0.036}));
        assert_eq!(answer["outcome"], "ok", "{answer}");
        answer
    }

    #[test]
    fn a_finger_takes_the_thing_it_touches_and_what_is_on_it() {
        let answer = map(CAMELLIA, Some([0.4, 0.5]));
        let units = answer["units"].as_array().unwrap();
        let titles: Vec<&str> = units.iter().map(|u| u["title"].as_str().unwrap()).collect();
        assert_eq!(titles, ["影", "椿", "雪", "枝"]);
        // The flower lies on its shadow; the smaller is taken.
        assert_eq!(answer["picked"], 1);
        assert_eq!(units[1]["alone"]["lines"], json!([3, 4]));
        assert_eq!(units[1]["alone"]["instructions"], json!([1, 2]));
        assert_eq!(units[1]["together"]["lines"], json!([2, 3, 4]));
        assert_eq!(units[1]["together"]["instructions"], json!([0, 1, 2]));
        let near = |value: &Value, expected: &[f64]| {
            let value: Vec<f64> = serde_json::from_value(value.clone()).unwrap();
            assert!(
                value
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| (a - b).abs() < 1e-9),
                "{value:?}"
            );
        };
        near(&units[1]["alone"]["box"], &[0.35, 0.35, 0.65, 0.65]);
        near(&units[1]["alone"]["dx"], &[-0.35, 0.35]);
        near(&units[1]["together"]["dy"], &[-0.35, 0.32]);
        // The snow covers the paper, so it is never held.
        assert_eq!(units[2]["reason"], "background");
        assert_eq!(units[2]["alone"], Value::Null);
        // Beside a thin line, whose box has no height.
        let answer = map(CAMELLIA, Some([0.2, 0.83]));
        assert_eq!(answer["picked"], 3);
        let branch = &answer["units"][3];
        assert_eq!(branch["alone"], branch["together"]);
        assert_eq!(map(CAMELLIA, Some([0.2, 0.2]))["picked"], Value::Null);
        assert_eq!(map(CAMELLIA, None)["picked"], Value::Null);
    }

    #[test]
    fn a_work_without_chunks_is_held_by_the_sentence() {
        let doc = Doc::of(CAMELLIA);
        let plain = doc.lines.join("\n");
        // On the flower's middle.
        let answer = map(&plain, Some([0.5, 0.5]));
        let units = answer["units"].as_array().unwrap();
        assert_eq!(units.len(), doc.lines.len());
        assert_eq!(answer["picked"], 4);
        assert_eq!(units[4]["text"], doc.lines[4]);
        assert_eq!(units[4]["together"]["lines"], json!([4]));
        assert_eq!(units[3]["together"]["lines"], json!([2, 3, 4]));
        assert_eq!(units[0]["reason"], "not_drawn");
        assert_eq!(units[0]["title"], Value::Null);
        assert_eq!(units[5]["reason"], "background");
    }

    #[test]
    fn a_textured_shape_is_held_by_its_inside_and_an_empty_one_by_its_line() {
        let ddl = |paint: &str| {
            format!(
                "画面比1:1。\n画面の横0.5、縦0.5の位置に、幅0.5、高さ0.4の灰のチョークの{paint}楕円を1個置く。"
            )
        };
        for paint in ["薄い細かい疎な粒の", "粗い疎な刷毛目の", "塗りの"] {
            assert_eq!(map(&ddl(paint), Some([0.5, 0.5]))["picked"], 1, "{paint}");
        }
        assert_eq!(map(&ddl("空の"), Some([0.5, 0.5]))["picked"], Value::Null);
        assert_eq!(map(&ddl("空の"), Some([0.25, 0.5]))["picked"], 1);
    }

    #[test]
    fn a_large_thing_is_held_only_where_nothing_smaller_is_near() {
        let ddl = "画面比1:1。\n\
            画面の横0.5、縦0.5の位置に、幅0.9、高さ0.9の青のガッシュの塗りの四角を1個置く。\n\
            画面の横0.5、縦0.5の位置に、直径0.1の赤のガッシュの塗りの円を1個置く。";
        assert_eq!(map(ddl, Some([0.58, 0.5]))["picked"], 2);
        let answer = map(ddl, Some([0.2, 0.2]));
        assert_eq!(answer["picked"], 1);
        // It takes nothing along.
        assert_eq!(answer["units"][1]["together"]["lines"], json!([1]));
    }

    #[test]
    fn a_line_is_held_where_the_hand_drew_it() {
        let config = config();
        for line in [
            "画面の横0.5、縦0.5の位置に、回転0度の青の太いガッシュの破線の長さ0.8の線を1本置く。",
            "画面の横0.5、縦0.5の位置に、回転30度の青の太いガッシュの長さ0.8の線を1本置く。",
        ] {
            let ddl = format!("画面比1:1。\n{line}");
            let score = drawn(&config, &ddl);
            let render = render_input(&config, &score);
            let input: RenderInput = serde_json::from_value(render.clone()).unwrap();
            let request = RenderRequest {
                score: read_score(&score).unwrap().0,
                options: serde_json::from_value(input.request.options).unwrap(),
            };
            // The painted dashes and strokes, turned as the painter turns them.
            let svg = inku_render::render::render_with_resources(
                request,
                &input.hard_policy,
                input.operational_budget,
                crate::appearance::CLIP,
            )
            .unwrap()
            .svg;
            let turn = svg.split("rotate(").nth(1).map(|rest| {
                let numbers = rest[..rest.find(')').unwrap()].split(' ');
                let numbers: Vec<f64> = numbers.map(|word| word.parse().unwrap()).collect();
                [numbers[0].to_radians(), numbers[1], numbers[2]]
            });
            let painted: Vec<[f64; 2]> = svg
                .split(" d=\"M ")
                .skip(1)
                .flat_map(|path| path[..path.find('"').unwrap()].split(['M', 'L']))
                .filter_map(|point| {
                    let mut numbers = point.trim().trim_end_matches(" Z").split(' ');
                    let x = numbers.next()?.parse::<f64>().ok()?;
                    Some([x, numbers.next()?.parse::<f64>().ok()?])
                })
                .map(|[x, y]| match turn {
                    Some([turn, cx, cy]) => {
                        let (sin, cos) = (turn.dsin(), turn.dcos());
                        let (x, y) = (x - cx, y - cy);
                        [
                            (cx + x * cos - y * sin) / 1000.0,
                            (cy + x * sin + y * cos) / 1000.0,
                        ]
                    }
                    None => [x / 1000.0, y / 1000.0],
                })
                .collect();
            let angle = turn.map_or(0.0, |turn| turn[0]);
            let away =
                |at: &[f64; 2]| ((at[1] - 0.5) * angle.dcos() - (at[0] - 0.5) * angle.dsin()).abs();
            let farthest = painted
                .iter()
                .max_by(|a, b| away(a).total_cmp(&away(b)))
                .unwrap();
            // With gesture capped at 2%, keep the probe beyond the straight
            // line's half-width (0.004) plus the picking radius.
            let reach = 0.005;
            assert!(away(farthest) > 0.004 + reach, "{line}: {}", away(farthest));
            let picked = |point: [f64; 2]| {
                ask(&json!({"action": "grab_map", "config": config, "ddl": ddl,
                    "render": render, "point": point, "reach": reach}))["picked"]
                    .clone()
            };
            assert_eq!(picked(*farthest), 1, "{line}");
            // The same way off the asked line on its other side: bare paper.
            let across = [-angle.dsin(), angle.dcos()];
            let side = (farthest[1] - 0.5) * across[1] + (farthest[0] - 0.5) * across[0];
            let bare = [
                farthest[0] - 2.0 * side * across[0],
                farthest[1] - 2.0 * side * across[1],
            ];
            assert_eq!(picked(bare), Value::Null, "{line}");
        }
    }

    #[test]
    fn the_boxes_stand_for_marks_that_cannot_be_read() {
        let config = config();
        let score = drawn(&config, CAMELLIA);
        let mut render = render_input(&config, &score);
        // No budget: the marks are not performed.
        for budget in ["/hard_policy/budget/maximum", "/operational_budget/maximum"] {
            for value in render
                .pointer_mut(budget)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .values_mut()
            {
                *value = json!(0);
            }
        }
        let mut request = json!({"action": "grab_map", "config": config, "ddl": CAMELLIA,
            "render": render, "point": [0.4, 0.5], "reach": 0.036});
        assert_eq!(ask(&request)["picked"], 1);
        request["derivation_kind"] = json!("canvas_fit");
        assert_eq!(ask(&request)["reason"], "fitted");
        request["unknown"] = json!(1);
        assert_eq!(ask(&request)["error"], "invalid_request");
    }
}
