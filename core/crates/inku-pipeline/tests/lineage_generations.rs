use inku_pipeline::lineage_generations::lineage_generations;
use serde_json::{Value, json};

fn run(input: &Value) -> Value {
    let bytes = serde_json::to_vec(input).unwrap();
    serde_json::from_slice(&lineage_generations(&bytes)).unwrap()
}

#[test]
fn shared_lineage_fixture() {
    let cases: Vec<Value> = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/lineage-generations.json"
    ))
    .unwrap();
    for case in cases {
        assert_eq!(run(&case["input"]), case["expected"], "{}", case["name"]);
    }
}

#[test]
fn tree_members_can_be_ancestors_and_empty_trees_have_a_maximum_of_one() {
    assert_eq!(
        run(&json!({
            "action": "generations", "nodes": ["b"], "edges": [{"child":"b", "parent":"a"}],
            "trees": [{"root":"a", "nodes":["a"]}, {"root":"empty","nodes":[]}]
        })),
        json!({"outcome":"ok","generations":{"a":1,"b":2},"max_generations":{"a":1,"empty":1}})
    );
}

#[test]
fn duplicate_roots_and_malformed_requests_are_invalid() {
    let result = run(&json!({
        "action":"generations", "nodes":[], "edges":[],
        "trees":[{"root":"a","nodes":[]},{"root":"a","nodes":[]}]
    }));
    assert_eq!(
        result,
        json!({"outcome":"refused", "code":"invalid","reason":"duplicate_root"})
    );
    for input in [
        b"[".as_slice(),
        br#"{"action":"other","nodes":[],"edges":[]}"#,
    ] {
        let result: Value = serde_json::from_slice(&lineage_generations(input)).unwrap();
        assert_eq!(
            result,
            json!({"outcome":"refused", "code":"invalid","reason":"invalid_request"})
        );
    }
}
