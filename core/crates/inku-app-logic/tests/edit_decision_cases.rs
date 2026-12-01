use inku_app_logic::saved_work_bytes;
use serde_json::Value;

#[test]
fn server_author_ddl_decisions() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/edit-decision-cases.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let answer: Value = serde_json::from_slice(&saved_work_bytes(
            &serde_json::to_vec(&case["request"]).unwrap(),
        ))
        .unwrap();
        assert_eq!(answer["outcome"], "ok", "{}: {answer}", case["id"]);
        assert_eq!(answer["decision"], case["expected"], "{}", case["id"]);
    }
}

#[test]
fn omitted_and_empty_record_options_are_the_same_flat_options() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/edit-decision-cases.json"
    ))
    .unwrap();
    let mut request = fixture["cases"][0]["request"].clone();
    request["old_options"]
        .as_object_mut()
        .unwrap()
        .remove("record");
    request["new_options"]["record"] = serde_json::json!({});
    let answer: Value =
        serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(&request).unwrap())).unwrap();
    assert_eq!(answer["decision"], "commit");
}
