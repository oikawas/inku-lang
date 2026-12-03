//! The okugaki rules against the shared fixture.

use serde_json::{Value, json};

fn answer(request: Value) -> Value {
    serde_json::from_slice(&inku_app_logic::saved_work(
        serde_json::to_vec(&request).unwrap(),
    ))
    .unwrap()
}

#[test]
fn fact_sheet_cases_match_the_fixture() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/colophon-fact-sheet.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let got = answer(json!({
            "action": "colophon_fact_sheet",
            "nodes": case["nodes"],
            "edges": case["edges"],
        }));
        if std::env::var("PRINT_CASES").is_ok() {
            println!("CASE {}", got["fact_sheet"]);
            continue;
        }
        assert_eq!(got["outcome"], "ok", "{}", case["name"]);
        assert_eq!(got["fact_sheet"], case["fact_sheet"], "{}", case["name"]);
    }
}

#[test]
fn request_keeps_only_the_prefix() {
    let sheet = json!({"generations": [{"node_id": "a"}, {"node_id": "b"}, {"node_id": "c"}]});
    let got = answer(json!({
        "action": "colophon_request", "fact_sheet": sheet, "index": 1,
        "prior_observations": ["one", "two"],
    }));
    assert_eq!(got["request"]["generation_index"], 1);
    assert_eq!(
        got["request"]["known_generations"],
        json!([{"node_id": "a"}, {"node_id": "b"}])
    );
    assert_eq!(got["request"]["prior_observations"], json!(["one"]));
    assert_eq!(got["request"]["current"], json!({"node_id": "b"}));
}

#[test]
fn first_person_and_warnings() {
    let say = |text: &str, language: &str| {
        answer(json!({"action": "colophon_first_person", "text": text, "language": language}))["text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(say("  円が見える ", "ja"), "私には、円が見える");
    assert_eq!(say("わたしは円を見た", "ja"), "わたしは円を見た");
    assert_eq!(
        say("", "en"),
        "I see no visible difference could be identified."
    );
    assert_eq!(say("My eyes follow it", "en"), "My eyes follow it");
    assert_eq!(say("a circle", "en"), "I see a circle");
    assert_eq!(
        say(
            "画像は現世代です。見える物理だけを読んでください。\u{1f}円",
            "ja"
        ),
        "私には、円"
    );
    let warn =
        answer(json!({"action": "colophon_warnings", "body": "最高の 8点", "language": "ja"}));
    assert_eq!(
        warn["warnings"],
        json!(["evaluation_word:最高", "numeric_evaluation"])
    );
}

#[test]
fn bad_requests_are_refused() {
    assert_eq!(
        answer(json!({"action": "colophon_fact_sheet", "nodes": [], "edges": []}))["outcome"],
        "refused"
    );
    assert_eq!(
        answer(json!({"action": "colophon_warnings", "language": "ja"}))["outcome"],
        "refused"
    );
}
