//! The song around a melody: the same from the same picture, playable, in
//! tune with itself, and within the synthesizer's bounds.
use std::collections::BTreeSet;

use super::band::{Note, Role};
use super::{Draft, Shape, Subject, compose, scale, write};
use crate::{MAX_EVENTS, Onpu, SONG_RULE, Synth, Tuning};

const SCALES: &str = include_str!("../../../../inku-onpu-compose/assets/onpu-scales-v1.json");

fn tunings() -> Vec<Tuning> {
    let table: serde_json::Value = serde_json::from_str(SCALES).unwrap();
    let scales = table["scales"].as_array().unwrap().iter();
    scales
        .enumerate()
        .map(|(i, s)| Tuning {
            scale_id: s["id"].as_str().unwrap().into(),
            tradition: s["tradition"].as_str().unwrap().into(),
            tonic_millihz: 261_626 + 13_000 * (i as u32 % 11),
            degrees_cents_x100: s["degrees_cents"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| (c.as_f64().unwrap() * 100.0).round() as i32)
                .collect(),
            pair_beat_millihz: 0,
        })
        .collect()
}

fn shapes(count: u16) -> Vec<Shape> {
    (0..count)
        .map(|i| Shape {
            source: u32::from(i % 23),
            x: 60 + (i * 211) % 900,
            y: 80 + (i * 157) % 860,
            width: 30 + (i * 67) % 420,
            height: 24 + (i * 41) % 380,
            rgb: [
                (i * 53 % 256) as u8,
                (i * 31 % 256) as u8,
                (i * 97 % 256) as u8,
            ],
            curved: matches!(i % 5, 0 | 3),
            filled: i % 3 != 0,
        })
        .collect()
}

/// A song of an ensemble (or the picture's own) and of more silence or less.
type Ask = (Option<u8>, Option<bool>);

fn song(shapes: &[Shape], seed: u64, tuning: &Tuning, beats: u8, ask: Ask) -> Draft {
    let subject = Subject {
        shapes,
        seed,
        tuning,
        beats_per_bar: beats,
        beat_samples: 34_000 + 1000 * (seed % 7) as u32,
    };
    write(&subject, ask.0, ask.1).unwrap()
}

/// Every scale and ensemble, few shapes and many.
fn songs(mut check: impl FnMut(&str, Draft)) {
    for (i, tuning) in tunings().iter().enumerate() {
        let ask = (Some(i as u8 % 9 + 1), Some(i % 5 == 4));
        for (count, beats) in [(1, 4), (12, 4), (120, [3, 4, 5][i % 3])] {
            let made = song(&shapes(count), 77 * i as u64 + 5, tuning, beats, ask);
            let name = format!("{} {count} {beats} {ask:?}", tuning.scale_id);
            check(&name, made);
        }
    }
}

fn lead(song: &Draft) -> Vec<&Note> {
    (song.notes.iter())
        .filter(|n| n.role == Role::Lead)
        .collect()
}

fn height(song: &Draft, n: &Note) -> i32 {
    song.keys[n.key].height(n.degree)
}

#[test]
fn the_resting_tones_are_those_of_the_scales_table() {
    let table: serde_json::Value = serde_json::from_str(SCALES).unwrap();
    let scales = table["scales"].as_array().unwrap();
    assert_eq!(scales.len(), scale::RESTING.len());
    for (row, s) in scale::RESTING.iter().zip(scales) {
        assert_eq!(row.0, s["id"]);
        assert!(
            s["stable_degrees"]
                .as_array()
                .unwrap()
                .contains(&row.1.into()),
            "{}",
            row.0
        );
        assert_eq!(s["cadence_degree"], row.2, "{}", row.0);
    }
}

#[test]
fn the_same_picture_gives_the_same_song() {
    let tuning = &tunings()[18];
    let made = |seed| song(&shapes(40), seed, tuning, 4, (None, None));
    assert_eq!(made(9).seat(), made(9).seat());
    let sung = |s: &Draft| -> Vec<(i32, i32, i32)> {
        (lead(s).iter())
            .map(|n| (n.at, n.dur, height(s, n)))
            .collect()
    };
    assert_ne!(sung(&made(9)), sung(&made(10)));
}

#[test]
fn the_score_stays_within_its_bounds() {
    songs(|name, s| {
        let (cycle, layers, peaks) = s.seat().unwrap();
        assert!(layers.iter().map(|l| l.events.len()).sum::<usize>() <= MAX_EVENTS);
        let length = cycle.length_samples;
        let mut edges: Vec<(u64, i32)> = Vec::new();
        for e in layers.iter().flat_map(|l| &l.events) {
            assert!(e.at < length && e.dur > 0, "{name}");
            assert!((1..=1000).contains(&e.velocity_milli), "{name}");
            // Two bars or six seconds.
            assert!(e.dur <= 6 * 48_000, "{name}: a note of {} samples", e.dur);
            edges.push((e.at, 1));
            edges.push((e.at + e.dur, -1));
        }
        edges.sort_unstable();
        let mut now = 0;
        for (_, d) in edges {
            now += d;
            assert!(now <= 32, "{name}");
        }
        for p in &peaks {
            assert!(p.length > 0 && p.at + p.length <= length, "{name}");
            assert!(p.strength_milli <= 1000, "{name}");
        }
        // The waves have few places.
        for w in peaks.windows(2) {
            assert!(w[1].at - w[0].at >= 29 * 48_000, "{name}: {peaks:?}");
        }
    });
}

#[test]
fn held_notes_do_not_rub() {
    songs(|name, s| {
        let held: Vec<&Note> = (s.notes.iter())
            .filter(|n| !matches!(n.role, Role::Great | Role::Light) && n.dur > 12)
            .collect();
        let mut rubbed = 0;
        for (i, a) in held.iter().enumerate() {
            for b in &held[i + 1..] {
                let both = (a.at + a.dur).min(b.at + b.dur) - a.at.max(b.at);
                if both > 12 && scale::clashes(height(&s, a) - height(&s, b)) {
                    rubbed += both;
                }
            }
        }
        assert!(
            rubbed * 100 <= 3 * s.end,
            "{name}: {rubbed} of {} ticks",
            s.end
        );
    });
}

#[test]
fn the_melody_sings() {
    songs(|name, s| {
        let lead = lead(&s);
        let sung: i32 = lead.iter().map(|n| n.dur).sum();
        assert!(
            (45..=88).contains(&(sung * 100 / s.end)),
            "{name}: {}",
            sung * 100 / s.end
        );
        // One line, never two notes at once.
        for w in lead.windows(2) {
            assert!(w[0].at + w[0].dur <= w[1].at, "{name}: {w:?}");
        }
        let mut lengths: Vec<i32> = lead.iter().map(|n| n.dur / 3).collect();
        lengths.sort_unstable();
        lengths.dedup();
        assert!(lengths.len() >= 3, "{name}");
    });
}

/// The face of the melody returns, but no bar's rhythm goes on and on.
#[test]
fn the_rhythm_turns() {
    songs(|name, s| {
        let bar = s.beats * super::BEAT;
        let mut seen: Vec<Vec<(i32, i32)>> = Vec::new();
        for i in [1, 2, 4] {
            let first = s.parts[i].from / bar;
            for b in first..first + s.parts[i].bars {
                let inside = lead(&s)
                    .into_iter()
                    .filter(|n| (b * bar..(b + 1) * bar).contains(&n.at));
                seen.push(inside.map(|n| (n.at - b * bar, n.dur.min(30))).collect());
            }
        }
        seen.retain(|r| !r.is_empty());
        let most = seen.iter().map(|r| seen.iter().filter(|q| *q == r).count());
        let most = most.max().unwrap();
        assert!(3 * most <= seen.len(), "{name}: {most} of {}", seen.len());
    });
}

/// The melody is not outrun by a figure under a voice that begins softly.
#[test]
fn the_melody_leads() {
    songs(|name, s| {
        if s.ensemble == 7 {
            let count = |role: Role| {
                let notes = s.notes.iter().filter(|n| n.role == role);
                notes.map(|n| n.at).collect::<BTreeSet<i32>>().len()
            };
            assert!(2 * count(Role::Chord) <= 5 * count(Role::Lead), "{name}");
        }
    });
}

/// A picture of a few shapes gets more silence.
#[test]
fn few_shapes_make_a_roomy_song() {
    let tuning = &tunings()[18];
    let roomy = |n| song(&shapes(n), 7, tuning, 4, (None, None)).roomy;
    assert_eq!([4, 14, 15, 120].map(roomy), [true, true, false, false]);
}

fn base() -> Onpu {
    serde_json::from_str(include_str!("../../../tests/fixtures/onpu/layers_w03.json")).unwrap()
}

#[test]
fn every_ensemble_plays() {
    let shapes = shapes(30);
    let (base, tuning) = (base(), &tunings()[18]);
    let mut leads = BTreeSet::new();
    for ensemble in 1..=9 {
        let made = song(&shapes, 5, tuning, 4, (Some(ensemble), None));
        leads.insert(made.parts[1].lead);
        let (cycle, layers, _) = made.seat().unwrap();
        let mut score = base.clone();
        (score.cycle, score.layers, score.tuning) = (cycle, layers, tuning.clone());
        score.tonic_shifts.clear();
        let mut synth = Synth::new(&score).unwrap();
        let mut out = vec![0.0; 2 * 48_000];
        synth.render(&mut out);
        assert!(out.iter().all(|v| v.is_finite()) && out.iter().any(|v| *v != 0.0));
    }
    assert_eq!(leads.len(), 8, "{leads:?}");
}

#[test]
fn a_song_takes_the_place_of_the_performance() {
    let (score, peaks) = compose(base(), &shapes(30)).unwrap();
    assert!(score.layers.iter().all(|l| l.origin.rule == SONG_RULE));
    assert!(!peaks.is_empty());
    assert_eq!(score.provenance, base().provenance);
    Synth::new(&score).unwrap();
    assert!(compose(base(), &[]).is_none());
}
