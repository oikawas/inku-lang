//! The definitions' identities are made once for a step. A config with a
//! definition whose identity fails answers the same bytes and errors as it did
//! when each use computed its own identity (PIPE-M4). The expected digests were
//! taken from the commit before the table. The successful start snapshot
//! and the acknowledgement were refreshed for the v5 vocabulary and group syntax.
//! The acknowledgement for "at center" now carries the v7 completion request.
//! Its fourth digest was refreshed when that request's vocabulary gained the
//! technical pen, then for English polygon word order and draw and place
//! guidance. The other four byte baselines remain unchanged.

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::authority::VariationAuthorityState;
use crate::byte_envelope::step_owned;
use crate::focused_flow::{ack, config, envelope};
use crate::machine::{AuthoringInput, PipelineInput, PipelineSnapshot};

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Preserve the original byte baseline after removing only the additive D-3a
/// fields. Errors have no additive fields and remain checked as whole bytes.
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
    let mut output: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let next = (output["kind"] == "output")
        .then(|| serde_json::from_value(output["payload"]["result"]["snapshot"].clone()).unwrap());
    if next.is_some() {
        let payload = output["payload"].as_object_mut().unwrap();
        for key in ["view", "next", "render_invalidated"] {
            assert!(payload.remove(key).is_some(), "missing {key}");
        }
        (serde_json::to_vec(&output).unwrap(), next)
    } else {
        (bytes, next)
    }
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
fn a_definition_whose_identity_fails_answers_as_it_did_before_the_table() {
    let good = definitions();
    let mut bad = good[0].clone();
    bad.heading = String::new();
    assert!(bad.identity().is_err());
    let mut observed = Vec::new();

    // Start refuses a config holding the failing definition.
    let mut with_bad = good.clone();
    with_bad.push(bad.clone());
    let (bytes, next) = step(None, &start(with_bad));
    assert!(next.is_none());
    observed.push(hex(&bytes));

    // A retired-edition definition asks for its migration.
    let mut with_retired = good.clone();
    with_retired.insert(0, retired_definition());
    let (bytes, next) = step(None, &start(with_retired));
    assert!(next.is_none());
    observed.push(hex(&bytes));

    // A valid config starts and takes the commit acknowledgement.
    let (bytes, started) = step(None, &start(good.clone()));
    observed.push(hex(&bytes));
    let started = started.unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(&bytes)));
    let (bytes, committed) = step(Some(&started), &envelope(Some(&started), ack(&started)));
    observed.push(hex(&bytes));
    assert!(committed.is_some());
    assert!(String::from_utf8_lossy(&bytes).contains(crate::prompts::HOLE_COMPLETION_PROMPT_ID));

    // The same snapshot with the failing definition sealed in answers an error.
    let mut tampered = started.clone();
    tampered.config.definitions.push(bad);
    tampered.config.macro_summaries.push("a leaf".into());
    tampered.seal().unwrap();
    let (bytes, next) = step(Some(&tampered), &envelope(Some(&tampered), ack(&started)));
    assert!(next.is_none());
    observed.push(hex(&bytes));

    assert_eq!(observed, EXPECTED);
}

const EXPECTED: [&str; 5] = [
    "7865156b0519a9e5babf56110d9814376f0dc677fd8409c63e8d974ae004b73a",
    "bf25353a8d478351d3b88cbd9e2657e008696607f3e60c5eafe60c220ce85ee0",
    "98be1f10a190ebd9ff9b9c60f244e70fbefa9940c8667823441dce38561c4f80",
    "e87a46c66e9111bb426c751a5f6e0e562640711424d764af53b209cf21dae279",
    "7865156b0519a9e5babf56110d9814376f0dc677fd8409c63e8d974ae004b73a",
];
