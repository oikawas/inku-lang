//! The three techniques (PLAN §7, §6.5 S2c): phase loops ([`phase_loops`]),
//! build ([`build`]) and sequenced scales ([`sequenced_scales`]).
//!
//! The weights of the three (PLAN §7.4, [`crate::form::technique_weights`])
//! choose the rules. The heaviest technique is the main one. A technique's
//! central rule (`tech.phase_loops`, `tech.ostinato_build`,
//! `tech.sequenced_scales`) is a candidate when the technique is the main one
//! or weighs a third or more; every other rule is a candidate when the
//! material has what strengthens it (the tables of §7.1–§7.3). When the main
//! weight is above `dominant_milli` (0.6), the main technique takes all its
//! candidates and each of the other two only its first; otherwise all three
//! take all their candidates.
//!
//! Every period a rule adds is L/k and every rule's layer keeps inside the
//! seam margins (the window of its part), so the loop still closes; a key
//! change returns to the tonic where only the ground sounds.
//!
//! Where a rule may choose, it takes the side that tires the ear less (the
//! author's S5 listening): no onsets closer than 0.25 s, the figures an
//! octave below the instruction's centre, strengths of 0.2 to 0.45 of the
//! instruction's intensity, at most three layers stacked.

pub mod build;
pub mod phase_loops;
pub(crate) mod rhythm;
pub mod sequenced_scales;

use crate::material::{MaterialInstruction, OnpuMaterial};

/// The techniques in the order of their weights.
pub const TECHNIQUES: [&str; 3] = ["phase_loops", "build", "sequenced_scales"];
/// The rules of each technique, in the order they are offered.
pub const RULES: [&[&str]; 3] = [
    &["tech.phase_loops", "tech.slow_envelopes", "tech.tape_delay"],
    &[
        "tech.ostinato_build",
        "tech.pedal_chords",
        "tech.shepard",
        "tech.braam",
        "tech.clock",
        "tech.drums",
    ],
    &[
        "tech.sequenced_scales",
        "tech.layered_vocal",
        "tech.step_modulation",
    ],
];
/// A technique that is not the main one offers its central rule from this
/// weight on (an even share).
pub const CENTRAL_SHARE: f64 = 1.0 / 3.0;
/// The ground's absorption from which it strengthens the phase loops (1/1000;
/// paper is 1000, washi 2200).
pub const ABSORBENT_GROUND_MILLI: u32 = 1500;
/// The vertical canvas (9:16, reduced to 4:7 in the material): a canvas this
/// tall or taller strengthens the key change (§7.3).
pub const TALL_CANVAS: [u32; 2] = [4, 7];
/// A drawn line rises when its right end is this much higher (1/1024 of the
/// canvas).
pub const RISING_LINE_Q: i32 = 32;

/// The rules a material's weights choose.
#[derive(Clone, Debug, PartialEq)]
pub struct TechniquePlan {
    /// Index into [`TECHNIQUES`] of the heaviest technique.
    pub main: usize,
    /// The main weight is above the dominant share.
    pub dominant: bool,
    /// The chosen rule ids, technique by technique in table order.
    pub rules: Vec<&'static str>,
}

impl TechniquePlan {
    #[must_use]
    pub fn has(&self, rule: &str) -> bool {
        self.rules.contains(&rule)
    }
}

/// Whether a drawn line rises to the right (its right end higher on the
/// canvas, y down).
#[must_use]
pub fn rises(instruction: &MaterialInstruction) -> bool {
    instruction.primitive == "line"
        && instruction.marks.iter().any(|mark| {
            mark.ends_q.is_some_and(|[x0, y0, x1, y1]| {
                let (left, right) = if x0 <= x1 { (y0, y1) } else { (y1, y0) };
                i32::from(left) - i32::from(right) >= RISING_LINE_Q
            })
        })
}

fn texture_is(instruction: &MaterialInstruction, textures: &[&str]) -> bool {
    instruction
        .surface
        .as_ref()
        .is_some_and(|surface| textures.contains(&surface.texture.as_str()))
}

/// Whether one instruction has what strengthens `rule` (PLAN §7.1–§7.3).
#[must_use]
pub fn strengthens(instruction: &MaterialInstruction, rule: &str) -> bool {
    let i = instruction;
    if i.geometry == "reserved" {
        return false;
    }
    match rule {
        "tech.phase_loops" => {
            matches!(i.weight.as_str(), "watercolor" | "silverpoint")
                || i.layout.as_deref() == Some("scatter")
                || i.primitive == "point"
        }
        "tech.slow_envelopes" => {
            i.weight == "watercolor" || texture_is(i, &["sweep", "wash", "solid"])
        }
        "tech.tape_delay" => i.process.as_deref() == Some("restated") || i.ink_spread,
        "tech.ostinato_build" => {
            texture_is(i, &["hatch", "crosshatch"])
                || i.layout.as_deref() == Some("grid")
                || i.style == "dashed"
        }
        "tech.pedal_chords" => {
            i.primitive == "square"
                || i.relation
                    .as_ref()
                    .is_some_and(|relation| relation.kind == "resting_on")
        }
        "tech.shepard" => rises(i) || i.rhythm_spacing.as_deref() == Some("accelerando"),
        "tech.braam" => {
            i.weight == "painting_knife" || i.thinness.as_deref() == Some("extra_thick")
        }
        "tech.clock" => {
            i.primitive == "point" && (i.layout.as_deref() == Some("grid") || i.style == "dotted")
        }
        "tech.drums" => {
            i.primitive == "circle"
                && (i.weight == "oil_paint"
                    || matches!(i.thinness.as_deref(), Some("thick" | "extra_thick")))
        }
        "tech.sequenced_scales" => {
            i.weight == "computer"
                || i.layout.as_deref() == Some("grid")
                || matches!(i.primitive.as_str(), "square" | "polygon")
        }
        "tech.step_modulation" => rises(i),
        // S6b: a cloud or a bleed sings too (a choir), not only a figure-
        // or group-like presence.
        "tech.layered_vocal" => i.primitive == "cloudform" || texture_is(i, &["bleed"]),
        _ => false,
    }
}

/// Whether the material has what strengthens `rule` (PLAN §7.1–§7.3).
#[must_use]
pub fn strengthened(material: &OnpuMaterial, rule: &str) -> bool {
    let presence = material
        .presence
        .as_ref()
        .map_or("none", |presence| presence.kind.as_str());
    let by_instruction = material
        .instructions
        .iter()
        .any(|instruction| strengthens(instruction, rule));
    match rule {
        "tech.phase_loops" => material.absorb_milli >= ABSORBENT_GROUND_MILLI || by_instruction,
        // A strong beat stays out of music to listen past (§7.1): the drums
        // need a presence.
        "tech.drums" => presence != "none" && by_instruction,
        "tech.layered_vocal" => matches!(presence, "figure_like" | "group_like") || by_instruction,
        "tech.step_modulation" => {
            let [width, height] = material.canvas_ratio;
            u64::from(width) * u64::from(TALL_CANVAS[1])
                <= u64::from(height) * u64::from(TALL_CANVAS[0])
                || by_instruction
        }
        _ => by_instruction,
    }
}

/// PLAN §7.4: the rules the weights choose.
#[must_use]
pub fn plan(material: &OnpuMaterial, weights: [f64; 3], dominant_milli: u32) -> TechniquePlan {
    let main = (0..3)
        .reduce(|best, index| {
            if weights[index] > weights[best] {
                index
            } else {
                best
            }
        })
        .unwrap_or(0);
    let dominant = weights[main] > f64::from(dominant_milli) / 1000.0;
    let mut rules = Vec::new();
    for (technique, offered) in RULES.iter().enumerate() {
        let central = technique == main || weights[technique] >= CENTRAL_SHARE;
        let candidates = offered
            .iter()
            .enumerate()
            .filter(|(index, rule)| (*index == 0 && central) || strengthened(material, rule));
        let take = if dominant && technique != main {
            1
        } else {
            usize::MAX
        };
        rules.extend(candidates.take(take).map(|(_, rule)| *rule));
    }
    TechniquePlan {
        main,
        dominant,
        rules,
    }
}
