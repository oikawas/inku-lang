//! T-REL-1 (S2d, layer B): the relations and the mirror (PLAN §6.5).
//!
//! On one period of a figure: each relation changes `a`'s figure by `b`'s as
//! its rule says. On a pair of materials (with the relation and without):
//! only `a`'s layers change (and `b`'s note lengths for `rel.cutting`, the
//! gain of all when a window moves), and the loop rules hold.

mod common;

use inku_onpu::{Event, LayerRole, Onpu};
use inku_onpu_compose::relations::{
    self, ALONG_DEGREES, COPY_STRENGTH, NOT_TOUCHING_DEGREES, OVERLAP_DETUNE_CENTS_X100,
    PEDAL_STRENGTH, Voice, degree_at,
};
use inku_onpu_compose::rules::{Note, Pattern, RuleContext, pattern_offset, wrap};
use inku_onpu_compose::{OnpuMaterial, onpu_from_material};
use serde_json::{Value, json};

const W05: &str = include_str!("fixtures/materials/w05.json");
const BEAT: f64 = 36_000.0;

fn context() -> RuleContext {
    RuleContext {
        seed: 7,
        length: 36_000 * 4 * 45,
        degrees: 7,
        beat_samples: 36_000,
        beats_per_bar: 4,
        bars: 45,
        scale_cents_x100: vec![0, 20_000, 40_000, 50_000, 70_000, 90_000, 110_000],
        question_class: 4,
        color_degrees: vec![2, 6],
        cadence_degree: 6,
    }
}

/// A pattern of notes `(at, dur, degree)` in beats.
fn pattern(voice: &str, grid: bool, cycles: u32, notes: &[(f64, f64, i32)]) -> Pattern {
    Pattern {
        rule: "motif.test".into(),
        role: LayerRole::Melody,
        voice_id: voice.into(),
        cycles,
        grid,
        notes: notes
            .iter()
            .map(|&(at, dur, degree)| Note {
                at: at * BEAT,
                dur: dur * BEAT,
                degree,
                detune_cents_x100: 0,
                velocity_milli: 500.0,
                mark: None,
            })
            .collect(),
        motion: None,
    }
}

/// b: a bar of 1·3·5·3 (degrees 0, 2, 4, 2), a beat each, on the grid.
fn b_figure(grid: bool) -> Vec<Pattern> {
    vec![pattern(
        "pluck.soft",
        grid,
        if grid { 45 } else { 7 },
        &[(0.0, 1.0, 0), (1.0, 1.0, 2), (2.0, 1.0, 4), (3.0, 1.0, 2)],
    )]
}

/// a: four short notes off b's beats.
fn a_figure() -> Vec<Pattern> {
    vec![pattern(
        "fm.metallophone",
        true,
        45,
        &[(0.5, 0.5, 5), (1.5, 0.5, 6), (2.5, 0.5, 9), (3.5, 0.5, -3)],
    )]
}

fn related(kind: &str, b: &[Pattern]) -> Vec<Pattern> {
    let context = context();
    let mut a = a_figure();
    let b = Voice {
        index: 0,
        center: 1,
        patterns: b,
    };
    assert!(
        relations::relate(&context, kind, 1, &mut a, &b, None),
        "{kind}"
    );
    a
}

/// A note's position in the loop (its pattern's first period).
fn loop_at(context: &RuleContext, index: u32, pattern: &Pattern, note: &Note) -> f64 {
    wrap(
        pattern_offset(context, Some(index), pattern) + note.at,
        context.length as f64,
    )
}

#[test]
fn t_rel_1_copies_follow_b() {
    let context = context();
    for grid in [true, false] {
        let b = b_figure(grid);
        // rel.overlapping: b's notes, 10 cents up and 1/32 beat later,
        // softer, in a's voice (free layers too: the offsets differ).
        let copy = related("overlapping", &b);
        assert_eq!(copy[0].rule, "rel.overlapping");
        assert_eq!(copy[0].voice_id, "fm.metallophone");
        assert_eq!(copy[0].cycles, b[0].cycles);
        let period = b[0].period(&context);
        for (theirs, ours) in b[0].notes.iter().zip(&copy[0].notes) {
            let gap = wrap(
                loop_at(&context, 1, &copy[0], ours) - loop_at(&context, 0, &b[0], theirs),
                period,
            );
            assert!((gap - BEAT / 32.0).abs() < 1e-6, "{grid} {gap}");
            assert_eq!(ours.degree, theirs.degree);
            assert_eq!(ours.detune_cents_x100, OVERLAP_DETUNE_CENTS_X100);
            assert!((ours.velocity_milli - theirs.velocity_milli * COPY_STRENGTH).abs() < 1e-9);
        }
        // rel.along: the same notes a third (two degrees) higher, together.
        let along = related("along", &b);
        assert_eq!(along[0].rule, "rel.along");
        for (theirs, ours) in b[0].notes.iter().zip(&along[0].notes) {
            let gap = wrap(
                loop_at(&context, 1, &along[0], ours) - loop_at(&context, 0, &b[0], theirs),
                period,
            );
            assert!(gap.min(period - gap) < 1e-6, "{grid} {gap}");
            assert_eq!(ours.degree, theirs.degree + ALONG_DEGREES);
        }
        // rel.mirror: the follower plays b's figure upside down about b's
        // centre degree (1): 0 2 4 2 → 2 0 −2 0.
        let mut follower = a_figure();
        let target = Voice {
            index: 0,
            center: 1,
            patterns: &b,
        };
        assert!(relations::mirror(&context, 1, &mut follower, &target));
        assert_eq!(follower[0].rule, "rel.mirror");
        let degrees: Vec<i32> = follower[0].notes.iter().map(|note| note.degree).collect();
        assert_eq!(degrees, vec![2, 0, -2, 0]);
    }
}

#[test]
fn t_rel_1_relations_bend_a_to_b() {
    let context = context();
    let b = b_figure(true);
    let voice = Voice {
        index: 0,
        center: 1,
        patterns: &b,
    };
    let b_at = |pattern: &Pattern, note: &Note| {
        degree_at(&context, &voice, loop_at(&context, 1, pattern, note)).unwrap()
    };

    // rel.touching: each note within a degree of b's at the same time.
    let touching = related("touching", &b);
    for note in &touching[0].notes {
        assert!(
            (note.degree - b_at(&touching[0], note)).abs() <= 1,
            "{note:?}"
        );
    }
    assert_ne!(touching, a_figure());

    // rel.inside: inside b's range 0..=4.
    let inside = related("inside", &b);
    assert!(
        inside[0]
            .notes
            .iter()
            .all(|note| (0..=4).contains(&note.degree))
    );

    // rel.crossing: above b's middle (2) in the first half of the period,
    // below it in the second.
    let crossing = related("crossing", &b);
    let period = crossing[0].period(&context);
    for note in &crossing[0].notes {
        if note.at < period / 2.0 {
            assert!(note.degree > 2, "{note:?}");
        } else {
            assert!(note.degree < 2, "{note:?}");
        }
    }

    // rel.between: passing notes strictly between b and the ground's drone
    // (two octaves below the tonic, −14), rising and falling.
    let between = related("between", &b);
    for note in &between[0].notes {
        let upper = b_at(&between[0], note);
        assert!(-14 < note.degree && note.degree < upper, "{note:?}");
    }
    let notes = &between[0].notes;
    assert!(notes.windows(2).any(|pair| pair[0].degree < pair[1].degree));
    assert!(notes.windows(2).any(|pair| pair[0].degree > pair[1].degree));

    // rel.resting_on: one held note an octave below b's most frequent
    // degree (2), softer than a's notes.
    let pedal = related("resting_on", &b);
    assert_eq!(pedal.len(), 1);
    assert_eq!(pedal[0].rule, "rel.resting_on");
    assert_eq!(pedal[0].notes.len(), 1);
    let note = &pedal[0].notes[0];
    assert_eq!(note.degree, 2 - 7);
    assert_eq!(note.dur, (pedal[0].period(&context) * 0.9).floor());
    assert!((note.velocity_milli - 500.0 * PEDAL_STRENGTH).abs() < 1e-9);

    // rel.not_touching: a figure on b's beats moves 1/16 beat off them and
    // keeps four degrees from b.
    let context = context.clone();
    let mut on_beats = vec![pattern(
        "fm.metallophone",
        true,
        45,
        &[(0.0, 0.5, 1), (1.0, 0.5, 3), (2.5, 0.5, 4)],
    )];
    assert!(relations::relate(
        &context,
        "not_touching",
        1,
        &mut on_beats,
        &voice,
        None
    ));
    let ats: Vec<f64> = on_beats[0]
        .notes
        .iter()
        .map(|note| note.at / BEAT)
        .collect();
    assert_eq!(ats, vec![1.0 / 16.0, 1.0 + 1.0 / 16.0, 2.5]);
    for note in &on_beats[0].notes {
        let theirs = degree_at(&context, &voice, note.at).unwrap();
        assert!(
            (note.degree - theirs).abs() >= NOT_TOUCHING_DEGREES,
            "{note:?}"
        );
    }
}

#[test]
fn t_rel_1_connected_and_cutting() {
    // rel.connected: a enters where b leaves, at least two bars, inside
    // the seam margin; no room, no window.
    let bar = 144_000;
    assert_eq!(
        relations::connect([10 * bar, 20 * bar], [5 * bar, 15 * bar], bar, 40 * bar),
        Some([15 * bar, 20 * bar])
    );
    assert_eq!(
        relations::connect([10 * bar, 16 * bar], [5 * bar, 15 * bar], bar, 40 * bar),
        Some([15 * bar, 17 * bar])
    );
    assert_eq!(
        relations::connect([10 * bar, 20 * bar], [5 * bar, 39 * bar], bar, 40 * bar),
        None
    );
    // rel.cutting: b's notes end at a's onsets (round the seam too).
    let event = |at, dur| Event {
        at,
        dur,
        degree: 0,
        detune_cents_x100: 0,
        velocity_milli: 500,
    };
    let mut events = vec![
        event(0, 10_000),
        event(20_000, 5_000),
        event(95_000, 10_000),
    ];
    let cut = relations::cut(&mut events, &[4_000, 30_000, 2_000], 100_000);
    assert_eq!(cut, 2);
    assert_eq!(
        events.iter().map(|event| event.dur).collect::<Vec<_>>(),
        vec![2_000, 5_000, 7_000]
    );
}

/// Two circles of w05: b (instruction 0, red) and a (instruction 1, blue,
/// fewer marks), a with the relation `kind` to b (none for `None`). On a
/// black background, so the pair stays on the modes side and the harmony
/// (S6c, which pulls notes by their length) leaves b's notes as they are.
fn pair(kind: Option<&str>, mirror: bool) -> Onpu {
    circle_pair(kind, mirror, true, false)
}

fn circle_pair(kind: Option<&str>, mirror: bool, strings: bool, restated: bool) -> Onpu {
    let mut material: Value = serde_json::from_str(W05).unwrap();
    material["background"] = json!("black");
    let b = material["instructions"][0].clone();
    let mut a = b.clone();
    a["index"] = json!(1);
    // Put the moving figure on strings. On a plucked circle, connected
    // would move the alternating rests along with the window.
    if strings {
        a["weight"] = json!("oil_paint");
    }
    if restated {
        a["process"] = json!("restated");
    }
    a["color"] = json!("blue");
    a["marks"] = json!(a["marks"].as_array().unwrap()[..3]);
    if let Some(kind) = kind {
        a["relation"] = json!({"kind": kind, "target": 0});
    }
    material["instructions"] = json!([b, a]);
    if mirror {
        material["mirrors"] = json!([[0, 1]]);
    }
    let material: OnpuMaterial = serde_json::from_value(material).unwrap();
    onpu_from_material(&material).unwrap()
}

/// The figure layer (the instruction's own `motif.*` or `rel.*` layer) of
/// instruction `index`.
fn figure_layer(onpu: &Onpu, index: u32) -> &inku_onpu::Layer {
    onpu.layers
        .iter()
        .find(|layer| {
            layer.origin.instruction_index == Some(index)
                && (layer.origin.rule.starts_with("motif.")
                    || layer.origin.rule.starts_with("rel."))
        })
        .unwrap()
}

/// Each relation (and the mirror) on a pair of materials changes a's figure
/// layer (b's note lengths for cutting, a's window for connected) and leaves
/// b's figure as it was (but its gain, and its window when the parts change
/// in number: `rel.resting_on` strengthens `tech.pedal_chords`, S2c), names
/// itself in the diagnostics, and keeps the loop rules; the Onpu is one the
/// synthesizer reads.
#[test]
fn t_rel_1_each_relation_changes_its_own_figure() {
    let plain = pair(None, false);
    common::check_loop("plain", &plain);
    let cases = [
        "overlapping",
        "touching",
        "inside",
        "crossing",
        "along",
        "between",
        "resting_on",
        "connected",
        "cutting",
        "not_touching",
        "mirror",
    ];
    for kind in cases {
        let onpu = if kind == "mirror" {
            pair(None, true)
        } else {
            pair(Some(kind), false)
        };
        common::check_loop(kind, &onpu);
        assert!(inku_onpu::Synth::new(&onpu).is_ok(), "{kind}");
        let named = onpu
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "relations")
            .map(|diagnostic| diagnostic.detail.clone());
        assert_eq!(named.as_deref(), Some(format!("rel.{kind}:1").as_str()));

        let (a_before, a_after) = (figure_layer(&plain, 1), figure_layer(&onpu, 1));
        let (b_before, b_after) = (figure_layer(&plain, 0), figure_layer(&onpu, 0));
        let mut b_expected = b_before.clone();
        b_expected.gain_cdb = b_after.gain_cdb;
        b_expected.window = b_after.window;
        // S6e: the pans spread over all the work's places.
        b_expected.pan_milli = b_after.pan_milli;
        match kind {
            "connected" => {
                assert_eq!(a_after.events, a_before.events);
                assert_eq!(a_after.window[0], b_after.window[1]);
                assert_ne!(a_after.window, a_before.window);
                assert_eq!(b_after, &b_expected);
            }
            "cutting" => {
                assert_eq!(a_after.events, a_before.events);
                let notes = |events: &[Event]| {
                    events
                        .iter()
                        .map(|event| (event.at, event.degree, event.velocity_milli))
                        .collect::<Vec<_>>()
                };
                assert_eq!(notes(&b_after.events), notes(&b_before.events));
                assert!(
                    b_before
                        .events
                        .iter()
                        .zip(&b_after.events)
                        .all(|(was, now)| now.dur <= was.dur)
                );
                assert!(
                    b_before
                        .events
                        .iter()
                        .zip(&b_after.events)
                        .any(|(was, now)| now.dur < was.dur)
                );
            }
            _ => {
                assert_ne!(a_after.events, a_before.events, "{kind}");
                assert_eq!(b_after, &b_expected, "{kind}");
            }
        }
    }
}

#[test]
fn plucked_circles_follow_the_window_after_connection_or_added_echoes() {
    use std::collections::BTreeSet;
    let plain = circle_pair(None, false, false, false);
    let connected = circle_pair(Some("connected"), false, false, false);
    let echoed = circle_pair(None, false, false, true);
    assert_ne!(
        figure_layer(&plain, 1).window,
        figure_layer(&connected, 1).window
    );
    assert!(
        echoed
            .layers
            .iter()
            .any(|l| l.origin.rule == "process.restated")
    );
    for score in [&plain, &connected, &echoed] {
        let l = figure_layer(score, 1);
        assert!(l.voice_id.starts_with("pluck."));
        let period = u64::from(score.cycle.beat_samples) * u64::from(score.cycle.beats_per_bar) * 2;
        let [start, end] = l.window;
        let actual: BTreeSet<_> = l.events.iter().map(|e| e.at).collect();
        let offsets: BTreeSet<_> = actual
            .iter()
            .filter(|&&t| !(start..end).contains(&t))
            .map(|t| t % period)
            .collect();
        assert!(!offsets.is_empty());
        let expected: BTreeSet<_> = (0..score.cycle.length_samples)
            .step_by(period as usize)
            .flat_map(|base| offsets.iter().map(move |t| base + t))
            .filter(|&t| !(start..end).contains(&t) || ((t - start) / period).is_multiple_of(2))
            .collect();
        assert_eq!(actual, expected);
    }
}
