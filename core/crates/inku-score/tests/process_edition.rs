use inku_score::{Process, ScoreEdition, read_saved_score_json};
use serde_json::{Value, json};

fn read(data: &Value) -> serde_json::Result<inku_score::Score> {
    read_saved_score_json(&serde_json::to_vec(data).unwrap())
}

#[test]
fn a_score_without_a_process_keeps_its_json_and_its_edition() {
    let data = json!({"version":"0.24.0","instructions":[{"primitive":"line"}]});
    let score = read(&data).unwrap();
    assert_eq!(score.version, "0.24.0");
    assert!(!score.uses_process());
    assert!(score.validate_schema_edition().is_ok());
    let written = serde_json::to_value(&score.instructions[0]).unwrap();
    assert!(written.get("process").is_none(), "{written}");
}

#[test]
fn a_process_needs_score_025_and_reads_back() {
    for (name, process) in [
        ("scraped", Process::Scraped),
        ("reserved", Process::Reserved),
        ("restated", Process::Restated),
    ] {
        let data =
            json!({"version":"0.25.0","instructions":[{"primitive":"square","process":name}]});
        let score = read(&data).unwrap();
        assert_eq!(score.instructions[0].process, Some(process));
        assert_eq!(process.as_str(), name);
        assert!(score.uses_process());
        assert!(score.validate_schema_edition().is_ok());
        let written = serde_json::to_value(&score.instructions[0]).unwrap();
        assert_eq!(written["process"], name);

        for older in ["0.9.0", "0.24.0"] {
            let data =
                json!({"version":older,"instructions":[{"primitive":"square","process":name}]});
            let error = read(&data).unwrap_err().to_string();
            assert!(
                error.contains("process requires Score version 0.25.0"),
                "{older} {name}: {error}"
            );
        }
    }
}

#[test]
fn a_process_inside_an_object_template_body_is_refused_whatever_its_edition() {
    let body = |version: &str| {
        json!({"version":"0.25.0","instructions":[{"primitive":"square"}],
        "object_templates":[{"instruction_index":0,"aspect":[1,1],
            "body":{"version":version,"instructions":[{"primitive":"arc","process":"scraped"}]}}]})
    };
    let error = read(&body("0.24.0")).unwrap_err().to_string();
    assert!(
        error.contains("process requires Score version 0.25.0"),
        "{error}"
    );
    // The edition is read first; a body of 0.25.0 is refused for the process itself
    // (the renderer reads a process on its main route only).
    let error = read(&body("0.25.0")).unwrap_err().to_string();
    assert!(
        error.contains("object template body cannot contain process"),
        "{error}"
    );
}

#[test]
fn a_core_that_does_not_know_an_edition_refuses_the_score_instead_of_dropping_fields() {
    // A core from before Score 0.25.0 had no such edition: its version check
    // refuses the version string, so a process is never silently dropped. The
    // same check refuses any edition after this core's newest.
    assert_eq!(ScoreEdition::LATEST, ScoreEdition::V0_27);
    assert_eq!(ScoreEdition::parse("0.25.0"), Some(ScoreEdition::V0_25));
    assert_eq!(ScoreEdition::parse("0.26.0"), Some(ScoreEdition::V0_26));
    assert_eq!(ScoreEdition::parse("0.27.0"), Some(ScoreEdition::V0_27));
    assert_eq!(ScoreEdition::parse("0.28.0"), None);
    let data =
        json!({"version":"0.28.0","instructions":[{"primitive":"square","process":"scraped"}]});
    assert!(read(&data).is_err());
}
