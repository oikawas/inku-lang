#![allow(unused_imports)]
//! One representative authoring flow. This test never calls the native renderer.

use inku_score::{
    CANVAS_FORMAT_REGISTRY_ID, Color, HardResourcePolicy, OperationalResourceBudget,
    ResourceBudget, ResourceDemand, ScoreErrorPolicy, canvas_format_registry_digest,
};
use serde_json::json;

use inku_pipeline::authority::{AuthoringAuthority, VariationAuthorityState};
use inku_pipeline::byte_envelope::{EnvelopeLimits, step_owned};
use inku_pipeline::core_boundary::{
    CatalogMode, CompilerOptions, MacroExpansionLimitsDto, ResolvedHostOptions,
    ResolvedPaletteColorDto, ResolvedPaletteDto,
};
use inku_pipeline::machine::{
    AuthoringInput, ColorsConfig, CompositionConfig, CompositionRequest, DescriptionRoute,
    LawsConfig, PipelineConfig, PipelineInput, PipelinePhase, PipelineSnapshot, SketchRequest,
    SketchState, StepOutput,
};
use inku_pipeline::prompts::PromptLimits;
use inku_pipeline::protocol::{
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

pub(crate) fn ack(state: &PipelineSnapshot) -> PipelineInput {
    let action = state.action.as_ref().unwrap();
    PipelineInput::EffectResult {
        result: EffectResult::VisibleNormalizedDdlCommitted {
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

use serde_json::Value;
fn start(source: &str, selection: Option<Vec<usize>>, record: Option<Value>) -> PipelineSnapshot {
    let mut c = config();
    c.reposition = selection;
    c.placement_reader = Some("script/model".into());
    let input = envelope(
        None,
        PipelineInput::Start {
            variation_id: "place".into(),
            authoring_nonce: "place-1".into(),
            config: Box::new(c),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring: AuthoringInput::DirectDdl {
                source: source.into(),
                completion_ranges: None,
                placement_record: record,
                laws_layers: None,
                laws_basis: None,
                declare_canvas: false,
            },
        },
    );
    let initial = run(None, &input).snapshot;
    commit(&initial)
}
fn commit(s: &PipelineSnapshot) -> PipelineSnapshot {
    run(Some(s), &envelope(Some(s), ack(s))).snapshot
}
fn answer(s: &PipelineSnapshot, row: Value) -> PipelineSnapshot {
    answers(s, json!([row]))
}
fn answers(s: &PipelineSnapshot, rows: Value) -> PipelineSnapshot {
    let action = s.action.as_ref().unwrap();
    assert_eq!(action.tag, "place_words");
    run(
        Some(s),
        &envelope(
            Some(s),
            PipelineInput::EffectResult {
                result: EffectResult::WordsPlaced {
                    identity: action.identity.clone(),
                    response: json!({"placements":rows}).to_string(),
                    elapsed_ms: DecimalU64::new(5),
                },
            },
        ),
    )
    .snapshot
}
fn message(s: &PipelineSnapshot) -> Value {
    let p = &s.action.as_ref().unwrap().payload["prompt"];
    assert_eq!(p["prompt_id"], "inku.placement-prompt.v1");
    serde_json::from_str(p["message"].as_str().unwrap()).unwrap()
}
const SOURCE: &str = "place one red circle at \"above\" ().";
#[test]
fn direct_and_explicit_placement() {
    let s = start(SOURCE, None, None);
    let m = message(&s);
    assert_eq!(m["instructions"], SOURCE.replace("()", "(?1)"));
    let a = answer(
        &s,
        json!({"id":1,"kind":"point","numbers":[0.12345678,0.3],"refs":[]}),
    );
    assert!(a.placement_record.is_none());
    let done = commit(&a);
    assert!(matches!(done.phase, PipelinePhase::ScoreReady));
    let new = SOURCE.replace("()", "(horizontal 0.123457, vertical 0.3)");
    assert_eq!(done.document.unwrap().source, new);
    let r = done.placement_record.unwrap();
    assert_eq!(r["placements"][0]["stage"], "place");
    assert!(start(&new, None, Some(r.clone())).action.is_none());
    assert_eq!(
        message(&start(&new.replace("above", "below"), None, Some(r)))["targets"][0]["words"],
        "below"
    );
    assert_eq!(
        message(&start(&new, Some(vec![0]), None)),
        message(&start(&new.replace("0.3", "0.7"), Some(vec![0]), None))
    );
}
#[test]
fn retry_then_fallback() {
    for (kind, numbers, refs, reason) in [
        (
            "segment",
            json!([0, 0, 1, 1]),
            json!([]),
            "kind_not_allowed",
        ),
        ("point", json!([2, 0]), json!([]), "out_of_canvas"),
        (
            "range",
            json!([0.5, 0.5000001, 0, 1]),
            json!([]),
            "empty_range",
        ),
        ("point", json!([0.4, 0.4]), json!([1]), "schema_violation"),
    ] {
        let s = start(SOURCE, None, None);
        let bad = json!({"id":1,"kind":kind,"numbers":numbers,"refs":refs});
        let a = answer(&s, bad.clone());
        assert_eq!(message(&a)["placement_feedback"][0]["code"], reason);
        let done = answer(&a, bad);
        assert!(matches!(done.phase, PipelinePhase::ScoreReady));
        assert_eq!(done.document.unwrap().source, SOURCE);
    }
}

#[test]
fn failed_requests_and_competing_commits_do_not_publish_positions() {
    for selection in [None, Some(vec![])] {
        let state = start(SOURCE, selection.clone(), None);
        let fail = EffectResult::ProviderFailed {
            identity: state.action.as_ref().unwrap().identity.clone(),
            failure: ProviderFailure::ProviderRejected,
            elapsed_ms: DecimalU64::new(1),
            read: None,
            http_status: None,
            http_message: None,
        };
        let done = run(
            Some(&state),
            &envelope(Some(&state), PipelineInput::EffectResult { result: fail }),
        )
        .snapshot;
        assert_eq!(
            matches!(done.phase, PipelinePhase::Failed { .. }),
            selection.is_some()
        );
        assert!(done.placement_record.is_none());
        let pending = answer(
            &state,
            json!({"id":1,"kind":"point","numbers":[0.3,0.3],"refs":[]}),
        );
        let failure = EffectResult::HostCommitFailed {
            identity: pending.action.as_ref().unwrap().identity.clone(),
            actual_revision: Some(DecimalU64::new(4)),
        };
        let refused = run(
            Some(&pending),
            &envelope(
                Some(&pending),
                PipelineInput::EffectResult { result: failure },
            ),
        )
        .snapshot;
        assert!(refused.placement_record.is_none());
        assert_eq!(refused.document.unwrap().source, SOURCE);
    }
    assert!(matches!(
        start(SOURCE, Some(vec![9]), None).phase,
        PipelinePhase::Failed { .. }
    ));
}
#[test]
fn retry_preserves_earlier_accepted_answers_and_checks_dependencies() {
    let source = format!("{}\n{}", SOURCE, SOURCE.replace("above", "below"));
    let state = start(&source, None, None);
    let first = json!({"id":1,"kind":"point","numbers":[0.3,0.3],"refs":[]});
    let second = json!({"id":2,"kind":"point","numbers":[0.3,0.7],"refs":[1]});
    let bad = answers(&state, json!([second]));
    assert_eq!(message(&bad)["targets"].as_array().unwrap().len(), 2);
    let next = answers(&state, json!([first]));
    assert_eq!(message(&next)["targets"][0]["id"], 2);
    let done = commit(&answer(&next, second));
    let record = done.placement_record.unwrap();
    assert_eq!(record["placements"][1]["refs"].as_array().unwrap().len(), 1);
    let source = done.document.unwrap().source;
    for (src, changed) in [
        (format!("place one red circle.\n{source}"), false),
        (source.replacen("0.3", "0.4", 1), true),
    ] {
        let req = json!({"source":src,"placement_record":record,"config":config()});
        let states: Value = serde_json::from_slice(
            &inku_pipeline::placement::placement_states_json(&serde_json::to_vec(&req).unwrap()),
        )
        .unwrap();
        assert_eq!(
            states.to_string().contains("reference_moved"),
            changed,
            "{states}"
        );
    }
}

#[test]
fn holes_are_settled_before_placement() {
    let source = format!("{SOURCE}\nmany square.");
    let s = start(&source, None, None);
    let action = s.action.as_ref().unwrap();
    assert_eq!(action.tag, "complete_visible_ddl_holes");
    let result = EffectResult::VisibleDdlHolePatchGenerated {
        identity: action.identity.clone(),
        response: json!({"results":[{"id":"h1","status":"proposed","replacement":"8"}]})
            .to_string(),
        elapsed_ms: DecimalU64::new(1),
    };
    let s = run(
        Some(&s),
        &envelope(Some(&s), PipelineInput::EffectResult { result }),
    )
    .snapshot;
    let PipelinePhase::AwaitingPatchApproval {
        proposal_digest, ..
    } = &s.phase
    else {
        panic!("{:?}", s.phase)
    };
    let declined = run(
        Some(&s),
        &envelope(
            Some(&s),
            PipelineInput::DeclinePatch {
                proposal_digest: proposal_digest.clone(),
            },
        ),
    )
    .snapshot;
    assert!(
        declined.action.is_none() && matches!(declined.phase, PipelinePhase::NeedsUserEdit { .. })
    );
    let approved = run(
        Some(&s),
        &envelope(
            Some(&s),
            PipelineInput::ApprovePatch {
                proposal_digest: proposal_digest.clone(),
                expected_revision: DecimalU64::new(s.authority.revision()),
            },
        ),
    )
    .snapshot;
    let m = message(&commit(&approved));
    assert!(m["instructions"].as_str().unwrap().contains("8 square"));
}
#[test]
fn other_shapes_are_in_paper_units() {
    let source = format!(
        "{SOURCE}\nplace one red circle with radius 0.05 at horizontal 0.2, vertical 0.4.\nplace one red horizontal line with length 0.4 at horizontal 0.5, vertical 0.5."
    );
    let s = start(&source, None, None);
    let m = message(&s);
    let shapes = &m["placed"];
    assert_eq!(shapes[0]["center"], json!([0.2, 0.4]), "{m}");
    assert_eq!(shapes[0]["radius"], 0.05);
    assert_eq!(shapes[1]["angle"], 0.0);
    assert_eq!(shapes[1]["ends"].as_array().unwrap().len(), 2);
}

#[test]
fn degenerate_segments_and_marks_outside_the_paper_are_retried() {
    for (source, kind, numbers, reason) in [
        (
            r#"draw one black thick line on "road" ()."#,
            "segment",
            json!([0.4, 0.4, 0.4, 0.4]),
            "same_point",
        ),
        (
            r#"place one red circle with radius 0.1 at "above" ()."#,
            "point",
            json!([0.01, 0.01]),
            "new_diagnostic",
        ),
    ] {
        let state = start(source, None, None);
        let retry = answer(
            &state,
            json!({"id":1,"kind":kind,"numbers":numbers,"refs":[]}),
        );
        assert_eq!(message(&retry)["placement_feedback"][0]["code"], reason);
    }
}
