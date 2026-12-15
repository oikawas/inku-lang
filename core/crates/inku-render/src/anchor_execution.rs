//! Event execution keeps point targets and drawable targets in the same scope.

use super::*;
use crate::anchor_schedule::{AnchorSchedule, ScheduleNode, group_contains, schedule};
use crate::performance::PerformedInstruction;
use crate::planning::{Bounds, PlanningWarning};
use crate::typed_performance::{TypedExecutionPlan, TypedMirrorBody, TypedMirrorRelation};
use crate::types::Point;
use sha2::{Digest, Sha256};

/// One drawable copy of a source instruction after its relation was resolved.
#[derive(Clone)]
struct Performed {
    instruction: Instruction,
    /// Expanded drawing ordinal; SVG ids and seed material use it.
    ordinal: usize,
    seed_override: Option<crate::types::Seed>,
    /// Fixed centerline of a connected path host, in short-side units.
    line_centerline: Option<Vec<Point>>,
    /// What the copy inherits from the arrangement that made it.
    effects: crate::effects::MarkEffects,
}

/// Mutable state of one dependency-ordered execution.
///
/// Instruction-indexed vectors follow `request.score.instructions`. Group
/// nodes follow `request.score.transform_groups`, which here holds the affine
/// groups with every placement group inserted as an identity scope.
/// What execution knows about one source instruction.
struct Source {
    /// Drawable copies, filled when it executes.
    performed: Vec<Performed>,
    /// Accumulated enclosing-group transform, in short-side units.
    transform: AffineTransform,
    /// A target of a path position or endpoint; its centerline is kept.
    path_host: bool,
    /// A target of an interior path selection.
    interior_path_host: bool,
    /// Removed because its outermost enclosing group failed.
    omitted: bool,
    /// A member of a composite or grid arrangement, which relations cannot move alone.
    structural: bool,
    /// Drawn without its relation after it failed or formed a cycle.
    relation_omitted: bool,
}

struct Execution<'a> {
    request: PerformanceRequest<'a>,
    /// Render-time hand gesture setting for connected path hosts.
    wild: bool,
    /// Node order with cyclic relations already dropped.
    schedule: AnchorSchedule,
    /// What execution knows about each source instruction, by its index.
    sources: Vec<Source>,
    /// Resolved anchor points; `None` once omitted.
    anchors: Vec<Option<Point>>,
    omitted_groups: Vec<bool>,
    warnings: Vec<PlanningWarning>,
    diagnostics: Vec<ScoreExecutionDiagnostic>,
    /// For each group node, the placement group it stands for, if any.
    placement_indices: Vec<Option<usize>>,
    /// Fill scopes transformed together with each group node.
    group_fill_scope_indices: Vec<Vec<usize>>,
    omitted_fill_scopes: Vec<bool>,
    /// Compact-Score facts; `None` for legacy editions.
    typed: Option<TypedExecutionPlan>,
    /// Mirror relations already applied.
    mirror_done: Vec<bool>,
    /// Every expanded copy of each source instruction, by ordinal; a joint
    /// relation of a group of copies is fitted from all of them.
    copies: Vec<Vec<(usize, Instruction)>>,
}

fn relation_inside_member(
    group: &inku_score::PlacementGroup,
    source: usize,
    relation: &inku_score::Relation,
) -> bool {
    group.members.iter().any(|member| {
        if !(member.start <= source && source < member.end) {
            return false;
        }
        if let Some(anchor) = relation.target_anchor_index {
            return member.anchor_indices.contains(&anchor);
        }
        let target = relation
            .target_instruction_index
            .or_else(|| source.checked_sub(1));
        target.is_some_and(|target| member.start <= target && target < member.end)
            && (relation.kind != RelationType::Between
                || source
                    .checked_sub(2)
                    .is_some_and(|target| member.start <= target && target < member.end))
    })
}

enum TranslationPredicate {
    Exact(Point),
    NotTouching {
        center: Point,
        target: Point,
        minimum: f64,
    },
    Between {
        center: Point,
        first: Point,
        second: Point,
        moving_targets: [bool; 2],
    },
    Along {
        center: Point,
        start: Point,
        end: Point,
        gap: inku_score::RelationGap,
    },
    Cutting {
        start: Point,
        end: Point,
        target_start: Point,
        target_end: Point,
    },
    Joint {
        kind: RelationType,
        own: Bounds,
        prior: Bounds,
        inside: Option<Bounds>,
    },
}

struct ExternalConstraint {
    source: usize,
    preferred: Point,
    predicate: TranslationPredicate,
    numeric_reason: ScoreExecutionReason,
}

impl ExternalConstraint {
    fn accepts(&self, delta: Point) -> bool {
        let moved = |point: Point| Point::new(point.x + delta.x, point.y + delta.y);
        match self.predicate {
            TranslationPredicate::NotTouching {
                center,
                target,
                minimum,
            } => {
                distance(Point::new(
                    center.x + delta.x - target.x,
                    center.y + delta.y - target.y,
                )) + GEOMETRY_EPSILON
                    >= minimum
            }
            TranslationPredicate::Between {
                center,
                first,
                second,
                moving_targets,
            } => between_contains(
                moved(center),
                if moving_targets[0] {
                    moved(first)
                } else {
                    first
                },
                if moving_targets[1] {
                    moved(second)
                } else {
                    second
                },
            ),
            TranslationPredicate::Exact(required) => {
                distance(Point::new(required.x - delta.x, required.y - delta.y)) <= GEOMETRY_EPSILON
            }
            TranslationPredicate::Along {
                center,
                start,
                end,
                gap,
            } => along_band_contains(moved(center), start, end, gap),
            TranslationPredicate::Cutting {
                start,
                end,
                target_start,
                target_end,
            } => segments_properly_cross(moved(start), moved(end), target_start, target_end),
            TranslationPredicate::Joint {
                kind,
                own,
                prior,
                inside,
            } => crate::joint_relation::accepts(kind, own, prior, inside, delta),
        }
    }
}

fn union_bounds(union: Option<Bounds>, bounds: Bounds) -> Bounds {
    union.map_or(bounds, |union| Bounds {
        min: Point::new(union.min.x.min(bounds.min.x), union.min.y.min(bounds.min.y)),
        max: Point::new(union.max.x.max(bounds.max.x), union.max.y.max(bounds.max.y)),
    })
}

fn distance(point: Point) -> f64 {
    point.x.dhypot(point.y)
}

fn centerline_point(points: &[Point], position: f64) -> Option<Point> {
    let last = points.len().checked_sub(1)?;
    if last == 0 {
        return points.first().copied();
    }
    let scaled = position * last as f64;
    let lower = (scaled.floor() as usize).min(last);
    let upper = (lower + 1).min(last);
    let fraction = scaled - lower as f64;
    let from = points[lower];
    let to = points[upper];
    finite_point(Point::new(
        from.x + (to.x - from.x) * fraction,
        from.y + (to.y - from.y) * fraction,
    ))
    .ok()
}

/// The two-center segment with the existing diagonal jitter, independent of
/// which point the performance seed happens to select for a movable source.
fn between_contains(point: Point, first: Point, second: Point) -> bool {
    let vector = Point::new(second.x - first.x, second.y - first.y);
    let offset = Point::new(point.x - first.x, point.y - first.y);
    let sum = vector.x + vector.y;
    if sum.abs() <= GEOMETRY_EPSILON {
        return (offset.x + offset.y).abs() <= GEOMETRY_EPSILON
            && offset.x >= vector.x.min(0.0) - 0.04 - GEOMETRY_EPSILON
            && offset.x <= vector.x.max(0.0) + 0.04 + GEOMETRY_EPSILON;
    }
    let factor = (offset.x + offset.y) / sum;
    let jitter = offset.x - vector.x * factor;
    (-GEOMETRY_EPSILON..=1.0 + GEOMETRY_EPSILON).contains(&factor)
        && jitter.abs() <= 0.04 + GEOMETRY_EPSILON
}

fn finite_point(point: Point) -> Result<Point, ScoreExecutionReason> {
    (point.x.is_finite() && point.y.is_finite())
        .then_some(point)
        .ok_or(ScoreExecutionReason::InvalidTransformGroup)
}

fn node_failure(
    score: &Score,
    node: ScheduleNode,
    reason: ScoreExecutionReason,
    policy: ScoreErrorPolicy,
) -> ScoreExecutionDiagnostic {
    let (source, anchor) = match node {
        ScheduleNode::Instruction(index) => (index, None),
        ScheduleNode::Group(index) => {
            let group = &score.transform_groups[index];
            if group.start == group.end {
                (0, group.anchor_indices.first().copied())
            } else {
                (group.start, None)
            }
        }
    };
    let dependency = anchor
        .is_none()
        .then(|| {
            score
                .instructions
                .get(source)
                .and_then(|instruction| instruction.relation.as_ref())
                .and_then(|relation| relation.target_instruction_index)
        })
        .flatten();
    let mut diagnostic = connected_failure(source, dependency, reason, policy);
    diagnostic.anchor_index = anchor;
    diagnostic
}

fn merge_bounds(bounds: &mut Option<Bounds>, next: Bounds) {
    *bounds = Some(match *bounds {
        Some(current) => Bounds {
            min: Point::new(current.min.x.min(next.min.x), current.min.y.min(next.min.y)),
            max: Point::new(current.max.x.max(next.max.x), current.max.y.max(next.max.y)),
        },
        None => next,
    });
}

fn perpendicular_bisector_reflection(target: Point, follower: Point) -> Option<AffineTransform> {
    let normal = Point::new(follower.x - target.x, follower.y - target.y);
    let length = distance(normal);
    if !length.is_finite() || length <= GEOMETRY_EPSILON {
        return None;
    }
    let nx = normal.x / length;
    let ny = normal.y / length;
    let reflection = AffineTransform {
        a: 1.0 - 2.0 * nx * nx,
        b: -2.0 * nx * ny,
        c: -2.0 * nx * ny,
        d: 1.0 - 2.0 * ny * ny,
        e: 0.0,
        f: 0.0,
    };
    let midpoint = Point::new((target.x + follower.x) / 2.0, (target.y + follower.y) / 2.0);
    let moved = reflection.apply(midpoint);
    let result = AffineTransform {
        e: midpoint.x - moved.x,
        f: midpoint.y - moved.y,
        ..reflection
    };
    result.is_finite().then_some(result)
}

fn reflected_pose_at(
    follower_center: Point,
    follower_vector: Point,
    target_vector: Point,
    fallback: AffineTransform,
) -> Option<AffineTransform> {
    let follower_length = distance(follower_vector);
    let target_length = distance(target_vector);
    if follower_length <= GEOMETRY_EPSILON || target_length <= GEOMETRY_EPSILON {
        let moved = fallback.apply(follower_center);
        return Some(AffineTransform {
            e: follower_center.x - moved.x,
            f: follower_center.y - moved.y,
            ..fallback
        });
    }
    if !same_number(follower_length, target_length) {
        return None;
    }
    let source_unit = Point::new(
        follower_vector.x / follower_length,
        follower_vector.y / follower_length,
    );
    let target_unit = Point::new(
        target_vector.x / target_length,
        target_vector.y / target_length,
    );
    let mut pose = AffineTransform {
        a: target_unit.x * source_unit.x - target_unit.y * source_unit.y,
        b: target_unit.y * source_unit.x + target_unit.x * source_unit.y,
        c: target_unit.x * source_unit.y + target_unit.y * source_unit.x,
        d: target_unit.y * source_unit.y - target_unit.x * source_unit.x,
        e: 0.0,
        f: 0.0,
    };
    let mapped = pose.apply(follower_center);
    pose.e = follower_center.x - mapped.x;
    pose.f = follower_center.y - mapped.y;
    pose.is_finite().then_some(pose)
}

fn same_number(left: f64, right: f64) -> bool {
    (left - right).abs() <= GEOMETRY_EPSILON
}

fn same_point(left: Point, right: Point) -> bool {
    same_number(left.x, right.x) && same_number(left.y, right.y)
}

struct MirrorIdealFrame {
    origin: Point,
    x: Point,
    y: Point,
}

// An exact affine frame of the ideal primitive, not its varied stroke bounds.
fn mirror_ideal_frame(
    instruction: &Instruction,
    canvas: Option<crate::types::CanvasSize>,
    transform: AffineTransform,
) -> Option<MirrorIdealFrame> {
    let physical = |point| crate::geometry::point_to_short_side_units(point, canvas);
    let anchor = physical(crate::planning::instruction_anchor_on_canvas(
        instruction,
        canvas,
    ));
    let transform = transform.compose(AffineTransform::around(
        anchor,
        1.0,
        1.0,
        instruction.rotation.unwrap_or(0.0),
        Point::new(0.0, 0.0),
    ));
    let zero = Point::new(0.0, 0.0);
    let (origin, x, y) = match instruction.primitive {
        Primitive::Line | Primitive::FreeLine => {
            let start = physical(instruction.from_?);
            let end = physical(instruction.to?);
            (
                anchor,
                Point::new((end.x - start.x) / 2.0, (end.y - start.y) / 2.0),
                zero,
            )
        }
        Primitive::Arc if instruction.arc_form != Some(crate::types::ArcForm::Crescent) => {
            let angle = ((instruction.angle_start? + instruction.angle_end?) / 2.0).to_radians();
            let radius = instruction.radius?;
            (
                physical(instruction.center?),
                Point::new(radius * angle.dcos(), -radius * angle.dsin()),
                Point::new(-radius * angle.dsin(), -radius * angle.dcos()),
            )
        }
        Primitive::Circle | Primitive::Point | Primitive::Polygon => {
            let radius = instruction.radius?;
            (
                physical(instruction.center?),
                Point::new(radius, 0.0),
                Point::new(0.0, radius),
            )
        }
        Primitive::Ellipse | Primitive::Cloudform | Primitive::Arc => {
            let size = instruction.size?;
            (
                physical(instruction.center?),
                Point::new(size.x / 2.0, 0.0),
                Point::new(0.0, size.y / 2.0),
            )
        }
        Primitive::Square | Primitive::Triangle => {
            let size = instruction.size?;
            (
                anchor,
                Point::new(size.x / 2.0, 0.0),
                Point::new(0.0, size.y / 2.0),
            )
        }
    };
    let frame = MirrorIdealFrame {
        origin: transform.apply(origin),
        x: transform.vector(x),
        y: transform.vector(y),
    };
    [frame.origin, frame.x, frame.y]
        .into_iter()
        .all(|point| point.x.is_finite() && point.y.is_finite())
        .then_some(frame)
}

fn mirror_direction(
    instruction: &Instruction,
    canvas: Option<crate::types::CanvasSize>,
) -> Option<Point> {
    if matches!(
        instruction.primitive,
        Primitive::Line | Primitive::Arc | Primitive::FreeLine
    ) && instruction.arc_form != Some(crate::types::ArcForm::Crescent)
    {
        let (from, to, _, _) = crate::planning::endpoint_geometry(instruction, canvas)?;
        return Some(Point::new(to.x - from.x, to.y - from.y));
    }
    let angle = instruction.rotation.unwrap_or(0.0).to_radians();
    Some(Point::new(angle.dcos(), angle.dsin()))
}

fn copy_mirror_geometry(
    target: &Instruction,
    follower: &mut Instruction,
    canvas: Option<crate::types::CanvasSize>,
) {
    let target_anchor = crate::planning::instruction_anchor_on_canvas(target, canvas);
    let follower_anchor = crate::planning::instruction_anchor_on_canvas(follower, canvas);
    let moved = |point: Point| {
        Point::new(
            point.x + follower_anchor.x - target_anchor.x,
            point.y + follower_anchor.y - target_anchor.y,
        )
    };
    follower.from_ = target.from_.map(moved);
    follower.to = target.to.map(moved);
    follower.center = target.center.map(moved);
    follower.position = target.position.map(moved);
    follower.radius = target.radius;
    follower.size = target.size;
    follower.angle_start = target.angle_start;
    follower.angle_end = target.angle_end;
}

impl Execution<'_> {
    fn apply_instruction_transform(
        &mut self,
        index: usize,
        transform: AffineTransform,
    ) -> Result<(), ScoreExecutionReason> {
        let composed = transform.compose(self.sources[index].transform);
        if !composed.is_finite() {
            return Err(ScoreExecutionReason::InvalidTransformGroup);
        }
        let centerlines = self.sources[index]
            .performed
            .iter()
            .map(|value| {
                value
                    .line_centerline
                    .as_ref()
                    .map(|centerline| {
                        centerline
                            .iter()
                            .map(|point| finite_point(transform.apply(*point)))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.sources[index].transform = composed;
        for (value, centerline) in self.sources[index].performed.iter_mut().zip(centerlines) {
            value.line_centerline = centerline;
        }
        Ok(())
    }

    fn connected_path_centerline(
        &self,
        index: usize,
        instruction: &Instruction,
        seed_override: Option<crate::types::Seed>,
    ) -> Option<Vec<Point>> {
        if !self.sources[index].path_host {
            return None;
        }
        let canvas = self
            .request
            .canvas
            .unwrap_or_else(|| crate::types::CanvasSize::new(1.0, 1.0));
        let seed = seed_override.unwrap_or_else(|| {
            crate::determinism::instruction_seed(instruction, self.request.performance_seed)
        });
        match instruction.primitive {
            Primitive::Line => crate::mark_paths::connected_line_centerline(
                instruction,
                seed,
                canvas,
                self.sources[index].transform,
                self.wild,
            ),
            Primitive::Arc if self.sources[index].interior_path_host => {
                crate::mark_paths::connected_arc_centerline(
                    instruction,
                    seed,
                    canvas,
                    self.sources[index].transform,
                )
            }
            _ => None,
        }
    }

    fn interior_path_position(&self, source: usize) -> f64 {
        let seed = self
            .typed
            .as_ref()
            .and_then(|typed| typed.instructions[source].seed_override)
            .unwrap_or_else(|| {
                crate::determinism::instruction_seed(
                    &self.request.score.instructions[source],
                    self.request.performance_seed,
                )
            });
        let digest = Sha256::digest(format!("{seed}:connected-interior-path-position").as_bytes());
        let value = u32::from_le_bytes(digest[..4].try_into().expect("four digest bytes"));
        (f64::from(value) + 0.5) / 4_294_967_296.0
    }

    fn transform_fill_scope_indices(
        &mut self,
        scopes: &[usize],
        transform: AffineTransform,
    ) -> Result<(), ScoreExecutionReason> {
        let Some(typed) = self.typed.as_mut() else {
            return Ok(());
        };
        for &scope in scopes {
            if self.omitted_fill_scopes[scope] {
                continue;
            }
            typed.fill_scopes[scope].prepared_region = typed.fill_scopes[scope]
                .prepared_region
                .transformed(transform)
                .map_err(|_| ScoreExecutionReason::InvalidFillTarget)?;
        }
        Ok(())
    }

    fn transform_fill_scopes(
        &mut self,
        group_index: usize,
        transform: AffineTransform,
    ) -> Result<(), ScoreExecutionReason> {
        let scopes = self.group_fill_scope_indices[group_index].clone();
        self.transform_fill_scope_indices(&scopes, transform)
    }

    fn mirror_diagnostic(&mut self, relation: &TypedMirrorRelation, reason: ScoreExecutionReason) {
        let instruction_index = relation
            .follower_bodies
            .first()
            .and_then(|body| body.instruction_indices.first())
            .or_else(|| {
                relation
                    .target_bodies
                    .first()
                    .and_then(|body| body.instruction_indices.first())
            })
            .copied()
            .unwrap_or(0);
        self.diagnostics.push(ScoreExecutionDiagnostic {
            instruction_index,
            anchor_index: None,
            dependency_instruction_index: None,
            reason,
            disposition: ScoreExecutionDisposition::RelationOmitted,
        });
    }

    // Semantic anchors follow complete body operations, never an arbitrary
    // leaf's private transform. Placement anchors are already final targets and
    // become live only when their placement has completed.
    fn transform_mirror_anchors(
        &mut self,
        start: usize,
        end: usize,
        transform: AffineTransform,
        placement_complete: bool,
    ) {
        let Some(typed) = self.typed.as_mut() else {
            return;
        };
        for relation in &mut typed.mirror_relations {
            for body in relation
                .target_bodies
                .iter_mut()
                .chain(&mut relation.follower_bodies)
            {
                if body.instruction_indices.is_empty()
                    || !body
                        .instruction_indices
                        .iter()
                        .all(|&index| start <= index && index < end)
                {
                    continue;
                }
                if body.placement_pending {
                    if placement_complete
                        && body.instruction_indices.first() == Some(&start)
                        && body.instruction_indices.last() == Some(&(end - 1))
                    {
                        body.placement_pending = false;
                    }
                } else {
                    body.semantic_anchor = body.semantic_anchor.map(|point| transform.apply(point));
                }
            }
        }
    }

    fn mirror_body_anchor(&self, body: &TypedMirrorBody) -> Option<Point> {
        if body.placement_pending
            || body.instruction_indices.iter().any(|&index| {
                self.sources[index].omitted || self.sources[index].performed.is_empty()
            })
        {
            return None;
        }
        finite_point(body.semantic_anchor?).ok()
    }

    fn mirror_occurrence(
        &mut self,
        relation: &TypedMirrorRelation,
        target: &TypedMirrorBody,
        follower: &TypedMirrorBody,
    ) -> Result<(), ScoreExecutionReason> {
        let mismatch = ScoreExecutionReason::MirrorBodyMismatch;
        let conflict = if relation.follower_facts.dimensions_fixed {
            ScoreExecutionReason::MirrorExplicitConflict
        } else {
            mismatch
        };
        if target.primitive_body != follower.primitive_body
            || target.instruction_indices.len() != follower.instruction_indices.len()
            || target.anchor_indices.len() != follower.anchor_indices.len()
            || target.context_path != follower.context_path
        {
            return Err(mismatch);
        }
        let target_anchor = self
            .mirror_body_anchor(target)
            .ok_or(ScoreExecutionReason::MirrorReferenceOmitted)?;
        let follower_anchor = self
            .mirror_body_anchor(follower)
            .ok_or(ScoreExecutionReason::MirrorReferenceOmitted)?;
        let reflection = perpendicular_bisector_reflection(target_anchor, follower_anchor)
            .ok_or(ScoreExecutionReason::MirrorCoincidentAnchors)?;
        let single = follower.primitive_body && follower.instruction_indices.len() == 1;
        let mut candidates = Vec::new();
        let mut frames = Vec::new();
        for (&target_index, &follower_index) in target
            .instruction_indices
            .iter()
            .zip(&follower.instruction_indices)
        {
            let target_instruction = &self.sources[target_index].performed[0].instruction;
            let mut candidate = self.sources[follower_index].performed[0]
                .instruction
                .clone();
            if target_instruction.primitive != candidate.primitive
                || target_instruction.arc_form != candidate.arc_form
                || target_instruction.sides != candidate.sides
            {
                return Err(mismatch);
            }
            if single && !relation.follower_facts.dimensions_fixed {
                copy_mirror_geometry(target_instruction, &mut candidate, self.request.canvas);
            }
            if matches!(candidate.primitive, Primitive::Arc)
                && candidate.arc_form != Some(crate::types::ArcForm::Crescent)
                && !same_number(
                    (target_instruction.angle_end.ok_or(mismatch)?
                        - target_instruction.angle_start.ok_or(mismatch)?)
                    .abs(),
                    (candidate.angle_end.ok_or(mismatch)?
                        - candidate.angle_start.ok_or(mismatch)?)
                    .abs(),
                )
            {
                return Err(conflict);
            }
            let target_frame = mirror_ideal_frame(
                target_instruction,
                self.request.canvas,
                reflection.compose(self.sources[target_index].transform),
            )
            .ok_or(mismatch)?;
            let follower_frame = mirror_ideal_frame(
                &candidate,
                self.request.canvas,
                self.sources[follower_index].transform,
            )
            .ok_or(mismatch)?;
            frames.push((target_frame, follower_frame));
            candidates.push(candidate);
        }
        let (desired, source) = frames.first().ok_or(mismatch)?;
        let pose =
            reflected_pose_at(follower_anchor, source.x, desired.x, reflection).ok_or(conflict)?;
        // One rigid pose must carry every leaf's ideal origin and both axes.
        // This includes internal scales/rotations and concentric leaves; brush
        // variation and material do not participate in shape correspondence.
        if frames.iter().any(|(target, follower)| {
            !same_point(pose.apply(follower.origin), target.origin)
                || !same_point(pose.vector(follower.x), target.x)
                || !same_point(pose.vector(follower.y), target.y)
        }) {
            return Err(conflict);
        }
        if let Some(direction) = relation.follower_facts.direction_degrees {
            let angle = direction.to_radians();
            let expected = Point::new(angle.dcos(), angle.dsin());
            let actual = if single {
                let index = follower.instruction_indices[0];
                let vector =
                    mirror_direction(&candidates[0], self.request.canvas).ok_or(mismatch)?;
                pose.vector(self.sources[index].transform.vector(vector))
            } else {
                pose.vector(expected)
            };
            let length = distance(actual);
            if length <= GEOMETRY_EPSILON
                || !same_point(Point::new(actual.x / length, actual.y / length), expected)
            {
                return Err(ScoreExecutionReason::MirrorExplicitConflict);
            }
        }
        let anchors = target
            .anchor_indices
            .iter()
            .zip(&follower.anchor_indices)
            .map(|(&target, &follower)| {
                let expected = reflection.apply(self.anchors[target]?);
                let actual = pose.apply(self.anchors[follower]?);
                (same_point(actual, expected)).then_some((follower, actual))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(mismatch)?;
        let fills = self
            .typed
            .as_ref()
            .map(|typed| {
                follower
                    .fill_scope_indices
                    .iter()
                    .copied()
                    .filter(|&scope| !self.omitted_fill_scopes[scope])
                    .map(|scope| {
                        typed.fill_scopes[scope]
                            .prepared_region
                            .transformed(pose)
                            .map(|region| (scope, region))
                            .map_err(|_| mismatch)
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();
        let mut staged = Vec::new();
        for (&index, candidate) in follower.instruction_indices.iter().zip(candidates) {
            let transform = pose.compose(self.sources[index].transform);
            if !transform.is_finite() {
                return Err(mismatch);
            }
            let mut performed = self.sources[index].performed.clone();
            for value in &mut performed {
                if single && !relation.follower_facts.dimensions_fixed {
                    value.instruction = candidate.clone();
                    value.line_centerline = self.connected_path_centerline(
                        index,
                        &value.instruction,
                        value.seed_override,
                    );
                }
                value.line_centerline = value
                    .line_centerline
                    .as_ref()
                    .map(|points| {
                        points
                            .iter()
                            .map(|point| finite_point(pose.apply(*point)))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()?;
            }
            staged.push((index, transform, performed));
        }
        // Commit only after every geometry, anchor, fill and path operation
        // succeeded. A rejected occurrence leaves its follower untouched.
        for (index, transform, performed) in staged {
            self.sources[index].transform = transform;
            self.sources[index].performed = performed;
        }
        for (index, point) in anchors {
            self.anchors[index] = Some(point);
        }
        if let Some(typed) = self.typed.as_mut() {
            for (scope, region) in fills {
                typed.fill_scopes[scope].prepared_region = region;
            }
        }
        self.transform_mirror_anchors(
            follower.instruction_indices[0],
            follower.instruction_indices.last().unwrap() + 1,
            pose,
            false,
        );
        Ok(())
    }

    fn mirror_relation(&mut self, relation: &TypedMirrorRelation) {
        if relation.target_bodies.is_empty() || relation.follower_bodies.is_empty() {
            self.mirror_diagnostic(relation, ScoreExecutionReason::MirrorReferenceOmitted);
            return;
        }
        // A free line's path is its own performance, which a mirror cannot
        // reflect (I-715): a body that holds one drops the relation.
        if relation
            .target_bodies
            .iter()
            .chain(&relation.follower_bodies)
            .flat_map(|body| body.instruction_indices.iter())
            .any(|&index| {
                self.request
                    .score
                    .instructions
                    .get(index)
                    .is_some_and(|instruction| instruction.primitive == Primitive::FreeLine)
            })
        {
            self.mirror_diagnostic(relation, ScoreExecutionReason::MirrorBodyMismatch);
            return;
        }
        if relation.target_bodies.len() != relation.follower_bodies.len() {
            self.mirror_diagnostic(relation, ScoreExecutionReason::MirrorBodyMismatch);
            return;
        }
        for (target, follower) in relation.target_bodies.iter().zip(&relation.follower_bodies) {
            if let Err(reason) = self.mirror_occurrence(relation, target, follower) {
                self.mirror_diagnostic(relation, reason);
            }
        }
    }

    fn mirror_stage(&self, relation: &TypedMirrorRelation) -> Option<usize> {
        let instructions = relation
            .target_bodies
            .iter()
            .chain(&relation.follower_bodies)
            .flat_map(|body| body.instruction_indices.iter().copied())
            .collect::<Vec<_>>();
        (!instructions.is_empty()).then_some(())?;
        self.request
            .score
            .transform_groups
            .iter()
            .enumerate()
            .find(|(index, group)| {
                self.placement_indices[*index].is_none()
                    && instructions
                        .iter()
                        .all(|&instruction| group.start <= instruction && instruction < group.end)
            })
            .map(|(index, _)| index)
    }

    fn perform_mirrors_before_group(&mut self, group_index: usize) {
        let ready = self
            .typed
            .as_ref()
            .map(|typed| {
                typed
                    .mirror_relations
                    .iter()
                    .enumerate()
                    .filter_map(|(index, relation)| {
                        (!self.mirror_done[index]
                            && self.mirror_stage(relation) == Some(group_index))
                        .then_some((index, relation.clone()))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (index, relation) in ready {
            self.mirror_relation(&relation);
            self.mirror_done[index] = true;
        }
    }

    fn perform_remaining_mirrors(&mut self) {
        let remaining = self
            .typed
            .as_ref()
            .map(|typed| {
                typed
                    .mirror_relations
                    .iter()
                    .enumerate()
                    .filter_map(|(index, relation)| {
                        (!self.mirror_done[index]).then_some((index, relation.clone()))
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (index, relation) in remaining {
            self.mirror_relation(&relation);
            self.mirror_done[index] = true;
        }
    }

    fn drop_relation(&mut self, index: usize, reason: ScoreExecutionReason) {
        if !self.sources[index].relation_omitted {
            self.diagnostics
                .push(relation_failure(self.request.score, index, reason));
            self.sources[index].relation_omitted = true;
        }
        for value in &mut self.sources[index].performed {
            value.instruction.relation = None;
        }
    }

    fn placed_instruction(&self, ordinal: usize, original: &Instruction) -> Instruction {
        let mut instruction = ensure_line_coordinates(original);
        if let Some(seed) = self.request.performance_seed {
            instruction = resolve_at_region(&instruction, seed, ordinal, self.request.canvas);
        }
        instruction
    }

    fn prior(&self, index: usize) -> Option<&Instruction> {
        self.sources
            .get(index)?
            .performed
            .last()
            .map(|value| &value.instruction)
    }

    fn omit_group(&mut self, index: usize) {
        let groups = &self.request.score.transform_groups;
        let outermost = (index..groups.len())
            .rev()
            .find(|&outer| group_contains(&groups[outer], &groups[index]))
            .unwrap_or(index);
        let group = &groups[outermost];
        for member in group.start..group.end {
            self.sources[member].omitted = true;
            self.sources[member].performed.clear();
        }
        for &anchor in &group.anchor_indices {
            self.anchors[anchor] = None;
        }
        for (child, candidate) in groups.iter().enumerate() {
            if child == outermost || group_contains(group, candidate) {
                self.omitted_groups[child] = true;
            }
        }
        for &scope in &self.group_fill_scope_indices[outermost] {
            self.omitted_fill_scopes[scope] = true;
        }
    }

    fn connected_target(
        &self,
        source: usize,
        relation: &inku_score::Relation,
        start: Point,
    ) -> Result<Point, ScoreExecutionReason> {
        if let Some(anchor) = relation.target_anchor_index {
            if relation.target_instruction_index.is_some() || anchor >= self.anchors.len() {
                return Err(ScoreExecutionReason::MissingConnectedReference);
            }
            return self.anchors[anchor].ok_or(ScoreExecutionReason::ConnectedReferenceOmitted);
        }
        let target = relation
            .target_instruction_index
            .filter(|&target| {
                if relation.target_path_position.is_some() || relation.target_endpoint.is_some() {
                    target < self.sources.len()
                } else {
                    Some(target) == source.checked_sub(1)
                }
            })
            .ok_or(ScoreExecutionReason::MissingConnectedReference)?;
        let prior = self.sources[target]
            .performed
            .last()
            .ok_or(ScoreExecutionReason::ConnectedReferenceOmitted)?;
        if let Some(endpoint) = relation.target_endpoint {
            if relation.target_path_position.is_some()
                || !matches!(
                    prior.instruction.primitive,
                    Primitive::Line | Primitive::Arc | Primitive::FreeLine
                )
            {
                return Err(ScoreExecutionReason::UnsupportedConnectedPrimitive);
            }
            if let Some(centerline) = prior.line_centerline.as_deref() {
                let point = match endpoint {
                    inku_score::Endpoint::Start => centerline.first(),
                    inku_score::Endpoint::End => centerline.last(),
                };
                return point
                    .copied()
                    .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive);
            }
            return crate::affine_geometry::endpoints(
                &prior.instruction,
                self.request.canvas,
                self.sources[target].transform,
            )
            .map(|(start, end, _, _)| match endpoint {
                inku_score::Endpoint::Start => start,
                inku_score::Endpoint::End => end,
            })
            .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive);
        }
        if let Some(position) = &relation.target_path_position {
            let position = match position {
                inku_score::TargetPathPosition::Exact(position) => {
                    if prior.instruction.primitive != Primitive::Line {
                        return Err(ScoreExecutionReason::UnsupportedConnectedPrimitive);
                    }
                    *position
                }
                inku_score::TargetPathPosition::Selection(
                    inku_score::TargetPathSelection::Interior,
                ) => {
                    if !matches!(
                        prior.instruction.primitive,
                        Primitive::Line | Primitive::Arc
                    ) {
                        return Err(ScoreExecutionReason::UnsupportedConnectedPrimitive);
                    }
                    self.interior_path_position(source)
                }
            };
            if let Some(centerline) = prior.line_centerline.as_deref() {
                return centerline_point(centerline, position)
                    .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive);
            }
            if prior.instruction.primitive == Primitive::Arc {
                return Err(ScoreExecutionReason::UnsupportedConnectedPrimitive);
            }
            let (start, end, _, _) = crate::affine_geometry::endpoints(
                &prior.instruction,
                self.request.canvas,
                self.sources[target].transform,
            )
            .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive)?;
            return finite_point(Point::new(
                start.x + (end.x - start.x) * position,
                start.y + (end.y - start.y) * position,
            ));
        }
        let prior = &prior.instruction;
        if prior.is_closed_connection_target()
            && self
                .request
                .score
                .edition_at_least(inku_score::ScoreEdition::V0_20)
        {
            // A closed shape has no end: the start meets the nearest point of
            // its outline (Score 0.20.0).
            let outline = crate::affine_geometry::closed_outline(
                prior,
                self.request.canvas,
                self.sources[target].transform,
            )
            .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive)?;
            return crate::joint_relation::nearest_on_outline(&outline, start)
                .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive);
        }
        if !supports_connected(prior) {
            return Err(ScoreExecutionReason::UnsupportedConnectedPrimitive);
        }
        crate::affine_geometry::endpoints(
            prior,
            self.request.canvas,
            self.sources[target].transform,
        )
        .map(|geometry| geometry.1)
        .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive)
    }

    fn prepare_connected(
        &self,
        index: usize,
        mut instruction: Instruction,
    ) -> Result<Instruction, ScoreExecutionReason> {
        let relation = instruction.relation.as_ref().expect("Connected relation");
        if self.sources[index].structural
            || relation.target_instruction_index.is_some_and(|target| {
                self.sources
                    .get(target)
                    .is_some_and(|target| target.structural)
            })
            || !supports_connected(&instruction)
        {
            return Err(ScoreExecutionReason::UnsupportedConnectedStructure);
        }
        if relation.position_authority.is_none() {
            return Err(ScoreExecutionReason::MissingConnectedPositionAuthority);
        }
        if let Some(anchor) = relation.target_anchor_index {
            if anchor >= self.anchors.len() || relation.target_instruction_index.is_some() {
                return Err(ScoreExecutionReason::MissingConnectedReference);
            }
        } else if relation.target_instruction_index.is_none()
            || (relation.target_path_position.is_none()
                && relation.target_endpoint.is_none()
                && relation.target_instruction_index != index.checked_sub(1))
        {
            return Err(ScoreExecutionReason::MissingConnectedReference);
        }
        if self.schedule.external_groups[index].is_some() {
            // The target may be in an unfinished sibling group. The group event
            // checks its final position and applies one common correction.
            return Ok(instruction);
        }
        let start = endpoint_geometry(&instruction, self.request.canvas)
            .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive)?
            .0;
        let target = self.connected_target(index, relation, start)?;
        let delta = finite_point(Point::new(target.x - start.x, target.y - start.y))?;
        if relation.position_authority == Some(ConnectedPositionAuthority::NumericFixed)
            && distance(delta) > GEOMETRY_EPSILON
        {
            return Err(ScoreExecutionReason::NumericConnectedPositionConflict);
        }
        let delta = if relation.position_authority == Some(ConnectedPositionAuthority::NumericFixed)
        {
            Point::new(0.0, 0.0)
        } else {
            delta
        };
        instruction =
            translate_endpoint_instruction_on_canvas(&instruction, delta, self.request.canvas)
                .ok_or(ScoreExecutionReason::UnsupportedConnectedPrimitive)?;
        instruction.relation = None;
        Ok(instruction)
    }

    /// A free line joins another mark only at its ends (I-715): it takes a
    /// connection to an end, or a touch, as the current mark or as the mark
    /// the relation refers to. Any other relation, and a connection to a free
    /// line's middle, is dropped for the reason its kind gives a shape it does
    /// not support.
    fn free_line_refusal(
        &self,
        index: usize,
        current: &Instruction,
        relation: &inku_score::Relation,
    ) -> Option<ScoreExecutionReason> {
        let free = |target: usize| {
            self.request
                .score
                .instructions
                .get(target)
                .is_some_and(|instruction| instruction.primitive == Primitive::FreeLine)
        };
        let target_free = if relation.kind == RelationType::Between {
            (index.saturating_sub(2)..index).any(free)
        } else {
            relation.target_anchor_index.is_none()
                && relation
                    .target_instruction_index
                    .or_else(|| index.checked_sub(1))
                    .is_some_and(free)
        };
        if current.primitive != Primitive::FreeLine && !target_free {
            return None;
        }
        match relation.kind {
            RelationType::Touching => None,
            RelationType::Connected => (target_free && relation.target_path_position.is_some())
                .then_some(ScoreExecutionReason::UnsupportedConnectedPrimitive),
            RelationType::Along => Some(ScoreExecutionReason::UnsupportedAlongPrimitive),
            RelationType::Cutting => Some(ScoreExecutionReason::UnsupportedCuttingPrimitive),
            RelationType::NotTouching => Some(ScoreExecutionReason::UnsupportedNotTouchingGeometry),
            RelationType::Between => Some(ScoreExecutionReason::UnsupportedBetweenGeometry),
            RelationType::RestingOn
            | RelationType::Inside
            | RelationType::Overlapping
            | RelationType::Crossing => Some(ScoreExecutionReason::UnsupportedJointGeometry),
        }
    }

    fn prepare_instruction(
        &mut self,
        index: usize,
        ordinal: usize,
        original: &Instruction,
    ) -> Result<Instruction, ScoreExecutionReason> {
        let mut instruction = self.placed_instruction(ordinal, original);
        if self.sources[index].relation_omitted {
            instruction.relation = None;
        }
        let Some(relation) = instruction.relation.as_ref() else {
            return Ok(instruction);
        };
        if relation.target_anchor_index.is_some() && relation.kind != RelationType::Connected {
            return Err(ScoreExecutionReason::UnsupportedAnchorRelation);
        }
        if let Some(reason) = self.free_line_refusal(index, &instruction, relation) {
            return Err(reason);
        }
        if self.schedule.external_groups[index].is_none()
            && self.request.score.placement_groups.iter().any(|group| {
                group.start <= index
                    && index < group.end
                    && !relation_inside_member(group, index, relation)
            })
        {
            // Internal arrangement has priority. Check this relation against
            // the completed local layout instead of moving a child beforehand.
            return Ok(instruction);
        }
        if relation.kind == RelationType::Connected {
            return self.prepare_connected(index, instruction);
        }
        if self.schedule.external_groups[index].is_some()
            && (is_bounds_relation(relation)
                || is_checked_touching(relation)
                || is_checked_line_relation(relation, RelationType::Along)
                || is_checked_line_relation(relation, RelationType::Cutting))
        {
            // Preserve the member geometry until the scope's own transform has
            // completed. Only a common translation can satisfy this relation.
            return Ok(instruction);
        }
        if relation.kind.is_joint() && is_checked_bounds_relation(relation) {
            return self.prepare_joint(index, ordinal, instruction);
        }
        if is_bounds_relation(relation)
            && (is_checked_bounds_relation(relation)
                || (index.saturating_sub(if relation.kind == RelationType::Between {
                    2
                } else {
                    1
                })..index)
                    .any(|target| !self.sources[target].transform.is_identity()))
        {
            let constraint = self.bounds_constraint(index, ordinal, &instruction, None)?;
            let zero = Point::new(0.0, 0.0);
            let delta = if constraint.accepts(zero) {
                zero
            } else {
                if relation.position_authority == Some(ConnectedPositionAuthority::NumericFixed) {
                    return Err(constraint.numeric_reason);
                }
                if !constraint.accepts(constraint.preferred) {
                    return Err(ScoreExecutionReason::ConflictingRelationConstraints);
                }
                constraint.preferred
            };
            self.apply_instruction_transform(index, AffineTransform::translation(delta))?;
            self.transform_mirror_anchors(
                index,
                index + 1,
                AffineTransform::translation(delta),
                false,
            );
            instruction.relation = None;
            return Ok(instruction);
        }
        let target = relation.target_instruction_index;
        let legacy_target = target.or_else(|| {
            index.checked_sub(if relation.kind == RelationType::Between {
                2
            } else {
                1
            })
        });
        if legacy_target.is_some_and(|target| {
            enclosing_external_group(&self.request.score.transform_groups, index, target).is_some()
        }) {
            return Err(ScoreExecutionReason::UnsupportedTransformGroupRelation);
        }
        if is_checked_touching(relation) {
            if self.sources[index].structural
                || target.is_some_and(|target| {
                    self.sources
                        .get(target)
                        .is_some_and(|target| target.structural)
                })
            {
                return Err(ScoreExecutionReason::UnsupportedTouchingStructure);
            }
            let target = target
                .filter(|&target| Some(target) == index.checked_sub(1))
                .ok_or(ScoreExecutionReason::MissingTouchingReference)?;
            let prior = self
                .prior(target)
                .ok_or(ScoreExecutionReason::TouchingReferenceOmitted)?;
            return checked_touching_candidate(
                &instruction,
                prior,
                self.request.canvas,
                self.sources[target].transform,
            );
        }
        let along = is_checked_line_relation(relation, RelationType::Along);
        let cutting = is_checked_line_relation(relation, RelationType::Cutting);
        if along || cutting {
            let (structure, missing, omitted, primitive) = if along {
                (
                    ScoreExecutionReason::UnsupportedAlongStructure,
                    ScoreExecutionReason::MissingAlongReference,
                    ScoreExecutionReason::AlongReferenceOmitted,
                    ScoreExecutionReason::UnsupportedAlongPrimitive,
                )
            } else {
                (
                    ScoreExecutionReason::UnsupportedCuttingStructure,
                    ScoreExecutionReason::MissingCuttingReference,
                    ScoreExecutionReason::CuttingReferenceOmitted,
                    ScoreExecutionReason::UnsupportedCuttingPrimitive,
                )
            };
            if self.sources[index].structural
                || target.is_some_and(|target| {
                    self.sources
                        .get(target)
                        .is_some_and(|target| target.structural)
                })
            {
                return Err(structure);
            }
            let target = target
                .filter(|&target| Some(target) == index.checked_sub(1))
                .ok_or(missing)?;
            let prior = self.prior(target).ok_or(omitted)?;
            if instruction.primitive != Primitive::Line || prior.primitive != Primitive::Line {
                return Err(primitive);
            }
            let candidate = if along {
                checked_along_candidate
            } else {
                checked_cutting_candidate
            };
            return candidate(
                &instruction,
                prior,
                relation,
                self.request.performance_seed.unwrap_or_default(),
                ordinal,
                self.request.canvas,
                self.sources[target].transform,
            );
        }
        if let Some(seed) = self.request.performance_seed {
            let needed = usize::from(relation.kind == RelationType::Between) + 1;
            if index >= needed
                && self.sources[index - needed..index]
                    .iter()
                    .any(|source| source.omitted)
            {
                return Err(ScoreExecutionReason::ConnectedReferenceOmitted);
            }
            if (index.saturating_sub(needed)..index)
                .any(|target| !self.sources[target].transform.is_identity())
            {
                return Err(ScoreExecutionReason::UnsupportedTransformGroupRelation);
            }
            // Execution order may differ from drawing order; legacy predecessor
            // relations still receive their original predecessors, never future nodes.
            let mut previous = self.sources[..index]
                .iter()
                .rev()
                .flat_map(|source| source.performed.iter().rev())
                .take(2)
                .map(|value| value.instruction.clone())
                .collect::<Vec<_>>();
            previous.reverse();
            let resolved = resolve_relation_on_canvas(
                &instruction,
                &previous,
                seed,
                ordinal,
                self.request.canvas,
            );
            instruction = resolved.instruction;
            if let Some(warning) = resolved.warning {
                self.warnings.push(warning);
            }
        }
        Ok(instruction)
    }

    /// A joint relation of one source (Score 0.20.0). A compact arrangement
    /// performs its copies as consecutive sources that all target the same
    /// previous instruction; together they are one group. Resting on,
    /// overlapping and crossing fit the whole group with one translation when
    /// its first source is prepared; inside fits each copy alone.
    fn prepare_joint(
        &mut self,
        index: usize,
        ordinal: usize,
        mut instruction: Instruction,
    ) -> Result<Instruction, ScoreExecutionReason> {
        let relation = self.request.score.instructions[index]
            .relation
            .clone()
            .ok_or(ScoreExecutionReason::MissingJointReference)?;
        let target = relation
            .target_instruction_index
            .filter(|&target| target < index)
            .ok_or(ScoreExecutionReason::MissingJointReference)?;
        let instructions = &self.request.score.instructions;
        let run = (target + 1..instructions.len())
            .take_while(|&member| {
                instructions[member].relation.as_ref().is_some_and(|other| {
                    other.kind == relation.kind && other.target_instruction_index == Some(target)
                })
            })
            .collect::<Vec<_>>();
        if !run.contains(&index) {
            return Err(ScoreExecutionReason::MissingJointReference);
        }
        let per_copy = relation.kind == RelationType::Inside;
        if !per_copy && (index != run[0] || !self.sources[index].performed.is_empty()) {
            // The first copy already moved (or failed for) the whole group.
            instruction.relation = None;
            return Ok(instruction);
        }
        let bounds = |value: &Instruction, source: usize, ordinal: usize| {
            crate::affine_geometry::bounds(
                value,
                self.request.performance_seed,
                ordinal,
                self.request.canvas,
                None,
                self.sources[source].transform,
            )
            .ok_or(ScoreExecutionReason::UnsupportedJointGeometry)
        };
        let own = if per_copy {
            bounds(&instruction, index, ordinal)?
        } else {
            let mut union: Option<Bounds> = None;
            for &member in &run {
                for (copy, original) in &self.copies[member] {
                    let placed = self.placed_instruction(*copy, original);
                    union = Some(union_bounds(union, bounds(&placed, member, *copy)?));
                }
            }
            union.ok_or(ScoreExecutionReason::UnsupportedJointGeometry)?
        };
        let constraint = self.joint_constraint(index, target, ordinal, &relation, own)?;
        let zero = Point::new(0.0, 0.0);
        let delta = if constraint.accepts(zero) {
            zero
        } else {
            if relation.position_authority == Some(ConnectedPositionAuthority::NumericFixed) {
                return Err(constraint.numeric_reason);
            }
            if !constraint.accepts(constraint.preferred) {
                return Err(ScoreExecutionReason::ConflictingRelationConstraints);
            }
            constraint.preferred
        };
        if per_copy {
            let canvas = self.request.canvas;
            let anchor = crate::geometry::point_to_short_side_units(
                crate::planning::instruction_anchor_on_canvas(&instruction, canvas),
                canvas,
            );
            let moved = crate::geometry::point_from_short_side_units(
                Point::new(anchor.x + delta.x, anchor.y + delta.y),
                canvas,
            );
            instruction = crate::planning::move_copy(
                &instruction,
                moved,
                false,
                canvas,
                relation.position_authority != Some(ConnectedPositionAuthority::NumericFixed),
            );
        } else {
            let translation = AffineTransform::translation(delta);
            for &member in &run {
                self.apply_instruction_transform(member, translation)?;
                self.transform_mirror_anchors(member, member + 1, translation, false);
            }
        }
        instruction.relation = None;
        Ok(instruction)
    }

    /// The constraint of a joint relation from the current bounds and the
    /// bounds of every performed copy of the target source.
    fn joint_constraint(
        &self,
        source: usize,
        target: usize,
        ordinal: usize,
        relation: &inku_score::Relation,
        own: Bounds,
    ) -> Result<ExternalConstraint, ScoreExecutionReason> {
        if relation.target_anchor_index.is_some() || target >= source {
            return Err(ScoreExecutionReason::MissingJointReference);
        }
        if self.sources[source].structural || self.sources[target].structural {
            return Err(ScoreExecutionReason::UnsupportedJointGeometry);
        }
        let mut prior: Option<Bounds> = None;
        for value in &self.sources[target].performed {
            let bounds = crate::affine_geometry::bounds(
                &value.instruction,
                self.request.performance_seed,
                value.ordinal,
                self.request.canvas,
                value.seed_override,
                self.sources[target].transform,
            )
            .ok_or(ScoreExecutionReason::UnsupportedJointGeometry)?;
            prior = Some(union_bounds(prior, bounds));
        }
        let prior = prior.ok_or(ScoreExecutionReason::JointReferenceOmitted)?;
        let prior_primitive = self.request.score.instructions[target].primitive;
        // A fill is drawn clipped to its target, so the joint holds to the
        // part that is seen; a shape inside it stays in the part of its inner
        // rectangle that is seen.
        let fill_target = self.fill_target_bounds(target);
        let clip = |bounds: Bounds| {
            fill_target
                .and_then(|area| crate::joint_relation::part_within(bounds, area))
                .unwrap_or(bounds)
        };
        let inside = crate::joint_relation::inside_region(prior_primitive, prior).map(clip);
        let prior = clip(prior);
        let paper = Bounds {
            min: Point::new(0.0, 0.0),
            max: crate::geometry::point_to_short_side_units(
                Point::new(1.0, 1.0),
                self.request.canvas,
            ),
        };
        let preferred = crate::joint_relation::preferred(
            relation.kind,
            own,
            prior,
            inside,
            prior_primitive,
            paper,
            self.request.performance_seed.unwrap_or_default(),
            ordinal,
        )
        .ok_or(ScoreExecutionReason::UnsupportedJointGeometry)?;
        Ok(ExternalConstraint {
            source,
            preferred,
            predicate: TranslationPredicate::Joint {
                kind: relation.kind,
                own,
                prior,
                inside,
            },
            numeric_reason: ScoreExecutionReason::NumericJointPositionConflict,
        })
    }

    /// The bounds of the target a source instruction's fill is clipped to, in
    /// canvas-short-edge units, when the instruction belongs to a fill that is
    /// drawn.
    fn fill_target_bounds(&self, source: usize) -> Option<Bounds> {
        let typed = self.typed.as_ref()?;
        let scope = typed.instructions.get(source)?.fill_scope_index?;
        if self.omitted_fill_scopes.get(scope).copied().unwrap_or(true) {
            return None;
        }
        let contour = typed.fill_scopes.get(scope)?.prepared_region.contour();
        let first = *contour.first()?;
        Some(contour.iter().fold(
            Bounds {
                min: first,
                max: first,
            },
            |bounds, point| Bounds {
                min: Point::new(bounds.min.x.min(point.x), bounds.min.y.min(point.y)),
                max: Point::new(bounds.max.x.max(point.x), bounds.max.y.max(point.y)),
            },
        ))
    }

    fn bounds_constraint(
        &self,
        source: usize,
        ordinal: usize,
        instruction: &Instruction,
        scope: Option<usize>,
    ) -> Result<ExternalConstraint, ScoreExecutionReason> {
        let relation = instruction.relation.as_ref().expect("bounds relation");
        let between = relation.kind == RelationType::Between;
        let joint = relation.kind.is_joint();
        let (missing, omitted, geometry, numeric_reason) = if joint {
            (
                ScoreExecutionReason::MissingJointReference,
                ScoreExecutionReason::JointReferenceOmitted,
                ScoreExecutionReason::UnsupportedJointGeometry,
                ScoreExecutionReason::NumericJointPositionConflict,
            )
        } else if between {
            (
                ScoreExecutionReason::MissingBetweenReference,
                ScoreExecutionReason::BetweenReferenceOmitted,
                ScoreExecutionReason::UnsupportedBetweenGeometry,
                ScoreExecutionReason::NumericBetweenPositionConflict,
            )
        } else {
            (
                ScoreExecutionReason::MissingNotTouchingReference,
                ScoreExecutionReason::NotTouchingReferenceOmitted,
                ScoreExecutionReason::UnsupportedNotTouchingGeometry,
                ScoreExecutionReason::NumericNotTouchingPositionConflict,
            )
        };
        let needed = if between { 2 } else { 1 };
        let first_index = source.checked_sub(needed).ok_or(missing)?;
        if relation.target_anchor_index.is_some()
            || relation
                .target_instruction_index
                .is_some_and(|target| Some(target) != source.checked_sub(1))
        {
            return Err(missing);
        }
        if self.sources[source].structural
            || (first_index..source).any(|target| self.sources[target].structural)
        {
            return Err(geometry);
        }
        let bounds = |value: &Instruction, index: usize, ordinal, seed_override| {
            crate::affine_geometry::bounds(
                value,
                self.request.performance_seed,
                ordinal,
                self.request.canvas,
                seed_override,
                self.sources[index].transform,
            )
            .ok_or(geometry)
        };
        let own = bounds(
            instruction,
            source,
            ordinal,
            self.sources[source]
                .performed
                .last()
                .and_then(|value| value.seed_override),
        )?;
        if joint {
            return self.joint_constraint(source, source - 1, ordinal, relation, own);
        }
        let target = |index: usize| {
            let value = self.sources[index].performed.last().ok_or(omitted)?;
            bounds(
                &value.instruction,
                index,
                value.ordinal,
                value.seed_override,
            )
        };
        let prior = target(source - 1)?;
        let center = own.center();
        let seed = self.request.performance_seed.unwrap_or_default();
        if !between {
            let radius = own.radius() + prior.radius();
            let gap = relation_gap_amount(relation.gap, seed, ordinal);
            let minimum_gap = match relation.gap {
                RelationGap::Narrow => 0.02,
                RelationGap::Medium => 0.06,
                RelationGap::Wide => 0.15,
            };
            let angle = std::f64::consts::TAU
                * crate::determinism::hash01(ordinal as i64, seed, "not-touching-angle");
            let target = clamp_short_side_point(
                Point::new(
                    prior.center().x + angle.dcos() * (radius + gap),
                    prior.center().y + angle.dsin() * (radius + gap),
                ),
                self.request.canvas,
            );
            return Ok(ExternalConstraint {
                source,
                preferred: Point::new(target.x - center.x, target.y - center.y),
                predicate: TranslationPredicate::NotTouching {
                    center,
                    target: prior.center(),
                    minimum: radius + minimum_gap,
                },
                numeric_reason,
            });
        }
        let other = target(source - 2)?;
        let moving_targets = scope.map_or([false; 2], |scope| {
            let group = &self.request.score.transform_groups[scope];
            [source - 2, source - 1].map(|target| group.start <= target && target < group.end)
        });
        let jitter =
            0.08 * (crate::determinism::hash01(ordinal as i64, seed, "between-jitter") - 0.5);
        let target = Point::new(
            (prior.center().x + other.center().x) / 2.0 + jitter,
            (prior.center().y + other.center().y) / 2.0 - jitter,
        );
        let factor = 1.0 - moving_targets.iter().filter(|&&moving| moving).count() as f64 / 2.0;
        if factor <= 0.0 {
            return Err(geometry);
        }
        let target = clamp_short_side_point(
            Point::new(
                center.x + (target.x - center.x) / factor,
                center.y + (target.y - center.y) / factor,
            ),
            self.request.canvas,
        );
        Ok(ExternalConstraint {
            source,
            preferred: Point::new(target.x - center.x, target.y - center.y),
            predicate: TranslationPredicate::Between {
                center,
                first: other.center(),
                second: prior.center(),
                moving_targets,
            },
            numeric_reason,
        })
    }

    fn external_constraint(
        &self,
        source: usize,
    ) -> Result<ExternalConstraint, ScoreExecutionReason> {
        let instruction = self
            .prior(source)
            .ok_or(ScoreExecutionReason::ConnectedReferenceOmitted)?;
        let relation = instruction.relation.as_ref().expect("deferred relation");
        if is_bounds_relation(relation) {
            return self.bounds_constraint(
                source,
                self.sources[source]
                    .performed
                    .last()
                    .expect("performed member")
                    .ordinal,
                instruction,
                self.schedule.external_groups[source],
            );
        }
        let canvas = self.request.canvas;
        let (unsupported, structure, missing, omitted, authority_missing, numeric_reason) =
            match relation.kind {
                RelationType::Connected => (
                    ScoreExecutionReason::UnsupportedConnectedPrimitive,
                    ScoreExecutionReason::UnsupportedConnectedStructure,
                    ScoreExecutionReason::MissingConnectedReference,
                    ScoreExecutionReason::ConnectedReferenceOmitted,
                    ScoreExecutionReason::MissingConnectedPositionAuthority,
                    ScoreExecutionReason::NumericConnectedPositionConflict,
                ),
                RelationType::Touching => (
                    ScoreExecutionReason::UnsupportedTouchingPrimitive,
                    ScoreExecutionReason::UnsupportedTouchingStructure,
                    ScoreExecutionReason::MissingTouchingReference,
                    ScoreExecutionReason::TouchingReferenceOmitted,
                    ScoreExecutionReason::MissingTouchingPositionAuthority,
                    ScoreExecutionReason::NumericTouchingPositionConflict,
                ),
                RelationType::Along => (
                    ScoreExecutionReason::UnsupportedAlongPrimitive,
                    ScoreExecutionReason::UnsupportedAlongStructure,
                    ScoreExecutionReason::MissingAlongReference,
                    ScoreExecutionReason::AlongReferenceOmitted,
                    ScoreExecutionReason::MissingAlongPositionAuthority,
                    ScoreExecutionReason::NumericAlongPositionConflict,
                ),
                RelationType::Cutting => (
                    ScoreExecutionReason::UnsupportedCuttingPrimitive,
                    ScoreExecutionReason::UnsupportedCuttingStructure,
                    ScoreExecutionReason::MissingCuttingReference,
                    ScoreExecutionReason::CuttingReferenceOmitted,
                    ScoreExecutionReason::MissingCuttingPositionAuthority,
                    ScoreExecutionReason::NumericCuttingPositionConflict,
                ),
                _ => return Err(ScoreExecutionReason::UnsupportedTransformGroupRelation),
            };
        if self.sources[source].structural
            || relation.target_instruction_index.is_some_and(|target| {
                self.sources
                    .get(target)
                    .is_some_and(|target| target.structural)
            })
        {
            return Err(structure);
        }
        relation.position_authority.ok_or(authority_missing)?;
        let (start, end, _, _) =
            crate::affine_geometry::endpoints(instruction, canvas, self.sources[source].transform)
                .ok_or(unsupported)?;
        let exact = |target: Point| ExternalConstraint {
            source,
            preferred: Point::new(target.x - start.x, target.y - start.y),
            predicate: TranslationPredicate::Exact(Point::new(
                target.x - start.x,
                target.y - start.y,
            )),
            numeric_reason,
        };
        if relation.kind == RelationType::Connected {
            return Ok(exact(self.connected_target(source, relation, start)?));
        }
        let target = relation
            .target_instruction_index
            .filter(|&target| Some(target) == source.checked_sub(1))
            .ok_or(missing)?;
        let prior = self.prior(target).ok_or(omitted)?;
        let (target_start, target_end, _, _) =
            crate::affine_geometry::endpoints(prior, canvas, self.sources[target].transform)
                .ok_or(unsupported)?;
        let vector = Point::new(end.x - start.x, end.y - start.y);
        let target_vector =
            Point::new(target_end.x - target_start.x, target_end.y - target_start.y);
        let length = distance(vector);
        let target_length = distance(target_vector);
        if length <= GEOMETRY_EPSILON || target_length <= GEOMETRY_EPSILON {
            return Err(unsupported);
        }
        if relation.kind == RelationType::Touching {
            relation
                .touching_constraints
                .ok_or(ScoreExecutionReason::MissingTouchingConstraints)?;
            if !matches!(
                instruction.primitive,
                Primitive::Line | Primitive::Arc | Primitive::FreeLine
            ) || !matches!(
                prior.primitive,
                Primitive::Line | Primitive::Arc | Primitive::FreeLine
            ) {
                return Err(unsupported);
            }
            if (length - target_length).abs() > GEOMETRY_EPSILON {
                return Err(ScoreExecutionReason::TouchingGeometryConflict);
            }
            if distance(Point::new(
                vector.x - target_vector.x,
                vector.y - target_vector.y,
            )) > GEOMETRY_EPSILON
            {
                return Err(ScoreExecutionReason::TouchingDirectionConflict);
            }
            return Ok(exact(target_start));
        }
        if instruction.primitive != Primitive::Line || prior.primitive != Primitive::Line {
            return Err(unsupported);
        }
        let center = Point::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
        let parallel = (vector.x * target_vector.y - vector.y * target_vector.x).abs()
            / (length * target_length)
            <= GEOMETRY_EPSILON;
        let seed = self.request.performance_seed.unwrap_or_default();
        let ordinal = self.sources[source]
            .performed
            .last()
            .expect("performed member")
            .ordinal;
        if relation.kind == RelationType::Along {
            if instruction.rotation.is_none() && !parallel {
                return Err(ScoreExecutionReason::AlongDirectionConflict);
            }
            let target = typed_along_target(
                target_start,
                target_end,
                relation.gap,
                seed,
                ordinal,
                canvas,
            )
            .ok_or(unsupported)?;
            return Ok(ExternalConstraint {
                source,
                preferred: Point::new(target.x - center.x, target.y - center.y),
                predicate: TranslationPredicate::Along {
                    center,
                    start: target_start,
                    end: target_end,
                    gap: relation.gap,
                },
                numeric_reason,
            });
        }
        if parallel {
            return Err(ScoreExecutionReason::CuttingDirectionConflict);
        }
        let factor = 0.18 + 0.64 * crate::determinism::hash01(ordinal as i64, seed, "cutting-t");
        let target = Point::new(
            target_start.x + target_vector.x * factor,
            target_start.y + target_vector.y * factor,
        );
        Ok(ExternalConstraint {
            source,
            preferred: Point::new(target.x - center.x, target.y - center.y),
            predicate: TranslationPredicate::Cutting {
                start,
                end,
                target_start,
                target_end,
            },
            numeric_reason,
        })
    }

    fn correct_external_relations(&mut self, index: usize) -> Result<(), ScoreExecutionReason> {
        let group = self.request.score.transform_groups[index].clone();
        let mut constraints = Vec::new();
        for source in group.start..group.end {
            if self.schedule.external_groups[source] != Some(index)
                || self.sources[source].relation_omitted
            {
                continue;
            }
            match self.external_constraint(source) {
                Ok(constraint) => constraints.push(constraint),
                Err(reason) => self.drop_relation(source, reason),
            }
        }
        let zero = Point::new(0.0, 0.0);
        let fixed = !group.fixed_position_indices.is_empty()
            || group
                .anchor_indices
                .iter()
                .any(|&anchor| self.request.score.anchors[anchor].position.is_some())
            || (group.start..group.end).any(|source| {
                self.request.score.instructions[source]
                    .relation
                    .as_ref()
                    .is_some_and(|relation| {
                        relation.position_authority
                            == Some(ConnectedPositionAuthority::NumericFixed)
                    })
            });
        // Check semantic predicates at every proposed translation. Two Along or
        // Cutting relations need not choose the same preferred point to coexist.
        let correction = std::iter::once(zero)
            .chain(
                constraints
                    .iter()
                    .filter(|_| !fixed)
                    .map(|constraint| constraint.preferred),
            )
            .find(|&candidate| {
                candidate.x.is_finite()
                    && candidate.y.is_finite()
                    && constraints
                        .iter()
                        .all(|constraint| constraint.accepts(candidate))
            });
        let delta = correction.unwrap_or(zero);
        if correction.is_none() {
            for constraint in &constraints {
                if !constraint.accepts(zero) {
                    self.drop_relation(
                        constraint.source,
                        if fixed {
                            constraint.numeric_reason
                        } else {
                            ScoreExecutionReason::ConflictingRelationConstraints
                        },
                    );
                }
            }
        }
        // No mutation precedes the common decision, so a failed relation cannot
        // leave behind a partial translation or change any member's geometry.
        let translation = AffineTransform::translation(delta);
        for member in group.start..group.end {
            self.apply_instruction_transform(member, translation)?;
            if self.schedule.external_groups[member] == Some(index) {
                for value in &mut self.sources[member].performed {
                    value.instruction.relation = None;
                }
            }
        }
        self.transform_mirror_anchors(group.start, group.end, translation, false);
        for &anchor in &group.anchor_indices {
            self.anchors[anchor] = self.anchors[anchor]
                .map(|point| finite_point(translation.apply(point)))
                .transpose()?;
        }
        self.transform_fill_scopes(index, translation)?;
        Ok(())
    }

    fn perform_group(&mut self, index: usize) -> Result<(), ScoreExecutionReason> {
        if let Some(placement_index) = self.placement_indices[index] {
            return self.perform_placement(index, placement_index);
        }
        let group = self.request.score.transform_groups[index].clone();
        if (group.start..group.end)
            .any(|member| self.sources[member].omitted || self.sources[member].performed.is_empty())
            || group
                .anchor_indices
                .iter()
                .any(|&anchor| self.anchors[anchor].is_none())
        {
            return Err(ScoreExecutionReason::ConnectedReferenceOmitted);
        }
        let mut bounds = None;
        for member in group.start..group.end {
            for value in &self.sources[member].performed {
                let next = crate::affine_geometry::bounds(
                    &value.instruction,
                    self.request.performance_seed,
                    value.ordinal,
                    self.request.canvas,
                    value.seed_override,
                    self.sources[member].transform,
                )
                .ok_or(ScoreExecutionReason::UnsupportedTransformGroupRelation)?;
                merge_bounds(&mut bounds, next);
            }
        }
        // Named/numeric point targets do not enlarge the shape pivot. An
        // anchor-only scope uses its points' bbox, including already transformed children.
        if bounds.is_none() {
            for &anchor in &group.anchor_indices {
                let point =
                    self.anchors[anchor].ok_or(ScoreExecutionReason::ConnectedReferenceOmitted)?;
                merge_bounds(
                    &mut bounds,
                    Bounds {
                        min: point,
                        max: point,
                    },
                );
            }
        }
        let bounds = bounds.ok_or(ScoreExecutionReason::InvalidTransformGroup)?;
        let transform = AffineTransform::around(
            bounds.center(),
            group.scale_x,
            group.scale_y,
            group.rotation_degrees,
            crate::geometry::point_to_short_side_units(
                Point::new(group.translate_x, group.translate_y),
                self.request.canvas,
            ),
        );
        if !transform.is_finite() {
            return Err(ScoreExecutionReason::InvalidTransformGroup);
        }
        for member in group.start..group.end {
            self.apply_instruction_transform(member, transform)?;
        }
        self.transform_mirror_anchors(group.start, group.end, transform, false);
        for &anchor in &group.anchor_indices {
            self.anchors[anchor] = self.anchors[anchor]
                .map(|point| finite_point(transform.apply(point)))
                .transpose()?;
        }
        self.transform_fill_scopes(index, transform)?;
        self.correct_external_relations(index)?;
        let has_outer = self.request.score.transform_groups[index + 1..]
            .iter()
            .any(|outer| group_contains(outer, &group));
        if !has_outer {
            let extent = crate::geometry::point_to_short_side_units(
                Point::new(1.0, 1.0),
                self.request.canvas,
            );
            let inside = |point: Point| {
                point.x >= -GEOMETRY_EPSILON
                    && point.y >= -GEOMETRY_EPSILON
                    && point.x <= extent.x + GEOMETRY_EPSILON
                    && point.y <= extent.y + GEOMETRY_EPSILON
            };
            for &anchor in &group.anchor_indices {
                if self.request.score.anchors[anchor].position.is_some()
                    && !self.anchors[anchor].is_some_and(inside)
                {
                    return Err(ScoreExecutionReason::NumericTransformGroupPositionConflict);
                }
            }
            for &member in &group.fixed_position_indices {
                for value in &self.sources[member].performed {
                    if !crate::affine_geometry::bounds(
                        &value.instruction,
                        self.request.performance_seed,
                        value.ordinal,
                        self.request.canvas,
                        value.seed_override,
                        self.sources[member].transform,
                    )
                    .is_some_and(|bounds| inside(bounds.min) && inside(bounds.max))
                    {
                        return Err(ScoreExecutionReason::NumericTransformGroupPositionConflict);
                    }
                }
            }
        }
        Ok(())
    }

    fn perform_placement(
        &mut self,
        scope_index: usize,
        index: usize,
    ) -> Result<(), ScoreExecutionReason> {
        if self
            .typed
            .as_ref()
            .is_some_and(|typed| index < typed.placement_scopes.len())
        {
            return self.perform_typed_placement(scope_index, index);
        }
        let group = self.request.score.placement_groups[index].clone();
        let members = if group.members.is_empty() {
            (group.start..group.end)
                .map(|start| inku_score::PlacementMember {
                    start,
                    end: start + 1,
                    anchor_indices: vec![],
                    transform_group_indices: vec![],
                    symbolic: None,
                })
                .collect::<Vec<_>>()
        } else {
            group.members.clone()
        };
        let mut placed_drawables = None;
        let mut placed_anchors = None;
        let mut domain =
            crate::geometry::point_to_short_side_units(Point::new(1.0, 1.0), self.request.canvas);
        let count = members.len();
        let seed = self.request.performance_seed.unwrap_or_default();
        if group.layout == inku_score::GroupLayout::Tile {
            domain.x *= group.at.region[2] - group.at.region[0];
            domain.y *= group.at.region[3] - group.at.region[1];
        }
        let columns = if group.layout == inku_score::GroupLayout::Tile {
            let landscape = domain.x >= domain.y;
            let long_count = if domain.x == 0.0 || domain.y == 0.0 {
                count
            } else {
                let aspect = if landscape {
                    domain.x / domain.y
                } else {
                    domain.y / domain.x
                };
                ((count as f64 * aspect).sqrt().ceil() as usize).min(count)
            };
            if landscape {
                long_count
            } else {
                count.div_ceil(long_count)
            }
        } else {
            1
        };
        let rows = count.div_ceil(columns);
        for (ordinal, member) in members.iter().enumerate() {
            let mut drawable_bounds = None;
            for instruction in member.start..member.end {
                for value in &self.sources[instruction].performed {
                    merge_bounds(
                        &mut drawable_bounds,
                        crate::affine_geometry::bounds(
                            &value.instruction,
                            self.request.performance_seed,
                            value.ordinal,
                            self.request.canvas,
                            value.seed_override,
                            self.sources[instruction].transform,
                        )
                        .ok_or(ScoreExecutionReason::UnsupportedTransformGroupRelation)?,
                    );
                }
            }
            let mut anchor_bounds = None;
            for &anchor in &member.anchor_indices {
                let point =
                    self.anchors[anchor].ok_or(ScoreExecutionReason::ConnectedReferenceOmitted)?;
                merge_bounds(
                    &mut anchor_bounds,
                    Bounds {
                        min: point,
                        max: point,
                    },
                );
            }
            let bounds = drawable_bounds
                .or(anchor_bounds)
                .ok_or(ScoreExecutionReason::UnsupportedTransformGroupRelation)?;
            let center = bounds.center();
            let target = match group.layout {
                inku_score::GroupLayout::Overlap => Point::new(0.0, 0.0),
                inku_score::GroupLayout::HorizontalSourceOrder => {
                    Point::new(ordinal as f64 * domain.x / count as f64, 0.0)
                }
                inku_score::GroupLayout::Scatter => {
                    let sampled = crate::placement::scatter_position(ordinal, seed, 0.0);
                    Point::new(sampled.x * domain.x, sampled.y * domain.y)
                }
                inku_score::GroupLayout::Tile => Point::new(
                    (ordinal % columns) as f64 * domain.x / columns as f64,
                    (ordinal / columns) as f64 * domain.y / rows as f64,
                ),
                // Cells exist only as resolved recipes, which the typed path performs.
                inku_score::GroupLayout::Cells => {
                    return Err(ScoreExecutionReason::InvalidCompactPerformance);
                }
            };
            let delta = Point::new(target.x - center.x, target.y - center.y);
            for instruction in member.start..member.end {
                self.apply_instruction_transform(instruction, AffineTransform::translation(delta))?;
            }
            self.transform_mirror_anchors(
                member.start,
                member.end,
                AffineTransform::translation(delta),
                false,
            );
            for &anchor in &member.anchor_indices {
                self.anchors[anchor] = self.anchors[anchor]
                    .map(|point| Point::new(point.x + delta.x, point.y + delta.y));
            }
            for (placed, bounds) in [
                (&mut placed_drawables, drawable_bounds),
                (&mut placed_anchors, anchor_bounds),
            ] {
                if let Some(bounds) = bounds {
                    merge_bounds(
                        placed,
                        Bounds {
                            min: Point::new(bounds.min.x + delta.x, bounds.min.y + delta.y),
                            max: Point::new(bounds.max.x + delta.x, bounds.max.y + delta.y),
                        },
                    );
                }
            }
        }
        let [x0, y0, x1, y1] = group.at.region;
        let target = crate::geometry::point_to_short_side_units(
            Point::new(
                x0 + (x1 - x0)
                    * crate::determinism::hash01(index as i64, seed, "placement-group-x"),
                y0 + (y1 - y0)
                    * crate::determinism::hash01(index as i64, seed, "placement-group-y"),
            ),
            self.request.canvas,
        );
        let center = placed_drawables
            .or(placed_anchors)
            .expect("validated nonempty placement")
            .center();
        let translation =
            AffineTransform::translation(Point::new(target.x - center.x, target.y - center.y));
        for member in group.start..group.end {
            self.apply_instruction_transform(member, translation)?;
        }
        self.transform_mirror_anchors(group.start, group.end, translation, false);
        for member in &members {
            for &anchor in &member.anchor_indices {
                self.anchors[anchor] = self.anchors[anchor].map(|point| translation.apply(point));
            }
        }
        for member in group.start..group.end {
            if self.schedule.external_groups[member].is_none()
                && self
                    .prior(member)
                    .is_some_and(|instruction| instruction.relation.is_some())
            {
                match self.external_constraint(member) {
                    Ok(constraint) if constraint.accepts(Point::new(0.0, 0.0)) => {}
                    Ok(_) => self.drop_relation(
                        member,
                        ScoreExecutionReason::ConflictingRelationConstraints,
                    ),
                    Err(reason) => self.drop_relation(member, reason),
                }
                for value in &mut self.sources[member].performed {
                    value.instruction.relation = None;
                }
            }
        }
        self.correct_external_relations(scope_index)
    }

    /// The bounds of one placement member as performed, before its placement:
    /// its drawn instructions and its anchors.
    fn performed_member_bounds(
        &self,
        member: &inku_score::PlacementMember,
    ) -> Result<Bounds, ScoreExecutionReason> {
        let mut bounds = None;
        for instruction in member.start..member.end {
            for value in &self.sources[instruction].performed {
                merge_bounds(
                    &mut bounds,
                    crate::affine_geometry::bounds(
                        &value.instruction,
                        self.request.performance_seed,
                        value.ordinal,
                        self.request.canvas,
                        value.seed_override,
                        self.sources[instruction].transform,
                    )
                    .ok_or(ScoreExecutionReason::UnsupportedTransformGroupRelation)?,
                );
            }
        }
        for &anchor in &member.anchor_indices {
            let point =
                self.anchors[anchor].ok_or(ScoreExecutionReason::ConnectedReferenceOmitted)?;
            merge_bounds(
                &mut bounds,
                Bounds {
                    min: point,
                    max: point,
                },
            );
        }
        bounds.ok_or(ScoreExecutionReason::UnsupportedTransformGroupRelation)
    }

    /// One cell per copy of a cells group, each cell at least the size of the
    /// largest performed copy, which relations inside the body may have moved.
    fn cells_member_centers(
        &self,
        group: &inku_score::PlacementGroup,
        seed: crate::types::Seed,
    ) -> Result<Vec<Point>, ScoreExecutionReason> {
        let Some(inku_score::ResolvedPlacementGroup {
            domain,
            anchor: inku_score::ResolvedPlacementAnchor::Named { region },
            ..
        }) = group.resolved.as_ref()
        else {
            return Err(ScoreExecutionReason::InvalidCompactPerformance);
        };
        let mut copy = Point::new(0.0, 0.0);
        for member in &group.members {
            let bounds = self.performed_member_bounds(member)?;
            copy.x = copy.x.max(bounds.max.x - bounds.min.x);
            copy.y = copy.y.max(bounds.max.y - bounds.min.y);
        }
        let origin =
            crate::placement::region_origin_in_short_side_units(*region, self.request.canvas);
        Ok(crate::placement::cells_centers(
            *domain,
            origin,
            copy,
            group.members.len(),
            seed,
        ))
    }

    fn perform_typed_placement(
        &mut self,
        scope_index: usize,
        index: usize,
    ) -> Result<(), ScoreExecutionReason> {
        let group = self.request.score.placement_groups[index].clone();
        let placement = self
            .typed
            .as_ref()
            .and_then(|typed| typed.placement_scopes.get(index))
            .ok_or(ScoreExecutionReason::InvalidCompactPerformance)?
            .clone();
        if group.members.len() != placement.member_centers.len()
            || group.members.len() != placement.member_fill_scope_indices.len()
        {
            return Err(ScoreExecutionReason::InvalidCompactPerformance);
        }
        let member_centers = match placement.cells_seed {
            Some(seed) => self.cells_member_centers(&group, seed)?,
            None => placement.member_centers,
        };
        for ((member, target), fill_scopes) in group
            .members
            .iter()
            .zip(member_centers)
            .zip(placement.member_fill_scope_indices)
        {
            let center = self.performed_member_bounds(member)?.center();
            let translation =
                AffineTransform::translation(Point::new(target.x - center.x, target.y - center.y));
            for instruction in member.start..member.end {
                self.apply_instruction_transform(instruction, translation)?;
            }
            self.transform_mirror_anchors(member.start, member.end, translation, true);
            for &anchor in &member.anchor_indices {
                self.anchors[anchor] = self.anchors[anchor].map(|point| translation.apply(point));
            }
            self.transform_fill_scope_indices(&fill_scopes, translation)?;
        }
        self.transform_mirror_anchors(group.start, group.end, AffineTransform::identity(), true);
        for member in group.start..group.end {
            if self.schedule.external_groups[member].is_none()
                && self
                    .prior(member)
                    .is_some_and(|instruction| instruction.relation.is_some())
            {
                match self.external_constraint(member) {
                    Ok(constraint) if constraint.accepts(Point::new(0.0, 0.0)) => {}
                    Ok(_) => self.drop_relation(
                        member,
                        ScoreExecutionReason::ConflictingRelationConstraints,
                    ),
                    Err(reason) => self.drop_relation(member, reason),
                }
                for value in &mut self.sources[member].performed {
                    value.instruction.relation = None;
                }
            }
        }
        self.correct_external_relations(scope_index)
    }
}

/// Record the follower of each successful checked-Touching closed Arc pair on
/// the pair's earlier performed Arc.
fn mark_closed_arc_pairs(
    score: &Score,
    sources: &[Source],
    performed: &mut [PerformedInstruction],
) {
    for (follower_owner, follower) in score.instructions.iter().enumerate() {
        let Some(relation) = follower.relation.as_ref() else {
            continue;
        };
        let Some(target_owner) = relation.target_instruction_index else {
            continue;
        };
        if sources
            .get(follower_owner)
            .is_none_or(|source| source.relation_omitted)
            || !is_checked_touching(relation)
            || target_owner.checked_add(1) != Some(follower_owner)
            || follower.primitive != Primitive::Arc
            || follower.arc_form.is_some()
            || !crate::accepted_fills::solid_fill(follower)
            || !score.instructions.get(target_owner).is_some_and(|target| {
                target.primitive == Primitive::Arc && target.arc_form.is_none()
            })
        {
            continue;
        }
        let performed_of = |owner: usize| {
            performed
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| {
                    (entry.original_instruction_index == owner).then_some(index)
                })
                .collect::<Vec<_>>()
        };
        let targets = performed_of(target_owner);
        let followers = performed_of(follower_owner);
        for (target, follower) in targets.into_iter().zip(followers) {
            if target < follower && performed[target].closed_arc_pair_follower.is_none() {
                performed[target].closed_arc_pair_follower = Some(follower);
            }
        }
    }
}

fn resolve_impl(
    request: PerformanceRequest<'_>,
    typed: Option<TypedExecutionPlan>,
    wild: bool,
) -> Result<PerformancePlan, CheckedPerformanceError> {
    let policy = ScoreErrorPolicy::OmitAndContinue;
    let transform_groups_valid = if typed.is_some() {
        let mut executable = request.score.clone();
        // The compact 0.10 contract has already been validated and consumed.
        // Dense synthetic placement members intentionally use the 0.9 executed
        // representation: concrete ranges without symbolic/resolved metadata.
        executable.version = "0.9.0".into();
        // Typed placement scopes are validated by the compact source contract
        // and may be properly nested; legacy placement groups are disjoint.
        executable.placement_groups.clear();
        executable.validate_transform_groups().is_ok()
    } else {
        request.score.validate_transform_groups().is_ok()
    };
    if !transform_groups_valid {
        return Err(CheckedPerformanceError {
            diagnostics: vec![connected_failure(
                0,
                None,
                ScoreExecutionReason::InvalidTransformGroup,
                ScoreErrorPolicy::Stop,
            )],
        });
    }
    // Placement and affine transforms have separate wire contracts, while their
    // dependency scopes share the existing scheduler and relation recovery.
    let original_score = request.score;
    let mut placement_indices = Vec::new();
    let mut group_fill_scope_indices = Vec::new();
    let scoped_score = if original_score.placement_groups.is_empty() {
        placement_indices.resize(original_score.transform_groups.len(), None);
        group_fill_scope_indices = typed.as_ref().map_or_else(
            || vec![Vec::new(); original_score.transform_groups.len()],
            |typed| typed.transform_fill_scope_indices.clone(),
        );
        std::borrow::Cow::Borrowed(original_score)
    } else {
        let mut scoped_score = original_score.clone();
        let insertion_points = original_score
            .placement_groups
            .iter()
            .map(|group| {
                original_score
                    .transform_groups
                    .iter()
                    .enumerate()
                    .position(|(affine_index, affine)| {
                        affine.start <= group.start
                            && group.end <= affine.end
                            && !group.members.iter().any(|member| {
                                member.transform_group_indices.contains(&affine_index)
                            })
                    })
                    .unwrap_or(original_score.transform_groups.len())
            })
            .collect::<Vec<_>>();
        // The groups of each slot, in group order (insertion points are at
        // most the number of transform groups).
        let mut groups_by_slot = vec![Vec::new(); original_score.transform_groups.len() + 1];
        for (index, slot) in insertion_points.iter().enumerate() {
            groups_by_slot[*slot].push(index);
        }
        let mut scopes = Vec::new();
        for (slot, slot_groups) in groups_by_slot.iter().enumerate() {
            for &index in slot_groups {
                let group = &original_score.placement_groups[index];
                scopes.push(TransformGroup {
                    start: group.start,
                    end: group.end,
                    rotation_degrees: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    translate_x: 0.0,
                    translate_y: 0.0,
                    fixed_position_indices: Vec::new(),
                    anchor_indices: group
                        .members
                        .iter()
                        .flat_map(|member| member.anchor_indices.iter().copied())
                        .collect(),
                });
                placement_indices.push(Some(index));
                group_fill_scope_indices.push(
                    typed
                        .as_ref()
                        .and_then(|typed| typed.placement_fill_scope_indices.get(index))
                        .cloned()
                        .unwrap_or_default(),
                );
            }
            if let Some(affine) = original_score.transform_groups.get(slot) {
                scopes.push(affine.clone());
                placement_indices.push(None);
                group_fill_scope_indices.push(
                    typed
                        .as_ref()
                        .and_then(|typed| typed.transform_fill_scope_indices.get(slot))
                        .cloned()
                        .unwrap_or_default(),
                );
            }
        }
        scoped_score.transform_groups = scopes;
        std::borrow::Cow::Owned(scoped_score)
    };
    let request = PerformanceRequest {
        score: &scoped_score,
        ..request
    };
    let (expanded, origins) = expand_composite_groups_with_origins(
        request.score,
        request.composition_seed.or(request.performance_seed),
        request.performance_seed,
        request.canvas,
    );
    let mut ordinals = vec![Vec::new(); request.score.instructions.len()];
    for (ordinal, origin) in origins.iter().enumerate() {
        ordinals[origin.original_instruction_index].push(ordinal);
    }
    let anchors = request
        .score
        .anchors
        .iter()
        .enumerate()
        .map(|(index, anchor)| {
            if let Some(position) = anchor.position {
                return anchor
                    .at
                    .is_none()
                    .then(|| crate::geometry::point_to_short_side_units(position, request.canvas));
            }
            let at = anchor.at.as_ref()?;
            let [x0, y0, x1, y1] =
                crate::placement::named_region_in_short_side_units(at.region, request.canvas);
            let seed = request.performance_seed.unwrap_or_default();
            Some(Point::new(
                x0 + (x1 - x0) * crate::determinism::hash01(index as i64, seed, "anchor-region-x"),
                y0 + (y1 - y0) * crate::determinism::hash01(index as i64, seed, "anchor-region-y"),
            ))
        })
        .collect();
    let mut omitted_relations = vec![false; request.score.instructions.len()];
    let mut path_hosts = vec![false; request.score.instructions.len()];
    let mut interior_path_hosts = vec![false; request.score.instructions.len()];
    for instruction in &request.score.instructions {
        let Some(relation) = instruction.relation.as_ref() else {
            continue;
        };
        if (relation.target_path_position.is_some() || relation.target_endpoint.is_some())
            && let Some(host) = relation.target_instruction_index
            && let Some(targeted) = path_hosts.get_mut(host)
        {
            *targeted = true;
        }
        if matches!(
            relation.target_path_position,
            Some(inku_score::TargetPathPosition::Selection(
                inku_score::TargetPathSelection::Interior
            ))
        ) && let Some(host) = relation.target_instruction_index
            && let Some(targeted) = interior_path_hosts.get_mut(host)
        {
            *targeted = true;
        }
    }
    let mut diagnostics = typed
        .as_ref()
        .map_or_else(Vec::new, |typed| typed.diagnostics.clone());
    let mut dependency_schedule = schedule(request.score, &omitted_relations);
    while !dependency_schedule.cyclic_relations.is_empty() {
        for &source in &dependency_schedule.cyclic_relations {
            omitted_relations[source] = true;
            diagnostics.push(relation_failure(
                request.score,
                source,
                ScoreExecutionReason::CyclicConnectedDependency,
            ));
        }
        dependency_schedule = schedule(request.score, &omitted_relations);
    }
    let structural = structural_instruction_indices(request.score);
    let sources = (0..request.score.instructions.len())
        .map(|index| Source {
            performed: Vec::new(),
            transform: AffineTransform::identity(),
            path_host: path_hosts[index],
            interior_path_host: interior_path_hosts[index],
            omitted: false,
            structural: structural[index],
            relation_omitted: omitted_relations[index],
        })
        .collect();
    let mut execution = Execution {
        request,
        wild,
        schedule: dependency_schedule,
        sources,
        anchors,
        omitted_groups: vec![false; request.score.transform_groups.len()],
        warnings: Vec::new(),
        diagnostics,
        placement_indices,
        group_fill_scope_indices,
        omitted_fill_scopes: vec![false; typed.as_ref().map_or(0, |typed| typed.fill_scopes.len())],
        mirror_done: vec![
            false;
            typed
                .as_ref()
                .map_or(0, |typed| typed.mirror_relations.len())
        ],
        typed,
        copies: ordinals
            .iter()
            .map(|ordinals| {
                ordinals
                    .iter()
                    .map(|&ordinal| (ordinal, expanded.instructions[ordinal].clone()))
                    .collect()
            })
            .collect(),
    };
    let count = request.score.instructions.len();
    let groups = &request.score.transform_groups;
    let in_transform = if groups.len() < 2 {
        (0..count)
            .map(|index| in_any_transform_group(groups, index))
            .collect::<Vec<_>>()
    } else {
        let mut starts = vec![0usize; count + 1];
        let mut ends = vec![0usize; count + 1];
        for group in groups {
            let start = group.start.min(count);
            let end = group.end.min(count);
            if start < end {
                starts[start] += 1;
                ends[end] += 1;
            }
        }
        let mut depth = 0usize;
        (0..count)
            .map(|index| {
                depth += starts[index];
                depth -= ends[index];
                depth > 0
            })
            .collect()
    };
    for node in execution.schedule.order.clone() {
        if let ScheduleNode::Group(index) = node {
            execution.perform_mirrors_before_group(index);
        }
        let failure = match node {
            ScheduleNode::Instruction(index) => {
                if execution.sources[index].omitted {
                    continue;
                }
                for &ordinal in &ordinals[index] {
                    let instruction = match execution.prepare_instruction(
                        index,
                        ordinal,
                        &expanded.instructions[ordinal],
                    ) {
                        Ok(instruction) => instruction,
                        Err(reason) => {
                            execution.drop_relation(index, reason);
                            let mut instruction = execution
                                .placed_instruction(ordinal, &expanded.instructions[ordinal]);
                            instruction.relation = None;
                            instruction
                        }
                    };
                    let seed_override = execution
                        .typed
                        .as_ref()
                        .and_then(|typed| typed.instructions[index].seed_override)
                        .or_else(|| {
                            in_transform[index].then(|| {
                                crate::determinism::instruction_seed(
                                    &instruction,
                                    request.performance_seed,
                                )
                            })
                        });
                    let line_centerline =
                        execution.connected_path_centerline(index, &instruction, seed_override);
                    // A typed instance's arrangement ran in the typed Builder;
                    // a legacy composite head's ran in the expansion above.
                    let effects = execution
                        .typed
                        .as_ref()
                        .map_or(origins[ordinal].effects, |typed| {
                            typed.instructions[index].effects
                        });
                    execution.sources[index].performed.push(Performed {
                        instruction,
                        ordinal,
                        seed_override,
                        line_centerline,
                        effects,
                    });
                }
                None
            }
            ScheduleNode::Group(index) => {
                if execution.omitted_groups[index] {
                    continue;
                }
                match execution.perform_group(index) {
                    Ok(()) => None,
                    Err(reason) => {
                        execution.omit_group(index);
                        Some((request.score.transform_groups[index].start, reason))
                    }
                }
            }
        };
        if let Some((_, reason)) = failure {
            execution
                .diagnostics
                .push(node_failure(request.score, node, reason, policy));
        }
    }
    execution.perform_remaining_mirrors();
    let mut rendered = Vec::new();
    for (owner, source) in execution.sources.iter_mut().enumerate() {
        for value in std::mem::take(&mut source.performed) {
            rendered.push((owner, value));
        }
    }
    rendered.sort_by_key(|(_, value)| value.ordinal);
    if rendered.is_empty()
        && execution.typed.is_none()
        && !matches!(&request.score.canvas, Canvas::Spec(spec) if spec.ground.is_some())
    {
        let mut diagnostic = connected_failure(
            request.score.instructions.len().saturating_sub(1),
            None,
            ScoreExecutionReason::NoDrawableInstructions,
            ScoreErrorPolicy::Stop,
        );
        if request.score.instructions.is_empty() && !request.score.anchors.is_empty() {
            diagnostic.anchor_index = Some(0);
        }
        execution.diagnostics.push(diagnostic);
        return Err(CheckedPerformanceError {
            diagnostics: execution.diagnostics,
        });
    }
    let (instructions, mut performed): (Vec<_>, Vec<_>) = rendered
        .into_iter()
        .map(|(owner, value)| {
            let entry = PerformedInstruction {
                instruction_index: value.ordinal,
                original_instruction_index: owner,
                seed_override: value.seed_override,
                transform: execution.sources[owner].transform,
                line_centerline: value.line_centerline,
                closed_arc_pair_follower: None,
                fill_scope_index: None,
                effects: value.effects,
            };
            (value.instruction, entry)
        })
        .unzip();
    mark_closed_arc_pairs(request.score, &execution.sources, &mut performed);
    let mut score = request.score.clone();
    score.instructions = instructions;
    score.transform_groups.clear();
    score.placement_groups.clear();
    score.repetition_groups.clear();
    score.fill_groups.clear();
    for instruction in &mut score.instructions {
        instruction.arrangement = None;
    }
    let summary = (!execution.diagnostics.is_empty()).then(|| ScoreExecutionSummary {
        input_score_digest: execution.typed.as_ref().map_or_else(
            || canonical_score_digest(original_score).expect("validated Score canonicalization"),
            |typed| typed.input_score_digest.clone(),
        ),
        diagnostics: execution.diagnostics,
        rendered_instruction_indices: performed
            .iter()
            .map(|entry| entry.original_instruction_index)
            .collect(),
    });
    let fill_scopes = if let Some(mut typed) = execution.typed {
        let mut used = vec![false; typed.fill_scopes.len()];
        let mut dense_to_performed = vec![Vec::new(); request.score.instructions.len()];
        for (performed_index, entry) in performed.iter_mut().enumerate() {
            let owner = entry.original_instruction_index;
            dense_to_performed[owner].push(performed_index);
            // The dense scope index until the used scopes are renumbered below.
            let scope = typed.instructions[owner].fill_scope_index;
            entry.fill_scope_index = scope;
            let mut current = scope;
            while let Some(index) = current {
                if execution.omitted_fill_scopes[index] {
                    break;
                }
                used[index] = true;
                typed.fill_scopes[index]
                    .instruction_indices
                    .push(performed_index);
                current = typed.fill_scopes[index].parent_scope_index;
            }
        }
        let mut scope_map = vec![None; typed.fill_scopes.len()];
        let unit = request.canvas.map_or(1.0, crate::types::CanvasSize::unit);
        let pixel_scale = AffineTransform {
            a: unit,
            b: 0.0,
            c: 0.0,
            d: unit,
            e: 0.0,
            f: 0.0,
        };
        let mut scopes = Vec::new();
        for (old, mut scope) in typed.fill_scopes.into_iter().enumerate() {
            if !used[old] {
                continue;
            }
            scope.prepared_region =
                scope
                    .prepared_region
                    .transformed(pixel_scale)
                    .map_err(|_| CheckedPerformanceError {
                        diagnostics: vec![connected_failure(
                            0,
                            None,
                            ScoreExecutionReason::InvalidFillTarget,
                            ScoreErrorPolicy::Stop,
                        )],
                    })?;
            scope.atomic_instruction_groups = scope
                .atomic_instruction_groups
                .into_iter()
                .map(|dense| {
                    dense
                        .into_iter()
                        .flat_map(|index| dense_to_performed[index].iter().copied())
                        .collect::<Vec<_>>()
                })
                .filter(|group| !group.is_empty())
                .collect();
            scope_map[old] = Some(scopes.len());
            scopes.push(scope);
        }
        for scope in &mut scopes {
            scope.parent_scope_index = scope.parent_scope_index.and_then(|old| scope_map[old]);
        }
        for entry in &mut performed {
            entry.fill_scope_index = entry.fill_scope_index.and_then(|old| scope_map[old]);
        }
        scopes
    } else {
        Vec::new()
    };
    Ok(PerformancePlan {
        score,
        warnings: execution.warnings,
        performed,
        fill_scopes,
        resource_demand: None,
        resource_diagnostics: Vec::new(),
        relation_diagnostics: Vec::new(),
        execution: summary,
    })
}

pub(super) fn resolve(
    request: PerformanceRequest<'_>,
    wild: bool,
) -> Result<PerformancePlan, CheckedPerformanceError> {
    resolve_impl(request, None, wild)
}

pub(crate) fn resolve_typed(
    request: PerformanceRequest<'_>,
    typed: TypedExecutionPlan,
    wild: bool,
) -> Result<PerformancePlan, CheckedPerformanceError> {
    resolve_impl(request, Some(typed), wild)
}
