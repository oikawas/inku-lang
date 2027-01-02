//! A small, crowded scatter keeps inside the ellipse of its range, so the
//! flock does not read as a square (I-883).
//!
//! Only the marks that fall outside the ellipse are drawn again; the others
//! stay where the uniform scatter put them, and the count does not change. A
//! range stays square when it is meant to reach something square: an edge of
//! the paper, or a square face that it mostly covers.

use inku_score::ResolvedPlacementRecipe;

use crate::determinism::seed_salt_index_digest;
use crate::geometry::short_side_scales;
use crate::performance::PerformanceRequest;
use crate::typed_performance::{recipe_centers, scoped_seed};
use crate::types::{CanvasSize, Point, Primitive, Seed};

/// Fewer marks than this do not show an outline.
const LEAST_MARKS: usize = 30;
/// The widest range rounded, as a share of the paper along each axis.
const LARGEST_SHARE: f64 = 0.5;
/// A longer range reads as a band and keeps its shape.
const LONGEST_RATIO: f64 = 1.5;
/// A range this close to a paper edge, in short-side units, reaches for it.
const EDGE_REACH: f64 = 0.02;
/// How far a range may stick out of the face that holds it, in short-side units.
const FACE_SLACK: f64 = 0.005;
/// The least a range takes of a face, along each axis, to be that face's texture.
const LEAST_FACE_SHARE: f64 = 0.6;
/// A face this large along both axes is the ground, not a panel.
const GROUND_SHARE: f64 = 0.96;
/// Draws for one mark. All of them miss the ellipse about once in 10^42.
const DRAWS: i128 = 64;

/// A square face as `[left, top, right, bottom]` in short-side units.
pub(crate) type Face = [f64; 4];

/// Whether the scatter of `count` marks over `domain` about `center` is rounded.
/// `on_face` is asked last, since it may have to list the faces of the Score.
pub(crate) fn rounds(
    center: Point,
    domain: Point,
    count: usize,
    canvas: Option<CanvasSize>,
    on_face: &dyn Fn(Point, Point) -> bool,
) -> bool {
    let scale = short_side_scales(canvas);
    if count < LEAST_MARKS
        || domain.x * scale.x > LARGEST_SHARE + 1.0e-9
        || domain.y * scale.y > LARGEST_SHARE + 1.0e-9
        || domain.x.max(domain.y) > LONGEST_RATIO * domain.x.min(domain.y)
    {
        return false;
    }
    let at_edge = center.x - domain.x / 2.0 <= EDGE_REACH
        || center.y - domain.y / 2.0 <= EDGE_REACH
        || center.x + domain.x / 2.0 >= 1.0 / scale.x - EDGE_REACH
        || center.y + domain.y / 2.0 >= 1.0 / scale.y - EDGE_REACH;
    !at_edge && !on_face(center, domain)
}

/// `first`, a position in the unit square, or the first further draw for this
/// mark that lies inside the inscribed circle.
pub(crate) fn inside_ellipse(first: Point, ordinal: usize, seed: Seed) -> Point {
    let inside = |p: Point| {
        let (x, y) = (2.0 * p.x - 1.0, 2.0 * p.y - 1.0);
        x * x + y * y <= 1.0
    };
    if inside(first) {
        return first;
    }
    (1..DRAWS)
        .map(|draw| {
            let digest = seed_salt_index_digest(seed, "soft", ordinal as i128 * DRAWS + draw);
            let unit = |at: usize| {
                f64::from(u32::from_le_bytes(
                    digest[at..at + 4].try_into().expect("four digest bytes"),
                )) / f64::from(u32::MAX)
            };
            Point::new(unit(0), unit(4))
        })
        .find(|&p| inside(p))
        .unwrap_or(Point::new(0.5, 0.5))
}

/// Whether the range mostly covers a face that holds it.
pub(crate) fn fills_a_face(
    faces: &[Face],
    center: Point,
    domain: Point,
    canvas: Option<CanvasSize>,
) -> bool {
    let scale = short_side_scales(canvas);
    faces.iter().any(|&[left, top, right, bottom]| {
        let (width, height) = (right - left, bottom - top);
        let ground = width >= GROUND_SHARE / scale.x && height >= GROUND_SHARE / scale.y;
        !ground
            && center.x - domain.x / 2.0 >= left - FACE_SLACK
            && center.y - domain.y / 2.0 >= top - FACE_SLACK
            && center.x + domain.x / 2.0 <= right + FACE_SLACK
            && center.y + domain.y / 2.0 <= bottom + FACE_SLACK
            && domain.x >= LEAST_FACE_SHARE * width
            && domain.y >= LEAST_FACE_SHARE * height
    })
}

/// The filled or textured, unturned squares of the Score, including each copy of
/// a repeated one. Squares that a Macro transform makes or moves are not
/// followed.
pub(crate) fn square_faces(request: &PerformanceRequest<'_>) -> Vec<Face> {
    let score = request.score;
    let canvas = request.canvas;
    let seed = request.performance_seed.unwrap_or_default();
    let face_size = |index: usize| {
        let mark = &score.instructions[index];
        let face = mark.primitive == Primitive::Square
            && (mark.filled || mark.surface.is_some())
            && mark.rotation.unwrap_or(0.0) == 0.0;
        face.then_some(mark.size).flatten()
    };
    // Rows and grids place their copies; a scatter or a fill holds no panel.
    let places_panels = |recipe: &ResolvedPlacementRecipe| {
        !matches!(
            recipe,
            ResolvedPlacementRecipe::Cells
                | ResolvedPlacementRecipe::ScatterUniformWithCentroidTranslation
        )
    };
    let mut faces = Vec::new();
    let mut add = |center: Point, size: Point| {
        faces.push([
            center.x - size.x / 2.0,
            center.y - size.y / 2.0,
            center.x + size.x / 2.0,
            center.y + size.y / 2.0,
        ]);
    };
    for (index, instruction) in score.instructions.iter().enumerate() {
        let Some(size) = face_size(index) else {
            continue;
        };
        let Some(arrangement) = instruction.arrangement.as_ref() else {
            continue;
        };
        let Some(resolved) = arrangement.resolved.as_ref() else {
            continue;
        };
        if !places_panels(&resolved.recipe) {
            continue;
        }
        // A member of a group has no place of its own; the group below places it.
        if matches!(
            resolved.anchor,
            inku_score::ResolvedPlacementAnchor::EnclosingGroup
        ) {
            continue;
        }
        for center in recipe_centers(
            &resolved.recipe,
            &resolved.anchor,
            resolved.domain,
            usize::try_from(arrangement.count).expect("u32 fits usize"),
            resolved.first_instance_ordinal,
            scoped_seed(seed, "arrangement", &resolved.owner, &[]),
            0,
            canvas,
            &|_, _| false,
        ) {
            add(center, size);
        }
    }
    for group in &score.placement_groups {
        let Some(resolved) = group.resolved.as_ref() else {
            continue;
        };
        if !places_panels(&resolved.recipe) || group.members.is_empty() {
            continue;
        }
        let centers = recipe_centers(
            &resolved.recipe,
            &resolved.anchor,
            resolved.domain,
            usize::try_from(resolved.logical_count).expect("admitted count fits usize"),
            0,
            scoped_seed(seed, "placement-group", &resolved.owner, &[]),
            0,
            canvas,
            &|_, _| false,
        );
        for (occurrence, &center) in centers.iter().enumerate() {
            let member = &group.members[occurrence % group.members.len()];
            for size in (member.start..member.end).filter_map(face_size) {
                add(center, size);
            }
        }
    }
    faces
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::typed_performance::resolve_with_digest;
    use crate::types::Score;

    const SEED: u64 = 2718;

    fn canvas() -> Option<CanvasSize> {
        Some(CanvasSize::new(1000.0, 1000.0))
    }

    /// Where `count` marks go over a square range of `side` about (x, y).
    fn centers(x: f64, y: f64, side: f64, count: usize, on_face: bool) -> Vec<Point> {
        recipe_centers(
            &ResolvedPlacementRecipe::ScatterUniformWithCentroidTranslation,
            &inku_score::ResolvedPlacementAnchor::Numeric {
                point: Point::new(x, y),
            },
            Point::new(side, side),
            count,
            0,
            SEED.into(),
            0,
            canvas(),
            &|_, _| on_face,
        )
    }

    /// The uniform scatter over the square range, as it was before I-883.
    fn uniform(x: f64, y: f64, side: f64, count: usize) -> Vec<Point> {
        let drawn: Vec<Point> = (0..count)
            .map(|index| {
                let p = crate::placement::scatter_position(index, SEED.into(), 0.0);
                Point::new(p.x * side, p.y * side)
            })
            .collect();
        let sum = drawn.iter().fold(Point::new(0.0, 0.0), |sum, p| {
            Point::new(sum.x + p.x, sum.y + p.y)
        });
        drawn
            .iter()
            .map(|p| {
                Point::new(
                    p.x + x - sum.x / count as f64,
                    p.y + y - sum.y / count as f64,
                )
            })
            .collect()
    }

    fn same(left: &[Point], right: &[Point]) -> bool {
        left.len() == right.len()
            && left
                .iter()
                .zip(right)
                .all(|(a, b)| (a.x - b.x).abs() < 1.0e-12 && (a.y - b.y).abs() < 1.0e-12)
    }

    /// The farthest mark from (x, y), in half sides: 1 on the inscribed circle,
    /// 1.41 in a corner.
    fn reach(points: &[Point], x: f64, y: f64, side: f64) -> f64 {
        points
            .iter()
            .map(|p| ((p.x - x).powi(2) + (p.y - y).powi(2)).sqrt() / (side / 2.0))
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_small_crowded_scatter_loses_its_corners_and_keeps_its_count() {
        let round = centers(0.5, 0.5, 0.3, 200, false);
        assert_eq!(round.len(), 200);
        // The centroid translation moves the circle by a few hundredths.
        assert!(reach(&round, 0.5, 0.5, 0.3) < 1.1);
        assert!(reach(&uniform(0.5, 0.5, 0.3, 200), 0.5, 0.5, 0.3) > 1.25);
    }

    #[test]
    fn no_draw_falls_back_to_one_shared_spot() {
        for ordinal in 0..20_000 {
            let corner = inside_ellipse(Point::new(0.0, 0.0), ordinal, SEED.into());
            assert_ne!(corner, Point::new(0.5, 0.5));
        }
    }

    #[test]
    fn a_range_at_a_paper_edge_or_over_a_face_or_with_29_marks_is_as_before() {
        for (x, count, on_face) in [(0.16, 200, false), (0.5, 200, true), (0.5, 29, false)] {
            assert!(same(
                &centers(x, 0.5, 0.3, count, on_face),
                &uniform(x, 0.5, 0.3, count)
            ));
        }
        assert!(!same(
            &centers(0.5, 0.5, 0.3, 30, false),
            &uniform(0.5, 0.5, 0.3, 30)
        ));
    }

    fn performed(score: Value) -> Vec<(usize, Point)> {
        let score: Score = serde_json::from_value(score).expect("a Score");
        let plan = resolve_with_digest(
            PerformanceRequest {
                score: &score,
                performance_seed: Some(SEED.into()),
                composition_seed: Some(SEED.into()),
                canvas: canvas(),
            },
            "test",
            false,
        )
        .expect("the Score performs");
        plan.performed_instructions()
            .map(|(mark, entry)| {
                (
                    entry.original_instruction_index,
                    crate::planning::instruction_anchor(mark),
                )
            })
            .collect()
    }

    fn placed(owner: usize, count: u32, recipe: &str, domain: f64, mut mark: Value) -> Value {
        let region = json!([0.5, 0.5, 0.5, 0.5]);
        mark["at"] = json!({"region": region});
        mark["arrangement"] = json!({
            "count": count, "layout": "horizontal", "jitter": 0.0,
            "resolved": {
                "owner": {"kind": "source_instruction", "instruction_index": owner},
                "count_origin": {"kind": if count == 1 { "omitted_default" } else { "explicit" }},
                "anchor": {"kind": "named", "region": region},
                "recipe": {"kind": recipe}, "domain": [domain, domain],
                "first_instance_ordinal": 0,
                "ordinal_scheme": "source_member_then_instance_v1"
            }
        });
        mark
    }

    fn resources() -> Value {
        let maximum: Value = [
            "logical_objects",
            "primitive_marks",
            "object_templates",
            "maximum_per_template_primitive_marks",
            "maximum_resolved_count",
            "template_nodes",
            "anchor_instances",
            "transform_instances",
            "placement_instances",
            "fill_instances",
        ]
        .iter()
        .map(|name| ((*name).to_owned(), json!(4096)))
        .collect::<serde_json::Map<_, _>>()
        .into();
        json!({
            "accounting_id": "inku.resource-accounting.v1",
            "hard_policy": {"identity": "test", "budget": {"maximum": maximum}},
            "operational_budget": {"maximum": maximum}
        })
    }

    #[test]
    fn a_scatter_inside_a_painted_square_stays_square() {
        let reach_over = |filled: bool| {
            let square = json!({"primitive": "square", "size": [0.32, 0.32], "filled": filled,
                "weight": "gouache", "color": "black"});
            let dot = json!({"primitive": "point", "radius": 0.002, "filled": true,
                "weight": "pen", "color": "white"});
            let points: Vec<Point> = performed(json!({
                "version": "0.24.0", "resource_policy": resources(),
                "instructions": [
                    placed(0, 1, "place", 1.0, square),
                    placed(1, 200, "scatter_uniform_with_centroid_translation", 0.3, dot),
                ]
            }))
            .into_iter()
            .filter_map(|(source, point)| (source == 1).then_some(point))
            .collect();
            assert_eq!(points.len(), 200);
            reach(&points, 0.5, 0.5, 0.3)
        };
        assert!(reach_over(true) > 1.25);
        // An empty square is a line around the marks, not a panel under them.
        assert!(reach_over(false) < 1.1);
    }

    #[test]
    fn a_scattered_pair_is_rounded_and_stays_concentric() {
        let member = |owner, mark| placed(owner, 1, "place", 1.0, mark);
        let ring = json!({"primitive": "circle", "radius": 0.02, "filled": false,
            "weight": "pen", "color": "gray"});
        let dot = json!({"primitive": "point", "radius": 0.002, "filled": true,
            "weight": "pen", "color": "white"});
        let region = json!([0.5, 0.5, 0.5, 0.5]);
        let marks = performed(json!({
            "version": "0.24.0", "resource_policy": resources(),
            "instructions": [member(0, ring), member(1, dot)],
            "placement_groups": [{
                "start": 0, "end": 2, "layout": "scatter", "at": {"region": region},
                "cycle_members": {"occurrence_count": 84},
                "members": [{"start": 0, "end": 2, "symbolic": {
                    "kind": "ordinary_group", "member_ordinal": 0, "instance_count": 1,
                    "first_instance_ordinal": 0, "count_origin": {"kind": "omitted_default"},
                    "owner": {"kind": "ordinary_group", "source_instruction_indices": [0, 1]}
                }}],
                "resolved": {
                    "owner": {"kind": "coordinated_group", "group_index": 0},
                    "anchor": {"kind": "named", "region": region},
                    "recipe": {"kind": "scatter_uniform_with_centroid_translation"},
                    "domain": [0.15, 0.15], "logical_count": 84,
                    "ordinal_scheme": "source_member_then_instance_v1"
                }
            }]
        }));
        let of = |source| -> Vec<Point> {
            marks
                .iter()
                .filter_map(|&(found, point)| (found == source).then_some(point))
                .collect()
        };
        let (rings, dots) = (of(0), of(1));
        assert_eq!(rings.len(), 84);
        assert!(same(&rings, &dots));
        assert!(reach(&rings, 0.5, 0.5, 0.15) < 1.15);
    }
}
