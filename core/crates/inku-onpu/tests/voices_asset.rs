//! T-TAB-3: the voices table.

use std::collections::BTreeSet;

use inku_onpu::loudness::measured_level_cdb;
use inku_onpu::{VOICES_SCHEMA, VoiceAlgorithm, voices_asset};

/// Every voice names one of the ten methods, takes exactly that method's
/// parameters, each in its range, and the ids are unique.
#[test]
fn t_tab_3_voices_use_the_ten_methods_with_parameters_in_range() {
    let asset = voices_asset();
    assert_eq!(asset.schema, VOICES_SCHEMA);
    let mut ids = BTreeSet::new();
    for voice in &asset.voices {
        assert!(ids.insert(voice.id.as_str()), "duplicate {}", voice.id);
        assert!(VoiceAlgorithm::ALL.contains(&voice.algorithm));
        voice.validate().unwrap();
        assert!(!voice.note.trim().is_empty(), "{}", voice.id);
    }
    // The first table already has a voice of each method.
    let used: BTreeSet<VoiceAlgorithm> = asset.voices.iter().map(|voice| voice.algorithm).collect();
    assert_eq!(used.len(), VoiceAlgorithm::ALL.len());
}

/// S6a: every voice's `level_cdb` is what `measured_level_cdb` measures now
/// (the synthesizer's power for the voice's reference notes over the
/// loudness estimate's). Change a voice's sound and this names the new
/// value; the synthesizer is deterministic, so every host measures the same.
#[test]
fn every_voice_level_is_its_measurement() {
    let asset = voices_asset();
    let measured: Vec<(String, i32, i32)> = std::thread::scope(|scope| {
        let handles: Vec<_> = asset
            .voices
            .iter()
            .map(|voice| {
                scope.spawn(move || {
                    (
                        voice.id.clone(),
                        voice.level_cdb,
                        measured_level_cdb(asset, &voice.id),
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect()
    });
    let wrong: Vec<String> = measured
        .iter()
        .filter(|(_, stored, now)| stored != now)
        .map(|(id, stored, now)| format!("{id}: {stored} → {now}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "measure the levels again:\n{}",
        wrong.join("\n")
    );
}
