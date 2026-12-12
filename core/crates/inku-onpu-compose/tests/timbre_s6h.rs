//! S6h (the author's seventh listening): under the waves the paper grain
//! is silent (its steady band filled the troughs between the waves: the
//! author heard noise in them that was not the sea); every other work keeps
//! it.

use inku_onpu_compose::compose::GRAIN_SILENT_CDB;
use inku_onpu_compose::{OnpuMaterial, mapping_asset, onpu_from_material};

const MATERIALS: [&str; 12] = [
    include_str!("fixtures/materials/w01.json"),
    include_str!("fixtures/materials/w02.json"),
    include_str!("fixtures/materials/w03.json"),
    include_str!("fixtures/materials/w04.json"),
    include_str!("fixtures/materials/w05.json"),
    include_str!("fixtures/materials/w06.json"),
    include_str!("fixtures/materials/w07.json"),
    include_str!("fixtures/materials/w08.json"),
    include_str!("fixtures/materials/w09.json"),
    include_str!("fixtures/materials/w10.json"),
    include_str!("fixtures/materials/w11.json"),
    include_str!("fixtures/materials/w12.json"),
];

/// The paper grain sounds at its mapped level except in a work with the
/// waves, where its layer stays (the ids and the layers sounding at once do
/// not move) at the floor. Both happen among the twelve works.
#[test]
fn the_paper_grain_is_silent_under_the_waves() {
    let waves = mapping_asset().nature.kinds["waves"].waves.clone().unwrap();
    assert!(waves.silences_grain);
    let (mut hushed, mut kept) = (0, 0);
    for text in MATERIALS {
        let material: OnpuMaterial = serde_json::from_str(text).unwrap();
        let onpu = onpu_from_material(&material).unwrap();
        let grain: Vec<_> = onpu
            .layers
            .iter()
            .filter(|layer| layer.origin.rule == "ground.tooth")
            .collect();
        assert_eq!(grain.len(), 1);
        let under_waves = onpu
            .layers
            .iter()
            .any(|layer| layer.voice_id == waves.foam_voice_id);
        if under_waves {
            assert_eq!(grain[0].gain_cdb, GRAIN_SILENT_CDB);
            hushed += 1;
        } else {
            assert_eq!(grain[0].gain_cdb, onpu.space.tooth_noise_cdb);
            kept += 1;
        }
    }
    assert!(hushed > 0 && kept > 0, "{hushed} {kept}");
}
