//! T-TAB-3: the voices table.

use std::collections::BTreeSet;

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
