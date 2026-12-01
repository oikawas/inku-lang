//! Shared cases use a snapshot produced by a real image-to-DDL execution.
use inku_app_logic::{
    compile_and_render_svg_limited, render_saved, render_saved_svg_limited,
    render_saved_with_svg_limit, saved_work_bytes,
};
use serde_json::{Value, json};

fn ask(input: &Value) -> Value {
    serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(input).unwrap())).unwrap()
}

#[test]
fn limited_saved_and_compile_entries_use_real_fixture() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/svg-refusal-cases.json"
    ))
    .unwrap();
    let request = &fixture["cases"][0]["request"];
    let snapshot = &request["snapshot"];
    let config = &snapshot["config"];
    let payload = &request["input"]["payload"];
    let mut render_options = payload["options"].clone();
    for field in ["render_seed", "composition_seed"] {
        if let Some(value) = render_options[field].as_str() {
            render_options[field] = json!(value.parse::<u64>().unwrap());
        }
    }
    let saved = json!({"request": {"score":snapshot["delivery"]["score"], "options":render_options},
        "hard_policy":config["compiler"]["hard_resource_policy"],
        "operational_budget":config["compiler"]["operational_resource_budget"], "clip":payload["clip"]});
    let saved_bytes = serde_json::to_vec(&saved).unwrap();
    let old: Value = serde_json::from_slice(&render_saved(saved_bytes.clone())).unwrap();
    let svg = old["svg"].as_str().unwrap_or_else(|| panic!("{old}"));
    assert_eq!(svg.len(), 3040);
    let compile = json!({"document":snapshot["document"], "definitions":config["definitions"],
        "compiler":config["compiler"], "options":payload["options"], "clip":payload["clip"]});
    let compile_bytes = serde_json::to_vec(&compile).unwrap();
    let baseline = compile_and_render_svg_limited(compile_bytes.clone(), 32 << 20);
    assert_eq!(baseline.svg.as_deref(), Some(svg));
    for limit in [svg.len(), svg.len() - 1] {
        let (bytes, separated) = render_saved_with_svg_limit(saved_bytes.clone(), limit);
        let native = render_saved_svg_limited(saved_bytes.clone(), limit as u64);
        assert_eq!(native.json_bytes, bytes);
        assert_eq!(native.svg, separated);
        let compiled = compile_and_render_svg_limited(compile_bytes.clone(), limit as u64);
        if limit == svg.len() {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            value["svg"] = json!(separated.unwrap());
            assert_eq!(value, old);
            assert_eq!(compiled.svg, baseline.svg);
            assert_eq!(compiled.json_bytes, baseline.json_bytes);
        } else {
            for (result, output) in [(bytes, separated), (compiled.json_bytes, compiled.svg)] {
                assert!(output.is_none());
                let error: Value = serde_json::from_slice(&result).unwrap();
                assert_eq!(error["error"], "svg_output_too_large");
                assert_eq!(error["limit_bytes"], limit);
                assert_eq!(error["measured"], "final");
                assert!(error["message"].is_string());
            }
        }
    }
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
