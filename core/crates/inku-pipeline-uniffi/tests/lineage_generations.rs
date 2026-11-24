#[test]
fn lineage_fixture_passes_through_uniffi() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/lineage-generations.json"
    ))
    .unwrap();
    let case = cases
        .iter()
        .find(|case| case["name"] == "multiple_tree_maxima")
        .unwrap();
    let output =
        inku_pipeline_uniffi::lineage_generations(serde_json::to_vec(&case["input"]).unwrap());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output).unwrap(),
        case["expected"]
    );
}
