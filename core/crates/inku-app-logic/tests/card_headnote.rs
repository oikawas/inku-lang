//! The share card's headnote line breaking against the shared fixture.

use serde_json::{Value, json};

fn answer(request: Value) -> Value {
    serde_json::from_slice(&inku_app_logic::saved_work(
        serde_json::to_vec(&request).unwrap(),
    ))
    .unwrap()
}

#[test]
fn fixture_cases_break_as_recorded() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../fixtures/card-headnote-wrap.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let mut request = json!({
            "action": "card_headnote_lines",
            "text": case["text"],
            "max_em": case["max_em"],
        });
        if let Some(limit) = case.get("max_lines") {
            request["max_lines"] = limit.clone();
        }
        let got = answer(request);
        if std::env::var("PRINT_CASES").is_ok() {
            println!(
                "CASE {}",
                json!({"lines": got["lines"], "truncated": got["truncated"]})
            );
            continue;
        }
        assert_eq!(got["outcome"], "ok", "{}", case["name"]);
        assert_eq!(got["lines"], case["lines"], "{}", case["name"]);
        assert_eq!(got["truncated"], case["truncated"], "{}", case["name"]);
    }
}

#[test]
fn refuses_bad_requests() {
    assert_eq!(
        answer(json!({"action": "card_headnote_lines", "text": "a", "max_em": 0}))["outcome"],
        "refused"
    );
    assert_eq!(
        answer(json!({"action": "card_headnote_lines", "max_em": 3}))["outcome"],
        "refused"
    );
}
