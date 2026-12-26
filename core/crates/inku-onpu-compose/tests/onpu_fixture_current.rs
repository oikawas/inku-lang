//! The frozen Onpu JSON of `inku-onpu/tests/fixtures/onpu/` must be what the
//! present core composes from the twelve saved works, byte for byte: `w01` to
//! `w12` the works' songs (Apple's CoreCheck and Android's JNI test compare
//! them too), `layers_w01` to `layers_w12` the performances a work without a
//! song falls back to. When the render engine version, the voices table or
//! the material digest moves, regenerate the songs with
//! `cargo run -p inku-onpu-compose --example compose < <work>.json > <wNN>.json`
//! (and `--performance` for the others).

use std::path::PathBuf;

use inku_onpu::{Onpu, SONG_RULE, Synth};
use inku_onpu_compose::{
    onpu_from_material, onpu_from_work_bytes, onpu_material_from_work, read_input,
};

#[test]
fn the_frozen_onpu_fixtures_are_what_the_core_composes_now() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let works = root.join("tests/fixtures/works");
    let frozen = root.join("../inku-onpu/tests/fixtures/onpu");
    let mut inputs: Vec<PathBuf> = std::fs::read_dir(&works)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    inputs.sort();
    assert_eq!(inputs.len(), 12);
    let mut stale = Vec::new();
    let mut check = |name: String, composed: Vec<u8>| {
        let mut expected = std::fs::read(frozen.join(format!("{name}.json"))).unwrap();
        if expected.last() == Some(&b'\n') {
            expected.pop();
        }
        if composed != expected {
            stale.push(name);
        }
    };
    for path in inputs {
        let name = &path.file_name().unwrap().to_str().unwrap()[..3];
        let bytes = std::fs::read(&path).unwrap();
        let material = onpu_material_from_work(&read_input(&bytes).unwrap()).unwrap();
        let performance = onpu_from_material(&material).unwrap();
        check(
            format!("layers_{name}"),
            serde_json::to_vec(&performance).unwrap(),
        );
        let composed = onpu_from_work_bytes(bytes);
        let song: Onpu = serde_json::from_slice(&composed).unwrap();
        assert_eq!(song.layers[0].origin.rule, SONG_RULE, "{name}");
        assert_eq!(song.provenance, performance.provenance, "{name}");
        Synth::new(&song).unwrap();
        check(name.into(), composed);
    }
    assert!(stale.is_empty(), "stale Onpu fixtures: {stale:?}");
}
