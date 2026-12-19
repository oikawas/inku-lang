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
    let work: Onpu = serde_json::from_str(include_str!("fixtures/onpu/w03.json")).unwrap();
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
