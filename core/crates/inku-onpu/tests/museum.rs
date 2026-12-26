use inku_onpu::{
    Event, Onpu,
    museum::{Exhibition, Pose},
};
fn score() -> Onpu {
    serde_json::from_str(include_str!("fixtures/onpu/example.json")).unwrap()
}
#[test]
fn silence_seam_and_seek() {
    let mut work = score();
    let show = Exhibition::prepare(&work).unwrap();
    assert_eq!(show.evaluate(0), Pose::default());
    assert_eq!(
        show.evaluate(work.cycle.length_samples - 1),
        Pose::default()
    );
    assert_eq!(
        show.evaluate(966000),
        show.evaluate(work.cycle.length_samples + 966000)
    );
    for layer in &mut work.layers {
        layer.events.clear();
    }
    assert_eq!(
        Exhibition::prepare(&work).unwrap().evaluate(966000),
        Pose::default()
    );
}
#[test]
fn repeated_phrase_hands_off_then_leaves_the_reply_unlit() {
    let mut work = score();
    work.layers = vec![work.layers[1].clone(), work.layers[1].clone()];
    for (i, layer) in work.layers.iter_mut().enumerate() {
        layer.origin.instruction_index = Some(i as u32);
        layer.window = [0, work.cycle.length_samples];
        layer.window_fade_samples = 0;
        layer.events.clear();
        for start in [480000, 600000] {
            for (n, degree) in [1, 4, 2].into_iter().enumerate() {
                let at = start + i as u64 * 240000 + n as u64 * 24000;
                layer.events.push(Event {
                    at,
                    dur: 12000,
                    degree,
                    velocity_milli: 800,
                    detune_cents_x100: 0,
                });
            }
        }
    }
    let show = Exhibition::prepare(&work).unwrap();
    assert_eq!(show.evaluate(485000).solo, Some(0));
    assert_eq!(show.evaluate(725000).solo, Some(1));
    assert!(show.evaluate(725000).light > 0.);
    assert_eq!(show.evaluate(700000).yaw, show.evaluate(725000).yaw);
    assert_eq!(show.evaluate(845000).light, 0.);
}

#[test]
fn orbit_and_polyphony_follow_the_same_clock() {
    let mut work = score();
    work.layers = vec![work.layers[1].clone(); 2];
    for (i, layer) in work.layers.iter_mut().enumerate() {
        layer.origin.instruction_index = Some(i as u32);
        layer.window = [0, work.cycle.length_samples];
        layer.window_fade_samples = 0;
        layer.events.clear();
        for at in [72000, 144000] {
            layer.events.push(Event {
                at,
                dur: 24000,
                degree: 3,
                velocity_milli: if i == 0 { 900 } else { 400 },
                detune_cents_x100: 0,
            });
        }
    }
    let show = Exhibition::prepare(&work).unwrap();
    assert!(show.pulse(80000, 0) > show.pulse(80000, 1));
    assert!(show.pulse(80000, 1) > 0.);
    assert_eq!(show.pulse(80000, 2), 0.);
    assert_eq!(show.pulse(100000, 0), 0.);
    assert_eq!(show.withdrawal(72000, 0), 0.);
    let peak = show.withdrawal(80400, 0);
    assert!(peak > show.withdrawal(80400, 1));
    assert!(peak > show.withdrawal(88000, 0));
    assert_eq!(show.withdrawal(96000, 0), 0.);
    assert_eq!(show.withdrawal(80400, 2), 0.);
    assert_eq!(show.withdrawal(80400 + work.cycle.length_samples, 0), peak);
    assert_eq!(
        show.pulse(80000, 1),
        show.pulse(80000 + work.cycle.length_samples, 1)
    );
    assert_eq!(show.evaluate(80000).zoom_in, 0.);
    assert_eq!(show.evaluate(144000).focus[0], Some(0));
}

#[test]
fn orbit_visits_the_reverse_and_overhead_without_pumping() {
    let work: Onpu = serde_json::from_str(include_str!("fixtures/onpu/layers_w03.json")).unwrap();
    let show = Exhibition::prepare(&work).unwrap();
    let mut last = 0.;
    let (mut high, mut rear) = (false, false);
    for t in (0..work.cycle.length_samples).step_by(2400) {
        let p = show.evaluate(t);
        assert_eq!(p.zoom_in, 0.);
        if p.open == 0. {
            continue;
        }
        assert!(p.yaw >= last && p.yaw - last < 0.61);
        last = p.yaw;
        high |= p.pitch < -60.;
        rear |= (p.yaw % 360. - 180.).abs() < 1.;
    }
    assert!(rear && high);
    assert!((last / 360. - (last / 360.).round()).abs() < 0.001);
}

#[test]
fn tool_names_and_legacy_finishes() {
    use inku_onpu::museum::material;
    for (i, name) in [
        "silverpoint",
        "pencil",
        "pen",
        "chalk",
        "oil_pastel",
        "gouache",
        "watercolor",
        "oil_paint",
        "painting_knife",
        "etching",
        "computer",
    ]
    .iter()
    .enumerate()
    {
        let m = material(name);
        assert_eq!(m[0], (i + 1) as f32);
        assert!(m[1..].iter().all(|x| (0.0..=1.).contains(x)));
    }
    for (old, current) in [
        ("technical_pen", "pen"),
        ("rotring", "pen"),
        ("crayon", "oil_pastel"),
        ("brush_thin", "watercolor"),
        ("brush_thick", "oil_paint"),
        ("burin", "etching"),
        ("drypoint", "etching"),
        ("hair", "silverpoint"),
    ] {
        assert_eq!(material(old), material(current));
    }
    assert_eq!(material("unknown"), [0.; 4]);
}

#[test]
fn sustained_register_relay_and_transformation_are_seekable() {
    const S: u64 = 48000;
    let mut work = score();
    let length = 60 * S;
    work.cycle.length_samples = length;
    work.layers = vec![work.layers[1].clone(); 2];
    for (i, l) in work.layers.iter_mut().enumerate() {
        l.window = [0, length];
        l.window_fade_samples = 0;
        l.gain_cdb = 0;
        l.origin.instruction_index = Some(i as u32);
        l.events = vec![Event {
            at: (10 + i as u64) * S,
            dur: 4 * S,
            degree: if i == 0 { -7 } else { 7 },
            velocity_milli: 900,
            detune_cents_x100: 10,
        }];
    }
    let mut feature = work.layers[1].events[0].clone();
    feature.at = 30 * S;
    work.layers[1].events.push(feature);
    let show = Exhibition::prepare(&work).unwrap();
    let light = show.illumination(10 * S + S / 2);
    assert_eq!(&light[1..3], &[0., 1.]);
    assert!(light[4] > 0.);
    assert_eq!(light, show.illumination(length + 10 * S + S / 2));
    assert!(show.illumination(32 * S)[6] > 0.);
    assert_eq!(show.illumination(36 * S)[6], 0.);
    assert_eq!(show.illumination(0)[4], 0.);
    let bass = show.resonance(13 * S, 0);
    assert!(bass[0] < 0.5 && bass[1] > 0. && show.resonance(13 * S, 1)[0] > 0.5);
    assert_eq!(bass, show.resonance(length + 13 * S, 0));
    assert!(show.resonance(14 * S + S / 2, 0)[2] > 0.);
    assert_eq!(show.resonance(15 * S, 0)[2], 0.);
    for layer in &mut work.layers {
        layer.gain_cdb = -2554;
    }
    let quiet = Exhibition::prepare(&work).unwrap();
    assert!(quiet.illumination(10 * S + S / 2)[4] > 0.2);
    assert!(quiet.illumination(32 * S)[6] > 0.2);
    work.layers[1].events[0].at = 10 * S;
    let show = Exhibition::prepare(&work).unwrap();
    assert_eq!(show.illumination(10 * S + S / 2)[4], 0.);
}

const SEC: u64 = 48000;
fn conversation(events: &[(usize, u64, i16, u16)]) -> Exhibition {
    let mut work = score();
    work.cycle.length_samples = 90 * SEC;
    work.tuning.degrees_cents_x100 = (0..12).map(|n| n * 10000).collect();
    work.layers = vec![work.layers[1].clone(); 5];
    for (i, l) in work.layers.iter_mut().enumerate() {
        l.origin.instruction_index = Some(i as u32);
        l.window = [0, 90 * SEC];
        l.window_fade_samples = 0;
        l.gain_cdb = -2554;
        l.events = events
            .iter()
            .filter(|e| e.0 == i)
            .map(|&(_, at, degree, velocity_milli)| Event {
                at: at * SEC,
                dur: SEC / 4,
                degree,
                velocity_milli,
                detune_cents_x100: 10,
            })
            .collect();
    }
    Exhibition::prepare(&work).unwrap()
}

#[test]
fn dialogue_has_one_thread_delayed_reply_and_a_recognisable_return() {
    let show = conversation(&[
        (0, 10, 55, 900),
        (1, 11, 56, 900),
        (2, 12, 49, 900),
        (3, 13, 40, 900),
        (4, 14, 42, 900),
        (0, 25, 55, 900),
        (1, 26, 56, 900),
        (2, 27, 49, 900),
        (0, 40, -12, 900),
        (1, 41, -5, 900),
    ]);
    let at = |s| show.dialogue(s * SEC);
    assert_eq!(&at(11)[..4], &[0., 1., 2., 3.]);
    assert!(at(11)[4] > 0. && at(11)[10] > 0. && at(11)[11] == 0.);
    assert_eq!(at(11)[12], -1.);
    assert_eq!(at(11)[17], 1.);
    let after = show.dialogue(11 * SEC + SEC / 3);
    assert!(after[11] > 0. && after[14] > 0. && after[9] == 0.);
    assert_eq!(at(14), [0.; 24]);
    assert_eq!(at(25)[4], 0.);
    assert_eq!(at(25)[5], 1.);
    assert_eq!(at(40)[6], 0.);
    for t in (9 * SEC..42 * SEC).rev().step_by(7777) {
        let d = show.dialogue(t);
        assert_eq!(d, show.dialogue(t + 90 * SEC));
        assert!([d[9], d[14], d[19]].iter().filter(|v| **v > 0.).count() <= 1);
    }
}

#[test]
fn simultaneous_balance_changes_are_not_a_conversation() {
    let show = conversation(&[
        (0, 10, 1, 900),
        (1, 10, 2, 500),
        (0, 11, 5, 500),
        (1, 11, 4, 900),
    ]);
    assert_eq!(show.dialogue(10 * SEC + SEC / 2), [0.; 24]);
    let show = conversation(&[
        (0, 7, 1, 900),
        (0, 8, 2, 900),
        (0, 10, 1, 900),
        (1, 11, 2, 900),
        (0, 16, 0, 900),
        (1, 17, 1, 900),
    ]);
    assert_eq!(show.dialogue(8 * SEC - 1), [0.; 24]);
    assert_eq!(show.dialogue(10 * SEC - 1), [0.; 24]);
    assert_eq!(show.dialogue(12 * SEC - 1)[7], 2.);
    assert_eq!(show.dialogue(12 * SEC), [0.; 24]);
    assert_eq!(show.dialogue(13 * SEC - 1), [0.; 24]);
    assert_eq!(show.dialogue(17 * SEC - 1)[7], 2.);
}

#[test]
fn counterpoint_never_moves_the_same_actor_twice() {
    let show = conversation(&[
        (0, 10, 0, 900),
        (2, 10, 3, 600),
        (1, 11, 4, 900),
        (3, 11, 7, 600),
    ]);
    let t = 10 * SEC + SEC / 2;
    assert_eq!(&show.dialogue(t)[..2], &[0., 1.]);
    assert_eq!(&show.counterpoint(t)[..2], &[2., 3.]);
    assert!(show.counterpoint(t)[9] > 0.);
    assert_eq!(show.counterpoint(t), show.counterpoint(t + 90 * SEC));
    assert_eq!(show.counterpoint(12 * SEC), [0.; 24]);
}

#[test]
fn sparse_sustained_notes_remember_an_earlier_voice_without_sounding_it() {
    let mut work = score();
    work.cycle.length_samples = 90 * SEC;
    work.layers = vec![work.layers[1].clone(); 2];
    for (i, l) in work.layers.iter_mut().enumerate() {
        l.origin.instruction_index = Some(i as u32);
        l.window = [0, 90 * SEC];
        l.window_fade_samples = 0;
        l.gain_cdb = -2554;
        l.events = vec![Event {
            at: (10 + 12 * i as u64) * SEC,
            dur: 3 * SEC,
            degree: 0,
            velocity_milli: 850,
            detune_cents_x100: 0,
        }];
    }
    let show = Exhibition::prepare(&work).unwrap();
    assert_eq!(show.dialogue(11 * SEC), [0.; 24]);
    assert_eq!(&show.dialogue(23 * SEC)[..2], &[1., 0.]);
    assert_eq!(show.resonance(24 * SEC, 0)[1], 0.);
    assert_eq!(show.dialogue(25 * SEC), [0.; 24]);
}
