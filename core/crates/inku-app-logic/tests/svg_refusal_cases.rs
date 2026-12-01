//! Shared cases use a snapshot produced by a real image-to-DDL execution.
use inku_app_logic::saved_work_bytes;
use serde_json::{Value, json};

fn ask(input: &Value) -> Value {
    serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(input).unwrap())).unwrap()
}

#[test]
fn shared_svg_refusal_cases() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/svg-refusal-cases.json"
    ))
    .unwrap();
    assert_eq!(fixture["schema"], "inku.svg-refusal-cases.v1");
    for case in fixture["cases"].as_array().unwrap() {
        let request = &case["request"];
        let output = ask(request);
        assert_eq!(output["outcome"], "ok", "{}: {output}", case["id"]);
        match case["id"].as_str().unwrap() {
            "final-too-large" => {
                let envelope = &output["envelope"];
                assert_eq!(envelope["kind"], "output");
                assert_eq!(envelope["payload"]["svg_refusal"], case["expected"]);
                assert_eq!(
                    envelope["payload"]["result"]["snapshot"],
                    request["snapshot"]
                );
                assert!(output["svg"].is_null());
                let restored = ask(
                    &json!({"action":"pipeline_view", "snapshot":request["snapshot"],
                    "host_facts":{"svg_refusal":case["expected"]}}),
                );
                assert_eq!(restored["view"], envelope["payload"]["view"]);
                assert_eq!(restored["next"], envelope["payload"]["next"]);
            }
            "within-limit" => {
                assert_eq!(output["envelope"]["kind"], "output");
                assert!(output["envelope"]["payload"]["svg_refusal"].is_null());
                assert!(output["svg"].as_str().unwrap().starts_with("<svg"));
                assert_eq!(
                    output["envelope"]["payload"]["result"]["snapshot"]["phase"]["tag"],
                    "completed"
                );
            }
            "legacy-name" => {
                assert_eq!(output["view"]["reason"], "svg_output_too_large");
                assert_eq!(output["next"]["kind"], "stopped");
            }
            _ => panic!("unknown case"),
        }
    }
}
