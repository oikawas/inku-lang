//! S6f (the author's fifth listening): more layers at once but the theme in
//! front, the Shepard glide's fall carried by a shō's chords, strings held
//! from chord to chord over low strings, a longer ostinato, and men's voices
//! under the choir and the solo.

use inku_onpu::{Event, Layer, LayerOrigin, LayerRole};
use inku_onpu_compose::focus::{BACK_CUT_CDB, EARLIER_AT_ONCE, HELD_AT_ONCE, MELODIC_AT_ONCE, cap};
use inku_onpu_compose::rules::{MotifBase, Pattern, RuleContext};
use inku_onpu_compose::techniques::build::{
    LOW_STRINGS_VOICE, OSTINATO_BARS, SHO_STAGGER_S, SHO_VOICE, STRINGS_VOICE, chord_period,
    ostinato_build, pedal_chords, sho,
};
use inku_onpu_compose::techniques::sequenced_scales::{
    MAN_SOLO_VOICE, MEN_CHOIR_VOICE, MEN_ROOT_CENTS_X100, layered_vocal,
};

fn context(bars: u64) -> RuleContext {
    RuleContext {
        seed: 11,
        length: bars * 4 * 30_000,
        degrees: 7,
        beat_samples: 30_000,
        beats_per_bar: 4,
        bars,
        scale_cents_x100: vec![0, 20_000, 40_000, 50_000, 70_000, 90_000, 110_000],
        question_class: 4,
        color_degrees: vec![2, 6],
        cadence_degree: 6,
    }
}

fn base(voice: &str) -> MotifBase {
    MotifBase {
        voice_id: voice.into(),
        center: 0,
        intensity_milli: 900,
        free_cycles: 7,
        subdivision: 2,
    }
}

/// The degrees sounding at `at` within a pattern's first period.
fn sounding(pattern: &Pattern, period: f64, at: f64) -> Vec<i32> {
    let mut degrees: Vec<i32> = pattern
        .notes
        .iter()
        .filter(|note| {
            let from = note.at;
            let to = note.at + note.dur;
            (from <= at && at < to) || (to > period && at < to - period)
        })
        .map(|note| note.degree)
        .collect();
    degrees.sort_unstable();
    degrees
}

/// The shō: its chords are clusters of five to eight tones within its
/// window, each a scale step lower than the one before (so its classes
/// shift down by one), changing one pipe after another at least
/// [`SHO_STAGGER_S`] apart; a breath swells over every two chords.
#[test]
fn the_sho_falls_chord_by_chord() {
    let context = context(72);
    let pattern = sho(&context, &base("pad.slow"), 440_000);
    assert_eq!(pattern.voice_id, SHO_VOICE);
    assert_eq!(pattern.role, LayerRole::Shepard);
    assert!(pattern.motion.is_some());
    let period = pattern.period(&context);
    let span = period / 7.0;
    let mut classes_before: Option<Vec<i32>> = None;
    for chord in 0..7 {
        let middle = (f64::from(chord) + 0.6) * span;
        let tones = sounding(&pattern, period, middle);
        assert!((5..=8).contains(&tones.len()), "{chord}: {tones:?}");
        let mut classes: Vec<i32> = tones.iter().map(|degree| degree.rem_euclid(7)).collect();
        classes.sort_unstable();
        classes.dedup();
        if let Some(before) = &classes_before {
            let mut fallen: Vec<i32> = before
                .iter()
                .map(|class| (class - 1).rem_euclid(7))
                .collect();
            fallen.sort_unstable();
            assert_eq!(classes, fallen, "{chord}");
        }
        classes_before = Some(classes);
    }
    let mut onsets: Vec<f64> = pattern.notes.iter().map(|note| note.at).collect();
    onsets.sort_by(f64::total_cmp);
    for pair in onsets.windows(2) {
        assert!(
            pair[1] - pair[0] >= SHO_STAGGER_S * 48_000.0 - 1.0,
            "{pair:?}"
        );
    }
}

/// The strings hold each chord to the next (no gap where they would bow
/// again; the held tone continues), over the low strings on the roots, and
/// their period doubles where the loop allows.
#[test]
fn the_strings_hold_from_chord_to_chord_over_low_strings() {
    let context = context(72);
    assert_eq!(chord_period(&context), (24, 6));
    for harmony in ["none", "stacked"] {
        let patterns = pedal_chords(&context, &base("strings.ensemble"), harmony);
        assert_eq!(patterns.len(), 2);
        assert_eq!(patterns[0].voice_id, STRINGS_VOICE);
        assert_eq!(patterns[1].voice_id, LOW_STRINGS_VOICE);
        let period = patterns[0].period(&context);
        for pattern in &patterns {
            // Every note ends where a note of the next chord starts.
            let starts: Vec<f64> = pattern.notes.iter().map(|note| note.at).collect();
            for note in &pattern.notes {
                let end = (note.at + note.dur) % period;
                assert!(
                    starts.iter().any(|start| (start - end).abs() < 1.0),
                    "{harmony}: {end}"
                );
            }
        }
        let lowest_upper = patterns[0]
            .notes
            .iter()
            .map(|note| note.degree)
            .min()
            .unwrap();
        assert!(
            patterns[1]
                .notes
                .iter()
                .all(|note| note.degree < lowest_upper)
        );
        if harmony == "none" {
            // The pedal is one tone all through.
            let pedal: Vec<i32> = patterns[0]
                .notes
                .iter()
                .filter(|note| note.detune_cents_x100 == 0)
                .map(|note| note.degree)
                .collect();
            assert!(pedal.windows(2).all(|pair| pair[0] == pair[1]));
        }
    }
}

/// The ostinato moves over [`OSTINATO_BARS`] bars (not one), and its
/// second stacked layer is the low strings.
#[test]
fn the_ostinato_moves_over_four_bars() {
    let context = context(72);
    let patterns = ostinato_build(&context, &base("strings.ensemble"), 3);
    let voices: Vec<&str> = patterns
        .iter()
        .map(|pattern| pattern.voice_id.as_str())
        .collect();
    assert_eq!(voices, [STRINGS_VOICE, LOW_STRINGS_VOICE, STRINGS_VOICE]);
    let bar = context.bar_samples() as f64;
    for pattern in &patterns {
        assert_eq!(u64::from(pattern.cycles), context.bars / OSTINATO_BARS);
        let bars: Vec<Vec<i32>> = (0..OSTINATO_BARS)
            .map(|index| {
                pattern
                    .notes
                    .iter()
                    .filter(|note| (note.at / bar).floor() as u64 == index)
                    .map(|note| note.degree)
                    .collect()
            })
            .collect();
        assert!(bars.iter().all(|notes| !notes.is_empty()));
        assert_ne!(bars[0], bars[2]);
    }
}

/// The men sing the root and the fifth low, under a choir as a men's choir
/// and under a solo as one man.
#[test]
fn men_sing_under_the_choir_and_the_solo() {
    let context = context(72);
    for (voice, men) in [
        ("formant.choir", MEN_CHOIR_VOICE),
        ("formant.solo", MAN_SOLO_VOICE),
    ] {
        let patterns = layered_vocal(&context, &base(voice), voice);
        assert_eq!(patterns.len(), 2);
        assert_eq!(patterns[1].voice_id, men);
        assert_eq!(patterns[1].role, LayerRole::Vocal);
        let root = patterns[1]
            .notes
            .iter()
            .map(|note| note.degree)
            .min()
            .unwrap();
        let cents = context.cents_x100(root);
        assert!(
            (MEN_ROOT_CENTS_X100.0..MEN_ROOT_CENTS_X100.1).contains(&cents),
            "{cents}"
        );
        let fifth = patterns[1]
            .notes
            .iter()
            .map(|note| note.degree)
            .max()
            .unwrap();
        assert_eq!(context.cents_x100(fifth) - cents, 70_000);
    }
}

fn melodic(index: usize, length: u64) -> Layer {
    Layer {
        id: 0,
        origin: LayerOrigin {
            instruction_index: Some(index as u32),
            chunk: None,
            rule: "motif.points".into(),
        },
        role: LayerRole::Melody,
        voice_id: "pluck.soft".into(),
        cycles_per_loop: 1,
        window: [0, length],
        window_fade_samples: 0,
        gain_cdb: 0,
        pan_milli: 0,
        events: vec![Event {
            at: 1000 * index as u64,
            dur: 12_000,
            degree: 0,
            detune_cents_x100: 0,
            velocity_milli: 400,
        }],
        motion: None,
        procedural: None,
        reverse_attack: false,
        notches: Vec::new(),
        send_milli: inku_onpu::FULL_SEND_MILLI,
        duck_milli: 0,
    }
}

/// At most [`MELODIC_AT_ONCE`] melodic layers sound at once (S6f: 4
/// before); the ones the earlier caps would have taken out stay, set back
/// by [`BACK_CUT_CDB`].
#[test]
fn more_layers_stay_but_the_extra_ones_stand_back() {
    assert_eq!((MELODIC_AT_ONCE, HELD_AT_ONCE), (6, 4));
    assert_eq!(EARLIER_AT_ONCE, (4, 3));
    let context = context(72);
    let mut layers: Vec<Layer> = (0..8).map(|index| melodic(index, context.length)).collect();
    let capped = cap(&context, &mut layers, Some(0));
    assert_eq!(capped.out.len(), 2);
    assert_eq!(capped.back.len(), 2);
    assert!(capped.back.iter().all(|index| !capped.out.contains(index)));
    for (index, layer) in layers.iter().enumerate() {
        let expected = if capped.back.contains(&index) {
            BACK_CUT_CDB
        } else {
            0
        };
        assert_eq!(layer.gain_cdb, expected, "{index}");
    }
    assert!(!capped.out.contains(&0) && !capped.back.contains(&0));
}
