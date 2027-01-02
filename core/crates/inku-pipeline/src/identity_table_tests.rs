use serde_json::json;

use crate::authority::VariationAuthorityState;
use crate::byte_envelope::step_owned;
use crate::focused_flow::{ack, config, envelope};
use crate::machine::{AuthoringInput, PipelineInput, PipelineSnapshot};

fn step(
    snapshot: Option<&PipelineSnapshot>,
    input: &crate::protocol::Envelope<PipelineInput>,
) -> (Vec<u8>, Option<PipelineSnapshot>) {
    let snapshot_bytes = snapshot
        .map(|state| serde_json::to_vec(state).unwrap())
        .unwrap_or_default();
    let mut wire = serde_json::to_value(input).unwrap();
    wire["payload"]["version"] = json!(1);
    let bytes = step_owned(&snapshot_bytes, &serde_json::to_vec(&wire).unwrap());
    let output: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let next = (output["kind"] == "output")
        .then(|| serde_json::from_value(output["payload"]["result"]["snapshot"].clone()).unwrap());
    (bytes, next)
}

/// Two valid definitions.
fn definitions() -> Vec<inku_ddl::MacroDefinition> {
    ["Circle", "Round"]
        .map(|heading| {
            inku_ddl::MacroDefinition::from_json(
                &json!({
                    "schema": "inku.macro-definition.v1", "namespace": "Example",
                    "heading": heading, "version": "1.0.0", "parameters": {},
                    "components": {}, "body": [{
                        "op": "emit", "binding": null, "fields": {
                            "shape": {"expr": "semantic_ref", "category": "shape", "id": "circle"},
                            "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
                            "color": {"expr": "semantic_ref", "category": "color", "id": "black"},
                            "position_x": {"expr": "exact_decimal", "value": "0.5"},
                            "position_y": {"expr": "exact_decimal", "value": "0.5"},
                            "count": {"expr": "integer", "value": 1}
                        }
                    }]
                })
                .to_string(),
            )
            .unwrap()
        })
        .to_vec()
}

/// A definition of the retired edition: its identity fails and it can migrate.
fn retired_definition() -> inku_ddl::MacroDefinition {
    let asset: serde_json::Value = serde_json::from_str(include_str!(
        "../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
    ))
    .unwrap();
    asset["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            inku_ddl::MacroDefinition::from_json(&entry["definition"].to_string()).unwrap()
        })
        .find(|definition| definition.identity().is_err())
        .expect("a retired-edition definition")
}

fn start(definitions: Vec<inku_ddl::MacroDefinition>) -> crate::protocol::Envelope<PipelineInput> {
    let mut pipeline_config = config();
    pipeline_config.macro_summaries = definitions.iter().map(|_| "a leaf".to_owned()).collect();
    pipeline_config.definitions = definitions;
    envelope(
        None,
        PipelineInput::Start {
            variation_id: "identity-table".into(),
            authoring_nonce: "identity-table-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: "ink wash ground. place one red circle at center.".into(),
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    )
}

#[test]
fn a_failing_identity_is_rejected_consistently_at_start_and_commit() {
    let good = definitions();
    let mut bad = good[0].clone();
    bad.heading = String::new();
    assert!(bad.identity().is_err());

    // Start refuses a config holding the failing definition.
    let mut with_bad = good.clone();
    with_bad.push(bad.clone());
    let (first, next) = step(None, &start(with_bad));
    assert!(next.is_none());

    // A retired-edition definition asks for its migration.
    let mut with_retired = good.clone();
    with_retired.insert(0, retired_definition());
    let (_, next) = step(None, &start(with_retired));
    assert!(next.is_none());

    // A valid config starts and takes the commit acknowledgement.
    let (bytes, started) = step(None, &start(good.clone()));
    let started = started.unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(&bytes)));
    let (bytes, committed) = step(Some(&started), &envelope(Some(&started), ack(&started)));
    assert!(committed.is_some());
    assert!(String::from_utf8_lossy(&bytes).contains(crate::prompts::HOLE_COMPLETION_PROMPT_ID));

    // The same snapshot with the failing definition sealed in answers an error.
    let mut tampered = started.clone();
    tampered.config.definitions.push(bad);
    tampered.config.macro_summaries.push("a leaf".into());
    tampered.seal().unwrap();
    let (bytes, next) = step(Some(&tampered), &envelope(Some(&tampered), ack(&started)));
    assert!(next.is_none());

    assert_eq!(first, bytes);
}
