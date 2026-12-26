//! The frozen Onpu JSON of `inku-onpu/tests/fixtures/onpu/layers_w01..layers_w12` must be
//! what the present core composes from the twelve saved works, byte for byte
//! (Apple's CoreCheck makes the same comparison). When the render engine
//! version or the material digest moves, regenerate the fixtures with
//! `cargo run -p inku-onpu-compose --example compose < <work>.json > layers_<wNN>.json`.

use std::path::PathBuf;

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
    for input in inputs {
        let name = input.file_name().unwrap().to_str().unwrap()[..3].to_string();
        let mut expected = std::fs::read(frozen.join(format!("layers_{name}.json"))).unwrap();
        if expected.last() == Some(&b'\n') {
            expected.pop();
        }
        let composed = inku_onpu_compose::onpu_from_work_bytes(std::fs::read(&input).unwrap());
        if composed != expected {
            stale.push(name);
        }
    }
    assert!(stale.is_empty(), "stale Onpu fixtures: {stale:?}");
}
