//! One representative authoring flow. This test never calls the native renderer.

use inku_score::{
    CANVAS_FORMAT_REGISTRY_ID, Color, HardResourcePolicy, OperationalResourceBudget,
    ResourceBudget, ResourceDemand, ScoreErrorPolicy, canvas_format_registry_digest,
};
use serde_json::json;

use crate::authority::{AuthoringAuthority, VariationAuthorityState};
use crate::byte_envelope::{EnvelopeLimits, step_owned};
use crate::core_boundary::{
    CatalogMode, CompilerOptions, MacroExpansionLimitsDto, ResolvedHostOptions,
    ResolvedPaletteColorDto, ResolvedPaletteDto,
};
use crate::machine::{
    AuthoringInput, ColorsConfig, CompositionConfig, CompositionRequest, DescriptionRoute,
    LawsConfig, PipelineConfig, PipelineInput, PipelinePhase, PipelineSnapshot, SketchRequest,
    SketchState, StepOutput,
};
use crate::prompts::PromptLimits;
use crate::protocol::{
    DecimalU64, EffectResult, Envelope, PROTOCOL_NAME, PROTOCOL_VERSION, ProviderFailure,
    RetryPolicy,
};

/// A host's run configuration, also what a host sends with a recomposition.
pub(crate) fn config() -> PipelineConfig {
    let white = ResolvedPaletteColorDto {
        abstract_color: Color::White,
        concrete_rgb: [255; 3],
        oklch_lightness: 1.0,
    };
    let black = ResolvedPaletteColorDto {
        abstract_color: Color::Black,
        concrete_rgb: [0; 3],
        oklch_lightness: 0.0,
    };
    let host = ResolvedHostOptions::new(
        "square",
        CANVAS_FORMAT_REGISTRY_ID,
        canvas_format_registry_digest().unwrap(),
        "default",
        CatalogMode::Default,
        Color::White,
        ResolvedPaletteDto {
            background: white,
            black,
            white,
            observations: None,
            paints: None,
        },
    )
    .unwrap();
    let budget = ResourceBudget {
        maximum: ResourceDemand {
            logical_objects: 400,
            primitive_marks: 400,
            object_templates: 64,
            maximum_per_template_primitive_marks: 240,
            maximum_resolved_count: 2000,
            template_nodes: 512,
            anchor_instances: 400,
            transform_instances: 400,
            placement_instances: 400,
            fill_instances: 400,
        },
    };
    let retry = RetryPolicy {
        max_attempts: 2,
        attempt_timeout_ms: DecimalU64::new(1000),
        total_timeout_ms: DecimalU64::new(3000),
        retry_delay_ms: DecimalU64::new(10),
    };
    PipelineConfig {
        plugin_offers: Vec::new(),
        envelope_limits: EnvelopeLimits {
            max_input_bytes: 1_000_000,
            max_snapshot_bytes: 1_000_000,
            max_output_bytes: 2_000_000,
        },
        language: inku_ddl::ResolvedInstructionLanguage::En,
        compiler: CompilerOptions {
            host,
            composition_seed: Some(DecimalU64::new(17)),
            macro_expansion_limits: MacroExpansionLimitsDto {
                max_invocations: DecimalU64::new(16),
                max_depth: DecimalU64::new(16),
                max_evaluation_steps: DecimalU64::new(1000),
                max_nodes_per_invocation: DecimalU64::new(100),
                max_total_nodes: DecimalU64::new(500),
            },
            error_policy: ScoreErrorPolicy::OmitAndContinue,
            hard_resource_policy: HardResourcePolicy {
                identity: "pipeline-fixture.v1".into(),
                budget,
            },
            operational_resource_budget: OperationalResourceBudget(budget),
        },
        definitions: vec![],
        macro_summaries: vec![],
        catalogs: vec![],
        catalog_seed: None,
        prompt_limits: PromptLimits {
            max_offered_plugins: 8,
            max_catalog_entries: 16,
            max_summary_bytes: 1024,
            max_catalog_serialized_bytes: 32768,
            max_source_bytes: 8192,
            max_response_bytes: 16384,
        },
        catalog_retry: retry,
        stage1_retry: retry,
        placement_retry: None,
        placement_reader: None,
        placement_render: None,
        reposition: None,
        hole_retry: retry,
        sketch_retry: None,
        composition: None,
        composition_retry: None,
        laws: None,
        laws_retry: None,
        colors: None,
        colors_retry: None,
        image: None,
        image_retry: None,
        description_ddl: None,
    }
}

pub(crate) fn envelope(
    snapshot: Option<&PipelineSnapshot>,
    payload: PipelineInput,
) -> Envelope<PipelineInput> {
    let sequence = snapshot.map_or(0, |state| state.sequence.get() + 1);
    Envelope {
        protocol: PROTOCOL_NAME.into(),
        version: PROTOCOL_VERSION.into(),
        kind: "input".into(),
        execution_id: snapshot.map_or_else(|| "new".into(), |state| state.execution_id.clone()),
        message_id: format!("message-{sequence}"),
        sequence: DecimalU64::new(sequence),
        payload,
    }
}

pub(crate) fn run(
    snapshot: Option<&PipelineSnapshot>,
    input: &Envelope<PipelineInput>,
) -> StepOutput {
    let snapshot_bytes = snapshot
        .map(|state| serde_json::to_vec(state).unwrap())
        .unwrap_or_default();
    let mut wire = serde_json::to_value(input).unwrap();
    wire["payload"]["version"] = json!(1);
    let bytes = step_owned(&snapshot_bytes, &serde_json::to_vec(&wire).unwrap());
    let output: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        output["kind"], "output",
        "{output}; input={}",
        wire["payload"]["tag"]
    );
    serde_json::from_value(output["payload"]["result"].clone()).unwrap()
}

pub(crate) fn run_error(
    snapshot: Option<&PipelineSnapshot>,
    input: &Envelope<PipelineInput>,
) -> serde_json::Value {
    let snapshot_bytes = snapshot
        .map(|state| serde_json::to_vec(state).unwrap())
        .unwrap_or_default();
    let mut wire = serde_json::to_value(input).unwrap();
    wire["payload"]["version"] = json!(1);
    let bytes = step_owned(&snapshot_bytes, &serde_json::to_vec(&wire).unwrap());
    let output: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(output["kind"], "error", "{output}");
    output
}

pub(crate) fn ack(state: &PipelineSnapshot) -> PipelineInput {
    let action = state.action.as_ref().unwrap();
    PipelineInput::EffectResult {
        result: EffectResult::VisibleNormalizedDdlCommitted {
            supports_place_words: false,
            identity: action.identity.clone(),
            ddl_digest: action.payload["ddl_digest"].as_str().unwrap().into(),
            revision: serde_json::from_value(
                action.payload["authority"]["next_state"]["revision"].clone(),
            )
            .unwrap(),
            authority_digest: action.payload["authority_digest"].as_str().unwrap().into(),
        },
    }
}

#[test]
fn stage1_records_the_offer_in_the_saved_config() {
    let asset: serde_json::Value = serde_json::from_str(include_str!(
        "../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
    ))
    .unwrap();
    let definition =
        inku_ddl::MacroDefinition::from_json(&asset["entries"][0]["definition"].to_string())
            .unwrap();
    let mut config = config();
    config.language = inku_ddl::ResolvedInstructionLanguage::Ja;
    config.definitions = vec![definition];
    config.macro_summaries = vec!["若葉を描く。".into()];
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "offer-record".into(),
            authoring_nonce: "offer-1".into(),
            config: Box::new(config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "｛若葉｝".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    let snapshot = run(None, &start).snapshot;
    let saved = serde_json::to_value(&snapshot.config).unwrap();
    assert_eq!(
        saved["plugin_offers"][0]["stage"],
        "generate_normalized_ddl"
    );
    assert_eq!(
        saved["plugin_offers"][0]["offer"]["offered"][0]["reason"],
        "brace"
    );
    assert_eq!(saved["plugin_offers"][0]["offer"]["omitted"], json!([]));
}

#[test]
fn direct_ddl_run_does_not_inherit_the_parent_offer() {
    let mut config = config();
    config.plugin_offers.push(crate::plugin_offer::OfferRecord {
        stage: crate::prompts::LlmStage::GenerateNormalizedDdl,
        offer: crate::plugin_offer::PluginOffer::default(),
    });
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "fresh-offer".into(),
            authoring_nonce: "new".into(),
            config: Box::new(config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: "Place a circle.".into(),
                declare_canvas: false,
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
            },
        },
    );
    assert!(run(None, &start).snapshot.config.plugin_offers.is_empty());
}

#[test]
fn canonical_macro_crosses_owned_start_and_commit() {
    let definition = inku_ddl::MacroDefinition::from_json(
        &json!({
            "schema": "inku.macro-definition.v1", "namespace": "Example", "heading": "Circle",
            "version": "1.0.0", "parameters": {}, "components": {}, "body": [{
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
    .unwrap();
    let mut selected = config();
    selected.definitions = vec![definition];
    selected.macro_summaries = vec!["A black circle at the center".into()];
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "canonical-macro".into(),
            authoring_nonce: "macro-1".into(),
            config: Box::new(selected),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: "{circle}.".into(),
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let pending = run(None, &start).snapshot;
    let committed = run(Some(&pending), &envelope(Some(&pending), ack(&pending))).snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}; {:?}",
        committed.phase,
        committed.delivery
    );
    assert!(committed.delivery.unwrap().score.is_some());
}

#[test]
fn a_saved_unit_of_the_retired_saijiki_waits_for_its_host_to_migrate_it() {
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "retired-saijiki".into(),
            authoring_nonce: "retired-saijiki-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: "place one red circle at horizontal 0.5, vertical 0.5.".into(),
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let pending = run(None, &start).snapshot;
    let committed = run(Some(&pending), &envelope(Some(&pending), ack(&pending))).snapshot;
    let document = committed.document.as_ref().unwrap();
    // A new document names the edition it is written with.
    assert_eq!(document.saijiki, inku_ddl::SAIJIKI_ASSET_ID);
    assert_eq!(
        serde_json::to_value(document).unwrap()["saijiki"],
        inku_ddl::SAIJIKI_ASSET_ID
    );

    // A document saved before the field was written with v1 and keeps its saved bytes.
    let mut retired = committed.clone();
    retired.document.as_mut().unwrap().saijiki = inku_ddl::SAIJIKI_V1_ASSET_ID.into();
    assert!(
        serde_json::to_value(retired.document.as_ref().unwrap())
            .unwrap()
            .get("saijiki")
            .is_none()
    );
    retired.snapshot_digest.clear();
    retired.snapshot_digest =
        crate::protocol::value_digest("inku.pipeline-snapshot.v1", &retired).unwrap();
    let edit = PipelineInput::CommitUserDdl {
        expected_revision: DecimalU64::new(retired.authority.revision()),
        source: "place one blue circle at horizontal 0.5, vertical 0.5.".into(),
    };
    let refused = run_error(Some(&retired), &envelope(Some(&retired), edit));
    assert_eq!(refused["payload"]["code"], "saijiki_migration_required");

    // A saved definition that only a migration makes valid is refused the same way.
    let definition = |amplitude: &str| {
        inku_ddl::MacroDefinition::from_json(
            &json!({
                "schema": "inku.macro-definition.v1", "namespace": "Saved", "heading": "Sway",
                "version": "1.0.0", "parameters": {}, "components": {}, "body": [{
                    "op": "emit", "binding": null, "fields": {
                        "shape": {"expr": "semantic_ref", "category": "shape", "id": "line"},
                        "fluctuation_amplitude":
                            {"expr": "semantic_ref", "category": "variation", "id": amplitude}
                    }
                }]
            })
            .to_string(),
        )
        .unwrap()
    };
    for (amplitude, code) in [
        ("fine", "saijiki_migration_required"),
        ("unknown", "schema_violation"),
    ] {
        let mut saved = config();
        saved.definitions = vec![definition(amplitude)];
        saved.macro_summaries = vec!["A swaying line".into()];
        let start = envelope(
            None,
            PipelineInput::Start {
                variation_id: format!("retired-definition-{amplitude}"),
                authoring_nonce: "retired-definition-1".into(),
                config: Box::new(saved),
                authority: VariationAuthorityState::new_direct_ddl(),
                authoring: AuthoringInput::DirectDdl {
                    migration_placement: None,
                    allow_placement: false,
                    source: "Saved.Sway.".into(),
                    completion_ranges: None,
                    placement_record: None,
                    laws_layers: None,
                    laws_basis: None,
                    declare_canvas: false,
                },
            },
        );
        assert_eq!(
            run_error(None, &start)["payload"]["code"],
            code,
            "{amplitude}"
        );
    }
}

#[test]
fn unresolved_qualified_macro_blocks_without_stage2_completion() {
    let mut pipeline_config = config();
    pipeline_config.language = inku_ddl::ResolvedInstructionLanguage::Ja;
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "missing-macro".into(),
            authoring_nonce: "missing-macro-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: "Nature.若葉 を置く".into(),
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let pending = run(None, &start).snapshot;
    let committed = envelope(Some(&pending), ack(&pending));
    let state = run(Some(&pending), &committed).snapshot;

    assert!(
        matches!(
            state.phase,
            PipelinePhase::NeedsUserEdit { ref reason }
                if reason == "compiler_diagnostics"
        ),
        "{:?}",
        state.phase
    );
    assert!(
        state.action.is_none(),
        "unknown Macro must not start Stage 2"
    );
    let lock = state
        .delivery
        .as_ref()
        .and_then(|delivery| delivery.compiler_lock.as_ref())
        .expect("blocked compilation retains its compiler lock");
    assert_eq!(lock["state"], "blocked_diagnostic");
    assert!(
        lock["blocking_diagnostic_identities"]
            .as_array()
            .is_some_and(|identities| !identities.is_empty()),
        "MissingLock must be represented as a blocking diagnostic"
    );
}

#[test]
fn stage1_compiler_feedback_retries_before_the_corrected_ddl_commits() {
    let description = "One quiet black circle";
    // An unknown word is now a repairable clause hole; an ownerless shared
    // action still exercises the explicit action-owner feedback.
    let rejected_ddl = "place many red circle and white square at horizontal 0.5, vertical 0.5.";
    let corrected_ddl = "place one black circle at horizontal 0.5, vertical 0.5.";
    let mut pipeline_config = config();
    pipeline_config.stage1_retry.attempt_timeout_ms = DecimalU64::new(3_000);
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "compiler-feedback".into(),
            authoring_nonce: "compiler-feedback-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: description.into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    let mut state = run(None, &start).snapshot;
    let original_action = state.action.as_ref().unwrap().identity.clone();
    let rejected = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: original_action.clone(),
                response: json!({"normalized_ddl": rejected_ddl}).to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    let rejected_output = run(Some(&state), &rejected);
    state = rejected_output.snapshot;
    assert_eq!(
        state.config.plugin_offers.len(),
        1,
        "a reissued stage replaces its offer record"
    );
    assert!(state.document.is_none() && state.delivery.is_none());
    assert!(
        rejected_output
            .events
            .iter()
            .all(|event| event.tag != "visible_ddl_ready")
    );
    assert!(rejected_output.events.iter().any(|event| {
        event.tag == "retry_scheduled" && event.payload["failure"] == "semantic_violation"
    }));
    let feedback_action = state.action.as_ref().unwrap();
    assert_eq!(feedback_action.tag, "generate_normalized_ddl");
    assert_ne!(
        feedback_action.identity.action_id,
        original_action.action_id
    );
    assert_ne!(
        feedback_action.identity.request_digest,
        original_action.request_digest
    );
    assert_eq!(feedback_action.identity.attempt, 2);
    assert_eq!(feedback_action.timeout_ms, DecimalU64::new(2_970));
    let feedback: serde_json::Value = serde_json::from_str(
        feedback_action.payload["prompt"]["message"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(feedback["description"], description);
    assert_eq!(feedback["compiler_feedback"]["rejected_ddl"], rejected_ddl);
    assert!(
        feedback_action.payload["prompt"]["system"]
            .as_str()
            .unwrap()
            .contains("name its target shape in the same instruction")
    );
    let diagnostics = feedback["compiler_feedback"]["diagnostics"]
        .as_array()
        .expect("compiler feedback must contain diagnostics");
    assert!(!diagnostics.is_empty());
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| { diagnostic["kind"].is_string() && diagnostic["span"].is_object() })
    );

    let stale = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: original_action,
                response: json!({"normalized_ddl": corrected_ddl}).to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    assert_eq!(
        run_error(Some(&state), &stale)["payload"]["code"],
        "stale_result"
    );

    let corrected = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: feedback_action.identity.clone(),
                response: json!({"normalized_ddl": corrected_ddl}).to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    state = run(Some(&state), &corrected).snapshot;
    assert!(state.document.is_none());
    assert!(state.delivery.is_none());
    let commit = state.action.as_ref().unwrap();
    assert_eq!(commit.tag, "commit_visible_normalized_ddl");
    assert_eq!(
        commit.payload["document"]["source"],
        declared(corrected_ddl)
    );
    let committed = run(Some(&state), &envelope(Some(&state), ack(&state))).snapshot;
    assert!(matches!(committed.phase, PipelinePhase::ScoreReady));
    assert_eq!(
        committed.document.as_ref().unwrap().source,
        declared(corrected_ddl)
    );
    assert!(committed.delivery.as_ref().unwrap().score.is_some());
}

#[test]
fn stage1_compiler_feedback_uses_the_shared_attempt_budget() {
    let mut pipeline_config = config();
    pipeline_config.stage1_retry.max_attempts = 2;
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "compiler-feedback-exhaustion".into(),
            authoring_nonce: "compiler-feedback-exhaustion-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "One quiet black circle".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    let mut state = run(None, &start).snapshot;
    let original_action = state.action.as_ref().unwrap().identity.clone();
    let transport_retry = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::ProviderFailed {
                identity: original_action.clone(),
                failure: ProviderFailure::TransportUnavailable,
                elapsed_ms: DecimalU64::new(20),
                read: None,
                http_status: None,
                http_message: None,
            },
        },
    );
    state = run(Some(&state), &transport_retry).snapshot;
    assert_eq!(
        state.action.as_ref().unwrap().identity.action_id,
        original_action.action_id
    );
    assert_eq!(state.action.as_ref().unwrap().identity.attempt, 2);
    let rejected = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: state.action.as_ref().unwrap().identity.clone(),
                response: json!({"normalized_ddl": "{unknown macro}."}).to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    let rejected_output = run(Some(&state), &rejected);
    state = rejected_output.snapshot;
    assert!(
        matches!(state.phase, PipelinePhase::Failed { ref reason } if reason == "stage1_failed")
    );
    assert!(state.action.is_none() && state.document.is_none() && state.delivery.is_none());
    assert!(rejected_output.events.iter().any(|event| {
        event.tag == "failed"
            && event.payload["reason"] == "semantic_violation"
            && event.payload["detail"] == "macro_resolution_missing_lock"
    }));
    assert!(
        rejected_output
            .events
            .iter()
            .all(|event| event.tag != "visible_ddl_ready"),
        "an all-omitted candidate must not enter the CAS path"
    );
}

#[test]
fn a_retrying_stage1_reports_its_attempt_and_budget() {
    // Hosts showed only elapsed time, so a timed-out first attempt looked
    // like a slow answer.
    let mut pipeline_config = config();
    pipeline_config.stage1_retry.max_attempts = 2;
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "attempt-progress".into(),
            authoring_nonce: "attempt-progress-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "One quiet black circle".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    let first = run(None, &start).snapshot;
    let failed = envelope(
        Some(&first),
        PipelineInput::EffectResult {
            result: EffectResult::ProviderFailed {
                identity: first.action.as_ref().unwrap().identity.clone(),
                failure: ProviderFailure::TransportTimeout,
                elapsed_ms: DecimalU64::new(1000),
                read: None,
                http_status: None,
                http_message: None,
            },
        },
    );
    let second = run(Some(&first), &failed).snapshot;
    let report: serde_json::Value = serde_json::from_slice(
        &crate::byte_envelope::provider_attempt_owned(&serde_json::to_vec(&second).unwrap()),
    )
    .unwrap();
    assert_eq!(
        report,
        json!({"provider_attempt": {
            "action": "generate_normalized_ddl",
            "attempt": 2,
            "max_attempts": 2,
            "delay_ms": "10",
            "timeout_ms": "1000",
        }})
    );
}

#[test]
fn an_answer_measured_past_the_attempt_deadline_is_read_within_the_total_budget() {
    // I-733 PIPE-T1: a host enforces `timeout_ms` itself, so an answer that
    // arrived a little past it was discarded and asked again.
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "late-answer".into(),
            authoring_nonce: "late-answer-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "One red square".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    let state = run(None, &start).snapshot;
    let answer = |elapsed_ms| {
        envelope(
            Some(&state),
            PipelineInput::EffectResult {
                result: EffectResult::NormalizedDdlGenerated {
                    identity: state.action.as_ref().unwrap().identity.clone(),
                    response: json!({"normalized_ddl": "place one red square at horizontal 0.5, vertical 0.5."})
                        .to_string(),
                    elapsed_ms: DecimalU64::new(elapsed_ms),
                },
            },
        )
    };
    // 1,050 ms against the attempt's 1,000 ms: read, not asked again.
    let late = run(Some(&state), &answer(1050)).snapshot;
    assert_ne!(
        late.action.as_ref().map(|action| action.tag.as_str()),
        Some("generate_normalized_ddl")
    );
    // Past the run's total 3,000 ms it is a timeout, as before.
    let over = run(Some(&state), &answer(3050)).snapshot;
    let timed_out = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::ProviderFailed {
                identity: state.action.as_ref().unwrap().identity.clone(),
                failure: ProviderFailure::TransportTimeout,
                elapsed_ms: DecimalU64::new(3050),
                read: None,
                http_status: None,
                http_message: None,
            },
        },
    );
    assert_eq!(
        serde_json::to_value(&over).unwrap(),
        serde_json::to_value(run(Some(&state), &timed_out).snapshot).unwrap()
    );
}

#[test]
fn exhausted_stage1_proposes_sealed_residual_only_after_visible_ack() {
    let source = "mystery. place one red square at horizontal 0.5, vertical 0.5.";
    let mut pipeline_config = config();
    pipeline_config.stage1_retry.max_attempts = 1;
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "sealed-residual".into(),
            authoring_nonce: "sealed-residual-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "One red square with an unresolved clause".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    let state = run(None, &start).snapshot;
    let generated = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: state.action.as_ref().unwrap().identity.clone(),
                response: json!({"normalized_ddl": source}).to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    let proposed = run(Some(&state), &generated).snapshot;
    assert!(proposed.document.is_none() && proposed.delivery.is_none());
    let commit = proposed.action.as_ref().expect("residual CAS proposal");
    assert_eq!(commit.tag, "commit_visible_normalized_ddl");
    assert_eq!(commit.payload["document"]["source"], declared(source));
    assert_eq!(commit.payload["reason"], "stage1_residual_execution");

    let committed = run(Some(&proposed), &envelope(Some(&proposed), ack(&proposed))).snapshot;
    assert!(matches!(committed.phase, PipelinePhase::ScoreReady));
    assert_eq!(
        committed.document.as_ref().unwrap().source,
        declared(source)
    );
    assert!(
        committed.action.is_none(),
        "residual adoption must not open known-hole completion"
    );
    let delivery = committed.delivery.as_ref().expect("ACKed delivery");
    assert!(delivery.semantic_digest.is_none());
    assert!(delivery.execution_pre_expansion_digest.is_some());
    assert!(delivery.effective_stage15_digest.is_some());
    assert_eq!(delivery.score.as_ref().unwrap().instructions.len(), 1);
    assert!(
        delivery.upstream_diagnostics.iter().any(|diagnostic| {
            diagnostic["reason"].is_string() && diagnostic["span"].is_object()
        })
    );
}

#[test]
fn stage1_does_not_correct_canonical_ddl_when_macro_expansion_exceeds_its_budget() {
    let definition = inku_ddl::MacroDefinition::from_json(
        &json!({
            "schema": "inku.macro-definition.v1", "namespace": "Example", "heading": "Circle",
            "version": "1.0.0", "parameters": {}, "components": {}, "body": [{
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
    .unwrap();
    let source = "{circle}. {circle}.";
    let identity = definition.identity().unwrap();
    let document = inku_ddl::NormalizedDdlDocument::new(
        source,
        inku_ddl::ResolvedInstructionLanguage::En,
        vec![
            inku_ddl::MacroLock::new(
                identity.qualified_name(),
                identity.version(),
                format!("sha256:{}", identity.full_digest_hex()),
            )
            .unwrap(),
        ],
    )
    .unwrap();
    let mut pipeline_config = config();
    pipeline_config
        .compiler
        .macro_expansion_limits
        .max_invocations = DecimalU64::new(1);
    let compiled = inku_ddl::compile_typed_ddl(
        document,
        std::slice::from_ref(&definition),
        Some(17),
        pipeline_config.compiler.macro_limits().unwrap(),
    );
    assert!(compiled.pre_expansion_canonical_bytes().is_some());
    assert!(
        !compiled
            .compiler_lock
            .as_ref()
            .is_some_and(|lock| lock.state == inku_ddl::CompilerLockState::CanonicalReady)
    );
    pipeline_config.definitions = vec![definition];
    pipeline_config.macro_summaries = vec!["A black circle at the center".into()];
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "expansion-budget".into(),
            authoring_nonce: "expansion-budget-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "Two black circles at the center".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    let state = run(None, &start).snapshot;
    let generated = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: state.action.as_ref().unwrap().identity.clone(),
                response: json!({"normalized_ddl": source}).to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    let output = run(Some(&state), &generated);
    assert!(
        matches!(output.snapshot.phase, PipelinePhase::Failed { ref reason } if reason == "stage1_failed")
    );
    assert!(
        output.snapshot.action.is_none()
            && output.snapshot.document.is_none()
            && output.snapshot.delivery.is_none()
    );
    assert!(
        output
            .events
            .iter()
            .all(|event| event.tag != "effect_requested")
    );
}

#[test]
fn only_a_new_direct_ddl_declares_the_paper_and_an_own_declaration_stays() {
    let start = |source: &str, declare_canvas: bool| {
        let state = run(
            None,
            &envelope(
                None,
                PipelineInput::Start {
                    variation_id: "direct".into(),
                    authoring_nonce: "direct-1".into(),
                    config: Box::new(config()),
                    authority: VariationAuthorityState::new_direct_ddl(),
                    authoring: AuthoringInput::DirectDdl {
                        migration_placement: None,
                        allow_placement: false,
                        source: source.into(),
                        completion_ranges: None,
                        placement_record: None,
                        laws_layers: None,
                        laws_basis: None,
                        declare_canvas,
                    },
                },
            ),
        )
        .snapshot;
        committed_source(&state)
    };
    let source = "place one black circle at horizontal 0.5, vertical 0.5.";
    // A new work's DDL declares the square paper (DDL 26).
    assert_eq!(start(source, true), declared(source));
    // A DDL from a saved work is drawn as written.
    assert_eq!(start(source, false), source);
    // A ratio the author declared stays, whatever the paper.
    let own = "Aspect ratio 16:9.\nplace one black circle at horizontal 0.5, vertical 0.5.";
    assert_eq!(start(own, true), own);
}

#[test]
fn committed_ddl_and_approved_hole_patch_share_one_replayable_path() {
    let source = "place one black circle at horizontal 0.5, vertical 0.5.";
    // Both are new works, so both declare the paper (DDL 26).
    let direct_start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "direct".into(),
            authoring_nonce: "direct-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: source.into(),
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: true,
            },
        },
    );
    let direct_pending = run(None, &direct_start).snapshot;
    assert!(direct_pending.delivery.is_none());
    assert_eq!(
        direct_pending.action.as_ref().unwrap().tag,
        "commit_visible_normalized_ddl"
    );
    let direct_ack = envelope(Some(&direct_pending), ack(&direct_pending));
    let direct = run(Some(&direct_pending), &direct_ack).snapshot;
    assert!(
        matches!(direct.phase, PipelinePhase::ScoreReady),
        "{:?}",
        direct.phase
    );

    let mut transcript = vec![envelope(
        None,
        PipelineInput::Start {
            variation_id: "described".into(),
            authoring_nonce: "description-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "One quiet black circle".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    )];
    let mut outputs = vec![run(None, &transcript[0])];
    let mut state = outputs.last().unwrap().snapshot.clone();
    let first_action = state.action.as_ref().unwrap().identity.clone();
    let retry = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::ProviderFailed {
                identity: first_action.clone(),
                failure: ProviderFailure::TransportUnavailable,
                elapsed_ms: DecimalU64::new(20),
                read: None,
                http_status: None,
                http_message: None,
            },
        },
    );
    outputs.push(run(Some(&state), &retry));
    transcript.push(retry);
    state = outputs.last().unwrap().snapshot.clone();
    assert_eq!(
        state.action.as_ref().unwrap().identity.action_id,
        first_action.action_id
    );
    assert_eq!(state.action.as_ref().unwrap().identity.attempt, 2);
    let generated = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: state.action.as_ref().unwrap().identity.clone(),
                response: json!({"normalized_ddl": source}).to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    outputs.push(run(Some(&state), &generated));
    transcript.push(generated);
    state = outputs.last().unwrap().snapshot.clone();
    assert!(state.document.is_none() && state.delivery.is_none());
    assert_eq!(state.authority.revision(), 0);
    let committed = envelope(Some(&state), ack(&state));
    outputs.push(run(Some(&state), &committed));
    transcript.push(committed);
    state = outputs.last().unwrap().snapshot.clone();
    assert_eq!(
        state.delivery.as_ref().unwrap().score,
        direct.delivery.as_ref().unwrap().score
    );
    assert_eq!(
        state.authority.authority(),
        AuthoringAuthority::DescriptionAuthoritative
    );
    let acknowledged_delivery = state.delivery.clone().unwrap();

    let edit = envelope(
        Some(&state),
        PipelineInput::CommitUserDdl {
            expected_revision: DecimalU64::new(state.authority.revision()),
            source: "place one red circle at horizontal 0.5, vertical 0.5. many square.".into(),
        },
    );
    outputs.push(run(Some(&state), &edit));
    transcript.push(edit);
    state = outputs.last().unwrap().snapshot.clone();
    assert_eq!(state.delivery.as_ref(), Some(&acknowledged_delivery));
    let edit_ack = envelope(Some(&state), ack(&state));
    outputs.push(run(Some(&state), &edit_ack));
    transcript.push(edit_ack);
    state = outputs.last().unwrap().snapshot.clone();
    assert_eq!(
        state.authority.authority(),
        AuthoringAuthority::DdlAuthoritative
    );
    assert_eq!(
        state.action.as_ref().unwrap().tag,
        "complete_visible_ddl_holes",
        "committed known holes request completion without another user operation"
    );
    let current_safe_delivery = state.delivery.clone().unwrap();
    assert!(
        !current_safe_delivery
            .score
            .as_ref()
            .unwrap()
            .instructions
            .is_empty(),
        "the acknowledged drawable survives while its known hole is completed"
    );
    let base = inku_ddl::compile_typed_ddl(
        state.document.as_ref().unwrap().document().unwrap(),
        &[],
        Some(17),
        config().compiler.macro_limits().unwrap(),
    );
    let lock = base.compiler_lock.as_ref().unwrap();
    assert_eq!(
        lock.state,
        inku_ddl::CompilerLockState::IncompleteKnownHole,
        "fixture must expose only known holes; holes={:?}; conflicts={:?}; blocking={:?}",
        base.holes,
        base.conflicts,
        base.blocking_diagnostics
    );
    let provider_retry = run(
        Some(&state),
        &envelope(
            Some(&state),
            PipelineInput::EffectResult {
                result: EffectResult::ProviderFailed {
                    identity: state.action.as_ref().unwrap().identity.clone(),
                    failure: ProviderFailure::TransportUnavailable,
                    elapsed_ms: DecimalU64::new(20),
                    read: None,
                    http_status: None,
                    http_message: None,
                },
            },
        ),
    )
    .snapshot;
    assert_eq!(
        provider_retry.delivery.as_ref(),
        Some(&current_safe_delivery)
    );
    let provider_failed = run(
        Some(&provider_retry),
        &envelope(
            Some(&provider_retry),
            PipelineInput::EffectResult {
                result: EffectResult::ProviderFailed {
                    identity: provider_retry.action.as_ref().unwrap().identity.clone(),
                    failure: ProviderFailure::TransportUnavailable,
                    elapsed_ms: DecimalU64::new(20),
                    read: None,
                    http_status: None,
                    http_message: None,
                },
            },
        ),
    )
    .snapshot;
    assert!(matches!(
        provider_failed.phase,
        PipelinePhase::NeedsUserEdit { .. }
    ));
    assert_eq!(
        provider_failed.delivery.as_ref(),
        Some(&current_safe_delivery)
    );
    let validation_retry = run(
        Some(&state),
        &envelope(
            Some(&state),
            PipelineInput::EffectResult {
                result: EffectResult::VisibleDdlHolePatchGenerated {
                    identity: state.action.as_ref().unwrap().identity.clone(),
                    response: "{}".into(),
                    elapsed_ms: DecimalU64::new(20),
                },
            },
        ),
    )
    .snapshot;
    let validation_failed = run(
        Some(&validation_retry),
        &envelope(
            Some(&validation_retry),
            PipelineInput::EffectResult {
                result: EffectResult::VisibleDdlHolePatchGenerated {
                    identity: validation_retry.action.as_ref().unwrap().identity.clone(),
                    response: "{}".into(),
                    elapsed_ms: DecimalU64::new(20),
                },
            },
        ),
    )
    .snapshot;
    assert!(matches!(
        validation_failed.phase,
        PipelinePhase::NeedsUserEdit { .. }
    ));
    assert_eq!(
        validation_failed.delivery.as_ref(),
        Some(&current_safe_delivery)
    );
    assert_eq!(
        validation_failed.hole_completion_check.as_ref().unwrap()["results"][0]["reason"],
        "schema_violation"
    );
    let hole = base.holes.first().expect("known quantity hole").clone();
    let unresolved_patch =
        json!({"results":[{"id":"h1","status":"proposed","replacement":"many square."}]});
    // A refused proposal is asked once more with the reason (A1, 2026-10-06);
    // the same refusal then stops for the author's edit.
    let asked = run(
        Some(&state),
        &hole_response(&state, unresolved_patch.clone()),
    )
    .snapshot;
    assert_eq!(asked.action.as_ref().unwrap().identity.attempt, 2);
    assert_eq!(asked.delivery.as_ref(), Some(&current_safe_delivery));
    // The refused proposal stays beside its reason as data (2026-12-07).
    let first = &asked.hole_completion_check.as_ref().unwrap()["results"][0];
    assert_eq!(first["status"], "rejected");
    assert_eq!(first["replacement"], "many square.");
    assert!(first.get("earlier_replacement").is_none() && first.get("earlier_reason").is_none());
    let unresolved = run(Some(&asked), &hole_response(&asked, unresolved_patch));
    // The second check keeps its own proposal and the first refused one.
    let second = &unresolved.snapshot.hole_completion_check.as_ref().unwrap()["results"][0];
    assert_eq!(second["reason"], "target_unresolved");
    assert_eq!(second["replacement"], "many square.");
    assert_eq!(second["earlier_replacement"], "many square.");
    assert_eq!(second["earlier_reason"], "target_unresolved");
    assert!(matches!(
        unresolved.snapshot.phase,
        PipelinePhase::NeedsUserEdit { .. }
    ));
    assert!(unresolved.events.iter().any(|event| {
        event.tag == "needs_user_edit"
            && event.payload["reason"] == "semantic_violation"
            && event.payload["detail"] == "target_unresolved"
    }));
    assert_eq!(
        unresolved.snapshot.delivery.as_ref(),
        Some(&current_safe_delivery)
    );
    assert!(
        unresolved
            .events
            .iter()
            .any(|event| event.tag == "hole_completion_checked"
                && event.payload["results"][0]["hole_id"] == hole.id
                && event.payload["results"][0]["reason"] == "target_unresolved")
    );
    let patch = json!({"results":[{"id":"h1","status":"proposed","replacement":"8"}]});
    let proposed = envelope(
        Some(&state),
        PipelineInput::EffectResult {
            result: EffectResult::VisibleDdlHolePatchGenerated {
                identity: state.action.as_ref().unwrap().identity.clone(),
                response: serde_json::to_string(&patch).unwrap(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    );
    outputs.push(run(Some(&state), &proposed));
    transcript.push(proposed);
    state = outputs.last().unwrap().snapshot.clone();
    let passed = &state.hole_completion_check.as_ref().unwrap()["results"][0];
    assert_eq!(passed["status"], "validated");
    assert_eq!(passed["replacement"], "8");
    assert!(passed.get("earlier_replacement").is_none() && passed.get("earlier_reason").is_none());
    let PipelinePhase::AwaitingPatchApproval {
        proposal_digest, ..
    } = &state.phase
    else {
        panic!("{:?}", state.phase);
    };
    assert!(state.document.as_ref().unwrap().source.contains("many"));
    assert!(state.action.is_none());
    assert_eq!(state.delivery.as_ref(), Some(&current_safe_delivery));
    let declined = run(
        Some(&state),
        &envelope(
            Some(&state),
            PipelineInput::DeclinePatch {
                proposal_digest: proposal_digest.clone(),
            },
        ),
    )
    .snapshot;
    assert!(matches!(
        declined.phase,
        PipelinePhase::NeedsUserEdit { .. }
    ));
    assert_eq!(declined.delivery.as_ref(), Some(&current_safe_delivery));
    let approve = envelope(
        Some(&state),
        PipelineInput::ApprovePatch {
            expected_revision: DecimalU64::new(state.authority.revision()),
            proposal_digest: proposal_digest.clone(),
        },
    );
    outputs.push(run(Some(&state), &approve));
    transcript.push(approve);
    state = outputs.last().unwrap().snapshot.clone();
    assert!(state.document.as_ref().unwrap().source.contains("many"));
    assert_eq!(state.delivery.as_ref(), Some(&current_safe_delivery));
    let commit_failed = run(
        Some(&state),
        &envelope(
            Some(&state),
            PipelineInput::EffectResult {
                result: EffectResult::HostCommitFailed {
                    identity: state.action.as_ref().unwrap().identity.clone(),
                    actual_revision: Some(DecimalU64::new(state.authority.revision())),
                },
            },
        ),
    )
    .snapshot;
    assert!(matches!(commit_failed.phase, PipelinePhase::Failed { .. }));
    assert_eq!(
        commit_failed.delivery.as_ref(),
        Some(&current_safe_delivery)
    );
    let patch_ack = envelope(Some(&state), ack(&state));
    outputs.push(run(Some(&state), &patch_ack));
    transcript.push(patch_ack);
    state = outputs.last().unwrap().snapshot.clone();
    assert_eq!(
        state.document.as_ref().unwrap().source,
        "place one red circle at horizontal 0.5, vertical 0.5. 8 square."
    );
    assert!(
        matches!(state.phase, PipelinePhase::ScoreReady),
        "{:?}",
        state.phase
    );
    assert!(
        !state
            .delivery
            .as_ref()
            .unwrap()
            .score
            .as_ref()
            .unwrap()
            .instructions
            .is_empty(),
        "the completed source must retain a drawable instruction"
    );
    let replay = crate::replay::replay(None, &transcript).unwrap();
    assert_eq!(
        serde_json::to_value(&outputs).unwrap(),
        serde_json::to_value(&replay).unwrap()
    );
}

#[test]
fn committed_hole_with_local_diagnostics_still_requests_bounded_completion() {
    let mut pipeline_config = config();
    pipeline_config.language = inku_ddl::ResolvedInstructionLanguage::Ja;
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "mixed-hole-diagnostic".into(),
            authoring_nonce: "mixed-hole-diagnostic-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: "出力: 黒い背景に、粗筆の黒い四角を中心に置く。面: 粗く塗りつぶす。".into(),
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let pending = run(None, &start).snapshot;
    let committed = envelope(Some(&pending), ack(&pending));
    let state = run(Some(&pending), &committed).snapshot;

    assert_eq!(
        state.action.as_ref().map(|action| action.tag.as_str()),
        Some("complete_visible_ddl_holes")
    );
    let lock = state
        .delivery
        .as_ref()
        .and_then(|delivery| delivery.compiler_lock.as_ref())
        .expect("mixed compilation retains its compiler lock");
    assert_eq!(lock["state"], "blocked_diagnostic");
    assert_eq!(
        lock["blocking_diagnostic_identities"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(lock["hole_identities"].as_array().map(Vec::len), Some(1));
}

#[test]
fn independent_hole_results_keep_valid_subset_without_retry_after_ack() {
    // One failure: an invalid second quantity used to discard the valid first
    // edit. The same boundary must stay atomic for coordinated owners.
    for (source, independent) in [
        (
            "ink wash ground. place one red circle at horizontal 0.5, vertical 0.5. many square. many circle.",
            true,
        ),
        (
            "ink wash ground. place one red circle at horizontal 0.5, vertical 0.5. many circles and many squares.",
            false,
        ),
    ] {
        let start = envelope(
            None,
            PipelineInput::Start {
                variation_id: "partial-holes".into(),
                authoring_nonce: "partial-holes-1".into(),
                config: Box::new(config()),
                authority: VariationAuthorityState::new_direct_ddl(),
                authoring: AuthoringInput::DirectDdl {
                    migration_placement: None,
                    allow_placement: false,
                    source: source.into(),
                    completion_ranges: None,
                    placement_record: None,
                    laws_layers: None,
                    laws_basis: None,
                    declare_canvas: false,
                },
            },
        );
        let pending = run(None, &start).snapshot;
        let state = run(Some(&pending), &envelope(Some(&pending), ack(&pending))).snapshot;
        let base = inku_ddl::compile_typed_ddl(
            state.document.as_ref().unwrap().document().unwrap(),
            &[],
            Some(17),
            config().compiler.macro_limits().unwrap(),
        );
        assert_eq!(base.holes.len(), 2, "{:?}", base.holes);
        assert_eq!(
            crate::hole_completion::independent_units(
                &base,
                &base.holes.iter().collect::<Vec<_>>()
            )
            .len(),
            if independent { 2 } else { 1 }
        );
        let retained = state.delivery.clone();
        let response = json!({"results":[
            {"id":"h1","status":"proposed","replacement":"8"},
            {"id":"h2","status":"proposed","replacement":"many"}
        ]});
        // The refused proposal is asked once more (A1, 2026-10-06); the same
        // answer is final.
        let asked = run(Some(&state), &hole_response(&state, response.clone())).snapshot;
        assert_eq!(asked.action.as_ref().unwrap().identity.attempt, 2);
        let checked = run(Some(&asked), &hole_response(&asked, response));
        assert_eq!(checked.snapshot.delivery, retained);
        let report = checked
            .events
            .iter()
            .find(|event| event.tag == "hole_completion_checked")
            .unwrap();
        assert_eq!(report.payload["results"][1]["status"], "rejected");
        if independent {
            assert_eq!(
                report.payload["results"][0]["status"], "validated",
                "{:?}",
                report.payload
            );
            let PipelinePhase::AwaitingPatchApproval {
                patch,
                proposal_digest,
                ..
            } = &checked.snapshot.phase
            else {
                panic!("{:?}; {:?}", checked.snapshot.phase, report.payload)
            };
            assert_eq!(patch.edits.len(), 1);
            let approved = run(
                Some(&checked.snapshot),
                &envelope(
                    Some(&checked.snapshot),
                    PipelineInput::ApprovePatch {
                        expected_revision: DecimalU64::new(checked.snapshot.authority.revision()),
                        proposal_digest: proposal_digest.clone(),
                    },
                ),
            )
            .snapshot;
            let committed = run(Some(&approved), &envelope(Some(&approved), ack(&approved)));
            assert!(
                committed.snapshot.action.is_none(),
                "remaining holes must not auto-retry after partial ACK"
            );
            assert!(
                committed
                    .snapshot
                    .delivery
                    .as_ref()
                    .unwrap()
                    .score
                    .is_some()
            );
            assert!(
                committed
                    .snapshot
                    .document
                    .as_ref()
                    .unwrap()
                    .source
                    .contains("8 square")
            );
            assert!(
                committed
                    .snapshot
                    .document
                    .as_ref()
                    .unwrap()
                    .source
                    .contains("many circle")
            );
            assert!(
                committed
                    .events
                    .iter()
                    .any(|event| event.tag == "hole_completion_checked")
            );
        } else {
            assert_eq!(report.payload["results"][0]["status"], "rejected");
            assert!(matches!(
                checked.snapshot.phase,
                PipelinePhase::NeedsUserEdit { .. }
            ));
            assert!(checked.snapshot.action.is_none());
        }
    }
}

/// A1 (2026-10-06, the author's decision Q3): when the completion's proposals
/// are refused, the core asks once more with the reasons. Proposals that passed
/// stay as they were; the second answer is final.
#[test]
fn refused_hole_proposals_are_asked_once_more_with_the_reasons() {
    for second in ["9", "many"] {
        let state = started_direct_ddl(
            "ink wash ground. place one red circle at horizontal 0.5, vertical 0.5. many square. many circle.",
        );
        let first = state.action.as_ref().unwrap().clone();
        let asked = run(
            Some(&state),
            &hole_response(
                &state,
                json!({"results":[
                    {"id":"h1","status":"proposed","replacement":"8"},
                    {"id":"h2","status":"proposed","replacement":"many"}
                ]}),
            ),
        );
        let report = asked
            .events
            .iter()
            .find(|event| event.tag == "hole_completion_checked")
            .unwrap();
        assert_eq!(report.payload["results"][0]["status"], "validated");
        assert_eq!(report.payload["results"][1]["status"], "rejected");
        let refused = report.payload["results"][1]["reason"].clone();
        assert!(refused.as_str().is_some_and(|reason| !reason.is_empty()));
        assert!(asked.events.iter().any(|event| {
            event.tag == "retry_scheduled"
                && event.payload["failure"] == "semantic_violation"
                && event.payload["detail"] == refused
        }));
        let again = asked.snapshot.action.as_ref().expect("asked once more");
        assert_eq!(again.tag, "complete_visible_ddl_holes");
        assert_eq!(again.identity.attempt, 2);
        assert_ne!(again.identity.action_id, first.identity.action_id);
        let message: serde_json::Value =
            serde_json::from_str(again.payload["prompt"]["message"].as_str().unwrap()).unwrap();
        let feedback = &message["completion_feedback"];
        assert_eq!(feedback[0]["id"], "h1");
        assert_eq!(feedback[0]["status"], "validated");
        assert_eq!(feedback[0]["replacement"], "8");
        assert_eq!(feedback[1]["id"], "h2");
        assert_eq!(feedback[1]["status"], "rejected");
        assert_eq!(feedback[1]["reason"], refused);
        assert_eq!(feedback[1]["replacement"], "many");
        assert!(
            again.payload["prompt"]["system"]
                .as_str()
                .unwrap()
                .contains("completion_feedback")
        );

        // The second answer cannot change the proposal that passed.
        let answered = run(
            Some(&asked.snapshot),
            &hole_response(
                &asked.snapshot,
                json!({"results":[
                    {"id":"h1","status":"proposed","replacement":"many"},
                    {"id":"h2","status":"proposed","replacement":second}
                ]}),
            ),
        );
        assert!(
            !answered
                .events
                .iter()
                .any(|event| event.tag == "retry_scheduled"),
            "a second refusal is not asked again"
        );
        let PipelinePhase::AwaitingPatchApproval { patch, .. } = &answered.snapshot.phase else {
            panic!("{:?}", answered.snapshot.phase)
        };
        let replacements = patch
            .edits
            .iter()
            .map(|edit| edit.replacement.as_str())
            .collect::<Vec<_>>();
        if second == "9" {
            assert_eq!(replacements, ["8", "9"]);
        } else {
            assert_eq!(replacements, ["8"]);
        }
    }

    // Nothing passes twice: the run stops for the author's edit.
    let state = started_direct_ddl(
        "ink wash ground. place one red circle at horizontal 0.5, vertical 0.5. many circles and many squares.",
    );
    let refusal = json!({"results":[
        {"id":"h1","status":"proposed","replacement":"8"},
        {"id":"h2","status":"proposed","replacement":"many"}
    ]});
    let asked = run(Some(&state), &hole_response(&state, refusal.clone())).snapshot;
    assert_eq!(asked.action.as_ref().unwrap().identity.attempt, 2);
    let stopped = run(Some(&asked), &hole_response(&asked, refusal)).snapshot;
    assert!(matches!(stopped.phase, PipelinePhase::NeedsUserEdit { .. }));
    assert!(stopped.action.is_none());

    // Only "cannot write" answers are not asked again.
    let state = started_direct_ddl(
        "ink wash ground. place one red circle at horizontal 0.5, vertical 0.5. many square. many circle.",
    );
    let unresolved = run(
        Some(&state),
        &hole_response(
            &state,
            json!({"results":[
                {"id":"h1","status":"unresolved","reason":"unsupported"},
                {"id":"h2","status":"unresolved","reason":"ambiguous"}
            ]}),
        ),
    )
    .snapshot;
    assert!(matches!(
        unresolved.phase,
        PipelinePhase::NeedsUserEdit { .. }
    ));
}

/// A1 stage 3: a refused proposal that leaves words the compiler cannot read
/// is asked again with those words named.
#[test]
fn a_second_request_names_the_words_a_refused_proposal_left_unread() {
    let state = started_direct_ddl(
        "ink wash ground. place one red circle at horizontal 0.5, vertical 0.5. many square. many circle.",
    );
    let asked = run(
        Some(&state),
        &hole_response(
            &state,
            json!({"results":[
                {"id":"h1","status":"proposed","replacement":"8"},
                {"id":"h2","status":"proposed","replacement":"zzz"}
            ]}),
        ),
    );
    let again = asked.snapshot.action.as_ref().expect("asked once more");
    let message: serde_json::Value =
        serde_json::from_str(again.payload["prompt"]["message"].as_str().unwrap()).unwrap();
    let feedback = &message["completion_feedback"][1];
    assert_eq!(feedback["status"], "rejected", "{feedback}");
    assert!(
        feedback["unread"]
            .as_array()
            .is_some_and(|words| words.iter().any(|word| word == "zzz")),
        "{feedback}"
    );
    assert!(message["completion_feedback"][0].get("unread").is_none());
}

/// A1 screens (2026-10-06): the check names each hole's own source text, and
/// the attempt view tells a second request from a retry after a failure.
#[test]
fn the_check_names_hole_text_and_the_attempt_tells_a_second_request() {
    let state = started_direct_ddl(
        "ink wash ground. place one red circle at horizontal 0.5, vertical 0.5. many square. many circle.",
    );
    let first = state.provider_attempt().unwrap().unwrap();
    assert!(!first.asked_again);
    assert!(
        serde_json::to_value(first)
            .unwrap()
            .get("asked_again")
            .is_none()
    );
    let asked = run(
        Some(&state),
        &hole_response(
            &state,
            json!({"results":[
                {"id":"h1","status":"proposed","replacement":"8"},
                {"id":"h2","status":"proposed","replacement":"many"}
            ]}),
        ),
    );
    let report = asked
        .events
        .iter()
        .find(|event| event.tag == "hole_completion_checked")
        .unwrap();
    assert_eq!(report.payload["results"][0]["source"], "many");
    assert_eq!(report.payload["results"][1]["source"], "many");
    let again = asked.snapshot.provider_attempt().unwrap().unwrap();
    assert!(again.asked_again);
    assert_eq!(again.attempt, 2);
}

/// A3 (T5): an approved completion leaves the ranges it wrote in the work's
/// record, with their words, numbers and sentence, once the commit is
/// acknowledged.
#[test]
fn an_approved_completion_records_the_ranges_it_wrote() {
    let state = started_direct_ddl("scatter ten orange circles randomly at the bottom right.");
    let replacement = hole_source(&state, 0).replace(" randomly", "").replace(
        "at the bottom right",
        "at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)",
    );
    let proposed = run(
        Some(&state),
        &hole_response(
            &state,
            json!({"results":[{"id":"h1","status":"proposed","replacement":replacement}]}),
        ),
    )
    .snapshot;
    let approved = approve(&proposed);
    assert!(
        approved.completion_ranges.is_none(),
        "kept only after the ACK"
    );
    let committed = run(Some(&approved), &envelope(Some(&approved), ack(&approved))).snapshot;
    assert!(committed.action.is_none());
    assert!(matches!(committed.phase, PipelinePhase::ScoreReady));
    let record =
        serde_json::to_value(committed.completion_ranges.as_ref().expect("a record")).unwrap();
    assert_eq!(record["schema"], "inku.completion-ranges.v1");
    assert_eq!(record["ranges"].as_array().map(Vec::len), Some(1));
    assert_eq!(record["ranges"][0]["words"], "the bottom right");
    assert_eq!(record["ranges"][0]["horizontal"], json!(["2/3", "1"]));
    assert_eq!(record["ranges"][0]["vertical"], json!(["2/3", "1"]));
    assert!(
        record["ranges"][0]["sentence"]
            .as_str()
            .is_some_and(|sentence| sentence.contains('\u{FFFC}') && sentence.contains("orange"))
    );
}

/// A hole stops before its sentence end, so a completion that ends the
/// sentence itself keeps one end (2026-10-13, 「…散らす。。」 on Pixel 9). Where
/// the source has no end right after the hole, the completion's end stays.
#[test]
fn a_completion_that_ends_the_sentence_leaves_one_end() {
    use inku_ddl::ResolvedInstructionLanguage::{En, Ja};
    let scattered = "右上（横2/3〜1、縦0〜1/3）に橙の程よい塗りの直径0.12の円を30個散らす。";
    for (language, source, replacement, saved) in [
        (
            Ja,
            "右上に、橙の程よい塗りの直径0.12の円を30個散らす。",
            scattered,
            scattered,
        ),
        (
            Ja,
            "右上に、橙の程よい塗りの直径0.12の円を30個散らす！",
            scattered,
            "右上（横2/3〜1、縦0〜1/3）に橙の程よい塗りの直径0.12の円を30個散らす！",
        ),
        (
            Ja,
            "右上に、橙の程よい塗りの直径0.12の円を30個散らす",
            scattered,
            scattered,
        ),
        (
            Ja,
            "右上に、橙の程よい塗りの直径0.12の円を30個散らす\n背景を白で埋める。",
            scattered,
            "右上（横2/3〜1、縦0〜1/3）に橙の程よい塗りの直径0.12の円を30個散らす。\n背景を白で埋める。",
        ),
        (
            En,
            "scatter ten orange circles randomly at the bottom right.",
            "scatter ten orange circles at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).",
            "scatter ten orange circles at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).",
        ),
    ] {
        let state = started_direct_ddl_in(language, source);
        let proposed = run(
            Some(&state),
            &hole_response(
                &state,
                json!({"results":[{"id":"h1","status":"proposed","replacement":replacement}]}),
            ),
        )
        .snapshot;
        assert_eq!(committed_source(&approve(&proposed)), saved, "{source:?}");
    }
}

/// A3 (T4): a direct DDL from a work whose completion range the author renamed
/// asks the completion for that range's numbers again, while the text is drawn
/// as written; once approved, the record takes the new numbers and the run
/// settles without asking again.
#[test]
fn a_range_whose_words_changed_is_completed_again_and_recorded() {
    let completed =
        "scatter ten orange circles at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).";
    let compiled = inku_ddl::compile_typed_ddl(
        inku_ddl::NormalizedDdlDocument::new(
            completed,
            inku_ddl::ResolvedInstructionLanguage::En,
            Vec::new(),
        )
        .unwrap(),
        &[],
        None,
        config().compiler.macro_limits().unwrap(),
    );
    let record = inku_ddl::CompletionRangeRecord {
        ranges: inku_ddl::written_ranges(&compiled)
            .iter()
            .map(inku_ddl::RecordedRange::from)
            .collect(),
    };
    assert_eq!(record.ranges.len(), 1);
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "words-changed".into(),
            authoring_nonce: "words-changed-1".into(),
            config: Box::new(PipelineConfig {
                placement_reader: Some("fixture:model".into()),
                ..config()
            }),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: completed.replace("the bottom right", "the top left"),
                completion_ranges: Some(record.clone()),
                placement_record: Some({
                    let mut previous = inku_ddl::placement_record::from_legacy(&record);
                    previous["placements"][0]["reader"] = json!("previous:model");
                    previous["placements"][0]["refs"] = json!([{"sentence":"old"}]);
                    previous
                }),
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let pending = run(None, &start).snapshot;
    let state = run(Some(&pending), &envelope(Some(&pending), ack(&pending))).snapshot;
    let action = state.action.as_ref().expect("the completion is asked");
    assert_eq!(action.tag, "complete_visible_ddl_holes");
    assert_eq!(
        action.payload["prompt"]["prompt_id"],
        "inku.visible-ddl-hole-completion-prompt.v6"
    );
    let message: serde_json::Value =
        serde_json::from_str(action.payload["prompt"]["message"].as_str().unwrap()).unwrap();
    assert_eq!(message["selected_holes"].as_array().map(Vec::len), Some(1));
    assert_eq!(message["selected_holes"][0]["kind"], "range_words_changed");
    assert_eq!(
        message["selected_holes"][0]["source"],
        "the top left (horizontal 2/3 to 1, vertical 2/3 to 1)"
    );
    assert!(state.delivery.as_ref().unwrap().score.is_some());
    assert_eq!(state.completion_ranges.as_ref(), Some(&record));
    let proposed = run(
        Some(&state),
        &hole_response(
            &state,
            json!({"results":[{"id":"h1","status":"proposed",
                "replacement":"the top left (horizontal 0 to 1/3, vertical 0 to 1/3)"}]}),
        ),
    )
    .snapshot;
    let approved = approve(&proposed);
    let committed = run(Some(&approved), &envelope(Some(&approved), ack(&approved))).snapshot;
    assert!(committed.action.is_none(), "not asked again");
    assert!(matches!(committed.phase, PipelinePhase::ScoreReady));
    assert!(
        committed
            .document
            .as_ref()
            .unwrap()
            .source
            .contains("the top left (horizontal 0 to 1/3, vertical 0 to 1/3)")
    );
    let kept = committed.completion_ranges.as_ref().expect("a record");
    assert_eq!(kept.ranges.len(), 1);
    assert_eq!(kept.ranges[0].words, "the top left");
    let row = &committed.placement_record.as_ref().unwrap()["placements"][0];
    assert_eq!(row["reader"], "fixture:model");
    assert_eq!(row["by"], "completion");
    assert_eq!(row["words"], "the top left");
    assert!(row.get("stage").is_none());
    assert!(row.get("refs").is_none());
    assert_eq!(
        serde_json::to_value(kept).unwrap()["ranges"][0]["horizontal"],
        json!(["0", "1/3"])
    );
}

/// A3 (T8): a completion may keep the numbers of a range whose words changed
/// (the new words say the same place). The text does not change, so nothing
/// is asked for approval: the record takes the new words and the run settles.
#[test]
fn a_renamed_range_that_keeps_its_numbers_settles_without_approval() {
    let completed =
        "scatter ten orange circles at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).";
    let compiled = inku_ddl::compile_typed_ddl(
        inku_ddl::NormalizedDdlDocument::new(
            completed,
            inku_ddl::ResolvedInstructionLanguage::En,
            Vec::new(),
        )
        .unwrap(),
        &[],
        None,
        config().compiler.macro_limits().unwrap(),
    );
    let record = inku_ddl::CompletionRangeRecord {
        ranges: inku_ddl::written_ranges(&compiled)
            .iter()
            .map(inku_ddl::RecordedRange::from)
            .collect(),
    };
    let edited = completed.replace("the bottom right", "the bottom right area");
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "words-kept-numbers".into(),
            authoring_nonce: "words-kept-numbers-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: edited.clone(),
                completion_ranges: Some(record),
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let pending = run(None, &start).snapshot;
    let state = run(Some(&pending), &envelope(Some(&pending), ack(&pending))).snapshot;
    assert_eq!(
        hole_source(&state, 0),
        "the bottom right area (horizontal 2/3 to 1, vertical 2/3 to 1)"
    );
    let settled = run(
        Some(&state),
        &hole_response(
            &state,
            json!({"results":[{"id":"h1","status":"proposed",
                "replacement":"the bottom right area (horizontal 2/3 to 1, vertical 2/3 to 1)"}]}),
        ),
    );
    assert!(settled.snapshot.action.is_none());
    assert!(
        matches!(settled.snapshot.phase, PipelinePhase::ScoreReady),
        "{:?}",
        settled.snapshot.phase
    );
    assert!(
        settled
            .events
            .iter()
            .any(|event| event.tag == "score_finalized")
    );
    assert_eq!(settled.snapshot.document.as_ref().unwrap().source, edited);
    let kept = settled
        .snapshot
        .completion_ranges
        .as_ref()
        .expect("a record");
    assert_eq!(kept.ranges.len(), 1);
    assert_eq!(kept.ranges[0].words, "the bottom right area");
}

/// The source of the `index`-th hole the running completion asks for.
fn hole_source(state: &PipelineSnapshot, index: usize) -> String {
    let action = state.action.as_ref().unwrap();
    let message: serde_json::Value =
        serde_json::from_str(action.payload["prompt"]["message"].as_str().unwrap()).unwrap();
    message["selected_holes"][index]["source"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Approve the proposal the run waits on.
fn approve(state: &PipelineSnapshot) -> PipelineSnapshot {
    let PipelinePhase::AwaitingPatchApproval {
        proposal_digest, ..
    } = &state.phase
    else {
        panic!("{:?}; {:?}", state.phase, state.hole_completion_check)
    };
    run(
        Some(state),
        &envelope(
            Some(state),
            PipelineInput::ApprovePatch {
                expected_revision: DecimalU64::new(state.authority.revision()),
                proposal_digest: proposal_digest.clone(),
            },
        ),
    )
    .snapshot
}

fn started_direct_ddl(source: &str) -> PipelineSnapshot {
    started_direct_ddl_in(inku_ddl::ResolvedInstructionLanguage::En, source)
}

#[test]
fn view_draws_safe_score_before_sending_for_holes() {
    let state = started_direct_ddl(
        "Output: black background, quiet dream place a red circle at horizontal 0.5, vertical 0.5.",
    );
    assert!(
        state
            .delivery
            .as_ref()
            .and_then(|d| d.score.as_ref())
            .is_some()
    );
    let facts = crate::pipeline_view::HostFacts {
        has_rendered: Some(false),
        svg_refusal: Some(json!(false)),
        send_mark: Some(false),
        ..Default::default()
    };
    let (_, next) = crate::pipeline_view::project(&state, &facts);
    assert_eq!(next["kind"], "render");
    let drawn = crate::pipeline_view::HostFacts {
        has_rendered: Some(true),
        svg_refusal: Some(json!(false)),
        send_mark: Some(false),
        ..Default::default()
    };
    let (_, next) = crate::pipeline_view::project(&state, &drawn);
    assert_eq!(next["kind"], "send");
}

fn started_direct_ddl_in(
    language: inku_ddl::ResolvedInstructionLanguage,
    source: &str,
) -> PipelineSnapshot {
    let mut pipeline_config = config();
    pipeline_config.language = language;
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "asked-again".into(),
            authoring_nonce: "asked-again-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: source.into(),
                completion_ranges: None,
                placement_record: None,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let pending = run(None, &start).snapshot;
    let state = run(Some(&pending), &envelope(Some(&pending), ack(&pending))).snapshot;
    assert_eq!(
        state.action.as_ref().map(|action| action.tag.as_str()),
        Some("complete_visible_ddl_holes")
    );
    state
}

fn hole_response(state: &PipelineSnapshot, response: serde_json::Value) -> Envelope<PipelineInput> {
    envelope(
        Some(state),
        PipelineInput::EffectResult {
            result: EffectResult::VisibleDdlHolePatchGenerated {
                identity: state.action.as_ref().unwrap().identity.clone(),
                response: response.to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        },
    )
}

#[test]
fn host_json_float_roundtrip_preserves_snapshot_number() {
    let parsed: f64 = serde_json::from_str("108.58661719879423").unwrap();
    assert_eq!(parsed.to_bits(), 108.58661719879423_f64.to_bits());
}

fn sketch_start(sketch: SketchRequest) -> PipelineSnapshot {
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "sketch".into(),
            authoring_nonce: "sketch-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "A crane stands alone".into(),
                auto_catalog: false,
                sketch,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    run(None, &start).snapshot
}

fn sketch_answer(state: &PipelineSnapshot, response: serde_json::Value) -> StepOutput {
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "generate_sketch");
    let result = PipelineInput::EffectResult {
        result: EffectResult::SketchGenerated {
            identity: action.identity.clone(),
            response: response.to_string(),
            elapsed_ms: DecimalU64::new(5),
        },
    };
    run(Some(state), &envelope(Some(state), result))
}

fn stage1_message(state: &PipelineSnapshot) -> serde_json::Value {
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "generate_normalized_ddl");
    serde_json::from_str(action.payload["prompt"]["message"].as_str().unwrap()).unwrap()
}

#[test]
fn a_supplementing_sketch_reaches_stage1_beside_the_description() {
    let pending = sketch_start(SketchRequest::On);
    let output = sketch_answer(
        &pending,
        json!({"sketch": "A wide marsh under a pale winter sky."}),
    );
    let state = output.snapshot;
    let record = state.sketch.as_ref().unwrap();
    assert_eq!(record.state, SketchState::Supplemented);
    let message = stage1_message(&state);
    assert_eq!(message["description"], "A crane stands alone");
    assert_eq!(message["sketch"], "A wide marsh under a pale winter sky.");
    assert!(
        output
            .events
            .iter()
            .any(|event| event.tag == "sketch_ready")
    );
}

#[test]
fn an_empty_sketch_draws_from_the_description_alone() {
    let pending = sketch_start(SketchRequest::On);
    let state = sketch_answer(&pending, json!({"sketch": "  "})).snapshot;
    assert_eq!(state.sketch.as_ref().unwrap().state, SketchState::NotNeeded);
    assert!(stage1_message(&state).get("sketch").is_none());
}

#[test]
fn a_failed_sketch_falls_back_to_the_description_without_stopping() {
    let mut state = sketch_start(SketchRequest::On);
    for _ in 0..2 {
        let action = state.action.as_ref().unwrap();
        assert_eq!(action.tag, "generate_sketch");
        let failed = PipelineInput::EffectResult {
            result: EffectResult::ProviderFailed {
                identity: action.identity.clone(),
                failure: ProviderFailure::TransportUnavailable,
                elapsed_ms: DecimalU64::new(5),
                read: None,
                http_status: None,
                http_message: None,
            },
        };
        state = run(Some(&state), &envelope(Some(&state), failed)).snapshot;
    }
    assert_eq!(state.sketch.as_ref().unwrap().state, SketchState::Fallback);
    assert!(stage1_message(&state).get("sketch").is_none());
}

fn titled_start(sketch: SketchRequest) -> PipelineSnapshot {
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "title".into(),
            authoring_nonce: "title-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "A crane stands alone".into(),
                auto_catalog: false,
                sketch,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: true,
            },
        },
    );
    run(None, &start).snapshot
}

#[test]
fn title_http_fallback_keeps_the_reason_in_progress() {
    let state = titled_start(SketchRequest::Off);
    let result = EffectResult::ProviderFailed {
        identity: state.action.as_ref().unwrap().identity.clone(),
        failure: ProviderFailure::ProviderRejected,
        elapsed_ms: DecimalU64::new(1),
        read: None,
        http_status: Some(403),
        http_message: Some("denied".into()),
    };
    let output = run(
        Some(&state),
        &envelope(Some(&state), PipelineInput::EffectResult { result }),
    );
    let row = output
        .snapshot
        .run_finished
        .iter()
        .find(|row| row.action == "generate_title")
        .unwrap();
    assert_eq!(row.outcome, "fallback");
    assert_eq!(row.facts["http_status"], json!(403));
    assert_eq!(row.facts["http_message"], json!("denied"));
}

fn title_answer(state: &PipelineSnapshot, response: serde_json::Value) -> StepOutput {
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "generate_title");
    let message: serde_json::Value =
        serde_json::from_str(action.payload["prompt"]["message"].as_str().unwrap()).unwrap();
    assert_eq!(message, json!({"description": "A crane stands alone"}));
    let result = PipelineInput::EffectResult {
        result: EffectResult::TitleGenerated {
            identity: action.identity.clone(),
            response: response.to_string(),
            elapsed_ms: DecimalU64::new(5),
        },
    };
    run(Some(state), &envelope(Some(state), result))
}

#[test]
fn an_automatic_title_is_asked_for_before_the_sketch_and_kept() {
    let pending = titled_start(SketchRequest::On);
    let output = title_answer(&pending, json!({"title": "\"Lone Crane\""}));
    let state = output.snapshot;
    let record = state.title.as_ref().unwrap();
    assert_eq!(record.state, crate::machine::WorkTitleState::Generated);
    assert_eq!(record.text.as_deref(), Some("Lone Crane"));
    assert!(
        output
            .events
            .iter()
            .any(|event| event.tag == "title_ready" && event.payload["text"] == "Lone Crane")
    );
    assert_eq!(state.action.as_ref().unwrap().tag, "generate_sketch");
}

#[test]
fn an_unusable_title_leaves_the_work_untitled_and_the_drawing_goes_on() {
    let pending = titled_start(SketchRequest::Off);
    let state = title_answer(&pending, json!({"title": "Lone\nCrane"})).snapshot;
    let record = state.title.as_ref().unwrap();
    assert_eq!(record.state, crate::machine::WorkTitleState::Fallback);
    assert_eq!(record.text, None);
    assert_eq!(
        stage1_message(&state)["description"],
        "A crane stands alone"
    );
}

#[test]
fn no_title_is_asked_for_unless_the_author_turned_it_on() {
    let state = sketch_start(SketchRequest::Off);
    assert!(state.title.is_none());
    assert_eq!(
        state.action.as_ref().unwrap().tag,
        "generate_normalized_ddl"
    );
}

#[test]
fn an_edited_sketch_is_used_without_a_request() {
    let state = sketch_start(SketchRequest::Supplied {
        text: "Reeds in a row along the water.".into(),
    });
    assert_eq!(state.sketch.as_ref().unwrap().state, SketchState::Supplied);
    assert_eq!(
        stage1_message(&state)["sketch"],
        "Reeds in a row along the water."
    );
}

#[test]
fn a_run_without_a_sketch_keeps_its_previous_request_shape() {
    let state = sketch_start(SketchRequest::Off);
    assert!(state.sketch.is_none());
    assert!(stage1_message(&state).get("sketch").is_none());
    let wire = serde_json::to_value(&state).unwrap();
    assert!(wire.get("sketch").is_none());
}

fn ground_start(pipeline_config: PipelineConfig) -> PipelineSnapshot {
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "ground".into(),
            authoring_nonce: "ground-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: "A white circle beside a black square".into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    run(None, &start).snapshot
}

fn ground_answer(state: &PipelineSnapshot, ddl: &str) -> StepOutput {
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "generate_normalized_ddl");
    let result = PipelineInput::EffectResult {
        result: EffectResult::NormalizedDdlGenerated {
            identity: action.identity.clone(),
            response: json!({"normalized_ddl": ddl}).to_string(),
            elapsed_ms: DecimalU64::new(20),
        },
    };
    run(Some(state), &envelope(Some(state), result))
}

const WHITE_ON_WHITE: &str = "place one white circle at horizontal 0.5, vertical 0.5.\nplace one black square at horizontal 0.5, vertical 0.5.";

#[test]
fn stage1_returns_the_layers_drawn_only_in_the_background_colour() {
    // A white mark on the white ground it lies on is not seen. The reader
    // gets the compiled candidate back once, with the colour and the sentences.
    let answered = "Fill the background with gray.\nplace one white circle at horizontal 0.5, vertical 0.5.\nplace one black square at horizontal 0.5, vertical 0.5.";
    let first = ground_start(config());
    let first_action = first.action.as_ref().unwrap().identity.clone();
    let output = ground_answer(&first, WHITE_ON_WHITE);
    let state = output.snapshot;
    assert!(state.document.is_none() && state.delivery.is_none());
    assert_eq!(
        state.stage1_fallback.as_ref().unwrap().source,
        WHITE_ON_WHITE
    );
    let returned = output
        .events
        .iter()
        .find(|event| event.tag == "stage1_returned")
        .expect("the candidate goes back to the reader");
    assert_eq!(returned.payload["reason"], "ground_coloured_layers");
    assert_eq!(returned.payload["background"], "white");
    assert_eq!(returned.payload["layers"], 1);
    assert!(
        output
            .events
            .iter()
            .all(|event| { event.tag != "retry_scheduled" && event.tag != "visible_ddl_ready" })
    );
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.identity.attempt, 2);
    assert_ne!(action.identity.action_id, first_action.action_id);
    let feedback = &stage1_message(&state)["background_feedback"];
    assert_eq!(feedback["previous_ddl"], WHITE_ON_WHITE);
    assert_eq!(feedback["background"], "white");
    let layers = feedback["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(
        layers[0]["text"].as_str().unwrap().trim_end_matches('.'),
        "place one white circle at horizontal 0.5, vertical 0.5"
    );
    let system = action.payload["prompt"]["system"].as_str().unwrap();
    assert!(
        system.contains(
            "choose again a background color that every mark of the plan can be told from"
        )
    );
    assert!(system.contains("leave out the colors of the previous plan's marks"));
    // The circle is white and the square black; an unspecified background is white.
    let choices = action.payload["prompt"]["response_schema"]["properties"]["background"]["enum"]
        .as_array()
        .unwrap();
    for colour in ["white", "black", "unspecified"] {
        assert!(!choices.iter().any(|choice| choice == colour), "{colour}");
    }
    assert!(choices.iter().any(|choice| choice == "gray"));

    let state = ground_answer(&state, answered).snapshot;
    assert!(state.stage1_fallback.is_none());
    let commit = state.action.as_ref().unwrap();
    assert_eq!(commit.tag, "commit_visible_normalized_ddl");
    assert_eq!(commit.payload["document"]["source"], declared(answered));
    assert_eq!(commit.payload["reason"], "stage1_generated");
    let committed = run(Some(&state), &envelope(Some(&state), ack(&state))).snapshot;
    assert!(matches!(committed.phase, PipelinePhase::ScoreReady));
    let score = committed.delivery.unwrap().score.unwrap();
    assert_eq!(score.background, Color::Gray);
}

#[test]
fn a_failed_return_commits_the_kept_candidate() {
    let returned = ground_answer(&ground_start(config()), WHITE_ON_WHITE).snapshot;
    let identity = returned.action.as_ref().unwrap().identity.clone();
    let transport = PipelineInput::EffectResult {
        result: EffectResult::ProviderFailed {
            identity,
            failure: ProviderFailure::TransportUnavailable,
            elapsed_ms: DecimalU64::new(20),
            read: None,
            http_status: None,
            http_message: None,
        },
    };
    let failed = run(Some(&returned), &envelope(Some(&returned), transport));
    let uncompiled = ground_answer(&returned, "Unknown.Macro.");
    for output in [failed, uncompiled] {
        let state = output.snapshot;
        assert!(state.stage1_fallback.is_none());
        let commit = state.action.as_ref().unwrap();
        assert_eq!(commit.tag, "commit_visible_normalized_ddl");
        assert_eq!(
            commit.payload["document"]["source"],
            declared(WHITE_ON_WHITE)
        );
        assert_eq!(commit.payload["reason"], "stage1_generated");
        assert!(
            output
                .events
                .iter()
                .any(|event| event.tag == "stage1_fallback"
                    && event.payload["failure"].is_string())
        );
        assert!(output.events.iter().all(|event| event.tag != "failed"));
        let committed = run(Some(&state), &envelope(Some(&state), ack(&state))).snapshot;
        assert!(matches!(committed.phase, PipelinePhase::ScoreReady));
        assert_eq!(committed.document.unwrap().source, declared(WHITE_ON_WHITE));
    }
    let cancelled = run(
        Some(&returned),
        &envelope(Some(&returned), PipelineInput::Cancel),
    )
    .snapshot;
    assert!(cancelled.stage1_fallback.is_none());
    assert!(matches!(cancelled.phase, PipelinePhase::Cancelled));
}

#[test]
fn the_return_is_asked_once_and_its_answer_is_kept() {
    // The reader keeps a colour the description states; a second return
    // would ask the same question again.
    let still_white = "place one white square at horizontal 0.5, vertical 0.5.\nplace one black circle at horizontal 0.5, vertical 0.5.";
    let mut pipeline_config = config();
    pipeline_config.stage1_retry.max_attempts = 4;
    let returned = ground_answer(&ground_start(pipeline_config), WHITE_ON_WHITE).snapshot;
    let output = ground_answer(&returned, still_white);
    assert!(
        output
            .events
            .iter()
            .all(|event| event.tag != "stage1_returned")
    );
    let commit = output.snapshot.action.as_ref().unwrap();
    assert_eq!(commit.tag, "commit_visible_normalized_ddl");
    assert_eq!(commit.payload["document"]["source"], declared(still_white));
}

#[test]
fn stage1_keeps_its_candidate_without_budget_or_where_the_ground_covers_the_background() {
    let mut single = config();
    single.stage1_retry.max_attempts = 1;
    let without_budget = ground_answer(&ground_start(single), WHITE_ON_WHITE).snapshot;
    // The mezzotint plate covers the white background, so a white mark shows.
    let mezzotint = "Mezzotint.\nplace one white circle at horizontal 0.5, vertical 0.5.\nplace one gray square at horizontal 0.5, vertical 0.5.";
    let covered = ground_answer(&ground_start(config()), mezzotint).snapshot;
    let visible =
        "Fill the background with gray.\nplace one white circle at horizontal 0.5, vertical 0.5.";
    let distinct = ground_answer(&ground_start(config()), visible).snapshot;
    for (state, source) in [
        (without_budget, WHITE_ON_WHITE),
        (covered, mezzotint),
        (distinct, visible),
    ] {
        assert!(state.stage1_fallback.is_none(), "{source}");
        let commit = state.action.as_ref().unwrap();
        assert_eq!(commit.tag, "commit_visible_normalized_ddl", "{source}");
        assert_eq!(commit.payload["document"]["source"], declared(source));
        let wire = serde_json::to_value(&state).unwrap();
        assert!(wire.get("stage1_fallback").is_none(), "{source}");
    }
}

/// The run configuration with the default catalog's nine observed colours, so
/// a mark's actual colour can be told from what a covering ground shows.
fn observed_config(language: inku_ddl::ResolvedInstructionLanguage) -> PipelineConfig {
    let palette = inku_render::palette::work_palette_context(
        &inku_render::palette::default_color_map(),
        None,
        None,
        Color::White,
    )
    .unwrap();
    let dto = |colour: inku_score::ResolvedPaletteColor| ResolvedPaletteColorDto {
        abstract_color: colour.abstract_color(),
        concrete_rgb: colour.concrete_rgb(),
        oklch_lightness: colour.oklch_lightness(),
    };
    let mut pipeline_config = config();
    pipeline_config.language = language;
    pipeline_config.compiler.host = ResolvedHostOptions::new(
        "square",
        CANVAS_FORMAT_REGISTRY_ID,
        canvas_format_registry_digest().unwrap(),
        "default",
        CatalogMode::Default,
        Color::White,
        ResolvedPaletteDto {
            background: dto(palette.background()),
            black: dto(palette.black()),
            white: dto(palette.white()),
            observations: palette.observations().map(|colours| colours.map(dto)),
            paints: None,
        },
    )
    .unwrap();
    pipeline_config
}

#[test]
fn stage1_returns_the_layers_a_covering_ground_hides() {
    // The mezzotint plate covers the background, and the default catalog's
    // black lies 0.019 from the plate in OKLab, so the black circle is not
    // seen. The reader gets the candidate back once with the ground, and
    // chooses again a ground that does not cover the background and a
    // background every mark can be told from; the marks keep their colours.
    use inku_ddl::ResolvedInstructionLanguage::{En, Ja};
    for (language, source, circle, choose_again, ground_choices) in [
        (
            En,
            "Mezzotint.\nplace one black circle at horizontal 0.5, vertical 0.5.\nplace one white square at horizontal 0.5, vertical 0.5.",
            "place one black circle at horizontal 0.5, vertical 0.5",
            "choose again a ground that does not cover the background and a background color that every mark of the plan can be told from",
            "The ground choices leave out the grounds that cover the background (charcoal_ground, mezzotint).",
        ),
        (
            Ja,
            "メゾチント。\n画面の横0.5、縦0.5の位置に、黒の円を1個置く。\n画面の横0.5、縦0.5の位置に、白の四角を1個置く。",
            "画面の横0.5、縦0.5の位置に、黒の円を1個置く",
            "地を背景を覆わないものに、背景を下絵のどの痕とも見分けられる色に選び直して",
            "地の選択肢からは、背景を覆う地（charcoal_ground・mezzotint）を除いてある。",
        ),
    ] {
        let output = ground_answer(&ground_start(observed_config(language)), source);
        let state = output.snapshot;
        let returned = output
            .events
            .iter()
            .find(|event| event.tag == "stage1_returned")
            .expect("the candidate goes back to the reader");
        assert_eq!(returned.payload["reason"], "ground_coloured_layers");
        assert_eq!(returned.payload["ground"], "mezzotint");
        assert_eq!(returned.payload["layers"], 1);
        let feedback = &stage1_message(&state)["background_feedback"];
        assert_eq!(feedback["ground"], "mezzotint");
        let layers = feedback["layers"].as_array().unwrap();
        assert_eq!(layers.len(), 1, "{source}");
        assert_eq!(
            layers[0]["text"]
                .as_str()
                .unwrap()
                .trim_end_matches(['.', '。']),
            circle
        );
        let action = state.action.as_ref().unwrap();
        let system = action.payload["prompt"]["system"].as_str().unwrap();
        assert!(system.contains(choose_again), "{system}");
        assert!(system.contains(ground_choices), "{system}");
        let schema = &action.payload["prompt"]["response_schema"]["properties"];
        let grounds = schema["ground"]["enum"].as_array().unwrap();
        for ground in ["charcoal_ground", "mezzotint"] {
            assert!(!grounds.iter().any(|choice| choice == ground), "{ground}");
        }
        for ground in ["paper", "ink_wash_ground", "unspecified"] {
            assert!(grounds.iter().any(|choice| choice == ground), "{ground}");
        }
        let backgrounds = schema["background"]["enum"].as_array().unwrap();
        for colour in ["white", "black", "unspecified"] {
            assert!(
                !backgrounds.iter().any(|choice| choice == colour),
                "{colour}"
            );
        }
    }
}

#[test]
fn stage1_keeps_a_covering_ground_whose_marks_show() {
    // White and gray stand clear of the mezzotint plate, and black lies 0.41
    // from the charcoal over white: no layer hides, so nothing goes back.
    for source in [
        "Mezzotint.\nplace one white circle at horizontal 0.5, vertical 0.5.\nplace one gray square at horizontal 0.5, vertical 0.5.",
        "Charcoal ground.\nplace one black circle at horizontal 0.5, vertical 0.5.",
    ] {
        let output = ground_answer(
            &ground_start(observed_config(inku_ddl::ResolvedInstructionLanguage::En)),
            source,
        );
        assert!(
            output
                .events
                .iter()
                .all(|event| event.tag != "stage1_returned"),
            "{source}"
        );
        let commit = output.snapshot.action.as_ref().unwrap();
        assert_eq!(commit.tag, "commit_visible_normalized_ddl", "{source}");
        assert_eq!(commit.payload["document"]["source"], declared(source));
    }
}

#[test]
fn the_background_choices_stay_whole_when_every_colour_is_a_mark() {
    let every_colour = [
        "white", "black", "blue", "red", "green", "gray", "yellow", "orange", "purple",
    ]
    .map(|colour| format!("place one {colour} circle at horizontal 0.5, vertical 0.5."))
    .join("\n");
    let first = ground_start(config());
    let whole = first.action.as_ref().unwrap().payload["prompt"]["response_schema"]["properties"]
        ["background"]["enum"]
        .clone();
    let state = ground_answer(&first, &every_colour).snapshot;
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "generate_normalized_ddl");
    assert_eq!(
        action.payload["prompt"]["response_schema"]["properties"]["background"]["enum"],
        whole
    );
    assert!(
        action.payload["prompt"]["system"]
            .as_str()
            .unwrap()
            .contains("When the description states the background color")
    );
}

const COMPOSED_DESCRIPTION: &str = "A red circle above black dots scattered at the bottom";

fn plan_layer(
    action: &str,
    shape: &str,
    count: u32,
    position: &str,
    size: &str,
    color: &str,
) -> serde_json::Value {
    let length = match size {
        "very_small" => 0.09,
        "small" => 0.12,
        "large" => 0.36,
        "very_large" => 0.42,
        _ => 0.24,
    };
    let size = match shape {
        "circle" | "point" => json!({"kind":"diameter","diameter":length}),
        "square" => json!({"kind":"side","side":length}),
        "line" => json!({"kind":"length","length":length}),
        _ => serde_json::Value::Null,
    };
    let mut layer = json!({
        "action": action, "angle": "unspecified", "bleeding": "unspecified", "color": color,
        "continuity": "unspecified", "count": count, "handling": "dense",
        "line_up_direction": "unspecified", "motion_amplitude": "unspecified",
        "motion_quality": "unspecified", "position": position, "proportion": "unspecified",
        "shape": shape, "size": size, "surface": if shape == "point" { "empty" } else { "flat" },
        "thinness": "unspecified", "tool": "pen"
    });
    for field in ["angle", "position", "line_up_direction"] {
        layer.as_object_mut().unwrap().remove(field);
    }
    if position != "unspecified" {
        let numbers = match position {
            "top" => ["0", "1", "0", "1/3"],
            "bottom" => ["0", "1", "2/3", "1"],
            "left" => ["0", "1/3", "0", "1"],
            "right" => ["2/3", "1", "0", "1"],
            _ => ["1/3", "2/3", "1/3", "2/3"],
        };
        layer["place"] = json!({"kind":"range","words":position,"numbers":numbers});
    }
    layer
}

/// A plan as Stage 1 returns it: a field, a focal circle and dots the
/// description places at the bottom.
fn composed_plan_response() -> serde_json::Value {
    json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
        plan_layer("place", "circle", 1, "unspecified", "small", "red"),
        plan_layer("scatter", "point", 12, "bottom", "very_small", "black"),
    ]})
}

fn composition_start(composition: Option<CompositionConfig>) -> PipelineSnapshot {
    let mut pipeline_config = config();
    pipeline_config.composition = composition;
    started_description(pipeline_config)
}

fn started_description(pipeline_config: PipelineConfig) -> PipelineSnapshot {
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "composition".into(),
            authoring_nonce: "composition-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: COMPOSED_DESCRIPTION.into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    run(None, &start).snapshot
}

fn stage1_system(state: &PipelineSnapshot) -> &str {
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "generate_normalized_ddl");
    action.payload["prompt"]["system"].as_str().unwrap()
}

fn plan_answer(state: &PipelineSnapshot) -> StepOutput {
    plan_answer_with(state, &composed_plan_response())
}

fn plan_answer_with(state: &PipelineSnapshot, plan: &serde_json::Value) -> StepOutput {
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "generate_normalized_ddl");
    let result = PipelineInput::EffectResult {
        result: EffectResult::NormalizedDdlGenerated {
            identity: action.identity.clone(),
            response: plan.to_string(),
            elapsed_ms: DecimalU64::new(20),
        },
    };
    run(Some(state), &envelope(Some(state), result))
}

fn committed_source(state: &PipelineSnapshot) -> String {
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "commit_visible_normalized_ddl");
    action.payload["document"]["source"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A new DDL as the run commits it: the square paper's ratio declared first
/// (DDL 26).
fn declared(source: &str) -> String {
    inku_ddl::declare_canvas_ratio(
        source,
        inku_score::CanvasRatio {
            width_units: 1,
            height_units: 1,
        },
        inku_ddl::ResolvedInstructionLanguage::En,
        inku_ddl::CanvasRatioWriting::ReplaceDeclared,
    )
}

/// The sentences of a committed new DDL after its declaration.
fn ddl_lines(source: &str) -> Vec<&str> {
    let mut lines = source.lines();
    assert_eq!(lines.next(), Some("Aspect ratio 1:1."), "{source}");
    lines.collect()
}

pub(crate) fn tags(output: &StepOutput) -> Vec<&str> {
    output
        .events
        .iter()
        .map(|event| event.tag.as_str())
        .collect()
}

#[test]
fn a_composing_run_reads_the_settled_plan_and_commits_marked_ranges() {
    let pending = composition_start(Some(CompositionConfig { read: true }));
    // A composing run asks Stage 1 for a place only where the description states one.
    assert!(stage1_system(&pending).contains("8. Only where the description"));
    let reading_requested = plan_answer(&pending);
    let state = reading_requested.snapshot;
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "read_composition");
    assert_eq!(
        serde_json::to_value(state.run_progress().unwrap()).unwrap(),
        json!({
            "current": {"kind":"provider", "action":"read_composition"},
            "finished": [{"action":"generate_normalized_ddl", "outcome":"ready", "facts":{}}]
        })
    );
    assert!(state.composition.is_some());
    let message = action.payload["prompt"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("Description:\nA red circle above black dots"),
        "{message}"
    );
    assert!(message.contains("[fixed]"), "{message}");
    let reading = json!({
        "thesis": "a lone circle above a floor of dots",
        "roles": ["field", "focal", "scattered"],
        "relations": [{"type": "above", "layers": [1, 2], "side": "unspecified", "toward": "unspecified"}],
        "tension": {"motion": "still", "focus": "unspecified", "vertical": "unspecified",
                    "balance": "unspecified", "symmetry": "unspecified", "void": "unspecified"},
        "stated_places": [{"layer": 2, "words": "at the bottom", "place": "bottom"}]
    });
    let result = PipelineInput::EffectResult {
        result: EffectResult::CompositionRead {
            identity: action.identity.clone(),
            response: reading.to_string(),
            elapsed_ms: DecimalU64::new(30),
        },
    };
    let read = run(Some(&state), &envelope(Some(&state), result));
    assert!(
        tags(&read).contains(&"composition_read"),
        "{:?}",
        tags(&read)
    );
    let source = committed_source(&read.snapshot);
    let lines = ddl_lines(&source);
    // The field and the circle are placed by the composition; the dots keep the
    // place the description states.
    assert!(lines[2].contains(" (horizontal "), "{source}");
    assert!(lines[3].contains(" (horizontal "), "{source}");
    assert!(
        lines[4].ends_with(" at \"bottom\" (horizontal 0 to 1, vertical 2/3 to 1)."),
        "{source}"
    );
    assert!(read.snapshot.composition.is_none());
    let committed = run(
        Some(&read.snapshot),
        &envelope(Some(&read.snapshot), ack(&read.snapshot)),
    )
    .snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}",
        committed.phase
    );
}

/// I-711 C5: the joints a reading returns reach the committed DDL. The joint
/// the check keeps is printed with its phrase; the one it drops is named in the
/// reading's event.
#[test]
fn typed_placements_preserve_equal_numbers_and_repair_retired_fields() {
    let pending = composition_start(Some(CompositionConfig { read: false }));
    let mut plan = composed_plan_response();
    for slot in ["position", "angle", "line_up_direction"] {
        let mut old = plan.clone();
        old["layers"][1][slot] = json!("unspecified");
        let retry = plan_answer_with(&pending, &old).snapshot;
        assert_eq!(retry.action.unwrap().tag, "generate_normalized_ddl");
    }
    plan["layers"][2]["place"] =
        json!({"kind":"range","words":"below","numbers":["0","1","0.5","1"]});
    let first = committed_source(&plan_answer_with(&pending, &plan).snapshot);
    plan["layers"][2]["place"] =
        json!({"kind":"range","words":"low","numbers":["0","1","1/2","1"]});
    let second = committed_source(&plan_answer_with(&pending, &plan).snapshot);
    assert_eq!(
        first.replace("below", "low").replace(
            "\"low\" (horizontal 0 to 1, vertical 0.5",
            "\"low\" (horizontal 0 to 1, vertical 1/2"
        ),
        second
    );
    assert!(second.contains("vertical 1/2 to 1"));
}

#[test]
fn a_law_moves_the_partner_and_reattaches_the_joint_without_a_request() {
    let mut c = config();
    c.composition = Some(CompositionConfig { read: true });
    c.laws = Some(LawsConfig {});
    let pending = started_description(c);
    let mut plan = composed_plan_response();
    plan["layers"][1] = plan_layer("place", "circle", 1, "unspecified", "large", "red");
    plan["layers"][1]["place"] = json!({"kind":"point","words":"center","numbers":["0.5","0.5"]});
    plan["layers"][2] = plan_layer("place", "circle", 1, "unspecified", "very_small", "black");
    let state = plan_answer_with(&pending, &plan).snapshot;
    let reading = json!({"roles":["field","focal","secondary"],"relations":[],"tension":{},"thesis":"a pair",
            "joints":[{"type":"inside","layers":[2,1],"words":"black"}]});
    let input = PipelineInput::EffectResult {
        result: EffectResult::CompositionRead {
            identity: state.action.as_ref().unwrap().identity.clone(),
            response: reading.to_string(),
            elapsed_ms: DecimalU64::new(10),
        },
    };
    let asked = run(Some(&state), &envelope(Some(&state), input)).snapshot;
    assert_eq!(asked.action.as_ref().unwrap().tag, "choose_laws");
    let before = &asked.placement_record.as_ref().unwrap()["placements"][2];
    let done = laws_answer(&asked, &one_law()).snapshot;
    let source = committed_source(&done);
    let placements = &done.placement_record.as_ref().unwrap()["placements"];
    let after = &placements[2];
    assert_eq!(placements[1]["by"], "law", "{source} {placements}");
    assert_eq!(placements[1]["words"], "center");
    assert_eq!(after["by"], "composition");
    assert_eq!(after["words"], "black");
    assert_ne!(before["numbers"], after["numbers"], "{source} {placements}");
    assert_eq!(after["refs"][0]["numbers"], placements[1]["numbers"]);
}

#[test]
fn numeric_joints_keep_their_partner_on_a_wide_canvas() {
    for kind in [
        "rests_on",
        "inside",
        "overlaps",
        "crosses",
        "continues_from",
    ] {
        let mut c = config();
        let mut host = serde_json::to_value(&c.compiler.host).unwrap();
        host["canvas_format_id"] = json!("wide");
        c.compiler.host = serde_json::from_value(host).unwrap();
        c.composition = Some(CompositionConfig { read: true });
        let pending = started_description(c);
        let line = matches!(kind, "crosses" | "continues_from");
        let mut partner = plan_layer(
            "place",
            "square",
            1,
            "unspecified",
            if kind == "crosses" { "small" } else { "large" },
            "gray",
        );
        partner["place"] = json!({"kind":"point","words":"center","numbers":["0.5","0.5"]});
        let plan = json!({"ground":"paper","background":"white","plugins":[],"layers":[partner,
            plan_layer(if line{"draw"}else{"place"},if line{"line"}else{"circle"},1,"unspecified",if kind=="crosses"{"large"}else{"small"},"red")]});
        let state = plan_answer_with(&pending, &plan).snapshot;
        let action = state.action.as_ref().unwrap();
        assert_eq!(action.tag, "read_composition");
        let reading = json!({"roles":["field","focal"],"relations":[],"tension":{},"thesis":"a pair",
            "joints":[{"type":kind,"layers":[1,0],"words":"a"}]});
        let input = PipelineInput::EffectResult {
            result: EffectResult::CompositionRead {
                identity: action.identity.clone(),
                response: reading.to_string(),
                elapsed_ms: DecimalU64::new(10),
            },
        };
        let done = run(Some(&state), &envelope(Some(&state), input)).snapshot;
        let source = committed_source(&done);
        let record = done.placement_record.as_ref().unwrap();
        let attachment = &record["placements"][1];
        assert_eq!(attachment["words"], "", "{kind}: {source} {record}");
        assert_eq!(
            attachment["kind"],
            if line { "segment" } else { "point" },
            "{kind}: {source} {record}"
        );
        assert_eq!(
            attachment["refs"][0]["sentence"],
            record["placements"][0]["sentence"]
        );
        assert_eq!(
            attachment["refs"][0]["numbers"],
            record["placements"][0]["numbers"]
        );
        assert!(!source.contains("previous shape"));
        let mut req = json!({"config":done.config,"source":source,"placement_record":record,"seed":"23","work_id":"layout","mode":"principled"});
        req["placement_record"]["placements"][0]["by"] = json!("composition");
        assert_eq!(
            m7_layout(&req)["reason"],
            "no_eligible_placement",
            "{source}"
        );
        req["source"] = json!(source.replacen("horizontal 0.5,", "horizontal 0.4,", 1));
        let flags = String::from_utf8(crate::placement::placement_states_json(
            req.to_string().as_bytes(),
        ))
        .unwrap();
        assert!(flags.contains("reference_moved"), "{source} {flags}");
    }
}

#[test]
fn a_composing_run_writes_the_joints_the_reading_returns() {
    let pending = composition_start(Some(CompositionConfig { read: true }));
    let state = plan_answer(&pending).snapshot;
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "read_composition");
    let reading = json!({
        "thesis": "a lone circle above a floor of dots",
        "roles": ["field", "focal", "scattered"],
        "relations": [{"type": "above", "layers": [1, 2], "side": "unspecified", "toward": "unspecified"}],
        "tension": {"motion": "still", "focus": "unspecified", "vertical": "unspecified",
                    "balance": "unspecified", "symmetry": "unspecified", "void": "unspecified"},
        "stated_places": [{"layer": 2, "words": "at the bottom", "place": "bottom"}],
        "joints": [
            {"type": "overlaps", "layers": [1, 0], "words": "A red circle"},
            {"type": "rests_on", "layers": [2, 0], "words": "black dots scattered at the bottom"}
        ]
    });
    let result = PipelineInput::EffectResult {
        result: EffectResult::CompositionRead {
            identity: action.identity.clone(),
            response: reading.to_string(),
            elapsed_ms: DecimalU64::new(30),
        },
    };
    let read = run(Some(&state), &envelope(Some(&state), result));
    let findings = read
        .events
        .iter()
        .find(|event| event.tag == "composition_read")
        .map(|event| event.payload["findings"].clone());
    // The dots keep the place the description states, so they are not joined.
    assert_eq!(findings, Some(json!(["joint_stated"])));
    let source = committed_source(&read.snapshot);
    let lines = ddl_lines(&source);
    let record = read.snapshot.placement_record.as_ref().unwrap();
    assert!(
        record["placements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["refs"][0]["sentence"].is_string()),
        "{record}"
    );
    assert!(lines[3].contains(" (horizontal "), "{source}");
    assert!(!source.contains("previous shape"), "{source}");
    assert!(
        lines[4].ends_with(" at \"bottom\" (horizontal 0 to 1, vertical 2/3 to 1)."),
        "{source}"
    );
    let committed = run(
        Some(&read.snapshot),
        &envelope(Some(&read.snapshot), ack(&read.snapshot)),
    )
    .snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}",
        committed.phase
    );
}

#[test]
fn a_run_that_does_not_read_composes_from_the_default_reading() {
    let pending = composition_start(Some(CompositionConfig { read: false }));
    let output = plan_answer(&pending);
    let source = committed_source(&output.snapshot);
    let lines = ddl_lines(&source);
    assert!(lines[2].contains(" (horizontal "), "{source}");
    // Without a reading every place the plan set is kept.
    assert!(lines[3].contains(" (horizontal "), "{source}");
    assert!(
        lines[4].ends_with(" at \"bottom\" (horizontal 0 to 1, vertical 2/3 to 1)."),
        "{source}"
    );
}

#[test]
fn a_failed_reading_composes_from_the_default_reading() {
    let pending = composition_start(Some(CompositionConfig { read: true }));
    let mut state = plan_answer(&pending).snapshot;
    let mut last = None;
    for _ in 0..2 {
        let action = state.action.as_ref().unwrap();
        assert_eq!(action.tag, "read_composition");
        let result = PipelineInput::EffectResult {
            result: EffectResult::ProviderFailed {
                identity: action.identity.clone(),
                failure: ProviderFailure::RateLimited,
                elapsed_ms: DecimalU64::new(10),
                read: None,
                http_status: None,
                http_message: None,
            },
        };
        let output = run(Some(&state), &envelope(Some(&state), result));
        state = output.snapshot.clone();
        last = Some(output);
    }
    let last = last.unwrap();
    assert!(
        tags(&last).contains(&"composition_fallback"),
        "{:?}",
        tags(&last)
    );
    assert!(committed_source(&state).contains(" (horizontal "));
}

/// A white circle on the white ground sends the plan back to Stage 1 once,
/// keeping the candidate in case the returned request fails. The second plan
/// settles and is read for composition; the kept candidate belongs to the
/// returned request only (observed 2026-10-04: passing the reading failed with
/// invalid_state because the kept candidate outlived Stage 1).
#[test]
fn a_returned_stage1_settles_into_the_composition_reading() {
    let answer = |state: &PipelineSnapshot, plan: serde_json::Value| {
        let action = state.action.as_ref().unwrap();
        assert_eq!(action.tag, "generate_normalized_ddl");
        let result = PipelineInput::EffectResult {
            result: EffectResult::NormalizedDdlGenerated {
                identity: action.identity.clone(),
                response: plan.to_string(),
                elapsed_ms: DecimalU64::new(20),
            },
        };
        run(Some(state), &envelope(Some(state), result))
    };
    let pending = composition_start(Some(CompositionConfig { read: true }));
    let white_on_white = json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("place", "circle", 1, "unspecified", "small", "white"),
        plan_layer("place", "square", 1, "unspecified", "small", "black"),
    ]});
    let returned = answer(&pending, white_on_white);
    assert!(
        tags(&returned).contains(&"stage1_returned"),
        "{:?}",
        tags(&returned)
    );
    assert!(returned.snapshot.stage1_fallback.is_some());
    let settled = answer(&returned.snapshot, composed_plan_response()).snapshot;
    let action = settled.action.as_ref().unwrap();
    assert_eq!(action.tag, "read_composition");
    assert!(settled.stage1_fallback.is_none() && settled.stage1_fallback_plan.is_none());
    let reading = json!({
        "thesis": "a lone circle above a floor of dots",
        "roles": ["field", "focal", "scattered"],
        "relations": [{"type": "above", "layers": [1, 2], "side": "unspecified", "toward": "unspecified"}],
        "tension": {"motion": "still", "focus": "unspecified", "vertical": "unspecified",
                    "balance": "unspecified", "symmetry": "unspecified", "void": "unspecified"},
        "stated_places": [{"layer": 2, "words": "at the bottom", "place": "bottom"}]
    });
    let result = PipelineInput::EffectResult {
        result: EffectResult::CompositionRead {
            identity: action.identity.clone(),
            response: reading.to_string(),
            elapsed_ms: DecimalU64::new(30),
        },
    };
    let read = run(Some(&settled), &envelope(Some(&settled), result));
    assert!(
        tags(&read).contains(&"composition_read"),
        "{:?}",
        tags(&read)
    );
    assert!(committed_source(&read.snapshot).contains(" (horizontal "));
    let committed = run(
        Some(&read.snapshot),
        &envelope(Some(&read.snapshot), ack(&read.snapshot)),
    )
    .snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}",
        committed.phase
    );
}

#[test]
fn a_run_without_composition_commits_the_plan_as_printed() {
    let pending = composition_start(None);
    // Without the step Stage 1 keeps the principle that spreads the layers itself.
    let system = stage1_system(&pending);
    assert!(stage1_system(&pending).contains("8. Only where the description"));
    assert!(!system.contains("8. Choose a place only"));
    let output = plan_answer(&pending);
    let source = committed_source(&output.snapshot);
    assert_eq!(source.matches(" (horizontal ").count(), 1, "{source}");
    assert!(
        !tags(&output)
            .iter()
            .any(|tag| tag.starts_with("composition"))
    );
}

#[test]
fn saved_compiler_options_with_the_retired_variation_still_read() {
    // The explicit variation was retired on 2026-10-04, but saved fork contexts
    // and older hosts still carry `stage15_variation`, as null or as an
    // amplitude and seed pair. Both read as the options without it, and the
    // retired key is not written again.
    let options = config().compiler;
    let written = serde_json::to_value(&options).unwrap();
    assert!(written.get("stage15_variation").is_none());
    for retired in [
        serde_json::Value::Null,
        json!({"amplitude": "large", "seed": "9"}),
    ] {
        let mut saved = written.clone();
        saved["stage15_variation"] = retired;
        let read: CompilerOptions = serde_json::from_value(saved).unwrap();
        assert_eq!(read, options);
    }
}

/// A run that composes from the default reading and then asks for its laws.
fn laws_start(laws: Option<LawsConfig>) -> PipelineSnapshot {
    let mut pipeline_config = config();
    pipeline_config.composition = Some(CompositionConfig { read: false });
    pipeline_config.laws = laws;
    started_description(pipeline_config)
}

fn laws_reply(state: &PipelineSnapshot, result: EffectResult) -> StepOutput {
    assert_eq!(state.action.as_ref().unwrap().tag, "choose_laws");
    run(
        Some(state),
        &envelope(Some(state), PipelineInput::EffectResult { result }),
    )
}

fn laws_answer(state: &PipelineSnapshot, answer: &serde_json::Value) -> StepOutput {
    let identity = state.action.as_ref().unwrap().identity.clone();
    laws_reply(
        state,
        EffectResult::LawsChosen {
            identity,
            response: answer.to_string(),
            elapsed_ms: DecimalU64::new(30),
        },
    )
}

/// The red circle on the golden section's upper left crossing, the dots far
/// away in aerial perspective (the composed plan's layers 1 and 2).
fn two_laws() -> serde_json::Value {
    json!({"main_law": "B1", "description_counts": [],
           "laws": {"B1": {"targets": [{"layer": 1, "at": "point_ul"}]}, "B15": {"layers": [2]}},
           "reason": "“A red circle” leads the picture."})
}

fn one_law() -> serde_json::Value {
    json!({"main_law": "B1", "description_counts": [],
           "laws": {"B1": {"targets": [{"layer": 1, "at": "point_ul"}]}},
           "reason": "“A red circle” leads the picture."})
}

/// An answer the tool refuses: its main law is not among its laws.
fn main_law_missing() -> serde_json::Value {
    json!({"main_law": "B1", "description_counts": [],
           "laws": {"B15": {"layers": [2]}},
           "reason": "“A red circle” leads the picture."})
}

/// A plan whose large circle the description places at the bottom.
fn bottom_circle_plan_response() -> serde_json::Value {
    json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
        plan_layer("place", "circle", 1, "bottom", "large", "red"),
    ]})
}

/// The circle (the composed plan's layer 1) placed by the golden section.
fn golden(at: &str) -> serde_json::Value {
    json!({"main_law": "B1", "description_counts": [],
           "laws": {"B1": {"targets": [{"layer": 1, "at": at}]},
                    "B21": {"targets": [{"layer": 1, "hand": "still"}]}},
           "reason": "“A red circle” leads the picture."})
}

pub(crate) fn event<'a>(output: &'a StepOutput, tag: &str) -> Option<&'a serde_json::Value> {
    output
        .events
        .iter()
        .find(|event| event.tag == tag)
        .map(|event| &event.payload)
}

#[test]
fn m7_object_angle() {
    let mut c = config();
    c.definitions=vec![inku_ddl::MacroDefinition::from_json(&json!({"schema":"inku.macro-definition.v2","namespace":"Trial","id":"Boat","names":{"ja":["舟"],"en":["boat"]},"kind":"object","aspect":"2:1","counter":"general","version":"1.0.0","parameters":{},"components":{},"body":[]}).to_string()).unwrap()];
    let source = r#"Place 2 {boat} with orientation "tilted" (rotated 30 degrees)."#;
    let doc = crate::recompose::document(source, c.language, &c.definitions).unwrap();
    assert!(inku_ddl::placement_record::written(&doc).is_empty());
    assert!(
        !inku_ddl::work_plan::work_plan_capabilities().placement_kinds["object"]
            .iter()
            .any(|k| k == "angle")
    );
}

#[test]
fn m7_retry_keeps_json_and_raw_layer_index() {
    let start = laws_start(None);
    let mut plan = composed_plan_response();
    plan["layers"][1]["place"] = json!({"kind":"point","words":"high","numbers":["9","1"]});
    plan["layers"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({"shape":"unknown"}));
    let retry = plan_answer_with(&start, &plan);
    let prompt = &retry.snapshot.action.as_ref().unwrap().payload["prompt"];
    let parsed: crate::prompts::LlmPrompt = serde_json::from_value(prompt.clone()).unwrap();
    let schema = serde_json::to_string(&parsed.response_schema).unwrap();
    assert_eq!(
        crate::prompts::hash_prompt(parsed, &schema).prompt_digest,
        prompt["prompt_digest"]
    );
    assert_ne!(
        prompt["prompt_digest"],
        start.action.as_ref().unwrap().payload["prompt"]["prompt_digest"]
    );
    let body: serde_json::Value =
        serde_json::from_str(prompt["message"].as_str().unwrap()).unwrap();
    assert_eq!(
        body["place_feedback"],
        json!([{"layer":2,"field":"place","reason":"invalid_numbers"}])
    );
    assert_eq!(
        stage1_system(&retry.snapshot)
            .matches("# response_schema")
            .count(),
        1
    );
    assert_eq!(
        event(&retry, "retry_scheduled").unwrap()["issues"],
        body["place_feedback"]
    );
}

#[test]
fn m7_record_controls_the_movable_layers() {
    let done = plan_answer(&laws_start(None)).snapshot;
    let mut req = json!({"config":done.config,"source":committed_source(&done),"placement_record":done.placement_record,"seed":"23","work_id":"layout","mode":"principled"});
    req["laws_layers"] = json!({"schema":"inku.laws-layers.v1","layers":[{"kind":"laws","laws":["B1"],"sentences":[ddl_lines(&committed_source(&done))[3]]}]});
    assert_eq!(m7_layout(&req)["outcome"], "recomposed");
    for by in ["law", "author", "placer", "composition"] {
        req["placement_record"]["placements"][1]["by"] = json!(by);
        if by == "composition" {
            req["placement_record"]["placements"][1]["numbers"] = json!(["0", "1", "0", "1"]);
        }
        let result = m7_layout(&req);
        assert_eq!(result["reason"], "no_other_answer", "{by} {result}");
    }
    req["placement_record"] = json!(null);
    assert_eq!(m7_layout(&req)["reason"], "missing_placement_record");
    req["laws_layers"] = json!(null);
    req["mode"] = json!("chance");
    for place in [
        "the bottom (horizontal 0 to 1, vertical 2/3 to 1)",
        "the range horizontal 0 to 1, vertical 2/3 to 1",
    ] {
        req["source"] = json!(format!("Place one red circle at {place}."));
        let result = m7_layout(&req);
        assert_eq!(result["outcome"], "recomposed", "{place} {result}");
    }
    req["source"] = json!(
        "Place one red circle at the bottom (horizontal 0 to 1, vertical 2/3 to 1).\nPlace one blue square at \"high\" (horizontal 0.5, vertical 0.2)."
    );
    assert_ne!(m7_layout(&req)["reason"], "missing_placement_record");
}

#[test]
fn m7_card_keeps_words() {
    let mut plan = composed_plan_response();
    plan["layers"][1]["place"] = json!({"kind":"point","words":"above","numbers":["0.4","0.25"]});
    let asked = plan_answer_with(&laws_start(Some(LawsConfig {})), &plan).snapshot;
    let result = laws_answer(
        &asked,
        &json!({"main_law":"C4","description_counts":[],"laws":{"C4":{"layer":1,"repeats":3,"sequence":["echo"],"path":"row"},"B15":{"layers":[2]}},"reason":"“A red circle” leads the picture."}),
    );
    let events = serde_json::to_string(&result.events).unwrap();
    assert!(events.contains("laws_chosen"), "{events}");
    let rows = result.snapshot.placement_record.as_ref().unwrap()["placements"]
        .as_array()
        .unwrap();
    let above: Vec<_> = rows.iter().filter(|r| r["words"] == "above").collect();
    assert_eq!(above.len(), 5, "{rows:?}");
    assert!(
        above
            .iter()
            .all(|r| r["by"] == "law" && r["law"] == "C4" && r["numbers"] == r["goal"])
    );
    assert!(committed_source(&result.snapshot).contains("\"above\""));
}

#[test]
fn m7_color_copy_tracks_top_partner_and_rejects_missing_partner() {
    let mut state = plan_answer_with(
        &colors_start(UNCOLORED_DESCRIPTION, None),
        &green_field_plan_response(),
    )
    .snapshot;
    let printed = &mut state.colors.as_mut().unwrap().printed;
    printed.plan.layers[1].place.as_mut().unwrap().partner = Some(0);
    let mut copy = printed.clone();
    copy.plan.layers.swap(0, 1);
    copy.plan.layers.push(copy.plan.layers[1].clone());
    copy.numeric.push(None);
    let mut print = crate::colors::ColorsPrint {
        printed: copy,
        from: vec![1, 0, 2, 0],
        under: [1].into(),
        changed: Default::default(),
    };
    crate::machine::plan_places::remap_partners(&mut print).unwrap();
    assert_eq!(
        print.printed.plan.layers[0].place.as_ref().unwrap().partner,
        Some(3)
    );
    printed.plan.layers[1].place.as_mut().unwrap().partner = Some(99);
    let mut doc = state.colors.as_ref().unwrap().document.clone();
    print.printed.plan.layers[1]
        .attributes
        .insert(inku_ddl::work_plan::WorkPlanSlot::Color, "black".into());
    doc.source = print.printed.source(state.config.language, &[]);
    let mut saved = state.clone();
    crate::machine::plan_places::remember(
        &mut saved,
        &doc,
        &print.printed.plan,
        Some(&print.printed),
    );
    let entries = &saved.placement_record.unwrap()["placements"];
    assert_eq!(
        entries[0]["refs"][0]["sentence"], entries[3]["sentence"],
        "{entries}"
    );
    assert_ne!(entries[1]["sentence"], entries[3]["sentence"]);
    state.seal().unwrap();
    let result = colors_answer(&state, &vivid_blue());
    assert_eq!(
        event(&result, "colors_fallback").unwrap()["failure"],
        "joint_partner"
    );
}

#[test]
fn m7_scene_is_not_a_layout_layer() {
    let done = plan_answer(&laws_start(None)).snapshot;
    let mut c = done.config.clone();
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
    ))
    .unwrap();
    c.definitions = fixture["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            inku_ddl::MacroDefinition::from_json(
                &inku_ddl::migrate_macro_definition_from_saijiki_v1(&e["definition"])
                    .unwrap()
                    .definition
                    .to_string(),
            )
            .unwrap()
        })
        .collect();
    let source = committed_source(&done).replace("Paper.", "Paper.\n{fallen leaves}.");
    assert!(source.contains("{fallen leaves}"));
    let req = json!({"config":c,"source":source,"placement_record":done.placement_record,"seed":"23","work_id":"layout","mode":"principled"});
    let result = m7_layout(&req);
    assert_eq!(result["outcome"], "recomposed", "{result}");
    assert!(
        result["source"]
            .as_str()
            .unwrap()
            .contains("{fallen leaves}.")
    );
}

fn m7_layout(req: &serde_json::Value) -> serde_json::Value {
    serde_json::from_slice(&crate::recompose::recompose_json(
        req.to_string().as_bytes(),
    ))
    .unwrap()
}

#[test]
fn m7_a_single_fill_can_keep_its_range_and_be_drawn() {
    let mut plan = composed_plan_response();
    plan["layers"].as_array_mut().unwrap().truncate(1);
    let done = plan_answer_with(&laws_start(None), &plan).snapshot;
    for (mode, reason) in [("chance", "same_ranges"), ("principled", "no_other_answer")] {
        let result = m7_layout(
            &json!({"config":done.config,"source":committed_source(&done),"placement_record":done.placement_record,"seed":"23","work_id":"fill","mode":mode}),
        );
        assert_eq!(result["reason"], reason, "{result}");
    }
}

#[test]
fn m7_points_and_segments_keep_the_selected_region() {
    for kind in ["point", "segment"] {
        let mut plan = composed_plan_response();
        if kind == "segment" {
            plan["layers"][1] =
                plan_layer("draw", "free_line", 1, "unspecified", "unspecified", "red");
        }
        plan["layers"][1]["place"] = json!({"kind":kind,"words":"above","numbers":[]});
        let done = plan_answer_with(&laws_start(None), &plan).snapshot;
        let record = done.placement_record.as_ref().unwrap();
        let key = &record["placements"][1]["region"];
        assert!(key.is_string(), "{record}");
        let result = m7_layout(
            &json!({"config":done.config,"source":committed_source(&done),"placement_record":record,"seed":"23","work_id":"layout","mode":"principled"}),
        );
        assert_eq!(result["moves"][0]["from_key"], *key, "{result}");
        assert_ne!(result["moves"][0]["to_key"], *key);
    }
}

#[test]
fn typed_layout_keeps_the_fixed_phrase_and_updates_the_record_twice() {
    let done = plan_answer(&laws_start(None)).snapshot;
    let mut req = json!({"config":done.config,"source":committed_source(&done),"placement_record":done.placement_record,"seed":"23","work_id":"layout","mode":"principled"});
    for mode in ["principled", "chance"] {
        req["mode"] = json!(mode);
        let result: serde_json::Value = serde_json::from_slice(&crate::recompose::recompose_json(
            req.to_string().as_bytes(),
        ))
        .unwrap();
        assert_eq!(result["outcome"], "recomposed", "{result}");
        assert!(
            result["source"]
                .as_str()
                .unwrap()
                .contains("at \"bottom\" (horizontal 0 to 1, vertical 2/3 to 1)")
        );
        req["source"] = result["source"].clone();
        req["placement_record"] = result["placement_record"].clone();
    }
}

#[test]
fn typed_law_badge_follows_a_numeric_edit_and_refitting_is_stable() {
    let asked = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    let done = laws_answer(&asked, &two_laws()).snapshot;
    let source = committed_source(&done);
    let mut req = json!({"config":done.config,"source":source,"operation":"refit","laws_basis":done.laws_basis,"placement_record":done.placement_record});
    let flags = |r: &serde_json::Value| {
        String::from_utf8(crate::placement::placement_states_json(
            r.to_string().as_bytes(),
        ))
        .unwrap()
    };
    assert!(!flags(&req).contains("off_law"));
    req["source"] = json!(source.replace("0.381966", "0.25"));
    assert!(
        flags(&req).contains("off_law"),
        "{} {:?}",
        flags(&req),
        done.placement_record
    );
    for _ in 0..2 {
        let result: serde_json::Value = serde_json::from_slice(
            &crate::placement::placement_rewrite_json(req.to_string().as_bytes()),
        )
        .unwrap();
        assert_eq!(result["source"], source, "{result}");
        req["source"] = result["source"].clone();
        req["placement_record"] = result["placement_record"].clone();
    }
}

#[test]
fn a_run_with_laws_asks_for_them_and_commits_what_they_print() {
    let pending = laws_start(Some(LawsConfig {}));
    let asked = plan_answer(&pending).snapshot;
    let action = asked.action.as_ref().unwrap();
    assert_eq!(action.tag, "choose_laws");
    assert!(asked.laws.is_some());
    let message = action.payload["prompt"]["message"].as_str().unwrap();
    assert!(
        message.starts_with(&format!("## Description\n{COMPOSED_DESCRIPTION}")),
        "{message}"
    );
    let chosen = laws_answer(&asked, &two_laws());
    assert_eq!(
        event(&chosen, "laws_chosen").map(|payload| payload["laws"].clone()),
        Some(json!(["B1", "B15"])),
        "{:?}",
        tags(&chosen)
    );
    let source = committed_source(&chosen.snapshot);
    let lines = ddl_lines(&source);
    // The field keeps its range; the circle is on the crossing in numbers; the
    // dots are smaller, at the place the description states.
    assert!(lines[2].contains(" (horizontal "), "{source}");
    assert!(
        lines[3].ends_with(" at horizontal 0.381966, vertical 0.381966."),
        "{source}"
    );
    assert!(lines[4].contains(" radius "), "{source}");
    assert!(
        lines[4].ends_with(" at \"bottom\" (horizontal 0 to 1, vertical 2/3 to 1)."),
        "{source}"
    );
    assert!(chosen.snapshot.laws.is_none());
    // The work keeps the record of the circle the laws placed; the dots, made
    // smaller, keep the place the description states (2026-10-20).
    let record = chosen
        .snapshot
        .laws_layers
        .clone()
        .expect("a laws layers record");
    assert_eq!(record.layers.len(), 1, "{record:?}");
    assert_eq!(record.layers[0].sentences, vec![lines[3].trim().to_owned()]);
    assert_eq!(record.layers[0].laws, vec!["B1".to_owned()]);
    let committed = run(
        Some(&chosen.snapshot),
        &envelope(Some(&chosen.snapshot), ack(&chosen.snapshot)),
    )
    .snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}",
        committed.phase
    );
    assert_eq!(committed.laws_layers, Some(record));
}

/// A law the work cannot hold where the answer puts it is refused with the way
/// out, not with the schema's choices alone: the circle is the only closed
/// shape B6 could size, and C4 cannot keep the one circle the description writes.
#[test]
fn a_law_a_layer_cannot_take_is_refused_with_the_way_out() {
    let cases = [
        (
            json!({"main_law": "B6", "description_counts": [],
                   "laws": {"B6": {"main": 1, "secondary": [2]}, "B15": {"layers": [2]}},
                   "reason": "“A red circle” leads the picture."}),
            "subordination_none",
            "besides B6's base layer 1, no layer (a closed shape or an arc) can be its \
             secondary or accent; drop B6",
        ),
        (
            json!({"main_law": "C4",
                   "description_counts": [{"layer": 1, "words": "A red circle"}],
                   "laws": {"C4": {"layer": 1, "repeats": 3, "sequence": ["echo"], "path": "row"},
                            "B15": {"layers": [2]}},
                   "reason": "“A red circle” leads the picture."}),
            "repeats_cannot_keep",
            "layer 1 keeps the count the description writes, 1, but C4 repeats three times at \
             least, so C4 cannot take this layer; drop C4 or put it on another layer",
        ),
    ];
    for (answer, detail, reason) in cases {
        let asked = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
        let refused = laws_answer(&asked, &answer);
        let retried = event(&refused, "retry_scheduled").expect("a retry");
        assert_eq!(retried["failure"], "semantic_violation");
        assert_eq!(retried["detail"], detail);
        let message = refused.snapshot.action.as_ref().unwrap().payload["prompt"]["message"]
            .as_str()
            .unwrap();
        assert!(
            message.ends_with(&format!(
                "The previous answer could not be used: {reason}\nReturn a corrected answer."
            )),
            "{message}"
        );
    }
}

#[test]
fn a_request_from_the_third_lists_the_reasons_refused_before() {
    // B6, then C4, then B6 again: the third request lists B6's reason after
    // C4's, the fourth C4's after B6's, and B6's only once.
    let b6 = json!({"main_law": "B6", "description_counts": [],
                    "laws": {"B6": {"main": 1, "secondary": [2]}, "B15": {"layers": [2]}},
                    "reason": "“A red circle” leads the picture."});
    let c4 = json!({"main_law": "C4",
                    "description_counts": [{"layer": 1, "words": "A red circle"}],
                    "laws": {"C4": {"layer": 1, "repeats": 3, "sequence": ["echo"], "path": "row"},
                             "B15": {"layers": [2]}},
                    "reason": "“A red circle” leads the picture."});
    let b6_reason = "besides B6's base layer 1, no layer (a closed shape or an arc) can be its \
                     secondary or accent; drop B6";
    let c4_reason = "layer 1 keeps the count the description writes, 1, but C4 repeats three times \
                     at least, so C4 cannot take this layer; drop C4 or put it on another layer";
    let mut pipeline_config = config();
    pipeline_config.composition = Some(CompositionConfig { read: false });
    pipeline_config.laws = Some(LawsConfig {});
    pipeline_config.laws_retry = Some(RetryPolicy {
        max_attempts: 4,
        ..pipeline_config.catalog_retry
    });
    let asked = plan_answer(&started_description(pipeline_config)).snapshot;
    let ending = |output: &StepOutput, latest: &str, before: Option<&str>| {
        let message = output.snapshot.action.as_ref().unwrap().payload["prompt"]["message"]
            .as_str()
            .unwrap()
            .to_owned();
        let listed = before.map_or(String::new(), |reason| {
            format!(
                "The answers before it could not be used either, for these reasons (do not \
                 repeat them):\n- {reason}\n"
            )
        });
        let expected = format!(
            "The previous answer could not be used: {latest}\n{listed}Return a corrected answer."
        );
        assert!(message.ends_with(&expected), "{message}");
    };
    let second = laws_answer(&asked, &b6);
    ending(&second, b6_reason, None);
    let third = laws_answer(&second.snapshot, &c4);
    ending(&third, c4_reason, Some(b6_reason));
    let fourth = laws_answer(&third.snapshot, &b6);
    ending(&fourth, b6_reason, Some(c4_reason));
}

/// A layer an answer named with the description's words keeps its count in the
/// answers after it, though they drop it from description_counts: C4 cannot
/// take the one red circle again, and another law can (2026-10-21).
#[test]
fn a_layer_a_refused_answer_quoted_keeps_its_count_after_it() {
    let c4 = |counts: serde_json::Value| {
        json!({"main_law": "C4", "description_counts": counts,
               "laws": {"C4": {"layer": 1, "repeats": 3, "sequence": ["echo"], "path": "row"},
                        "B15": {"layers": [2]}},
               "reason": "“A red circle” leads the picture."})
    };
    let mut pipeline_config = config();
    pipeline_config.composition = Some(CompositionConfig { read: false });
    pipeline_config.laws = Some(LawsConfig {});
    pipeline_config.laws_retry = Some(RetryPolicy {
        max_attempts: 3,
        ..pipeline_config.catalog_retry
    });
    let asked = plan_answer(&started_description(pipeline_config)).snapshot;
    let first = laws_answer(&asked, &c4(json!([{"layer": 1, "words": "A red circle"}])));
    assert_eq!(
        event(&first, "retry_scheduled").expect("a retry")["detail"],
        "repeats_cannot_keep"
    );
    assert_eq!(
        first.snapshot.laws.as_ref().unwrap().counted,
        std::collections::BTreeSet::from([1])
    );
    let second = laws_answer(&first.snapshot, &c4(json!([])));
    assert_eq!(
        event(&second, "retry_scheduled").expect("a retry")["detail"],
        "repeats_cannot_keep"
    );
    let chosen = laws_answer(&second.snapshot, &two_laws());
    assert_eq!(
        event(&chosen, "laws_chosen").map(|payload| payload["laws"].clone()),
        Some(json!(["B1", "B15"])),
        "{:?}",
        tags(&chosen)
    );
}

#[test]
fn a_refused_answer_is_asked_again_with_the_reason() {
    let asked = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    let first = asked.action.as_ref().unwrap().identity.clone();
    let refused = laws_answer(&asked, &main_law_missing());
    let retried = event(&refused, "retry_scheduled").expect("a retry");
    assert_eq!(retried["failure"], "semantic_violation");
    assert_eq!(retried["detail"], "main_law_missing");
    let again = refused.snapshot.action.as_ref().unwrap();
    assert_eq!(again.tag, "choose_laws");
    assert_eq!(again.identity.attempt, 2);
    assert_ne!(again.identity.action_id, first.action_id);
    let message = again.payload["prompt"]["message"].as_str().unwrap();
    // The refused answer comes back as it was written, before the reason.
    let reply = format!(
        "## The tool's reply to the previous answer\nThe previous answer:\n{}\n\
         The previous answer could not be used: \
         the main law B1 is not in laws\nReturn a corrected answer.",
        main_law_missing()
    );
    assert!(message.ends_with(&reply), "{message}");
    // The number of laws is not fixed (2026-10-21): the main law alone is chosen.
    let chosen = laws_answer(&refused.snapshot, &one_law());
    assert!(
        event(&chosen, "laws_chosen").is_some(),
        "{:?}",
        tags(&chosen)
    );
    assert!(committed_source(&chosen.snapshot).contains(" at horizontal 0.381966"));
}

#[test]
fn refused_answers_that_spend_the_budget_commit_the_composed_document() {
    let mut state = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    let composed = state.laws.as_ref().unwrap().document.source.clone();
    let mut last = None;
    for _ in 0..2 {
        let output = laws_answer(&state, &main_law_missing());
        state = output.snapshot.clone();
        last = Some(output);
    }
    let last = last.unwrap();
    assert_eq!(
        event(&last, "laws_fallback"),
        Some(&json!({"failure": "semantic_violation", "detail": "main_law_missing"}))
    );
    assert_eq!(committed_source(&state), declared(&composed));
    assert!(state.laws.is_none());
}

#[test]
fn a_failed_laws_request_commits_the_composed_document() {
    let mut state = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    let composed = state.laws.as_ref().unwrap().document.source.clone();
    let mut last = None;
    for _ in 0..2 {
        let identity = state.action.as_ref().unwrap().identity.clone();
        let output = laws_reply(
            &state,
            EffectResult::ProviderFailed {
                identity,
                failure: ProviderFailure::RateLimited,
                elapsed_ms: DecimalU64::new(10),
                read: None,
                http_status: None,
                http_message: None,
            },
        );
        state = output.snapshot.clone();
        last = Some(output);
    }
    assert_eq!(
        event(&last.unwrap(), "laws_fallback"),
        Some(&json!({"failure": "rate_limited"}))
    );
    assert_eq!(committed_source(&state), declared(&composed));
}

#[test]
fn a_printed_layer_the_canvas_cannot_hold_clips_without_retry() {
    let start = laws_start(Some(LawsConfig {}));
    let asked = plan_answer_with(&start, &bottom_circle_plan_response()).snapshot;
    // The golden section's left line keeps the circle's height at the bottom,
    // where a large circle at a numeric point crosses the lower edge.
    let refused = laws_answer(&asked, &golden("line_left"));
    assert!(event(&refused, "retry_scheduled").is_none());
    let chosen = refused;
    assert!(
        event(&chosen, "laws_chosen").is_some(),
        "{:?}",
        tags(&chosen)
    );
    let source = committed_source(&chosen.snapshot);
    assert!(
        source.contains(" at \"bottom\" (horizontal 0.381966, vertical 0."),
        "{source}"
    );
    let committed = run(
        Some(&chosen.snapshot),
        &envelope(Some(&chosen.snapshot), ack(&chosen.snapshot)),
    )
    .snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}",
        committed.phase
    );
}

/// A plan whose dots come before the large circle the description places at
/// the bottom.
fn dots_then_circle_plan_response() -> serde_json::Value {
    json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("line_up", "point", 6, "top", "very_small", "black"),
        plan_layer("place", "circle", 1, "bottom", "large", "red"),
    ]})
}

/// The dots (the composed plan's layer 0) in beat groups of three, and the
/// circle (its layer 1) placed by the golden section.
fn beats_and_golden(at: &str) -> serde_json::Value {
    json!({"main_law": "B1", "description_counts": [],
           "laws": {"B1": {"targets": [{"layer": 1, "at": at}]},
                    "B12": {"targets": [{"layer": 0, "group": "3", "strong": "first"}]}},
           "reason": "“A red circle” leads the picture."})
}

#[test]
fn a_layer_after_an_opened_layer_clips_without_retry() {
    let start = laws_start(Some(LawsConfig {}));
    let asked = plan_answer_with(&start, &dots_then_circle_plan_response()).snapshot;
    // The six dots are printed one sentence each, so the circle is the printed
    // document's seventh instruction; it still clips without a retry.
    let refused = laws_answer(&asked, &beats_and_golden("line_left"));
    assert!(event(&refused, "retry_scheduled").is_none());
    let chosen = refused;
    assert!(
        event(&chosen, "laws_chosen").is_some(),
        "{:?}",
        tags(&chosen)
    );
    let source = committed_source(&chosen.snapshot);
    let lines = ddl_lines(&source);
    // The ground and background, six dots, one circle.
    assert_eq!(lines.len(), 9, "{source}");
    assert!(
        lines[2..8]
            .iter()
            .all(|line| line.starts_with("Place one ") && line.contains(" at \"top\" (horizontal ")),
        "{source}"
    );
    assert!(
        lines[8].contains(" at \"bottom\" (horizontal 0.381966, vertical 0."),
        "{source}"
    );
    let committed = run(
        Some(&chosen.snapshot),
        &envelope(Some(&chosen.snapshot), ack(&chosen.snapshot)),
    )
    .snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}",
        committed.phase
    );
}

#[test]
fn a_printed_document_the_run_cannot_take_commits_the_composed_document() {
    let asked = plan_answer_with(
        &laws_start(Some(LawsConfig {})),
        &bottom_circle_plan_response(),
    )
    .snapshot;
    let composed = asked.laws.as_ref().unwrap().document.source.clone();
    let printed = committed_source(&laws_answer(&asked, &golden("point_ul")).snapshot);
    // The numbers make the printed document longer than the composed one.
    assert!(printed.len() > composed.len(), "{printed}");
    let mut pipeline_config = config();
    pipeline_config.composition = Some(CompositionConfig { read: false });
    pipeline_config.laws = Some(LawsConfig {});
    pipeline_config.prompt_limits.max_source_bytes = composed.len();
    let start = started_description(pipeline_config);
    let asked = plan_answer_with(&start, &bottom_circle_plan_response()).snapshot;
    let output = laws_answer(&asked, &golden("point_ul"));
    assert_eq!(
        event(&output, "laws_fallback"),
        Some(&json!({"failure": "compile"})),
        "{:?}",
        tags(&output)
    );
    assert_eq!(committed_source(&output.snapshot), composed);
    assert!(output.snapshot.laws.is_none());
}

#[test]
fn a_run_without_laws_commits_the_composed_document_without_asking() {
    let output = plan_answer(&laws_start(None));
    assert!(committed_source(&output.snapshot).contains(" (horizontal "));
    assert!(!tags(&output).iter().any(|tag| tag.starts_with("laws")));
    assert!(output.snapshot.laws.is_none());
}

// --- the color stage ---------------------------------------------------------------------------

/// A description without color words, so that the tool keeps no layer's color.
const UNCOLORED_DESCRIPTION: &str = "A circle above dots scattered at the bottom";

/// The composed plan with a green field: the red circle is not the one vivid
/// layer, so D2 does not already hold (on the gray field it would, by the
/// circle, 2026-10-21).
fn green_field_plan_response() -> serde_json::Value {
    json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "green"),
        plan_layer("place", "circle", 1, "center", "small", "red"),
        plan_layer("scatter", "point", 12, "bottom", "very_small", "black"),
    ]})
}

/// D5: the field (layer 0) in blue, the other layers near it.
fn analogous_blue() -> serde_json::Value {
    json!({"main_law": "D5", "laws": {"D5": {"hue": "blue", "layer": 0}},
           "reason": "A quiet continuity."})
}

fn started_with(pipeline_config: PipelineConfig, description: &str) -> PipelineSnapshot {
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "colors".into(),
            authoring_nonce: "colors-1".into(),
            config: Box::new(pipeline_config),
            authority: VariationAuthorityState::new_description(),
            authoring: AuthoringInput::Description {
                description: description.into(),
                auto_catalog: false,
                sketch: SketchRequest::Off,
                route: DescriptionRoute::Stages,
                source_labels: Vec::new(),
                composition: CompositionRequest::Off,
                auto_title: false,
            },
        },
    );
    run(None, &start).snapshot
}

/// A run that composes from the default reading, asks for its laws when it has
/// them, and then for its colors, with the default catalog's nine colors.
fn colors_start(description: &str, laws: Option<LawsConfig>) -> PipelineSnapshot {
    let mut pipeline_config = observed_config(inku_ddl::ResolvedInstructionLanguage::En);
    pipeline_config.composition = Some(CompositionConfig { read: false });
    pipeline_config.laws = laws;
    pipeline_config.colors = Some(ColorsConfig::default());
    started_with(pipeline_config, description)
}

fn colors_reply(state: &PipelineSnapshot, result: EffectResult) -> StepOutput {
    assert_eq!(state.action.as_ref().unwrap().tag, "choose_colors");
    run(
        Some(state),
        &envelope(Some(state), PipelineInput::EffectResult { result }),
    )
}

fn colors_answer(state: &PipelineSnapshot, answer: &serde_json::Value) -> StepOutput {
    let identity = state.action.as_ref().unwrap().identity.clone();
    colors_reply(
        state,
        EffectResult::ColorsChosen {
            identity,
            response: answer.to_string(),
            elapsed_ms: DecimalU64::new(40),
        },
    )
}

/// D2: the field (layer 0) in the vivid blue.
fn vivid_blue() -> serde_json::Value {
    json!({"main_law": "D2", "laws": {"D2": {"vivid": "blue", "layer": 0}},
           "reason": "“A circle” stands out."})
}

/// The request the state waits for, failed as the provider limits its rate.
fn rate_limited(state: &PipelineSnapshot) -> EffectResult {
    EffectResult::ProviderFailed {
        identity: state.action.as_ref().unwrap().identity.clone(),
        failure: ProviderFailure::RateLimited,
        elapsed_ms: DecimalU64::new(10),
        read: None,
        http_status: None,
        http_message: None,
    }
}

#[test]
fn a_run_with_colors_asks_for_them_and_commits_what_they_print() {
    let asked = plan_answer_with(
        &colors_start(UNCOLORED_DESCRIPTION, None),
        &green_field_plan_response(),
    )
    .snapshot;
    assert_eq!(asked.action.as_ref().unwrap().tag, "choose_colors");
    assert!(asked.colors.is_some());
    // D2 makes the green field the vivid blue and turns the red circle, more
    // vivid than half of it, neutral.
    let chosen = colors_answer(&asked, &vivid_blue());
    let payload = event(&chosen, "colors_chosen").expect("colors chosen");
    assert_eq!(payload["laws"], json!(["D2"]));
    let source = committed_source(&chosen.snapshot);
    let lines = ddl_lines(&source);
    assert_eq!(
        lines[2],
        "Fill one blue pen dense flat square side length 0.36 at \"whole canvas\" (horizontal 0 to 1, vertical 0 to 1).",
        "{source}"
    );
    assert_eq!(
        lines[3],
        "Place one gray pen dense flat circle diameter 0.12 at \"center\" (horizontal 1/3 to 2/3, vertical 1/3 to 2/3)."
    );
    assert_eq!(
        lines[4],
        "Scatter 12 black pen dense points diameter 0.09 at \"bottom\" (horizontal 0 to 1, vertical 2/3 to 1)."
    );
    assert!(chosen.snapshot.colors.is_none());
}

#[test]
fn the_colors_come_after_the_laws_with_what_the_laws_decided() {
    let asked = plan_answer(&colors_start(COMPOSED_DESCRIPTION, Some(LawsConfig {}))).snapshot;
    let after_laws = laws_answer(&asked, &two_laws()).snapshot;
    let action = after_laws.action.as_ref().unwrap();
    assert_eq!(action.tag, "choose_colors");
    let message = action.payload["prompt"]["message"].as_str().unwrap();
    // No main layer (the laws stage no longer chooses one, 2026-10-21), the
    // stated red circle and the dots in aerial perspective, whose color the
    // laws decided.
    assert!(!message.contains("Main layer"), "{message}");
    assert!(message.contains("- layer 1: “red” (red)"), "{message}");
    assert!(
        message.lines().any(|line| line.contains(" | B15 | ")),
        "{message}"
    );
    // 2026-12-08 (BII): no neighbors column; the stated circle is in the table
    // of the layers whose color cannot change; D3's pairs are grouped.
    assert!(!message.contains("neighbors"), "{message}");
    assert!(
        message.contains(
            "## The layers whose color cannot change (stated colors, scene words)\nlayer | shape | color | area | contrast | chroma | reason\n"
        ),
        "{message}"
    );
    assert!(
        message
            .lines()
            .any(|line| line.starts_with("1 | ") && line.ends_with(" | stated")),
        "{message}"
    );
    assert!(
        message
            .lines()
            .filter(|line| line.starts_with("- D3: pair"))
            .all(|line| line.starts_with("- D3: pair (strong layer-neighbour; below, each strong layer with its neighbours; write the answer's pair as one pair, such as \"")),
        "{message}"
    );
}

/// B20 with the stated red circle (layer 1) recolored blue.
fn recolored_circle() -> serde_json::Value {
    json!({"main_law": "B20", "laws": {"B20": {"accent_layer": 0, "layer": 1}},
           "colors": {"layers": [{"layer": 0, "color": "orange"}, {"layer": 1, "color": "blue"}]},
           "reason": "A warm field under a cool circle."})
}

#[test]
fn the_colors_keep_the_stated_colors() {
    // The description states the red circle and the black dots, so the answer
    // may recolor the field only.
    let asked = plan_answer(&colors_start(COMPOSED_DESCRIPTION, None)).snapshot;
    let left = asked.colors.as_ref().unwrap().document.source.clone();
    let first = asked.action.as_ref().unwrap().identity.clone();
    let message = asked.action.as_ref().unwrap().payload["prompt"]["message"]
        .as_str()
        .unwrap();
    assert!(message.contains("- layer 1: “red” (red)"), "{message}");
    assert!(message.contains("- layer 2: “black” (black)"), "{message}");
    let refused = colors_answer(&asked, &recolored_circle());
    let retried = event(&refused, "retry_scheduled").expect("a retry");
    assert_eq!(retried["failure"], "schema_violation");
    assert_eq!(retried["detail"], "not_a_choice");
    let again = refused.snapshot.action.as_ref().unwrap();
    assert_eq!(again.tag, "choose_colors");
    assert_eq!(again.identity.attempt, 2);
    assert_ne!(again.identity.action_id, first.action_id);
    let message = again.payload["prompt"]["message"].as_str().unwrap();
    assert!(
        message.ends_with(
            "## The tool's reply to the previous answer\nThe previous answer could not be used: \
             answer.colors.layers[1].layer = 1 is not one of 0\nReturn a corrected answer."
        ),
        "{message}"
    );
    // D5 gives the field the blue and the other layers colors near it,
    // which leaves the stated circle and dots as they are.
    let chosen = colors_answer(
        &refused.snapshot,
        &json!({"main_law": "D5", "laws": {"D5": {"hue": "blue", "layer": 0}},
                "reason": "A quiet continuity."}),
    );
    assert!(
        event(&chosen, "colors_chosen").is_some(),
        "{:?}",
        tags(&chosen)
    );
    let source = committed_source(&chosen.snapshot);
    let lines = ddl_lines(&source);
    let before: Vec<&str> = left.lines().collect();
    // The ground and the background, the field, the circle and the dots.
    assert_eq!(lines[..2], before[..2], "{source}");
    assert!(lines[2].starts_with("Fill one blue pen "), "{source}");
    assert_eq!(lines[3..], before[3..], "{source}");
}

#[test]
fn refused_colors_that_spend_the_budget_commit_the_document_the_laws_left() {
    let asked = plan_answer(&colors_start(COMPOSED_DESCRIPTION, Some(LawsConfig {}))).snapshot;
    let mut state = laws_answer(&asked, &two_laws()).snapshot;
    let left = state.colors.as_ref().unwrap().document.source.clone();
    let record = state.laws_layers.clone();
    assert!(record.is_some());
    let mut last = None;
    for _ in 0..2 {
        let output = colors_answer(&state, &recolored_circle());
        state = output.snapshot.clone();
        last = Some(output);
    }
    assert_eq!(
        event(&last.unwrap(), "colors_fallback"),
        Some(&json!({"failure": "schema_violation", "detail": "not_a_choice"}))
    );
    // The laws' print, with the record of the circle they placed.
    assert!(
        left.contains(" at horizontal 0.381966, vertical 0.381966."),
        "{left}"
    );
    assert_eq!(committed_source(&state), declared(&left));
    assert_eq!(state.laws_layers, record);
    assert!(state.colors.is_none());
}

#[test]
fn a_failed_colors_request_commits_the_document_the_laws_left() {
    let mut state = plan_answer(&colors_start(UNCOLORED_DESCRIPTION, None)).snapshot;
    let left = state.colors.as_ref().unwrap().document.source.clone();
    let mut last = None;
    for _ in 0..2 {
        let output = colors_reply(&state, rate_limited(&state));
        state = output.snapshot.clone();
        last = Some(output);
    }
    assert_eq!(
        event(&last.unwrap(), "colors_fallback"),
        Some(&json!({"failure": "rate_limited"}))
    );
    assert_eq!(committed_source(&state), declared(&left));
}

/// 2026-12-07: a description that states every layer's color leaves no law
/// to be the main one; the document is committed with that reason.
#[test]
fn colors_with_every_layer_stated_have_nothing_to_choose() {
    let output = plan_answer(&colors_start(
        "A gray field, a red circle above black dots scattered at the bottom",
        None,
    ));
    assert_eq!(
        event(&output, "colors_fallback"),
        Some(&json!({"failure": "nothing_to_choose"})),
        "{:?}",
        tags(&output)
    );
    assert_eq!(
        output.snapshot.action.as_ref().unwrap().tag,
        "commit_visible_normalized_ddl"
    );
    assert!(output.snapshot.colors.is_none());
}

#[test]
fn printed_colors_the_run_cannot_take_commit_the_document_the_laws_left() {
    let asked = plan_answer(&colors_start(UNCOLORED_DESCRIPTION, None)).snapshot;
    let left = asked.colors.as_ref().unwrap().document.source.clone();
    // B20: the field in a cool blue, the circle the warm accent.
    let warm_accent = json!({"main_law": "B20", "laws": {"B20": {"accent_layer": 1, "layer": 0}},
                             "colors": {"layers": [{"layer": 0, "color": "blue"}, {"layer": 1, "color": "orange"}]},
                             "reason": "A warm circle on a cool field."});
    let printed = committed_source(&colors_answer(&asked, &warm_accent).snapshot);
    // “orange” for the circle's “red” makes the printed document longer.
    assert!(printed.len() > left.len(), "{printed}");
    let mut pipeline_config = observed_config(inku_ddl::ResolvedInstructionLanguage::En);
    pipeline_config.composition = Some(CompositionConfig { read: false });
    pipeline_config.colors = Some(ColorsConfig::default());
    pipeline_config.prompt_limits.max_source_bytes = left.len();
    let asked = plan_answer(&started_with(pipeline_config, UNCOLORED_DESCRIPTION)).snapshot;
    let output = colors_answer(&asked, &warm_accent);
    assert_eq!(
        event(&output, "colors_fallback"),
        Some(&json!({"failure": "compile"})),
        "{:?}",
        tags(&output)
    );
    assert_eq!(committed_source(&output.snapshot), left);
    assert!(output.snapshot.colors.is_none());
}

#[test]
fn the_colors_are_asked_also_when_the_laws_fell_back() {
    let mut state = plan_answer(&colors_start(UNCOLORED_DESCRIPTION, Some(LawsConfig {}))).snapshot;
    let composed = state.laws.as_ref().unwrap().document.source.clone();
    let mut last = None;
    for _ in 0..2 {
        let output = laws_reply(&state, rate_limited(&state));
        state = output.snapshot.clone();
        last = Some(output);
    }
    assert_eq!(
        event(&last.unwrap(), "laws_fallback"),
        Some(&json!({"failure": "rate_limited"}))
    );
    let action = state.action.as_ref().unwrap();
    assert_eq!(action.tag, "choose_colors");
    assert_eq!(state.colors.as_ref().unwrap().document.source, composed);
    // No main layer is handed on, with the laws or without them.
    let message = action.payload["prompt"]["message"].as_str().unwrap();
    assert!(!message.contains("Main layer"), "{message}");
    let chosen = colors_answer(&state, &analogous_blue());
    let source = committed_source(&chosen.snapshot);
    assert!(
        ddl_lines(&source)[2].starts_with("Fill one blue pen "),
        "{source}"
    );
    assert!(chosen.snapshot.laws_layers.is_none());
}

#[test]
fn the_laws_record_follows_the_sentences_the_colors_print_again() {
    let asked = plan_answer(&colors_start(UNCOLORED_DESCRIPTION, Some(LawsConfig {}))).snapshot;
    let after_laws = laws_answer(&asked, &two_laws()).snapshot;
    let placed = after_laws
        .laws_layers
        .clone()
        .expect("a laws layers record");
    assert!(
        placed.layers[0].sentences[0].contains(" red "),
        "{placed:?}"
    );
    // D5 gives the circle (layer 1) the blue.
    let chosen = colors_answer(
        &after_laws,
        &json!({"main_law": "D5", "laws": {"D5": {"hue": "blue", "layer": 1}},
                "reason": "A quiet continuity."}),
    );
    let source = committed_source(&chosen.snapshot);
    let circle = source
        .lines()
        .find(|line| line.ends_with(" at horizontal 0.381966, vertical 0.381966."))
        .expect("the circle the laws placed");
    assert!(circle.contains(" blue "), "{source}");
    let record = chosen
        .snapshot
        .laws_layers
        .clone()
        .expect("a laws layers record");
    assert_eq!(record.layers.len(), 1, "{record:?}");
    assert_eq!(record.layers[0].sentences, vec![circle.trim().to_owned()]);
    assert_eq!(record.layers[0].laws, vec!["B1".to_owned()]);
    let committed = run(
        Some(&chosen.snapshot),
        &envelope(Some(&chosen.snapshot), ack(&chosen.snapshot)),
    )
    .snapshot;
    assert!(
        matches!(committed.phase, PipelinePhase::ScoreReady),
        "{:?}",
        committed.phase
    );
    assert_eq!(committed.laws_layers, Some(record));
}

/// The tool's reason for refusing an answer, as the request asks again.
fn refusal_reason(output: &StepOutput) -> &str {
    let again = output.snapshot.action.as_ref().expect("the request again");
    assert_eq!(again.tag, "choose_colors");
    let message = again.payload["prompt"]["message"].as_str().unwrap();
    message
        .rsplit_once("The previous answer could not be used: ")
        .map_or("", |(_, reason)| reason)
}

/// The colors request's line for one law: what the work lets it choose. The
/// schema the request sends is the same for every work, so the message tells
/// the work's choices (2026-10-25); the check still narrows the answer.
fn choice_line<'a>(state: &'a PipelineSnapshot, law: &str) -> &'a str {
    let message = state.action.as_ref().unwrap().payload["prompt"]["message"]
        .as_str()
        .unwrap();
    message
        .lines()
        .find(|line| line.starts_with(&format!("- {law}: ")))
        .unwrap_or_else(|| panic!("{law}: {message}"))
}

/// C9 fills the layer it enlarges, so a texture's fineness word (DDL 24),
/// which only a named texture takes, goes with the texture.
#[test]
fn c9_fills_a_textured_layer_without_its_texture_words() {
    let mut textured = plan_layer("place", "square", 1, "center", "small", "red");
    textured["surface"] = json!("stipple");
    textured["fineness"] = json!("packed");
    let plan = json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
        textured,
    ]});
    let asked = plan_answer_with(&colors_start(UNCOLORED_DESCRIPTION, None), &plan).snapshot;
    let c9 = choice_line(&asked, "C9");
    assert!(c9.starts_with("- C9: layer and color: 1 → "), "{c9}");
    assert!(c9.contains("red"), "{c9}");
    let chosen = colors_answer(
        &asked,
        &json!({"main_law": "C9", "laws": {"C9": {"color": "red", "layer": 1, "area": "15-30",
                "others": "keep"}}, "reason": "The red takes the canvas."}),
    );
    let source = committed_source(&chosen.snapshot);
    let square = source
        .lines()
        .find(|line| line.contains(" red "))
        .unwrap_or_else(|| panic!("the red square: {source}"));
    assert!(square.contains(" flat "), "{source}");
    assert!(!square.contains("packed"), "{source}");
    assert!(!square.contains("stipple"), "{source}");
}

/// A layer seen in no color against the ground is offered to no law that
/// names its color, and the lines say so; the seen colors of the others are
/// told a layer at a time (2026-10-25: every color the efficiency send had
/// refused as unseen was one the table already listed).
#[test]
fn the_colors_offer_no_color_to_a_layer_seen_in_none() {
    // A faint silverpoint outline: no paint stands far enough from the white.
    let mut faint = plan_layer("place", "square", 1, "bottom", "medium", "green");
    faint["tool"] = json!("silverpoint");
    faint["surface"] = json!("empty");
    faint["handling"] = json!("faint");
    let plan = json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
        plan_layer("place", "circle", 1, "center", "small", "red"),
        faint,
    ]});
    let asked = plan_answer_with(&colors_start(UNCOLORED_DESCRIPTION, None), &plan).snapshot;
    let message = asked.action.as_ref().unwrap().payload["prompt"]["message"]
        .as_str()
        .unwrap();
    assert!(
        message
            .lines()
            .any(|line| line == "Layers seen in no color: 2 (name no color for them)"),
        "{message}"
    );
    let seen = message
        .lines()
        .find(|line| line.starts_with("Seen colors (against the present ground; "))
        .unwrap_or_else(|| panic!("{message}"));
    assert!(seen.contains("1 → "), "{seen}");
    assert!(!seen.contains("2 → "), "{seen}");
    let assignments = choice_line(&asked, "C8");
    assert!(
        assignments.starts_with("- C8: assignments' layer: ") && !assignments.contains('2'),
        "{assignments}"
    );
    // B19 keeps every layer seen, so the unseen outline leaves it out.
    assert_eq!(
        choice_line(&asked, "B19"),
        "- B19: none (B19 needs every layer seen against the ground, and on the present ground some layer is seen in no color)"
    );
}

/// C9 fills a brushmarks layer (DDL 25) as it fills any textured layer: the
/// brushmarks and its fineness word go with the texture.
#[test]
fn c9_fills_a_brushmarks_layer_as_any_textured_layer() {
    let mut textured = plan_layer("place", "square", 1, "center", "small", "red");
    textured["surface"] = json!("brushmarks");
    textured["fineness"] = json!("packed");
    let plan = json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
        textured,
    ]});
    let asked = plan_answer_with(&colors_start(UNCOLORED_DESCRIPTION, None), &plan).snapshot;
    let chosen = colors_answer(
        &asked,
        &json!({"main_law": "C9", "laws": {"C9": {"color": "red", "layer": 1, "area": "15-30",
                "others": "keep"}}, "reason": "The red takes the canvas."}),
    );
    let source = committed_source(&chosen.snapshot);
    let square = source
        .lines()
        .find(|line| line.contains(" red "))
        .unwrap_or_else(|| panic!("the red square: {source}"));
    assert!(square.contains(" flat "), "{source}");
    assert!(!square.contains("brushmarks"), "{source}");
    assert!(!square.contains("packed"), "{source}");
}

#[test]
fn d2_holds_once_the_law_that_supports_it_is_applied() {
    // D4 lays the circle in the vivid blue the field takes, so the field is
    // no longer twice as vivid as every other layer.
    let asked = plan_answer_with(
        &colors_start(UNCOLORED_DESCRIPTION, None),
        &green_field_plan_response(),
    )
    .snapshot;
    let refused = colors_answer(
        &asked,
        &json!({"main_law": "D2", "laws": {"D2": {"vivid": "blue", "layer": 0}, "D4": {"color": "blue",
                "layers": [{"layer": 0, "handling": "dense"}, {"layer": 1, "handling": "temperate"}]}},
                "reason": "“A circle” in one blue."}),
    );
    let retried = event(&refused, "retry_scheduled").expect("a retry");
    assert_eq!(retried["detail"], "d2_not_held");
    let reason = refusal_reason(&refused);
    assert!(
        reason.starts_with("D2: layer 0, drawn, has a chroma of "),
        "{reason}"
    );
    assert!(
        reason.ends_with(" of layer 1\nReturn a corrected answer."),
        "{reason}"
    );
}

#[test]
fn d2_counts_the_vivid_layers_the_colors_keep() {
    // The description states both reds: D2 can only keep the circle red, and
    // the red row it cannot change stays as vivid.
    let plan = json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("place", "circle", 1, "center", "small", "red"),
        plan_layer("line_up", "circle", 3, "bottom", "small", "red"),
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
    ]});
    let start = colors_start("A red circle above red marks at the bottom", None);
    let asked = plan_answer_with(&start, &plan).snapshot;
    // The tool tries D2 alone before it asks (2026-10-25): the red row stays
    // as vivid, so the request offers no D2, and the check refuses it.
    assert_eq!(
        choice_line(&asked, "D2"),
        "- D2: none (the tool cannot realize D2 alone in this work)"
    );
    let refused = colors_answer(
        &asked,
        &json!({"main_law": "D2", "laws": {"D2": {"vivid": "red", "layer": 0}}, "reason": "“A red circle”."}),
    );
    assert_eq!(
        event(&refused, "retry_scheduled").expect("a retry")["detail"],
        "d2_not_held"
    );
}

/// D2 already holds where some layer is twice as vivid as every other, which
/// ever it is (2026-10-21): on the gray field the red circle is, so D2 may
/// support but not lead; beside a green field it may lead.
#[test]
fn d2_already_holds_by_any_layer() {
    let held = " (already holds in this picture; it cannot be the main law)";
    let gray = plan_answer(&colors_start(UNCOLORED_DESCRIPTION, None)).snapshot;
    let d2 = choice_line(&gray, "D2");
    assert!(!d2.starts_with("- D2: none"), "{d2}");
    assert!(d2.ends_with(held), "{d2}");
    let green = plan_answer_with(
        &colors_start(UNCOLORED_DESCRIPTION, None),
        &green_field_plan_response(),
    )
    .snapshot;
    let d2 = choice_line(&green, "D2");
    assert!(!d2.starts_with("- D2: none"), "{d2}");
    assert!(!d2.ends_with(held), "{d2}");
}

/// The color laws name the layers they work on (2026-10-21): D2 makes the
/// stated red circle the most vivid only in its red, and D5 puts its hue only
/// on a layer the tool found a combination for, which the reason names.
#[test]
fn the_color_laws_name_their_layers() {
    let asked = plan_answer_with(
        &colors_start("A red circle above dots scattered at the bottom", None),
        &green_field_plan_response(),
    )
    .snapshot;
    let refused = colors_answer(
        &asked,
        &json!({"main_law": "D2", "laws": {"D2": {"vivid": "blue", "layer": 1}},
                "reason": "“A red circle”."}),
    );
    assert_eq!(
        event(&refused, "retry_scheduled").expect("a retry")["detail"],
        "d2_layer"
    );
    let reason = refusal_reason(&refused);
    assert!(
        reason.starts_with("D2: layer 1 cannot take blue (a layer whose color the description states, only that color); layer 1 can take red"),
        "{reason}"
    );
    let refused = colors_answer(
        &asked,
        &json!({"main_law": "D5", "laws": {"D5": {"hue": "orange", "layer": 1}},
                "reason": "A quiet continuity."}),
    );
    assert_eq!(
        event(&refused, "retry_scheduled").expect("a retry")["detail"],
        "hue_layer"
    );
    let reason = refusal_reason(&refused);
    assert!(
        reason.starts_with("D5: with the main hue orange on layer 1, no combination keeps the rule with every layer seen; the layers that can take orange are "),
        "{reason}"
    );
    assert!(
        !reason.contains("are 1") && !reason.contains(", 1"),
        "{reason}"
    );
}

/// The laws stage no longer chooses a main layer (2026-10-21): its event and
/// basis write the field empty, for the hosts that read it by name, and a
/// saved work's basis still reads with its number.
#[test]
fn the_laws_basis_writes_no_main_layer_and_reads_a_saved_one() {
    let asked = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    let chosen = laws_answer(&asked, &two_laws());
    assert_eq!(
        event(&chosen, "laws_chosen").expect("laws chosen")["main_layer"],
        serde_json::Value::Null
    );
    let basis = chosen.snapshot.laws_basis.clone().expect("a laws basis");
    assert_eq!(basis.main_layer, None);
    let mut written = serde_json::to_value(&basis).unwrap();
    assert_eq!(written["main_layer"], serde_json::Value::Null);
    written["main_layer"] = json!(1);
    let saved: crate::laws_record::LawsBasis = serde_json::from_value(written).unwrap();
    assert_eq!(saved.main_layer, Some(1));
}

/// A ground the description does not state may be chosen (2026-10-21): the
/// colors are checked on it, the event names it, and the printed document
/// fills the background with it.
#[test]
fn the_colors_may_choose_a_ground_the_description_does_not_state() {
    let asked = plan_answer(&colors_start(UNCOLORED_DESCRIPTION, None)).snapshot;
    let schema = &asked.action.as_ref().unwrap().payload["prompt"]["response_schema"];
    assert!(schema["properties"]["ground"].is_object(), "{schema}");
    let chosen = colors_answer(
        &asked,
        &json!({"main_law": "D5", "laws": {"D5": {"hue": "blue", "layer": 0}}, "ground": "black",
                "reason": "A night of blues."}),
    );
    let payload = event(&chosen, "colors_chosen").expect("colors chosen");
    assert_eq!(payload["ground"], "black");
    let source = committed_source(&chosen.snapshot);
    assert!(
        source
            .lines()
            .any(|line| line == "Fill the background with black."),
        "{source}"
    );
    // The black dots, not seen on black, are recolored to be seen.
    assert!(!source.contains("black pen"), "{source}");
}

/// A ground the description states does not change, and a new ground that
/// hides a layer whose color cannot change is refused (2026-10-21).
#[test]
fn the_colors_keep_a_stated_ground_and_the_layers_it_shows() {
    let stated = plan_answer(&colors_start(
        "A circle above dots scattered on a white ground",
        None,
    ))
    .snapshot;
    let message = stated.action.as_ref().unwrap().payload["prompt"]["message"]
        .as_str()
        .unwrap();
    assert!(
        message.contains("\nGround: in a color the description states, so it does not change (leave ground out).\n"),
        "{message}"
    );
    let refused = colors_answer(
        &stated,
        &json!({"main_law": "D5", "laws": {"D5": {"hue": "blue", "layer": 0}}, "ground": "black",
                "reason": "A night of blues."}),
    );
    assert_eq!(
        event(&refused, "retry_scheduled").expect("a retry")["detail"],
        "ground_stated"
    );
    // The description states the black dots, which a black ground would hide.
    let asked = plan_answer(&colors_start(COMPOSED_DESCRIPTION, None)).snapshot;
    let refused = colors_answer(
        &asked,
        &json!({"main_law": "D5", "laws": {"D5": {"hue": "blue", "layer": 0}}, "ground": "black",
                "reason": "A night of blues."}),
    );
    assert_eq!(
        event(&refused, "retry_scheduled").expect("a retry")["detail"],
        "ground_hides"
    );
    let reason = refusal_reason(&refused);
    assert!(
        reason.starts_with("on a black ground, layer 2 (in a color the description states (“black”), black) would not be seen"),
        "{reason}"
    );
}

#[test]
fn a_gradation_runs_through_three_marks_or_more() {
    let mut lines = plan_layer("line_up", "line", 3, "middle", "small", "gray");
    lines["thinness"] = json!("thin");
    let plan = json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
        plan_layer("line_up", "circle", 2, "top", "small", "blue"),
        lines,
    ]});
    let asked = plan_answer_with(&colors_start(UNCOLORED_DESCRIPTION, None), &plan).snapshot;
    assert_eq!(choice_line(&asked, "B14"), "- B14: layers: 2");
    assert_eq!(choice_line(&asked, "B13"), "- B13: layer: 2");
    // The two circles cannot fade from the center: both lie as far from it.
    let refused = colors_answer(
        &asked,
        &json!({"main_law": "B14", "laws": {"B14": {"layers": [1]}}, "reason": "A fading pair."}),
    );
    assert_eq!(
        event(&refused, "retry_scheduled").expect("a retry")["detail"],
        "not_a_choice"
    );
    let chosen = colors_answer(
        &refused.snapshot,
        &json!({"main_law": "B14", "laws": {"B14": {"layers": [2]}}, "reason": "A fading row."}),
    );
    assert!(
        event(&chosen, "colors_chosen").is_some(),
        "{:?}",
        tags(&chosen)
    );
    let source = committed_source(&chosen.snapshot);
    assert!(
        source.contains(", fading outward from the center"),
        "{source}"
    );
}

#[test]
fn the_colors_may_recolor_a_distant_layer_in_its_order() {
    // The laws' aerial perspective sends the row of squares away in gray; the
    // circle is the main layer.
    let plan = json!({"ground": "paper", "background": "white", "plugins": [], "layers": [
        plan_layer("fill", "square", 1, "unspecified", "large", "gray"),
        plan_layer("place", "circle", 1, "center", "small", "red"),
        plan_layer("line_up", "square", 3, "bottom", "medium", "black"),
    ]});
    let asked = plan_answer_with(
        &colors_start(UNCOLORED_DESCRIPTION, Some(LawsConfig {})),
        &plan,
    )
    .snapshot;
    let after_laws = laws_answer(&asked, &two_laws()).snapshot;
    let action = after_laws.action.as_ref().unwrap();
    let message = action.payload["prompt"]["message"].as_str().unwrap();
    // The row of squares is fixed by B15 (the table's fixed column).
    assert!(
        message
            .lines()
            .any(|line| line.starts_with("2 | ") && line.ends_with(" | B15 | -")),
        "{message}"
    );
    assert_eq!(choice_line(&after_laws, "B11"), "- B11: layer: 2");
    let alternate = |colors: [&str; 2]| {
        json!({"main_law": "B11", "laws": {"B11": {"targets": [{"layer": 2, "colors": colors}]}},
               "reason": "A distant row in turn."})
    };
    // Black stands farther from the ground than the main circle.
    let refused = colors_answer(&after_laws, &alternate(["black", "gray"]));
    assert_eq!(
        event(&refused, "retry_scheduled").expect("a retry")["detail"],
        "aerial_order"
    );
    let reason = refusal_reason(&refused);
    assert!(
        reason.starts_with("B15: the distant layer 2 stands 0.2 or more from the ground"),
        "{reason}"
    );
    // Yellow and gray stay nearer the ground than the circle.
    let chosen = colors_answer(&refused.snapshot, &alternate(["yellow", "gray"]));
    assert!(
        event(&chosen, "colors_chosen").is_some(),
        "{:?}",
        tags(&chosen)
    );
    let source = committed_source(&chosen.snapshot);
    let row = source
        .lines()
        .find(|line| line.contains(" squares side length "))
        .expect("the row of squares");
    assert!(row.contains("yellow"), "{source}");
}

#[test]
fn a_direct_ddl_run_gives_back_the_laws_basis_it_was_given() {
    let asked = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    let described = laws_answer(&asked, &two_laws());
    let basis = described.snapshot.laws_basis.clone().expect("a laws basis");
    let start = envelope(
        None,
        PipelineInput::Start {
            variation_id: "layout".into(),
            authoring_nonce: "layout-1".into(),
            config: Box::new(config()),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                migration_placement: None,
                allow_placement: false,
                source: committed_source(&described.snapshot),
                completion_ranges: None,
                placement_record: None,
                laws_layers: described.snapshot.laws_layers.clone(),
                laws_basis: Some(basis.clone()),
                declare_canvas: false,
            },
        },
    );
    assert_eq!(run(None, &start).snapshot.laws_basis, Some(basis));
}

/// A snapshot saved by a laws move from a saved work (removed with the AI
/// refinement, 2026-11-13) keeps its `laws_move` mark: it is still read, its
/// progress shown and its run continued, and the mark is given back byte for
/// byte so that its digest holds. A new run never writes it.
#[test]
fn an_old_snapshot_with_a_laws_move_still_reads() {
    let asked = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    let described = laws_answer(&asked, &two_laws()).snapshot;
    assert!(described.laws_move.is_none());
    assert!(
        !String::from_utf8(serde_json::to_vec(&described).unwrap())
            .unwrap()
            .contains("laws_move")
    );
    // The mark as the old core wrote it: its fields in the order of the old
    // type, not sorted, so that a reader that sorted them would break the digest.
    let mark = r#"{"direction":{"exclude":["B15"],"cards":"none","note":"夜へ"},"titles":[null,"the first"]}"#;
    let mut old = described.clone();
    old.laws_move = Some(serde_json::value::RawValue::from_string(mark.to_owned()).unwrap());
    old.snapshot_digest.clear();
    old.snapshot_digest = crate::protocol::value_digest("inku.pipeline-snapshot.v1", &old).unwrap();
    let bytes = serde_json::to_vec(&old).unwrap();
    assert!(
        String::from_utf8(bytes.clone())
            .unwrap()
            .contains(&format!(r#","laws_move":{mark},"#))
    );
    let read: PipelineSnapshot = serde_json::from_slice(&bytes).expect("an old snapshot reads");
    assert_eq!(serde_json::to_vec(&read).unwrap(), bytes);
    assert!(read.run_progress().is_ok());
    let progress: serde_json::Value =
        serde_json::from_slice(&crate::byte_envelope::run_progress_owned(&bytes)).unwrap();
    assert!(progress.get("run_progress").is_some(), "{progress}");
    // Its run goes on as any run does.
    let acked = run(Some(&read), &envelope(Some(&read), ack(&read))).snapshot;
    assert!(
        matches!(
            acked.phase,
            PipelinePhase::ScoreReady | PipelinePhase::Completed
        ),
        "{:?}",
        acked.phase
    );
}

/// A run cancelled while a stage waits keeps no value of that stage, so the snapshot
/// stays one the core reads back and a host can show.
#[test]
fn a_cancelled_stage_leaves_no_pending_value_and_the_snapshot_reads_back() {
    let reading = plan_answer(&composition_start(Some(CompositionConfig { read: true }))).snapshot;
    assert!(reading.composition.is_some());
    let laws = plan_answer(&laws_start(Some(LawsConfig {}))).snapshot;
    assert!(laws.laws.is_some());
    let colors = plan_answer_with(
        &colors_start(UNCOLORED_DESCRIPTION, None),
        &green_field_plan_response(),
    )
    .snapshot;
    assert!(colors.colors.is_some());
    for asked in [reading, laws, colors] {
        let cancelled = run(Some(&asked), &envelope(Some(&asked), PipelineInput::Cancel)).snapshot;
        assert!(matches!(cancelled.phase, PipelinePhase::Cancelled));
        assert!(cancelled.composition.is_none());
        assert!(cancelled.laws.is_none());
        assert!(cancelled.colors.is_none());
        let bytes = serde_json::to_vec(&cancelled).unwrap();
        let progress: serde_json::Value =
            serde_json::from_slice(&crate::byte_envelope::run_progress_owned(&bytes)).unwrap();
        assert!(progress.get("error").is_none(), "{progress}");
        // The saved-work view reads a snapshot through the same two calls.
        cancelled.run_progress().unwrap();
        let (view, _next) = crate::pipeline_view::project(&cancelled, &Default::default());
        assert!(view.is_object());
    }
}

#[test]
fn placement_commit_reads_legacy_quotes_once_without_completion() {
    for (lang, src, words) in [
        (
            inku_ddl::ResolvedInstructionLanguage::En,
            "place one red circle in \"moon\" (horizontal 0 to 1, vertical 0 to 1).",
            "\"moon\"",
        ),
        (
            inku_ddl::ResolvedInstructionLanguage::Ja,
            "「月」（横0〜1、縦0〜1）に、赤い円を1個置く。",
            "「月」",
        ),
    ] {
        let mut old=Some(serde_json::from_value(json!({"schema":"inku.completion-ranges.v1","ranges":[{"words":words,"horizontal":["0","1"],"vertical":["0","1"],"sentence":"old"}]})).unwrap());
        let mut current = None;
        for index in 0..4 {
            let mut settings = config();
            settings.language = lang;
            let start = envelope(
                None,
                PipelineInput::Start {
                    variation_id: "position".into(),
                    authoring_nonce: "position-1".into(),
                    config: Box::new(settings),
                    authority: VariationAuthorityState::new_direct_ddl(),
                    authoring: AuthoringInput::DirectDdl {
                        migration_placement: None,
                        allow_placement: false,
                        source: src.into(),
                        completion_ranges: old.clone(),
                        placement_record: if index % 2 == 0 {
                            None
                        } else {
                            current.clone()
                        },
                        laws_layers: None,
                        laws_basis: None,
                        declare_canvas: false,
                    },
                },
            );
            let pending = run(None, &start).snapshot;
            let committed = run(Some(&pending), &envelope(Some(&pending), ack(&pending))).snapshot;
            assert!(committed.action.is_none());
            assert!(committed.delivery.as_ref().unwrap().score.is_some());
            old = committed.completion_ranges;
            current = committed.placement_record;
            assert_eq!(old.as_ref().unwrap().ranges[0].words, words);
            assert_eq!(
                current.as_ref().unwrap()["placements"][0]["by"],
                "completion"
            );
        }
    }
}
