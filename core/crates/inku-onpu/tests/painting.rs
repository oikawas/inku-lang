use inku_onpu::{
    MAX_EVENTS, MAX_LAYERS, MAX_ONPU_JSON_BYTES, Onpu, Synth,
    chamber::{
        Mark,
        painting::{Pigment, compose},
    },
    museum::Exhibition,
};

fn base() -> Onpu {
    serde_json::from_str(include_str!("fixtures/onpu/layers_w03.json")).unwrap()
}
fn paint(id: u32, x: u16, y: u16) -> Pigment {
    Pigment {
        mark: Mark {
            source: id,
            x,
            y,
            width: 220,
            height: 160,
            related: None,
        },
        rgb: [190, 80, 40],
        primitive: "circle".into(),
        filled: true,
    }
}
fn pitches(song: &Onpu, voice: &str) -> Vec<i16> {
    song.layers
        .iter()
        .filter(|l| l.voice_id == voice)
        .flat_map(|l| l.events.iter().map(|e| e.degree))
        .collect()
}

#[test]
fn the_opening_distinguishes_pictures_before_the_title_fades() {
    let mut line = paint(0, 450, 510);
    line.primitive = "line".into();
    line.filled = false;
    let mut blue = paint(0, 450, 510);
    blue.rgb = [20, 50, 125];
    let mut square = paint(0, 450, 510);
    square.primitive = "square".into();
    square.mark.height = 220;
    let pictures = [
        vec![paint(0, 450, 510)],
        vec![line],
        vec![blue],
        vec![square],
        vec![paint(0, 100, 510), paint(1, 900, 510)],
        (0..12)
            .map(|i| paint(i % 2, 100 + 65 * i as u16, 510))
            .collect(),
    ];
    let mut openings = std::collections::BTreeSet::new();
    for picture in pictures {
        let song = compose(base(), &picture).unwrap();
        let show = Exhibition::prepare(&song).unwrap();
        let mut attacks = Vec::new();
        for l in &song.layers {
            for e in l.events.iter().filter(|e| e.at < 3 * 48000) {
                attacks.push((e.at, l.voice_id.clone(), e.degree));
            }
        }
        attacks.sort();
        assert!(openings.insert(attacks));
        assert!((0..2 * 48000).step_by(800).any(|t| {
            picture
                .iter()
                .any(|pigment| show.pulse(t, pigment.mark.source) > 0.)
        }));
        assert!(
            (0..8 * 48000)
                .step_by(800)
                .all(|t| show.dialogue(t)[7] == 0. && show.counterpoint(t)[7] == 0.)
        );
    }
}

#[test]
fn one_seed_three_meters_and_distinct_bass_lines() {
    let source = base();
    let single = compose(source.clone(), &[paint(0, 350, 510)]).unwrap();
    let mut landscape = vec![
        paint(0, 130, 230),
        paint(1, 930, 660),
        paint(2, 450, 350),
        paint(3, 700, 230),
    ];
    let row = compose(source.clone(), &landscape).unwrap();
    landscape.truncate(2);
    for m in &mut landscape {
        m.rgb = [20, 50, 125];
        m.primitive = "line".into();
    }
    let line = compose(source.clone(), &landscape).unwrap();
    assert_eq!(line, compose(source.clone(), &landscape).unwrap());
    assert_eq!(
        [
            single.cycle.beats_per_bar,
            line.cycle.beats_per_bar,
            row.cycle.beats_per_bar
        ],
        [3, 4, 6]
    );
    assert_eq!(line.tuning.scale_id, "we_aeolian");
    assert!(!pitches(&line, "modal.soft_keys").is_empty());
    assert!(pitches(&row, "modal.soft_keys").is_empty());
    assert!(!pitches(&row, "modal.wood").is_empty());
    let mut shifted = landscape;
    shifted[1].mark.y = 50;
    let rise = compose(source, &shifted).unwrap();
    assert_eq!(line.cycle, rise.cycle);
    assert_eq!(line.tuning, rise.tuning);
    assert_ne!(pitches(&line, "strings.low"), pitches(&rise, "strings.low"));
    assert_ne!(
        pitches(&line, "modal.soft_keys"),
        pitches(&rise, "modal.soft_keys")
    );
    for song in [line, single, row, rise] {
        assert!((170 * 48000..=190 * 48000).contains(&song.cycle.length_samples));
        assert_eq!(song.provenance, base().provenance);
        Synth::new(&song).unwrap();
    }
}

#[test]
fn the_same_two_players_meet_again_on_the_written_clock() {
    for count in [2, 4, 14, 1024] {
        for (x, y) in [(150, 135), (720, 515), (980, 900), (0, 0), (511, 60)] {
            let mut art = vec![paint(0, 100, 500), paint(1, x, y)];
            for k in 2..count {
                let mut m = paint(k % 8, k as u16, 280);
                m.mark.width = 55;
                art.push(m);
            }
            let song = compose(base(), &art).unwrap();
            let length = song.cycle.length_samples;
            let beat = u64::from(song.cycle.beat_samples);
            let bar = beat * u64::from(song.cycle.beats_per_bar);
            let show = Exhibition::prepare(&song).unwrap();
            // A secondary pair can also meet again. Check the actual
            // opening attacks of the theme, not the first light in a window.
            let calls: Vec<_> = song
                .layers
                .iter()
                .flat_map(|l| &l.events)
                .filter(|e| e.velocity_milli == 960)
                .map(|e| e.at)
                .collect();
            assert_eq!(calls.len(), 2);
            let (first, echo) = (calls[0], calls[1]);
            assert_eq!(first % bar, 0);
            assert!(echo > length / 2 && echo < length * 63 / 100);
            assert_eq!(&show.dialogue(first)[..2], &[0., 1.]);
            assert_eq!(
                &show.dialogue(echo)[..2],
                &[0., 1.],
                "{x},{y} count {count}"
            );
            assert_eq!(show.dialogue(echo)[6], 1.);
            assert!(show.dialogue(echo - 12000)[5] > 0.);
            assert_eq!(show.dialogue(echo), show.dialogue(echo + length));
            assert!(
                song.layers.len() <= MAX_LAYERS
                    && song.layers.iter().map(|l| l.events.len()).sum::<usize>() <= MAX_EVENTS
            );
            assert!(serde_json::to_vec(&song).unwrap().len() <= MAX_ONPU_JSON_BYTES);
            for l in &song.layers {
                assert!(l.events.iter().all(|e| e.dur > 0 && e.at + e.dur <= length));
            }
        }
    }
}

#[test]
fn no_invented_partners_or_invalid_scores() {
    let marks = [paint(0, 200, 200), paint(0, 900, 850)];
    let score = compose(base(), &marks).unwrap();
    let show = Exhibition::prepare(&score).unwrap();
    assert!(
        (0..score.cycle.length_samples)
            .step_by(4800)
            .all(|t| show.dialogue(t)[7] == 0.)
    );
    let mut old = base();
    old.engine_version += 1;
    assert!(compose(old, &marks).is_none());
    let mut silent = base();
    silent.layers.clear();
    assert!(compose(silent, &marks).is_none());
    assert!(compose(base(), &[]).is_none());
    assert!(compose(base(), &[paint(0, 1025, 20)]).is_none());
}
