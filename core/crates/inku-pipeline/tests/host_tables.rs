//! The host tables and policies the core answers (K1, K4, K7): each fixture case
//! holds a request and the `result` the host's current table gives for it.
//! The expected values are written by hand from the Server's Python sources.

use inku_pipeline::composition_rules::composition_rules_json;
use inku_pipeline::provider_wire::provider_wire_json;
use serde_json::Value;

const FIXTURES: [&str; 1] = [include_str!("fixtures/declared-canvas-ratio.json")];

#[test]
fn fixtures_agree_with_the_core() {
    let mut count = 0;
    for text in FIXTURES {
        let fixture: Value = serde_json::from_str(text).expect("fixture parses");
        assert_eq!(fixture["schema"], "inku.host-table-cases.v1");
        let entry = fixture["entry"].as_str().expect("entry");
        for case in fixture["cases"].as_array().expect("cases") {
            let id = case["id"].as_str().expect("id");
            let request = serde_json::to_vec(&case["request"]).expect("request");
            let answer = match entry {
                "composition_rules" => composition_rules_json(&request),
                "provider_wire" => provider_wire_json(&request),
                other => panic!("unknown entry {other}"),
            };
            let answer: Value = serde_json::from_slice(&answer).expect("answer parses");
            assert_eq!(answer["outcome"], "ok", "{entry} {id}: {answer}");
            assert_eq!(answer["result"], case["result"], "{entry} {id}");
            count += 1;
        }
    }
    assert!(count > 0);
}
