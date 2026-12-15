//! Frozen direct and compact Scores from the v4 compiler. The source is
//! a fixture key only. A v5 drawing no longer accepts these relations.
pub fn saved(source: &str) -> inku_score::Score {
    let cases: std::collections::BTreeMap<String, serde_json::Value> =
        serde_json::from_str(include_str!("score-v4-relations.json")).unwrap();
    inku_score::read_saved_score_json(&serde_json::to_vec(&cases[source]).unwrap()).unwrap()
}
