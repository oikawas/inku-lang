//! Real core execution snapshots shared with hosts, through the existing JSON action.
use inku_app_logic::saved_work_bytes;
use serde_json::{Value, json};

fn ask(request: Value) -> Value {
    serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(&request).unwrap())).unwrap()
}

#[test]
fn step_and_saved_view_agree_on_the_same_snapshot_and_facts() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/pipeline-view-execution.json"
    ))
    .unwrap();
    let step = &fixture["failed_step"]["payload"];
    let request = json!({"action":"pipeline_view", "snapshot":step["result"]["snapshot"],
        "host_facts":{"provider_failure":step["view"]["provider_observation"]}});
    let standalone = ask(request);
    assert_eq!(standalone["outcome"], "ok", "{standalone}");
    assert_eq!(standalone["view"], step["view"]);
    assert_eq!(standalone["next"], step["next"]);
}

#[test]
fn pending_provider_never_sends_until_host_facts_are_known() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/pipeline-view-execution.json"
    ))
    .unwrap();
    let snapshot = &fixture["pending_snapshot"];
    let unknown = ask(json!({"action":"pipeline_view", "snapshot":snapshot}));
    assert_eq!(unknown["next"]["kind"], "host_facts_required");
    assert!(
        unknown["next"]["needs"]
            .as_array()
            .unwrap()
            .contains(&json!("send_mark"))
    );
    let send = ask(json!({"action":"pipeline_view", "snapshot":snapshot,
        "host_facts":{"svg_refusal":false,"send_mark":false}}));
    assert_eq!(send["next"]["kind"], "send");
    let cancel = ask(json!({"action":"pipeline_view", "snapshot":snapshot,
        "host_facts":{"svg_refusal":false,"send_mark":true}}));
    assert_eq!(cancel["next"]["kind"], "cancel_interrupted_send");
}
