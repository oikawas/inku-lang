//! The processes and carving (PLAN §6.5 S2b): `process.restated`,
//! `process.reserved`, `process.scraped` (a flag set in `compose.rs`) and
//! `carve.*`.

use inku_onpu::{Layer, LayerRole, Notch};

use super::{MotifBase, Pattern, RuleContext, origin, wrap};
use crate::material::MaterialInstruction;

/// The echoes of a restated figure: (delay in sixteenths of a beat,
/// strength): 3/16 beat at −6 dB, 6/16 beat at −12 dB.
pub const RESTATED_ECHOES: [(f64, f64); 2] = [(3.0, 0.501), (6.0, 0.251)];

/// `process.restated`: the figure's two echoes (the figure itself is the
/// first of the three takes), each its notes later and softer.
#[must_use]
pub fn process_restated(context: &RuleContext, pattern: &Pattern) -> Vec<Pattern> {
    let period = pattern.period(context);
    let sixteenth = context.beat_samples as f64 / 16.0;
    RESTATED_ECHOES
        .iter()
        .map(|&(delay, strength)| {
            let mut echo = pattern.clone();
            echo.rule = "process.restated".into();
            for note in &mut echo.notes {
                note.at = wrap(note.at + delay * sixteenth, period);
                note.velocity_milli *= strength;
            }
            echo
        })
        .collect()
}

/// `process.reserved`: a rest layer (no notes) whose window takes every
/// second note of the other layers sounding in it ([`hocket`]).
#[must_use]
pub fn process_reserved(
    context: &RuleContext,
    instruction: &MaterialInstruction,
    voice_id: &str,
) -> Layer {
    Layer {
        id: 0,
        origin: origin(Some(instruction), "process.reserved"),
        role: LayerRole::Rest,
        voice_id: voice_id.into(),
        cycles_per_loop: 1,
        window: [0, context.length],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events: Vec::new(),
        motion: None,
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

fn inside(window: [u64; 2], at: u64) -> bool {
    let [enter, leave] = window;
    if enter <= leave {
        (enter..leave).contains(&at)
    } else {
        at >= enter || at < leave
    }
}

/// The hocket of the rest layers: in each rest window, every second note
/// (in time order) of each other instruction layer that sounds there is
/// taken out. Returns the notes taken out.
pub fn hocket(layers: &mut [Layer]) -> usize {
    let rests: Vec<[u64; 2]> = layers
        .iter()
        .filter(|layer| layer.role == LayerRole::Rest)
        .map(|layer| layer.window)
        .collect();
    let mut taken = 0;
    for rest in rests {
        for layer in layers.iter_mut() {
            if layer.role == LayerRole::Rest || layer.origin.instruction_index.is_none() {
                continue;
            }
            let own = layer.window;
            let mut count = 0;
            let before = layer.events.len();
            layer.events.retain(|event| {
                if inside(rest, event.at) && inside(own, event.at) {
                    count += 1;
                    count % 2 == 1
                } else {
                    true
                }
            });
            taken += before - layer.events.len();
        }
    }
    taken
}

/// The notches a ground drone carries at most (`carve.*`).
pub const MAX_NOTCHES: usize = 8;

/// `carve.light`, `carve.half`, `carve.bright`: the carved instruction's
/// pitch class is cut out of the ground drone by the depth (−3, −6 or
/// −12 dB), so the carved figure sounds as a gap in the ground. The
/// synthesizer lowers the drone's partials within a semitone of it.
/// (`process.scraped` is a flag on the instruction's layers,
/// `Layer::reverse_attack`, set by the composer.)
#[must_use]
pub fn carve(base: &MotifBase, depth_cdb: i32) -> Notch {
    Notch {
        degree: base.center.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
        depth_cdb: depth_cdb.clamp(-6000, 0) as i16,
    }
}
