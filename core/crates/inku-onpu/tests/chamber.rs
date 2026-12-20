use inku_onpu::{
    MAX_LAYERS, MAX_ONPU_JSON_BYTES, Onpu, Synth,
    chamber::{Mark, arrange},
    museum::Exhibition,
};

fn work(i: usize) -> Onpu {
    let file = format!(
        "{}/tests/fixtures/onpu/w{i:02}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}
fn mark(source: u32, x: u16, y: u16) -> Mark {
    Mark {
        source,
        x,
        y,
        width: 100,
        height: 100,
        related: None,
    }
}

#[test]
fn a_painted_pair_recognises_the_return() {
    for i in 1..=12 {
        let original = work(i);
        for (x, y) in [(810, 200), (810, 540), (230, 590), (720, 850)] {
            let marks = [mark(0, 200, 540), mark(1, x, y)];
            let Some(score) = arrange(original.clone(), &marks) else {
                assert!(
                    original
                        .layers
                        .iter()
                        .all(|l| l.origin.instruction_index.is_none() || l.events.is_empty()),
                    "{i}"
                );
                continue;
            };
            assert_eq!(score, arrange(original.clone(), &marks).unwrap());
            assert_eq!(original.provenance, score.provenance);
            assert!(score.layers.len() <= MAX_LAYERS);
            assert!(serde_json::to_vec(&score).unwrap().len() <= MAX_ONPU_JSON_BYTES);
            let _synth = Synth::new(&score).unwrap();
            let show = Exhibition::prepare(&score).unwrap();
            let beat = u64::from(score.cycle.beat_samples);
            let first = show.dialogue(16 * beat);
            let second = show.dialogue(144 * beat);
            assert_eq!(&first[0..2], &[0., 1.]);
            assert_eq!(&second[0..2], &[0., 1.], "work {i} {x},{y}");
            assert_eq!(second[6], 1.);
            assert_eq!(show.dialogue(144 * beat - 12000)[6], 1.);
            assert_eq!(
                show.dialogue(144 * beat + score.cycle.length_samples),
                second
            );
        }
    }
}
#[test]
fn copies_do_not_invent_a_dialogue() {
    let input = work(1);
    let scene = [mark(0, 10, 500), mark(0, 540, 500)];
    let score = arrange(input.clone(), &scene).unwrap();
    let show = Exhibition::prepare(&score).unwrap();
    assert!(
        (0..score.cycle.length_samples)
            .step_by(4800)
            .all(|at| show.dialogue(at)[7] == 0.)
    );
    let mut invalid = input.clone();
    invalid.engine_version += 1;
    assert!(arrange(invalid, &scene).is_none());
    assert!(arrange(input.clone(), &[]).is_none());
    let mut silent = input;
    silent.layers.clear();
    assert!(arrange(silent, &scene).is_none());
}
