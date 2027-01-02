//! How the hand sways the members of placed groups: their sizes and tilts.
//!
//! A statement's members sway one by one, except on a straight
//! line, where these rules keep a drawn thing whole (render engine 120):
//!
//! - A bar (a box at least four times as long as it is wide) does not sway: keys,
//!   rungs and pillars keep their length and stand straight.
//! - Shallow arcs stay still together, but do not steady a round body.
//!   Panes filling an earlier frame hold their whole row still.
//! - Statements whose members share their places along the line draw the parts
//!   of one thing at each place. The parts that hold each other's center sway
//!   together, by one size and one tilt, about the center of the whole. The
//!   same shape laid under a row in another color is such a part.
//! - Split stacks of like shapes into separate things, keeping their linings
//!   and decorations. Join unlike shapes touching across the row, such as a
//!   roof and wall, unless this would join repeated tiers or mirrored copies.
//! - Where the same shape stands again at one place, apart from the first, it
//!   sways apart, so that two rows do not repeat each other, even where the rows
//!   touch. It takes the sizes and tilts of the first in another order, so no
//!   row is larger or smaller than another. Different shapes that touch sway by
//!   one, and so
//!   do copies laid over each other's center and a group with a mirror.

use std::collections::BTreeMap;
use std::ops::Range;

use inku_score::ResolvedPlacementRecipe;
use inku_score::math::DetFloat;

use crate::determinism::hash01;
use crate::geometry::{point_from_short_side_units, point_to_short_side_units};
use crate::planning::{
    Bounds, instruction_anchor_on_canvas, performed_instruction_bounds_on_canvas, rotate_point,
    scale_instruction_on_canvas,
};
use crate::stroke::grammar;
use crate::types::{CanvasSize, Instruction, Point, Primitive, Seed};

/// A box this many times as long as it is wide is a bar.
const BAR_RATIO: f64 = 4.0;
/// Two members stand at one place of the line when their centers are apart by
/// no more than this share of the wider one's extent along the line.
const SAME_PLACE_SHARE: f64 = 0.25;
/// The same shape laid under a row in another color stands off it by at most
/// this share of the canvas on each axis (the widest `kasane` offset is 0.016).
const UNDERLAY_OFFSET: f64 = 0.0165;
/// Two things of one kind of shape are the same shape while neither is more
/// than this many times as long as the other.
const SAME_SHAPE_RATIO: f64 = 2.0;
/// Closer than this, in canvas shares, the same shape lies on itself.
const SAME_POINT: f64 = 0.001;
/// How far outside a box, in short sides, a center still counts as held by it.
const HOLD_MARGIN: f64 = 0.01;
/// How far apart two edges that touch may stand.
const TOUCH_GAP: f64 = 0.002;
/// The share of the wider part that two touching parts have in common.
const TOUCH_SHARE: f64 = 0.5;
/// Shapes of one kind are alike while neither side differs by more than this share.
const ALIKE_SHARE: f64 = 0.1;
/// Written numbers that are equal may differ by this much once computed.
const ROUNDING: f64 = 1.0e-9;

/// The members one statement performed, before the hand sways them.
pub(crate) struct Layer<'a> {
    pub stated: &'a Instruction,
    /// The expansion the statement was performed in: only layers of one
    /// expansion can draw one thing.
    pub context: usize,
    /// Its members in the performed Score.
    pub members: Range<usize>,
    pub seed: Seed,
    /// A mirror turns each of these members about its own center afterwards.
    pub mirrored: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum LineAxis {
    Horizontal,
    Vertical,
    /// A unit vector in short-side units.
    Slant(f64, f64),
}

impl LineAxis {
    /// The line a statement places its members on, if it is one.
    fn of(stated: &Instruction) -> Option<Self> {
        match stated.arrangement.as_ref()?.resolved.as_ref()?.recipe {
            ResolvedPlacementRecipe::HorizontalLine { .. } => Some(Self::Horizontal),
            ResolvedPlacementRecipe::VerticalLine { .. } => Some(Self::Vertical),
            ResolvedPlacementRecipe::DiagonalLine { step } => {
                // The step is already in short-side units (`segment_span`).
                let length = step.x.dhypot(step.y);
                if length <= 0.0 {
                    None
                } else if step.y.abs() <= 1e-9 * length {
                    Some(Self::Horizontal)
                } else if step.x.abs() <= 1e-9 * length {
                    Some(Self::Vertical)
                } else {
                    let sign = if step.x < 0.0 { -1.0 } else { 1.0 };
                    Some(Self::Slant(sign * step.x / length, sign * step.y / length))
                }
            }
            _ => None,
        }
    }

    fn same(self, other: Self) -> bool {
        match (self, other) {
            (Self::Slant(a, b), Self::Slant(c, d)) => (a * d - b * c).abs() <= 0.02,
            _ => self == other,
        }
    }

    fn along(self, point: Point) -> f64 {
        match self {
            Self::Horizontal => point.x,
            Self::Vertical => point.y,
            Self::Slant(x, y) => point.x * x + point.y * y,
        }
    }
}

/// One member as placed, in short-side units.
#[derive(Clone, Copy)]
struct Placed {
    center: Point,
    bounds: Bounds,
}

impl Placed {
    fn of(instruction: &Instruction, canvas: Option<CanvasSize>) -> Self {
        let center =
            point_to_short_side_units(instruction_anchor_on_canvas(instruction, canvas), canvas);
        let bounds = performed_instruction_bounds_on_canvas(instruction, None, 0, canvas)
            .unwrap_or(Bounds {
                min: center,
                max: center,
            });
        Self { center, bounds }
    }

    fn extent(&self, axis: LineAxis) -> f64 {
        let (w, h) = (
            self.bounds.max.x - self.bounds.min.x,
            self.bounds.max.y - self.bounds.min.y,
        );
        match axis {
            LineAxis::Slant(x, y) => w * x.abs() + h * y.abs(),
            _ => axis.along(self.bounds.max) - axis.along(self.bounds.min),
        }
    }

    /// Whether the two touch or overlap across the line and lie side by side
    /// over at least half of the wider one along it.
    fn shares_edge(&self, other: &Self, axis: LineAxis) -> bool {
        let (a, b) = (&self.bounds, &other.bounds);
        let x = a.max.x.min(b.max.x) - a.min.x.max(b.min.x);
        let y = a.max.y.min(b.max.y) - a.min.y.max(b.min.y);
        let (along, across) = match axis {
            LineAxis::Horizontal => (x, y),
            LineAxis::Vertical => (y, x),
            LineAxis::Slant(..) => (x.max(y), x.min(y)),
        };
        let wider = self.extent(axis).max(other.extent(axis));
        across >= -TOUCH_GAP - ROUNDING && along >= TOUCH_SHARE * wider - ROUNDING
    }

    fn sides(&self) -> (f64, f64) {
        (
            self.bounds.max.x - self.bounds.min.x,
            self.bounds.max.y - self.bounds.min.y,
        )
    }

    fn length(&self) -> f64 {
        let (width, height) = self.sides();
        width.max(height)
    }

    fn area(&self) -> f64 {
        (self.bounds.max.x - self.bounds.min.x) * (self.bounds.max.y - self.bounds.min.y)
    }

    fn holds(&self, other: &Self) -> bool {
        let (min, max, at) = (self.bounds.min, self.bounds.max, other.center);
        at.x >= min.x - HOLD_MARGIN
            && at.x <= max.x + HOLD_MARGIN
            && at.y >= min.y - HOLD_MARGIN
            && at.y <= max.y + HOLD_MARGIN
    }
}

/// Whether a member is a bar. Lines and circles have no box.
fn is_bar(instruction: &Instruction) -> bool {
    !is_unboxed(instruction.primitive)
        && instruction.size.is_some_and(|size| {
            let (width, height) = (size.x.abs(), size.y.abs());
            width.max(height) >= BAR_RATIO * width.min(height)
        })
}

fn flat_arc(mark: &Instruction) -> bool {
    // chord / sagitta = 2 / tan(sweep / 4). Do not fold a major arc.
    const LIMIT_DEGREES: f64 = 87.205_637_945_407_25; // 4 atan(2/5), leaving the default 4:1 arc free to sway
    mark.primitive == Primitive::Arc
        && mark.arc_form != Some(crate::types::ArcForm::Crescent)
        && mark
            .angle_start
            .zip(mark.angle_end)
            .is_some_and(|(start, end)| {
                (end - start).abs() <= 180.0
                    && crate::arc::minor_arc_delta(start, end).abs() <= LIMIT_DEGREES + 1e-9
            })
}

fn upright_square(mark: &Instruction) -> bool {
    mark.primitive == Primitive::Square && mark.rotation.unwrap_or_default() == 0.0
}

/// Measure the actual placed row before any part sways. All coordinates and
/// the allowance are in short-side units, including on oblong paper.
fn fills_frame(
    index: usize,
    layers: &[Layer<'_>],
    instructions: &[Instruction],
    canvas: Option<CanvasSize>,
) -> bool {
    let row = &layers[index];
    if row.members.len() < 2
        || !upright_square(row.stated)
        || !matches!(
            LineAxis::of(row.stated),
            Some(LineAxis::Horizontal | LineAxis::Vertical)
        )
    {
        return false;
    }
    let bounds = |i: usize| Placed::of(&instructions[i], canvas).bounds;
    let mut span = bounds(row.members.start);
    for i in row.members.clone().skip(1) {
        let b = bounds(i);
        span.min.x = span.min.x.min(b.min.x);
        span.min.y = span.min.y.min(b.min.y);
        span.max.x = span.max.x.max(b.max.x);
        span.max.y = span.max.y.max(b.max.y);
    }
    layers[..index].iter().rev().any(|frame| {
        if frame.context != row.context || frame.members.len() != 1 || !upright_square(frame.stated)
        {
            return false;
        }
        let b = bounds(frame.members.start);
        let w = b.max.x - b.min.x;
        let h = b.max.y - b.min.y;
        let margin = w.min(h) * 0.02 + 1e-12;
        w > 0.0
            && h > 0.0
            && span.min.x >= b.min.x - margin
            && span.max.x <= b.max.x + margin
            && span.min.y >= b.min.y - margin
            && span.max.y <= b.max.y + margin
            && span.max.x - span.min.x + 1e-12 >= w * 0.5
            && span.max.y - span.min.y + 1e-12 >= h * 0.5
    })
}

const fn is_unboxed(primitive: Primitive) -> bool {
    matches!(
        primitive,
        Primitive::Line | Primitive::FreeLine | Primitive::Circle
    )
}

/// Statements that draw the parts of the same things, the longest first.
struct Things {
    axis: LineAxis,
    /// Each layer, and the place on the line of each of its members.
    layers: Vec<(usize, Vec<usize>)>,
}

/// Sway the members of every placed statement. Runs once all of them are
/// placed and before relations and transforms move them. Returns how far the
/// hand moved a member's center, in short-side units, where it did.
pub(crate) fn sway(
    instructions: &mut [Instruction],
    layers: &[Layer<'_>],
    canvas: Option<CanvasSize>,
) -> BTreeMap<usize, Point> {
    let mut moved = BTreeMap::new();
    let framed: Vec<_> = (0..layers.len())
        .map(|i| fills_frame(i, layers, instructions, canvas))
        .collect();
    let mut alone = vec![true; layers.len()];
    for things in gather_things(instructions, layers, canvas) {
        if things.layers.len() > 1 {
            let held = things.layers.iter().any(|(i, _)| framed[*i]);
            for (layer, _) in &things.layers {
                alone[*layer] = false;
            }
            if !held {
                sway_things(instructions, layers, &things, canvas, &mut moved);
            }
        }
    }
    for ((layer, alone), held) in layers.iter().zip(alone).zip(framed) {
        let members = &mut instructions[layer.members.clone()];
        let still = LineAxis::of(layer.stated).is_some()
            && (members.iter().any(is_bar) || members.iter().all(flat_arc));
        if alone && !held && !still {
            let arrangement = layer
                .stated
                .arrangement
                .as_ref()
                .expect("a layer places members");
            crate::group::sway_members(members, arrangement, layer.seed, canvas);
        }
    }
    moved
}

fn gather_things(
    instructions: &[Instruction],
    layers: &[Layer<'_>],
    canvas: Option<CanvasSize>,
) -> Vec<Things> {
    let mut order: Vec<(usize, LineAxis)> = layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer.members.len() > 1)
        .filter_map(|(index, layer)| Some((index, LineAxis::of(layer.stated)?)))
        .collect();
    if order.len() < 2 {
        return Vec::new();
    }
    // Stable, so that equal counts keep the order of the Score.
    order.sort_by_key(|&(index, _)| std::cmp::Reverse(layers[index].members.len()));
    let placed: BTreeMap<usize, Vec<Placed>> = order
        .iter()
        .map(|&(index, _)| {
            let members = &instructions[layers[index].members.clone()];
            let placed = members.iter().map(|member| Placed::of(member, canvas));
            (index, placed.collect())
        })
        .collect();
    let mut found: Vec<Things> = Vec::new();
    for (index, axis) in order {
        let layer = &layers[index];
        let mine = &placed[&index];
        let joined = found.iter_mut().find_map(|things| {
            let first = things.layers[0].0;
            if !things.axis.same(axis) || layers[first].context != layer.context {
                return None;
            }
            // The same shape laid exactly on itself shows its other color only
            // through the sway, as the bands of a rainbow do. An underlay shows
            // it through its offset, however small the marks are.
            let mut underlay = None;
            for (other, places) in &things.layers {
                if !same_shape(layers[*other].stated, layer.stated) {
                    continue;
                }
                match stand_off(&placed[other], mine, axis, canvas) {
                    StandOff::None => return None,
                    StandOff::Underlay => underlay = Some(places.clone()),
                    StandOff::Apart => {}
                }
            }
            let places = underlay.or_else(|| places_among(mine, &placed[&first], axis))?;
            Some((places, things))
        });
        match joined {
            Some((places, things)) => things.layers.push((index, places)),
            None => found.push(Things {
                axis,
                layers: vec![(index, (0..mine.len()).collect())],
            }),
        }
    }
    found
}

/// The place of each of `mine` among `places`, one to one; `None` when one of
/// them stands at none of the places left.
fn places_among(mine: &[Placed], places: &[Placed], axis: LineAxis) -> Option<Vec<usize>> {
    let mut taken = vec![false; places.len()];
    // The usual step between places; one place alone has none.
    let spacing = {
        let mut at: Vec<f64> = places.iter().map(|p| axis.along(p.center)).collect();
        at.sort_by(f64::total_cmp);
        let mut steps: Vec<f64> = at
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .filter(|step| *step > 1.0e-6)
            .collect();
        steps.sort_by(f64::total_cmp);
        steps.get(steps.len() / 2).copied().unwrap_or(f64::INFINITY)
    };
    mine.iter()
        .map(|member| {
            let at = axis.along(member.center);
            let apart = |place: &Placed| (axis.along(place.center) - at).abs();
            let (index, place) = places
                .iter()
                .enumerate()
                .filter(|(index, _)| !taken[*index])
                .min_by(|left, right| apart(left.1).total_cmp(&apart(right.1)))?;
            let width = member.extent(axis).max(place.extent(axis));
            taken[index] = true;
            // A narrow part laid along a long one (a bamboo joint and its shadow)
            // may stand a quarter of its length off, within a third of the step.
            let along_length = (member.length().max(place.length()) / 4.0).min(spacing / 3.0);
            let allowed = (SAME_PLACE_SHARE * width).max(along_length);
            (apart(place) <= allowed.max(1.0e-6)).then_some(index)
        })
        .collect()
}

/// How two rows of the same shape stand to each other.
enum StandOff {
    /// One lies exactly on the other.
    None,
    /// One lies under the other, a little off it.
    Underlay,
    /// They are two rows, or take turns along one.
    Apart,
}

fn stand_off(
    left: &[Placed],
    right: &[Placed],
    axis: LineAxis,
    canvas: Option<CanvasSize>,
) -> StandOff {
    if left.len() != right.len() {
        return StandOff::Apart;
    }
    // A reversed row counts the same places from the other end.
    let ordered = |row: &[Placed]| {
        let mut row = row.to_vec();
        row.sort_by(|a, b| axis.along(a.center).total_cmp(&axis.along(b.center)));
        row
    };
    let (left, right) = (&ordered(left)[..], &ordered(right)[..]);
    let within = |limit: f64| {
        left.iter()
            .zip(right)
            .all(|(left, right)| near(left, right, limit, canvas))
    };
    // Rows that take turns are a half or a third of the spacing apart.
    let take_turns = left.windows(2).zip(right).any(|(pair, right)| {
        let at = axis.along(pair[0].center);
        let spacing = axis.along(pair[1].center) - at;
        (axis.along(right.center) - at).abs() >= spacing.abs() / 4.0
    });
    if within(SAME_POINT) {
        StandOff::None
    } else if !take_turns && within(UNDERLAY_OFFSET) {
        StandOff::Underlay
    } else {
        StandOff::Apart
    }
}

/// Whether two centers are apart by at most `limit` canvas shares on each axis.
fn near(left: &Placed, right: &Placed, limit: f64, canvas: Option<CanvasSize>) -> bool {
    let apart = point_from_short_side_units(
        Point::new(
            right.center.x - left.center.x,
            right.center.y - left.center.y,
        ),
        canvas,
    );
    apart.x.abs() <= limit && apart.y.abs() <= limit
}

/// Whether two statements differ in color and placement only.
fn same_shape(left: &Instruction, right: &Instruction) -> bool {
    let plain = |instruction: &Instruction| Instruction {
        arrangement: None,
        color: crate::types::Color::Black,
        color_hint: None,
        at: None,
        center: None,
        position: None,
        path: None,
        stroke_width: None,
        from_: None,
        to: None,
        ..instruction.clone()
    };
    let reach = |instruction: &Instruction| {
        let (from, to) = instruction.from_.zip(instruction.to)?;
        Some(Point::new(to.x - from.x, to.y - from.y))
    };
    let same_reach = match (reach(left), reach(right)) {
        (Some(left), Some(right)) => {
            (left.x - right.x).abs() <= SAME_POINT && (left.y - right.y).abs() <= SAME_POINT
        }
        (left, right) => left.is_none() && right.is_none(),
    };
    same_reach && plain(left) == plain(right)
}

fn sway_things(
    instructions: &mut [Instruction],
    layers: &[Layer<'_>],
    things: &Things,
    canvas: Option<CanvasSize>,
    moved: &mut BTreeMap<usize, Point>,
) {
    let hand_of = |layer: usize| grammar(layers[layer].stated.weight);
    // A bar, or a tool that places without a hand, holds the whole thing still.
    let still = things.layers.iter().any(|&(layer, _)| {
        hand_of(layer).group_hand <= 0.0
            || instructions[layers[layer].members.clone()]
                .iter()
                .any(is_bar)
    });
    if still
        || things.layers.iter().all(|(i, _)| {
            instructions[layers[*i].members.clone()]
                .iter()
                .all(flat_arc)
        })
    {
        return;
    }
    // The largest part leads: it says whether the thing tilts.
    let area = |layer: usize| {
        let members = &instructions[layers[layer].members.clone()];
        let total: f64 = members
            .iter()
            .map(|member| Placed::of(member, canvas).area())
            .sum();
        total / members.len() as f64
    };
    let lead = things
        .layers
        .iter()
        .map(|&(layer, _)| (layer, area(layer)))
        .max_by(|left, right| left.1.total_cmp(&right.1))
        .expect("things have layers")
        .0;
    let hand = hand_of(lead);
    let tilts = !is_unboxed(layers[lead].stated.primitive)
        && layers[lead].stated.rotation.is_none()
        && hand.group_rotation > 0.0;
    let seed = things
        .layers
        .iter()
        .map(|&(layer, _)| layer)
        .min()
        .map(|layer| layers[layer].seed)
        .expect("things have layers");
    let mut parts_at = vec![Vec::new(); layers[things.layers[0].0].members.len()];
    for (layer, places) in &things.layers {
        for (member, &place) in layers[*layer].members.clone().zip(places) {
            parts_at[place].push(member);
        }
    }
    let mirrored = things
        .layers
        .iter()
        .any(|&(layer, _)| layers[layer].mirrored);
    let mut orders = vec![(0..parts_at.len()).collect::<Vec<_>>()];
    for (place, parts) in parts_at.iter().enumerate() {
        let mut found = bodies(instructions, parts, layers, things.axis, canvas);
        // The order decides which thing keeps the place's first hand.
        found.sort_by_key(|thing| thing.iter().map(|(member, _)| *member).min());
        let families = if mirrored {
            vec![found]
        } else {
            families(instructions, found, canvas)
        };
        for (family, members) in families.iter().enumerate() {
            while orders.len() <= family {
                let next = reorder(&orders[orders.len() - 1], seed, orders.len());
                orders.push(next);
            }
            // The first hand's size and tilt of another place.
            let drawn =
                |label: &str| (hash01(orders[family][place] as i64, seed, label) - 0.5) * 2.0;
            let scale = 1.0 + drawn("member-size") * hand.group_hand;
            let tilt = if tilts {
                drawn("member-rot") * hand.group_rotation
            } else {
                0.0
            };
            for thing in members {
                let scale = if stated_lengths(instructions, thing, layers, things) {
                    1.0
                } else {
                    scale
                };
                sway_whole(instructions, thing, scale, tilt, canvas, moved);
            }
        }
    }
}

/// Whether the thing has lines and every one of them has a stated length. The
/// thing then keeps its size, so that it stays whole.
fn stated_lengths(
    instructions: &[Instruction],
    thing: &[(usize, Placed)],
    layers: &[Layer<'_>],
    things: &Things,
) -> bool {
    let mut lines = thing
        .iter()
        .map(|&(member, _)| member)
        .filter(|&member| {
            matches!(
                instructions[member].primitive,
                Primitive::Line | Primitive::FreeLine
            )
        })
        .peekable();
    lines.peek().is_some()
        && lines.all(|member| {
            things.layers.iter().any(|&(layer, _)| {
                let layer = &layers[layer];
                layer.members.contains(&member)
                    && layer.stated.arrangement.as_ref().is_some_and(|stated| {
                        crate::group::keeps_length(stated, instructions[member].primitive)
                    })
            })
        })
}

/// A shuffle of the places for one family, which leaves no place with the
/// draw that `before` gave it: rows next to each other never agree there.
fn reorder(before: &[usize], seed: Seed, family: usize) -> Vec<usize> {
    let label = format!("member-order#{family}");
    let mut order: Vec<usize> = (0..before.len()).collect();
    order.sort_by(|&a, &b| {
        hash01(a as i64, seed, &label).total_cmp(&hash01(b as i64, seed, &label))
    });
    let same: Vec<usize> = (0..order.len())
        .filter(|&place| order[place] == before[place])
        .collect();
    match same[..] {
        [] => {}
        // Trading with any other place parts them both.
        [place] if order.len() > 1 => order.swap(place, (place + 1) % before.len()),
        // Passed round among themselves, none keeps its own.
        _ => {
            for pair in same.windows(2) {
                order.swap(pair[0], pair[1]);
            }
        }
    }
    order
}

/// The things of one place, split into those that sway by one hand. A thing
/// goes with a shape like its own only where one holds the other's center, else
/// with another shape it touches, else with the first that has no shape like
/// its own.
fn families(
    instructions: &[Instruction],
    things: Vec<Vec<(usize, Placed)>>,
    canvas: Option<CanvasSize>,
) -> Vec<Vec<Vec<(usize, Placed)>>> {
    // The largest part says what shape a thing is.
    let shape = |thing: &[(usize, Placed)]| {
        let (member, placed) = thing
            .iter()
            .max_by(|a, b| {
                let size = |p: &Placed| (p.area(), p.length());
                size(&a.1)
                    .0
                    .total_cmp(&size(&b.1).0)
                    .then(size(&a.1).1.total_cmp(&size(&b.1).1))
            })
            .expect("a thing has parts");
        (instructions[*member].primitive, placed.length())
    };
    let alike = |a: &[(usize, Placed)], b: &[(usize, Placed)]| {
        let (a, b) = (shape(a), shape(b));
        a.0 == b.0 && a.1.max(b.1) <= SAME_SHAPE_RATIO * a.1.min(b.1) + ROUNDING
    };
    let touching = |a: &[(usize, Placed)], b: &[(usize, Placed)]| {
        let (Some(a), Some(b)) = (common_box(a), common_box(b)) else {
            return false;
        };
        let gap = point_from_short_side_units(
            Point::new(
                (a.min.x - b.max.x).max(b.min.x - a.max.x).max(0.0),
                (a.min.y - b.max.y).max(b.min.y - a.max.y).max(0.0),
            ),
            canvas,
        );
        gap.x <= UNDERLAY_OFFSET && gap.y <= UNDERLAY_OFFSET
    };
    // Copies side by side or barely overlapping are rows; one laid this deep on
    // the other, an underlay or a slice of a pile, is the same drawn thing.
    let deep = |a: &[(usize, Placed)], b: &[(usize, Placed)]| {
        let (Some(a), Some(b)) = (common_box(a), common_box(b)) else {
            return false;
        };
        let inside = |at: Point, area: Bounds| {
            at.x >= area.min.x - ROUNDING
                && at.x <= area.max.x + ROUNDING
                && at.y >= area.min.y - ROUNDING
                && at.y <= area.max.y + ROUNDING
        };
        inside(a.center(), b) || inside(b.center(), a)
    };
    let mut families: Vec<Vec<Vec<(usize, Placed)>>> = Vec::new();
    for thing in things {
        let open =
            |family: &Vec<Vec<(usize, Placed)>>| !family.iter().any(|other| alike(&thing, other));
        let home = families
            .iter()
            .position(|family| {
                family
                    .iter()
                    .any(|other| alike(&thing, other) && deep(&thing, other))
            })
            // Touching another shape must not lead into a family that already
            // has this one: two rows of roofs and walls stay two.
            .or_else(|| {
                families.iter().position(|family| {
                    open(family) && family.iter().any(|other| touching(&thing, other))
                })
            })
            .or_else(|| families.iter().position(open));
        match home {
            Some(family) => families[family].push(thing),
            None => families.push(vec![thing]),
        }
    }
    families
}

fn common_box(parts: &[(usize, Placed)]) -> Option<Bounds> {
    parts
        .iter()
        .map(|(_, placed)| placed.bounds)
        .reduce(|left, right| Bounds {
            min: Point::new(left.min.x.min(right.min.x), left.min.y.min(right.min.y)),
            max: Point::new(left.max.x.max(right.max.x), left.max.y.max(right.max.y)),
        })
}

/// The parts of one place, split into those that hold each other's center.
fn held_together(
    instructions: &[Instruction],
    parts: &[usize],
    canvas: Option<CanvasSize>,
) -> Vec<Vec<(usize, Placed)>> {
    let placed = parts
        .iter()
        .map(|&part| (part, Placed::of(&instructions[part], canvas)))
        .collect();
    linked(placed, |(_, a): &(usize, Placed), (_, b)| {
        a.holds(b) || b.holds(a) || near(a, b, UNDERLAY_OFFSET, canvas)
    })
}

/// The parts of one place as the bodies that sway: a pile of one shape comes
/// apart, and two shapes that stand on each other stay together.
fn bodies(
    instructions: &[Instruction],
    parts: &[usize],
    layers: &[Layer<'_>],
    axis: LineAxis,
    canvas: Option<CanvasSize>,
) -> Vec<Vec<(usize, Placed)>> {
    let stated = |member: usize| {
        layers
            .iter()
            .find(|layer| layer.members.contains(&member))
            .expect("a layer placed every member")
    };
    let held = held_together(instructions, parts, canvas)
        .into_iter()
        .flat_map(|thing| split_pile(thing, &stated, canvas))
        .collect();
    join_standing(held, &stated, axis)
}

/// Alike shapes that hold each other only from neighbor to neighbor are a pile
/// of things. Each takes the parts nearest to it.
fn split_pile<'a>(
    mut thing: Vec<(usize, Placed)>,
    stated: &impl Fn(usize) -> &'a Layer<'a>,
    canvas: Option<CanvasSize>,
) -> Vec<Vec<(usize, Placed)>> {
    // The order the parts were written in must not decide a tie.
    thing.sort_by_key(|(_, placed)| {
        let step = |value: f64| (value / ROUNDING).round() as i64;
        (step(placed.center.y), step(placed.center.x))
    });
    let alike = |a: &(usize, Placed), b: &(usize, Placed)| {
        let (left, right) = (stated(a.0).stated, stated(b.0).stated);
        let close = |a: f64, b: f64| (a - b).abs() <= ALIKE_SHARE * a.max(b) + ROUNDING;
        let (a, b) = (a.1.sides(), b.1.sides());
        if is_stroke(left.primitive) {
            same_shape(left, right)
        } else {
            left.primitive == right.primitive && close(a.0, b.0) && close(a.1, b.1)
        }
    };
    let mut pile: Vec<Vec<(usize, Placed)>> = Vec::new();
    let mut largest = 0.0;
    for shapes in linked(thing.clone(), alike) {
        // An underlay is not another copy.
        let copies = linked(shapes.clone(), |a, b| {
            near(&a.1, &b.1, UNDERLAY_OFFSET, canvas)
        });
        let nested = shapes
            .iter()
            .all(|a| shapes.iter().all(|b| a.1.holds(&b.1)));
        // Windows in a wall, or eyes and buttons on longer parts: marks on a body.
        let others = || {
            thing
                .iter()
                .filter(|part| shapes.iter().all(|shape| shape.0 != part.0))
                .map(|(_, part)| part)
        };
        let on_a_body = others().any(|body| shapes.iter().all(|(_, mark)| body.holds(mark)))
            || shapes.iter().all(|(_, mark)| {
                others().any(|body| body.length() > mark.length() + ROUNDING && body.holds(mark))
            });
        let area = shapes
            .iter()
            .map(|(_, placed)| placed.area())
            .fold(0.0, f64::max);
        if copies.len() > 1 && !nested && !on_a_body && area > largest + ROUNDING {
            pile = copies;
            largest = area;
        }
    }
    if pile.is_empty() {
        return vec![thing];
    }
    let mut split = vec![Vec::new(); pile.len()];
    for (member, placed) in thing {
        let apart = |copy: &[(usize, Placed)]| {
            copy.iter()
                .map(|(_, copy)| {
                    (copy.center.x - placed.center.x).dhypot(copy.center.y - placed.center.y)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let nearest = (1..pile.len()).fold(0, |best, index| {
            if apart(&pile[index]) < apart(&pile[best]) - ROUNDING {
                index
            } else {
                best
            }
        });
        split[nearest].push((member, placed));
    }
    split
}

/// Split `items` into those `link` ties to each other, directly or through others.
fn linked<T>(items: Vec<T>, link: impl Fn(&T, &T) -> bool) -> Vec<Vec<T>> {
    let mut groups: Vec<Vec<T>> = Vec::new();
    for item in items {
        let (tied, apart): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|group: &Vec<T>| group.iter().any(|other| link(other, &item)));
        groups = apart;
        groups.push(
            tied.into_iter()
                .flatten()
                .chain(std::iter::once(item))
                .collect(),
        );
    }
    groups
}

/// Bodies of different shapes that share an edge, a roof and its wall, are one.
/// Where the largest parts of two are of one kind they are a pile or a grid,
/// and all stay apart.
fn join_standing<'a>(
    things: Vec<Vec<(usize, Placed)>>,
    stated: &impl Fn(usize) -> &'a Layer<'a>,
    axis: LineAxis,
) -> Vec<Vec<(usize, Placed)>> {
    let stands_on = |a: &(usize, Placed), b: &(usize, Placed)| {
        let (left, right) = (stated(a.0), stated(b.0));
        left.members.len() == right.members.len()
            && left.stated.primitive != right.stated.primitive
            && ![left, right]
                .iter()
                .any(|layer| layer.mirrored || is_stroke(layer.stated.primitive))
            && a.1.shares_edge(&b.1, axis)
    };
    let kind = |thing: &[(usize, Placed)]| {
        let (member, _) = thing
            .iter()
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .expect("a thing has parts");
        stated(*member).stated.primitive
    };
    linked(things, |a, b| {
        a.iter().any(|a| b.iter().any(|b| stands_on(a, b)))
    })
    .into_iter()
    .flat_map(|group| {
        let repeats = group.iter().enumerate().any(|(index, thing)| {
            group[..index]
                .iter()
                .any(|other| kind(other) == kind(thing))
        });
        if repeats {
            group
        } else {
            vec![group.into_iter().flatten().collect()]
        }
    })
    .collect()
}

const fn is_stroke(primitive: Primitive) -> bool {
    matches!(
        primitive,
        Primitive::Line | Primitive::FreeLine | Primitive::Arc | Primitive::Point
    )
}

/// Scale and turn the parts as one body about the center of their common box.
fn sway_whole(
    instructions: &mut [Instruction],
    parts: &[(usize, Placed)],
    scale: f64,
    tilt: f64,
    canvas: Option<CanvasSize>,
    moved: &mut BTreeMap<usize, Point>,
) {
    let Some(whole) = common_box(parts) else {
        return;
    };
    let pivot = whole.center();
    for (index, placed) in parts {
        let from = placed.center;
        let turned = rotate_point(from, pivot, tilt);
        let to = Point::new(
            pivot.x + scale * (turned.x - pivot.x),
            pivot.y + scale * (turned.y - pivot.y),
        );
        let step = Point::new(to.x - from.x, to.y - from.y);
        moved.insert(*index, step);
        let line = matches!(
            instructions[*index].primitive,
            Primitive::Line | Primitive::FreeLine
        );
        // A line has no rotation of its own: its ends turn.
        let place = |point: Point| {
            let point = point_to_short_side_units(point, canvas);
            let turned = if line {
                rotate_point(point, from, tilt)
            } else {
                point
            };
            point_from_short_side_units(Point::new(turned.x + step.x, turned.y + step.y), canvas)
        };
        let mut part = scale_instruction_on_canvas(&instructions[*index], scale, canvas);
        part.from_ = part.from_.map(place);
        part.to = part.to.map(place);
        part.center = part.center.map(place);
        part.position = part.position.map(place);
        if tilt != 0.0 && !is_unboxed(part.primitive) {
            part.rotation = Some(part.rotation.unwrap_or(0.0) + tilt);
        }
        instructions[*index] = part;
    }
}
