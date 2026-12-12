//! T-TAB-1 (scales), T-TAB-2 (rhythms), and the mapping's voices.

use std::collections::BTreeSet;

use inku_onpu::voices_asset;
use inku_onpu_compose::tables::{HARMONIES, REGIONS, TRADITIONS};
use inku_onpu_compose::{
    MAPPING_SCHEMA, RHYTHMS_SCHEMA, SCALES_SCHEMA, mapping_asset, rhythms_asset, scales_asset,
};

/// T-TAB-1: each scale starts at 0, ascends, stays below 1200; ids are
/// unique; tradition, region and harmony are from the fixed lists; every
/// named degree (stable, colour, cadence, centre, finals, ascent, descent,
/// inflection) is a degree of the scale; the paired-tuning beat is only on
/// Balinese rows; every row names its source.
#[test]
fn t_tab_1_scales_are_well_formed() {
    let asset = scales_asset();
    assert_eq!(asset.schema, SCALES_SCHEMA);
    // The eighteen of S1 and the 49 of S6c.
    assert_eq!(asset.scales.len(), 67);
    let mut ids = BTreeSet::new();
    for scale in &asset.scales {
        let id = &scale.id;
        assert!(ids.insert(id.as_str()), "duplicate {id}");
        let cents = &scale.degrees_cents;
        assert!(cents.len() >= 2, "{id}");
        assert_eq!(cents[0], 0.0, "{id}");
        assert!(cents.windows(2).all(|pair| pair[0] < pair[1]), "{id}");
        assert!(cents.iter().all(|&c| c.is_finite() && c < 1200.0), "{id}");
        assert!(TRADITIONS.contains(&scale.tradition.as_str()), "{id}");
        assert!(REGIONS.contains(&scale.region.as_str()), "{id}");
        assert!(HARMONIES.contains(&scale.harmony.as_str()), "{id}");
        let n = cents.len();
        let in_range = |degrees: &[u8]| degrees.iter().all(|&degree| usize::from(degree) < n);
        assert!(
            !scale.stable_degrees.is_empty() && in_range(&scale.stable_degrees),
            "{id}"
        );
        assert!(
            !scale.color_degrees.is_empty() && in_range(&scale.color_degrees),
            "{id}"
        );
        assert!(usize::from(scale.cadence_degree) < n, "{id}");
        for optional in [
            &scale.center_degrees,
            &scale.phrase_finals,
            &scale.ascending,
            &scale.descending,
        ]
        .into_iter()
        .flatten()
        {
            assert!(in_range(optional), "{id}");
        }
        for inflection in scale.inflections.iter().flatten() {
            assert!(usize::from(inflection.degree) < n, "{id}");
            let [low, high] = inflection.range_cents;
            assert!(low <= 0 && 0 <= high && low < high, "{id}");
        }
        if let Some(beat) = scale.pair_beat_hz {
            assert_eq!(scale.tradition, "balinese", "{id}: a paired-tuning beat");
            assert!(beat > 0.0 && beat < 20.0, "{id}");
        }
        assert!(
            !scale.note.ja.trim().is_empty() && !scale.note.en.trim().is_empty(),
            "{id}"
        );
        assert!(
            !scale.name.ja.trim().is_empty() && !scale.name.en.trim().is_empty(),
            "{id}"
        );
    }
    // S6c: the first eighteen stay first, in their order (the modes side
    // draws over them as before); every later scale is a variant of one
    // of them; a scale with chords names a class with progressions.
    let originals: Vec<&str> = asset
        .scales
        .iter()
        .filter(|scale| scale.variant_of.is_none())
        .map(|scale| scale.id.as_str())
        .collect();
    assert_eq!(originals.len(), 18);
    assert!(
        asset.scales[..18]
            .iter()
            .all(|scale| scale.variant_of.is_none())
    );
    let progressions = &mapping_asset().harmony.progressions;
    for scale in &asset.scales {
        if let Some(original) = &scale.variant_of {
            assert!(originals.contains(&original.as_str()), "{}", scale.id);
        }
        if let Some(chords) = &scale.chords {
            assert!(chords.weight_milli > 0, "{}", scale.id);
            assert!(
                progressions
                    .get(&chords.class)
                    .is_some_and(|list| !list.is_empty()),
                "{}",
                scale.id
            );
            assert_ne!(scale.harmony, "none", "{}", scale.id);
        }
    }
}

/// T-TAB-2: onsets and every other pulse position are below `pulses`; the
/// groups add up to `pulses`; strokes name each pulse once.
#[test]
fn t_tab_2_rhythms_are_well_formed() {
    let asset = rhythms_asset();
    assert_eq!(asset.schema, RHYTHMS_SCHEMA);
    let mut ids = BTreeSet::new();
    for rhythm in &asset.rhythms {
        let id = &rhythm.id;
        assert!(ids.insert(id.as_str()), "duplicate {id}");
        assert!(rhythm.pulses > 0, "{id}");
        assert!(TRADITIONS.contains(&rhythm.tradition.as_str()), "{id}");
        let below = |positions: &[u32]| {
            positions.iter().all(|&pulse| pulse < rhythm.pulses)
                && positions.windows(2).all(|pair| pair[0] < pair[1])
        };
        for positions in [&rhythm.onsets, &rhythm.accent, &rhythm.empty]
            .into_iter()
            .flatten()
        {
            assert!(below(positions), "{id}");
        }
        for positions in rhythm.layers.iter().flat_map(|layers| layers.values()) {
            assert!(below(positions), "{id}");
        }
        for positions in rhythm.interlock.iter().flatten() {
            assert!(below(positions), "{id}");
        }
        if let Some(groups) = &rhythm.groups {
            assert!(groups.iter().all(|&group| group > 0), "{id}");
            assert_eq!(groups.iter().sum::<u32>(), rhythm.pulses, "{id}");
        }
        if let Some(strokes) = &rhythm.strokes {
            assert_eq!(strokes.len(), rhythm.pulses as usize, "{id}");
        }
        assert!(
            !rhythm.note.ja.trim().is_empty() && !rhythm.note.en.trim().is_empty(),
            "{id}"
        );
    }
}

/// Every voice the mapping names is a row of the voices table.
#[test]
fn mapping_names_only_voices_of_the_voices_table() {
    let mapping = mapping_asset();
    assert_eq!(mapping.schema, MAPPING_SCHEMA);
    let voices: BTreeSet<&str> = voices_asset()
        .voices
        .iter()
        .map(|voice| voice.id.as_str())
        .collect();
    let named = mapping
        .weight_voice
        .values()
        .map(String::as_str)
        .chain(mapping.background_drone.values().flat_map(|drone| {
            std::iter::once(drone.voice_id.as_str())
                .chain(drone.alternates.iter().map(String::as_str))
        }))
        .chain(mapping.vocal_alternates.iter().flat_map(|(voice, more)| {
            std::iter::once(voice.as_str()).chain(more.iter().map(String::as_str))
        }))
        .chain(mapping.shepard_voices.iter().map(String::as_str))
        .chain(
            mapping
                .presence_voice
                .values()
                .flatten()
                .map(String::as_str),
        );
    for voice in named {
        assert!(voices.contains(voice), "{voice}");
    }
}

/// The synthesizer's copy of the voices table digest (it has no SHA-256) is
/// the digest of the embedded bytes; an edit of the table must update it.
#[test]
fn the_synthesizer_knows_the_voices_table_digest() {
    assert_eq!(
        inku_onpu::VOICES_ASSET_SHA256,
        inku_onpu_compose::voices_asset_sha256_hex()
    );
}
