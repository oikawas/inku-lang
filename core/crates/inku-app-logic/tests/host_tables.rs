//! The host tables and policies the core answers (K1, K4, K7): each fixture case
//! holds a request and the `result` the host's current table gives for it.
//! The expected values are written by hand from the Server's Python sources.

use inku_pipeline::composition_rules::composition_rules_json;
use inku_pipeline::provider_wire::provider_wire_json;
use serde_json::{Value, json};

const FIXTURES: [&str; 8] = [
    include_str!("../../inku-pipeline/tests/fixtures/declared-canvas-ratio.json"),
    include_str!("../../inku-pipeline/tests/fixtures/derivation-kinds.json"),
    include_str!("../../inku-pipeline/tests/fixtures/description-lock.json"),
    include_str!("../../inku-pipeline/tests/fixtures/effect-table.json"),
    include_str!("../../inku-pipeline/tests/fixtures/shipping-defaults.json"),
    include_str!("../../inku-pipeline/tests/fixtures/settings-rules.json"),
    include_str!("../../inku-pipeline/tests/fixtures/color-catalogs.json"),
    include_str!("../../inku-pipeline/tests/fixtures/batch-lines.json"),
];

fn ask(entry: &str, request: &Value) -> Value {
    let bytes = serde_json::to_vec(request).expect("request");
    let answer = match entry {
        "composition_rules" => composition_rules_json(&bytes),
        "provider_wire" => provider_wire_json(&bytes),
        "shipping_defaults" => {
            let map = request.as_object().expect("request object");
            let action = map["action"].as_str().expect("action");
            let answered = inku_app_logic::shipping_defaults::answer(action, map)
                .expect("a shipping defaults action");
            return answered.unwrap_or_else(
                |refused| json!({"outcome": "refused", "code": refused.code, "reason": refused.reason}),
            );
        }
        other => panic!("unknown entry {other}"),
    };
    serde_json::from_slice(&answer).expect("answer parses")
}

/// The answer's own members: `result` of the composition rules, and the
/// members after `schema` and `outcome` of the provider wire.
fn payload(entry: &str, mut answer: Value) -> Value {
    if entry == "composition_rules" {
        return answer["result"].take();
    }
    let members = answer.as_object_mut().expect("object");
    members.remove("schema");
    members.remove("outcome");
    answer
}

#[test]
fn fixtures_agree_with_the_core() {
    let mut count = 0;
    for text in FIXTURES {
        let fixture: Value = serde_json::from_str(text).expect("fixture parses");
        assert_eq!(fixture["schema"], "inku.host-table-cases.v1");
        let entry = fixture["entry"].as_str().expect("entry");
        for case in fixture["cases"].as_array().expect("cases") {
            let id = case["id"].as_str().expect("id");
            let answer = ask(entry, &case["request"]);
            let outcome = case["outcome"].as_str().unwrap_or("ok");
            assert_eq!(answer["outcome"], outcome, "{entry} {id}: {answer}");
            if outcome == "refused" {
                if let Some(code) = case.get("code") {
                    assert_eq!(&answer["code"], code, "{entry} {id}");
                }
                if let Some(reason) = case.get("reason") {
                    assert_eq!(&answer["reason"], reason, "{entry} {id}");
                }
            } else if let Some(at) = case.get("at") {
                let payload = payload(entry, answer);
                for (pointer, expected) in at.as_object().expect("at") {
                    assert_eq!(
                        payload.pointer(pointer),
                        Some(expected),
                        "{entry} {id} {pointer}"
                    );
                }
                if let Some(lengths) = case.get("map_lengths") {
                    for (pointer, expected) in lengths.as_object().expect("map lengths") {
                        let object = payload
                            .pointer(pointer)
                            .and_then(Value::as_object)
                            .expect("map");
                        assert_eq!(
                            object.len() as u64,
                            expected.as_u64().unwrap(),
                            "{entry} {id} {pointer}"
                        );
                    }
                }
            } else {
                assert_eq!(payload(entry, answer), case["result"], "{entry} {id}");
            }
            count += 1;
        }
    }
    assert!(count > 0);
}

#[test]
fn only_two_derivations_reread_unchanged_descriptions() {
    let table = payload(
        "composition_rules",
        ask("composition_rules", &json!({"action": "derivation_kinds"})),
    );
    let kinds = table["kinds"].as_array().expect("kinds");
    let mut rereading = std::collections::BTreeSet::new();
    for kind in kinds {
        if kind["rereads_unchanged"].as_bool().expect("boolean") {
            rereading.insert(kind["kind"].as_str().expect("kind"));
        }
    }
    assert_eq!(
        rereading,
        ["composition_form_change", "model_comparison"].into()
    );
}

/// Every effect the core knows answers, and `effect_list` is those answers.
#[test]
fn effect_list_holds_every_effect_once() {
    let list = payload(
        "provider_wire",
        ask("provider_wire", &json!({"action": "effect_list"})),
    );
    let effects = list["effects"].as_array().expect("effects");
    assert_eq!(effects.len(), 17);
    let mut tags = std::collections::BTreeSet::new();
    for effect in effects {
        let tag = effect["tag"].as_str().expect("tag");
        assert!(tags.insert(tag), "{tag} twice");
        let single = payload(
            "provider_wire",
            ask(
                "provider_wire",
                &json!({"action": "effect_info", "tag": tag}),
            ),
        );
        assert_eq!(&single, effect, "{tag}");
    }
    for stage in inku_pipeline::prompts::LlmStage::ALL {
        assert!(
            tags.contains(stage.action_name()),
            "{}",
            stage.action_name()
        );
    }
}

/// The effects that send images are the ones the ChatGPT policy names.
#[test]
fn image_effects_agree_with_the_chatgpt_policy() {
    let constants: Value = serde_json::from_slice(&inku_pipeline::model_catalog::model_catalog_json(
        br#"{"schema":"inku.model-catalog-request.v1","action":"sign_in_auth_constants","service":"chatgpt"}"#,
    ))
    .expect("constants");
    let mut policy: Vec<&str> = constants["image_effects"]
        .as_array()
        .expect("image_effects")
        .iter()
        .map(|tag| tag.as_str().expect("tag"))
        .collect();
    policy.sort_unstable();
    let mut table: Vec<&str> = inku_pipeline::prompts::LlmStage::ALL
        .into_iter()
        .filter(|stage| stage.with_images())
        .map(|stage| stage.action_name())
        .collect();
    table.sort_unstable();
    assert_eq!(policy, table);
}

#[test]
fn authority_commit_check_matches_the_shared_fixture() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/authority-commit-check.json"
    ))
    .expect("fixture");
    let cases = fixture["cases"].as_array().expect("cases");
    assert!(cases.len() > 60);
    for case in cases {
        let bytes = serde_json::to_vec(&case["request"]).expect("request");
        let answer: Value = serde_json::from_slice(&inku_app_logic::saved_work(bytes)).unwrap();
        assert_eq!(answer, case["result"], "{}", case["name"]);
    }
}

fn saved(request: &Value) -> Value {
    let bytes = serde_json::to_vec(request).expect("request");
    serde_json::from_slice(&inku_app_logic::saved_work(bytes)).expect("answer")
}

#[test]
fn provider_usage_matches_the_shared_fixture() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/provider-usage-cases.json"
    ))
    .expect("fixture");
    for case in fixture["cases"].as_array().expect("cases") {
        let mut record = Value::Null;
        for step in case["steps"].as_array().expect("steps") {
            let mut request = step.clone();
            request["action"] = json!("usage_add");
            request["provider_usage"] = record.clone();
            let answer = saved(&request);
            assert_eq!(answer["outcome"], "ok", "{}", case["name"]);
            record = answer["provider_usage"].clone();
        }
        let usage = if record.is_null() { json!({}) } else { record };
        assert_eq!(
            if usage.as_object().unwrap().is_empty() {
                Value::Null
            } else {
                usage.clone()
            },
            case["provider_usage"],
            "{}",
            case["name"]
        );
        let totals = saved(&json!({"action": "usage_totals", "provider_usage": usage}));
        for (key, expected) in case["totals"].as_object().expect("totals") {
            assert_eq!(&totals[key], expected, "{} {key}", case["name"]);
        }
    }
    let unnamed = saved(
        &json!({"action": "usage_add", "stage": "colors", "used": null,
        "send_action": 7}),
    );
    assert_eq!(
        (&unnamed["outcome"], &unnamed["code"]),
        (&json!("refused"), &json!("invalid"))
    );
    for case in fixture["prompt_cases"].as_array().expect("prompt cases") {
        assert_eq!(saved(&case["request"]), case["result"], "{}", case["name"]);
    }
    let incomplete = saved(&json!({"action": "system_prompt_record", "send": {
        "tag": "generate_title", "identity": {"attempt": "1"},
        "payload": {"prompt": {"system": "s"}}}}));
    assert_eq!(incomplete["code"], "prompt_incomplete");
}
