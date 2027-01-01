use inku_score::Score;
use serde_json::{Value, json};

#[test]
fn fade_needs_a_single_non_point_in_both_scopes() {
    let mark = json!({"primitive":"line","fade_within":"outward","stroke_width":[0.03,0.05]});
    for nested in [false, true] {
        let read = |m: Value, version: &str| -> Score {
            let body = json!({"version":version,"instructions":[m]});
            serde_json::from_value(if nested{json!({"version":version,"instructions":[{"primitive":"square"}],"object_templates":[{"instruction_index":0,"aspect":[1,1],"body":body}]})}else{body}).unwrap()
        };
        assert!(
            read(mark.clone(), "0.29.0")
                .validate_schema_edition()
                .is_ok()
        );
        assert!(
            read(mark.clone(), "0.28.0")
                .validate_schema_edition()
                .unwrap_err()
                .contains("fade_within")
        );
        for mut m in [
            json!({"primitive":"point"}),
            json!({"primitive":"line","arrangement":{"count":2}}),
            json!({"primitive":"line","arrangement":{"count":1,"group_size":2}}),
            json!({"primitive":"line","arrangement":{"count":1,"fade":"outward"}}),
        ] {
            m["fade_within"] = json!("left_to_right");
            assert!(
                read(m, "0.29.0")
                    .validate_schema_edition()
                    .unwrap_err()
                    .contains("fade_within")
            );
        }
    }
}
