#![allow(unused_imports)]
//! Placement requests and local rendering with scripted hosts.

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
    let palette = inku_render::palette::work_palette_context(
        &inku_render::palette::default_color_map(),
        Some(7),
        Some("default"),
        Color::White,
    )
    .unwrap();
    let dto = |color: inku_score::ResolvedPaletteColor| ResolvedPaletteColorDto {
        abstract_color: color.abstract_color(),
        concrete_rgb: color.concrete_rgb(),
        oklch_lightness: color.oklch_lightness(),
    };
    let black = dto(palette.black());
    let white = dto(palette.white());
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

pub(crate) fn ack(state: &PipelineSnapshot, supports_place_words: bool) -> PipelineInput {
    let action = state.action.as_ref().unwrap();
    PipelineInput::EffectResult {
        result: EffectResult::VisibleNormalizedDdlCommitted {
            supports_place_words,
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
    begin(config(), source, selection, record).snapshot
}
fn begin(
    c: PipelineConfig,
    source: &str,
    selection: Option<Vec<usize>>,
    record: Option<Value>,
) -> StepOutput {
    begin_with_host(c, source, selection, record, true, true)
}
fn begin_with_host(
    c: PipelineConfig,
    source: &str,
    selection: Option<Vec<usize>>,
    record: Option<Value>,
    supports: bool,
    allow_placement: bool,
) -> StepOutput {
    begin_migration(
        c,
        source,
        selection,
        record,
        supports,
        allow_placement,
        None,
    )
}
fn begin_migration(
    mut c: PipelineConfig,
    source: &str,
    selection: Option<Vec<usize>>,
    record: Option<Value>,
    supports: bool,
    allow_placement: bool,
    migration_placement: Option<inku_pipeline::machine::MigrationPlacement>,
) -> StepOutput {
    c.reposition = selection;
    start_direct(
        c,
        supports,
        AuthoringInput::DirectDdl {
            migration_placement,
            allow_placement,
            source: source.into(),
            completion_ranges: None,
            placement_record: record,
            laws_layers: None,
            laws_basis: None,
            declare_canvas: false,
        },
    )
}
fn start_direct(mut c: PipelineConfig, supports: bool, authoring: AuthoringInput) -> StepOutput {
    c.placement_reader = Some("script/model".into());
    let input = envelope(
        None,
        PipelineInput::Start {
            variation_id: "place".into(),
            authoring_nonce: "place-1".into(),
            config: Box::new(c),
            authority: VariationAuthorityState::new_direct_ddl(),
            authoring,
        },
    );
    let initial = run(None, &input).snapshot;
    let committed = ack(&initial, supports);
    if !supports {
        assert!(
            serde_json::to_value(&committed).unwrap()["result"]
                .get("supports_place_words")
                .is_none()
        );
    }
    run(Some(&initial), &envelope(Some(&initial), committed))
}
fn commit(s: &PipelineSnapshot) -> PipelineSnapshot {
    run(Some(s), &envelope(Some(s), ack(s, true))).snapshot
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
fn m7_direct_allow_is_independent_of_host_support() {
    let source = SOURCE.replace("()", "(horizontal 0.5, vertical 0.5)");
    let run = |allow| begin_with_host(config(), &source, Some(vec![0]), None, true, allow).snapshot;
    assert_eq!(run(true).action.unwrap().tag, "place_words");
    let done = run(false);
    assert!(done.action.is_none());
    assert_eq!(done.document.unwrap().source, source);
}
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
        (
            "point",
            json!([0.4, 0.4]),
            json!([1]),
            "reference_not_placed",
        ),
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
        );
        assert!(done.events.iter().any(|e| e.tag == "placement_fallback"));
        let done = done.snapshot;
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
        assert!(start(&src, None, Some(record.clone())).action.is_none());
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
fn invalid_bare_measurements_never_request_completion() {
    for source in [
        "画面の横1/0、縦0.5の位置に、赤い点を1個置く。",
        "画面の横0.5、縦0.5の位置に、半径1/1000001の赤い円を1個置く。",
        "半径１０００００１．５の赤い円を1個置く。",
        "半径１０００００１の赤い円を1個置く。",
        "半径１００００００００００００００００００００．５の赤い円を1個置く。",
    ] {
        let mut c = config();
        c.language = inku_ddl::ResolvedInstructionLanguage::Ja;
        let state = begin(c, source, None, None).snapshot;
        assert!(
            state.action.is_none(),
            "{source}: {:?}",
            state.action.map(|a| a.tag)
        );
    }
}

#[test]
fn changed_legacy_range_and_a_hole_use_two_distinct_requests() {
    use inku_ddl::ResolvedInstructionLanguage::{En, Ja};
    for (lang, before, after, old, new, hole, replacement) in [
        (
            En,
            "the bottom right",
            "the top left",
            "place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).",
            "place one red circle at the top left (horizontal 2/3 to 1, vertical 2/3 to 1).",
            "scatter ten orange circles randomly at the bottom right.",
            "scatter ten orange circles at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)",
        ),
        (
            Ja,
            "右下",
            "左上",
            "右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。",
            "左上（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。",
            "右上に、橙の程よい塗りの直径0.12の円を30個散らす。",
            "右上（横2/3〜1、縦0〜1/3）に橙の程よい塗りの直径0.12の円を30個散らす。",
        ),
    ] {
        let mut cfg = config();
        cfg.language = lang;
        let legacy = json!({"schema":"inku.completion-ranges.v1","ranges":[{
            "words":before,"horizontal":["2/3","1"],"vertical":["2/3","1"],"sentence":old.replace(before,"")
        }]});
        let begin = |source: String, allow, supports| {
            start_direct(
                cfg.clone(),
                supports,
                AuthoringInput::DirectDdl {
                    allow_placement: allow,
                    migration_placement: None,
                    source,
                    completion_ranges: Some(serde_json::from_value(legacy.clone()).unwrap()),
                    placement_record: None,
                    laws_layers: None,
                    laws_basis: None,
                    declare_canvas: false,
                },
            )
            .snapshot
        };
        for (allow, supports) in [(false, true), (true, false)] {
            assert!(begin(new.into(), allow, supports).action.is_none());
        }
        let s = begin(format!("{new}\n{hole}"), true, true);
        let action = s.action.as_ref().unwrap();
        assert_eq!(action.tag, "complete_visible_ddl_holes");
        let prompt = &action.payload["prompt"];
        assert_eq!(
            prompt["prompt_id"],
            "inku.visible-ddl-hole-completion-prompt.v7"
        );
        let msg: Value = serde_json::from_str(prompt["message"].as_str().unwrap()).unwrap();
        assert_eq!(msg["selected_holes"].as_array().unwrap().len(), 1);
        let result = EffectResult::VisibleDdlHolePatchGenerated {
            identity: action.identity.clone(),
            response:
                json!({"results":[{"id":"h1","status":"proposed","replacement":replacement}]})
                    .to_string(),
            elapsed_ms: DecimalU64::new(1),
        };
        let proposal = run(
            Some(&s),
            &envelope(Some(&s), PipelineInput::EffectResult { result }),
        )
        .snapshot;
        let PipelinePhase::AwaitingPatchApproval {
            proposal_digest, ..
        } = &proposal.phase
        else {
            panic!("{:?} {:?}", proposal.phase, proposal.hole_completion_check)
        };
        let approved = run(
            Some(&proposal),
            &envelope(
                Some(&proposal),
                PipelineInput::ApprovePatch {
                    proposal_digest: proposal_digest.clone(),
                    expected_revision: DecimalU64::new(proposal.authority.revision()),
                },
            ),
        )
        .snapshot;
        assert_eq!(
            approved.placement_record.as_ref().unwrap()["placements"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let placed = commit(&approved);
        assert_eq!(
            message(&placed)["targets"],
            json!([{"id":1,"words":after,"allowed":["range"]}])
        );
        let done = commit(&answer(
            &placed,
            json!({"id":1,"kind":"range","numbers":[0,0.3,0,0.3],"refs":[]}),
        ));
        assert!(done.action.is_none() && done.completion_ranges.is_none());
        let record = done.placement_record.unwrap();
        assert_eq!(record["placements"].as_array().unwrap().len(), 2);
        assert_eq!(record["placements"][0]["by"], "placer");
        assert_eq!(record["placements"][1]["by"], "completion");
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
        "{SOURCE}\nplace one red circle with radius 0.05 at horizontal 0.2, vertical 0.4.\nplace one red line with length 0.4 at horizontal 0.5, vertical 0.5."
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
            json!([1.01, 0.01]),
            "out_of_canvas",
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

#[test]
fn numbering_and_geometry_match_the_instructions() {
    let mut c = config();
    let mut host = serde_json::to_value(&c.compiler.host).unwrap();
    host["canvas_format_id"] = json!("golden");
    c.compiler.host = serde_json::from_value(host).unwrap();
    let src = format!(
        "Aspect ratio 809:500.\n\n\"Moon\"\nplace one red line with length 0.4 at horizontal 0.5, vertical 0.5.\n{SOURCE}\nplace one red circle.\nscatter ten orange circles diameter 0.12 at \"bottom right\" (horizontal 2/3 to 1, vertical 2/3 to 1)."
    );
    let s = begin(c, &src, None, None).snapshot;
    let m = message(&s);
    let system = s.action.as_ref().unwrap().payload["prompt"]["system"]
        .as_str()
        .unwrap();
    assert!(system.contains(
        "one-based excluding title lines, canvas aspect ratio declarations and blank lines"
    ));
    assert_eq!(m["canvas"]["ratio"], "809:500");
    let placed = m["placed"].as_array().unwrap();
    assert_eq!(placed.len(), 2, "{m}");
    assert_eq!(placed[0]["sentence"], 1);
    let ends = &placed[0]["ends"];
    assert!(
        ((ends[1][0].as_f64().unwrap() - ends[0][0].as_f64().unwrap()).abs() - 0.4 * 500. / 809.)
            .abs()
            < 1e-6,
        "{m}"
    );
    assert_eq!(placed[1]["sentence"], 4);
    assert_eq!(placed[1].as_object().unwrap().len(), 3);
    assert!(placed[1]["box"].is_array());
    let done = commit(&answer(
        &s,
        json!({"id":1,"kind":"point","numbers":[0.2,0.3],"refs":[1]}),
    ));
    assert_eq!(
        done.placement_record.unwrap()["placements"][0]["refs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn multiple_targets_hide_coordinates_even_in_feedback() {
    let run_pair = |n: &str| {
        let src = format!("{}\n{}", SOURCE, SOURCE.replace("above", "below"))
            .replace("()", &format!("(horizontal {n}, vertical {n})"));
        let s = start(&src, Some(vec![]), None);
        let retry = answers(&s, json!([]));
        [message(&s), message(&retry)]
    };
    let pair = run_pair("0.213");
    assert_eq!(pair, run_pair("0.687"));
    for m in pair {
        assert_eq!(m["targets"].as_array().unwrap().len(), 2);
        assert!(
            m.as_object().unwrap().keys().all(|k| matches!(
                k.as_str(),
                "canvas"
                    | "instructions"
                    | "language"
                    | "targets"
                    | "placed"
                    | "placement_feedback"
                    | "accepted"
            )),
            "{m}"
        );
        assert!(!m.to_string().contains("0.213"));
    }
}

#[test]
fn excluded_phrase_has_a_reason() {
    let output = begin(
        config(),
        &format!(
            "place one red circle.\n{}",
            SOURCE.replace("one red circle", "500 red circles")
        ),
        None,
        None,
    );
    assert!(
        output.events.iter().any(|e| e.tag == "placement_skipped"
            && e.payload["reason"] == "no_allowed_kind"
            && e.payload["problems"]
                .as_array()
                .is_some_and(|problems| !problems.is_empty())
            && e.payload["sentence"] == 2),
        "{:?}",
        output.events
    );
}

#[test]
fn free_line_target_is_absent_from_placed() {
    let ask = |n: &str| {
        let src = format!(
            r#"draw one black free line on "road" (from horizontal {n}, vertical 0.2 to horizontal 0.8, vertical 0.7)."#
        );
        message(&start(&src, Some(vec![]), None))
    };
    let m = ask("0.234");
    assert_eq!(m["placed"], json!([]));
    assert_eq!(m, ask("0.345"));
}
#[test]
fn quoted_range_uses_placement_without_completion_approval() {
    let source = r#"place one red circle in "shade" (horizontal 0 to 1, vertical 0 to 1)."#;
    let s = start(source, Some(vec![]), None);
    let done = commit(&answer(
        &s,
        json!({"id":1,"kind":"range","numbers":[0.1,0.9,0.1,0.9],"refs":[]}),
    ));
    let src = done.document.unwrap().source.replace("shade", "moon");
    let changed = start(&src, None, done.placement_record);
    assert_eq!(message(&changed)["targets"][0]["words"], "moon");
    let accepted = answer(
        &changed,
        json!({"id":1,"kind":"point","numbers":[0.3,0.4],"refs":[]}),
    );
    assert_eq!(
        accepted.action.as_ref().unwrap().tag,
        "commit_visible_normalized_ddl"
    );
    assert!(commit(&accepted).action.is_none());
}

#[test]
fn migrated_orientation_uses_only_degrees_without_calling_the_placer() {
    let state = draw_locally(
        "Place one red square rotated 22.5 degrees at horizontal 0.5, vertical 0.5.",
        None,
    );
    assert!(state.placement_record.is_none());
}
#[test]
fn path_request_and_retry() {
    let s = start(
        r#"Line up 5 blue thin pen empty circles radius 0.03 on "bend" ()."#,
        None,
        None,
    );
    assert!(
        message(&s)["targets"][0]["allowed"]
            .as_array()
            .unwrap()
            .contains(&json!("path"))
    );
    let send = |numbers: Value| {
        answer(
            &s,
            json!({"id":1,"kind":"path","numbers":numbers,"refs":[]}),
        )
    };
    for (values, code) in [
        (json!(vec![0.2; 34]), "too_many_points"),
        (json!([0.2, 0.2, 0.5, 0.5, 0.5, 0.5]), "same_point"),
    ] {
        assert_eq!(
            message(&send(values))["placement_feedback"][0]["code"],
            code
        );
    }
    let done = commit(&send(json!([0.1, 0.5, 0.5, 0.3, 0.9, 0.5])));
    assert_eq!(
        done.placement_record.unwrap()["placements"][0]["kind"],
        "path"
    );
    let line = start(r#"draw one black thick line on "road" ()."#, None, None);
    assert!(
        message(&line)["targets"][0]["allowed"]
            .as_array()
            .unwrap()
            .contains(&json!("path"))
    );
    assert_eq!(message(&line)["targets"][0]["path_limit"], 48);
    for n in [48, 49] {
        let numbers = (0..n)
            .flat_map(|i| [f64::from(i) / 50., 0.5])
            .collect::<Vec<_>>();
        let next = answer(
            &line,
            json!({"id":1,"kind":"path","numbers":numbers,"refs":[]}),
        );
        if n == 48 {
            assert_eq!(
                commit(&next).placement_record.unwrap()["placements"][0]["kind"],
                "path"
            );
        } else {
            assert_eq!(
                message(&next)["placement_feedback"][0]["code"],
                "too_many_points"
            );
        }
    }
}

#[test]
fn stroke_via_requires_independent_performance() {
    let mut c = config();
    c.placement_render=Some(serde_json::from_value(json!({"resolved_color_map":{},"catalog_id":null,"canvas":{"width":1000,"height":1000},"canvas_aspect_id":"square","svg_profile":"display","render_seed":"23","composition_seed":"17","wild":false,"error_policy":"stop"})).unwrap());
    let stroke = "draw one black free line from horizontal 0.1, vertical 0.2 to horizontal 0.8, vertical 0.7.";
    let target = r#"Line up 5 blue thin pen empty circles radius 0.03 on "bend" ()."#;
    let before = format!("{stroke}\n{target}");
    let after = format!("{target}\n{stroke}");
    let isolated = message(&begin(c.clone(), &before, None, None).snapshot);
    assert_eq!(
        isolated["placed"][0]["via"].as_array().map(Vec::len),
        Some(3),
        "{isolated}"
    );
    for input in [
        message(&start(&before, None, None)),
        message(&begin(c, &after, None, None).snapshot),
    ] {
        assert!(input["placed"][0]["ends"].is_array());
        assert!(input["placed"][0].get("via").is_none());
    }
}

fn draw_locally(source: &str, record: Option<Value>) -> PipelineSnapshot {
    use inku_pipeline::{
        core_boundary::ClipPolicy,
        machine::{PipelineRenderCanvas, PipelineRenderOptions},
    };
    let mut c = config();
    if source.starts_with('「') {
        c.language = inku_ddl::ResolvedInstructionLanguage::Ja;
    }
    let ready = begin_with_host(c, source, None, record, false, true);
    assert!(
        ready
            .events
            .iter()
            .all(|e| !e.tag.starts_with("placement_") && e.tag != "words_placed")
    );
    let state = ready.snapshot;
    assert!(
        matches!(state.phase, PipelinePhase::ScoreReady),
        "{:?}",
        state.phase
    );
    assert!(state.action.is_none());
    assert_eq!(state.document.as_ref().unwrap().source, source);
    let compiler = &state.config.compiler;
    let options = PipelineRenderOptions {
        resolved_color_map: inku_render::palette::default_color_map(),
        catalog_id: Some("default".into()),
        // The core draws at the drawing's size whatever a host gives.
        canvas: PipelineRenderCanvas {
            width: 1.0,
            height: 1.0,
        },
        canvas_aspect_id: "square".into(),
        svg_profile: inku_render::types::SvgProfile::Display,
        render_seed: Some(DecimalU64::new(7)),
        composition_seed: compiler.composition_seed,
        wild: false,
        error_policy: compiler.error_policy,
    };
    let clip = ClipPolicy {
        tolerance_pixels: 0.1,
        max_nodes: DecimalU64::new(50_000),
        max_path_elements: DecimalU64::new(200_000),
        max_flattened_points: DecimalU64::new(200_000),
        max_work: DecimalU64::new(10_000_000),
        max_output_vertices: DecimalU64::new(200_000),
    };

    let output = run(
        Some(&state),
        &envelope(Some(&state), PipelineInput::Render { options, clip }),
    );
    assert!(matches!(output.snapshot.phase, PipelinePhase::Completed));
    assert!(output.snapshot.action.is_none());
    assert!(output.rendered.unwrap().svg.contains("<svg"));
    output.snapshot
}

#[test]
fn absent_placement_support_draws_locally_and_leaves_automatic_placement_available() {
    for source in [SOURCE, "「上」（）に、赤い円を1個置く。"] {
        let done = draw_locally(source, None);
        assert!(done.placement_record.is_none());
        let diagnostics = &done.delivery.unwrap().upstream_diagnostics;
        assert!(
            diagnostics
                .iter()
                .any(|d| d.to_string().contains("placement_unplaced")),
            "{diagnostics:?}"
        );
    }
    let prior = commit(&answer(
        &start(SOURCE, None, None),
        json!({"id":1,"kind":"point","numbers":[0.2,0.3],"refs":[]}),
    ));
    let changed = prior
        .document
        .as_ref()
        .unwrap()
        .source
        .replace("above", "below");
    let local = draw_locally(&changed, prior.placement_record);
    assert_eq!(
        local.delivery.as_ref().unwrap().score_digest,
        prior.delivery.unwrap().score_digest
    );
    let pending = start(&changed, None, local.placement_record);
    assert_eq!(message(&pending)["targets"][0]["words"], "below");
}

#[test]
fn absent_placement_support_draws_paths_in_both_languages() {
    for source in [
        "「池」（横0.3、縦0.3から横0.7、縦0.3から横0.7、縦0.7から横0.3、縦0.7から横0.3、縦0.3まで）に、黒い点を8つ並べる。",
        r#"Line up 8 black points on "bend" (from horizontal 0.1, vertical 0.5 to horizontal 0.5, vertical 0.3 to horizontal 0.9, vertical 0.5)."#,
    ] {
        let drawn = draw_locally(source, None);
        assert_eq!(drawn.delivery.unwrap().score.unwrap().version, "0.26.0");
    }
}

#[test]
fn completing_an_empty_phrase_migrates_the_legacy_completion_once() {
    let first =
        "place one blue circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).";
    let old = json!({"schema":"inku.completion-ranges.v1","ranges":[{
        "words":"the bottom right","horizontal":["2/3","1"],"vertical":["2/3","1"],"sentence":first
    }]});
    let s = start_direct(
        config(),
        true,
        AuthoringInput::DirectDdl {
            migration_placement: None,
            allow_placement: true,
            source: format!("{first}\n{SOURCE}"),
            completion_ranges: Some(serde_json::from_value(old.clone()).unwrap()),
            placement_record: None,
            laws_layers: None,
            laws_basis: None,
            declare_canvas: false,
        },
    )
    .snapshot;
    assert_eq!(message(&s)["targets"].as_array().unwrap().len(), 1);
    let done = commit(&answer(
        &s,
        json!({"id":1,"kind":"point","numbers":[0.2,0.3],"refs":[]}),
    ));
    let record = done.placement_record.unwrap();
    let entries = record["placements"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .any(|r| r["by"] == "completion" && r["words"] == "the bottom right")
    );
    assert!(entries.iter().any(|r| r["by"] == "placer"));
    assert!(done.completion_ranges.is_none());
}

#[test]
fn pending_matches_the_automatic_request_after_migration() {
    let source = format!("{SOURCE}\n{SOURCE}");
    let marker = inku_pipeline::machine::MigrationPlacement {
        legacy_redraw: false,
        words: vec!["above".into()],
        consumed: true,
    };
    let input = json!({"source":source,"config":config(),"migration_placement":marker});
    let states: Value = serde_json::from_slice(&inku_pipeline::placement::placement_states_json(
        &serde_json::to_vec(&input).unwrap(),
    ))
    .unwrap();
    assert_eq!(states["pending"], 1);
    let s = begin_migration(config(), &source, None, None, true, true, Some(marker)).snapshot;
    assert_eq!(
        message(&s)["instructions"],
        format!("{SOURCE}\n{}", SOURCE.replace("()", "(?1)"))
    );
}

#[test]
fn legacy_and_quoted_targets_share_one_request_across_a_bare_range() {
    let record = json!({"schema":"inku.placement-record.v1","placements":[
        {"by":"law","kind":"range","words":"","numbers":["0","1","0","1"],"sentence":"old"},
        {"by":"completion","kind":"range","words":"the bottom right","numbers":["2/3","1","2/3","1"],"sentence":"old"}
    ]});
    let bare = "place one blue circle in the range horizontal 0 to 1, vertical 0 to 1.";
    let named = "place one red circle at the top left (horizontal 2/3 to 1, vertical 2/3 to 1).";
    let source = format!("{bare}\n{named}\n{SOURCE}");
    let s = start(&source, None, Some(record));
    let m = message(&s);
    assert_eq!(m["targets"].as_array().unwrap().len(), 2);
    assert_eq!(m["targets"][0]["allowed"], json!(["range"]));
    assert_eq!(
        m["instructions"],
        format!(
            "{bare}\nplace one red circle at the top left (?1).\nplace one red circle at \"above\" (?2)."
        )
    );
    let partial = commit(&answers(
        &s,
        json!([
            {"id":1,"kind":"range","numbers":[0,0.4,0,0.4],"refs":[]},{"id":2,"unplaceable":"no_place"}
        ]),
    ));
    assert_eq!(
        partial.document.unwrap().source,
        source.replace("2/3 to 1", "0 to 0.4")
    );
    assert_eq!(
        partial.placement_record.unwrap()["placements"][0]["by"],
        "law"
    );
    let failed = answers(
        &s,
        json!([{"id":1,"unplaceable":"no_place"},{"id":2,"unplaceable":"no_place"}]),
    );
    assert_eq!(failed.document.unwrap().source, source);
    assert_eq!(failed.placement_record, s.placement_record);
}

#[test]
fn numeric_law_entries_do_not_shift_placer_answers() {
    let record = json!({"schema":"inku.placement-record.v1","placements":[
        {"by":"law","kind":"range","words":"","numbers":["0","1","0","1"],"sentence":"old"}]});
    let first = "place one blue circle in the range horizontal 0 to 1, vertical 0 to 1.";
    let source = format!("{first}\n{SOURCE}");
    let s = start(&source, None, Some(record));
    let done = commit(&answer(
        &s,
        json!({"id":1,"kind":"point","numbers":[0.2,0.3],"refs":[]}),
    ));
    assert_eq!(
        done.document.unwrap().source,
        source.replace("()", "(horizontal 0.2, vertical 0.3)")
    );
}

#[test]
fn migration_only_sends_once_and_does_not_disable_explicit_placement() {
    let draw = |consumed, selection| {
        begin_migration(
            config(),
            SOURCE,
            selection,
            None,
            true,
            true,
            Some(inku_pipeline::machine::MigrationPlacement {
                legacy_redraw: false,
                words: vec!["above".into()],
                consumed,
            }),
        )
        .snapshot
    };
    let first = draw(false, None);
    assert_eq!(first.action.as_ref().unwrap().tag, "place_words");
    assert!(first.migration_placement.as_ref().unwrap().consumed);
    let failure = answers(&first, json!([]));
    assert!(
        failure
            .action
            .as_ref()
            .is_none_or(|a| a.tag != "place_words")
    );
    assert!(draw(true, None).action.is_none());
    assert_eq!(draw(true, Some(vec![0])).action.unwrap().tag, "place_words");
}

/// A paper sentence, a ground sentence, a circle and a square: sentences 1 to 4.
const TITLED_JA: &str = "画面比1:1。\n紙。\n背景を白で埋める。\n\n「大きな青い円」\n「紙の中央」（横0.5、縦0.5）に、直径0.28の青の製図ペンの塗りの円を1個置く。\n\n「小さな赤い四角」\n「円の右下」（横0.666667、縦0.666667）に、幅0.10696、高さ0.10696の赤の製図ペンの塗りの四角を1個置く。";
const TITLED_EN: &str = "Aspect ratio 1:1.\nPaper.\nFill the background with white.\n\n\"Large blue circle\"\nplace one blue circle with diameter 0.28 at \"the middle of the paper\" (horizontal 0.5, vertical 0.5).\n\n\"Small red square\"\nplace one red square at \"the lower right of the circle\" (horizontal 0.666667, vertical 0.666667).";

fn titled(ja: bool, selection: Option<Vec<usize>>) -> PipelineSnapshot {
    let mut c = config();
    let mut source = TITLED_EN.to_owned();
    if ja {
        c.language = inku_ddl::ResolvedInstructionLanguage::Ja;
        source = TITLED_JA.to_owned();
    }
    if selection.is_none() {
        for (written, empty) in [
            ("（横0.5、縦0.5）", "（）"),
            ("（横0.666667、縦0.666667）", "（）"),
            ("(horizontal 0.5, vertical 0.5)", "()"),
            ("(horizontal 0.666667, vertical 0.666667)", "()"),
        ] {
            source = source.replace(written, empty);
        }
    }
    begin(c, &source, selection, None).snapshot
}

#[test]
fn references_to_sentences_without_a_position_are_left_out() {
    for (ja, selection) in [
        (true, Some(vec![])),
        (true, None),
        (false, Some(vec![])),
        (false, None),
    ] {
        for (at, first, second, kept) in [
            (0.68, json!([1]), json!([3]), 1),
            (0.66, json!([]), json!([2]), 0),
            (0.7, json!([1, 2]), json!([1, 3, 2]), 1),
        ] {
            let s = titled(ja, selection.clone());
            assert_eq!(message(&s)["targets"].as_array().unwrap().len(), 2);
            let a = answers(
                &s,
                json!([
                    {"id":1,"kind":"point","numbers":[0.5,0.5],"refs":first},
                    {"id":2,"kind":"point","numbers":[at,at],"refs":second}
                ]),
            );
            assert_eq!(
                a.action.as_ref().map(|x| x.tag.as_str()),
                Some("commit_visible_normalized_ddl"),
                "ja={ja} selection={selection:?} refs={first}/{second}: {:?}",
                a.phase
            );
            let done = commit(&a);
            assert!(matches!(done.phase, PipelinePhase::ScoreReady));
            let source = done.document.unwrap().source;
            assert_eq!(source.matches(&at.to_string()).count(), 2, "{source}");
            let record = done.placement_record.unwrap();
            let rows = record["placements"].as_array().unwrap();
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0]["refs"], json!([]));
            let refs = rows[1]["refs"].as_array().unwrap();
            assert_eq!(refs.len(), kept, "{record}");
            assert!(refs.iter().all(|r| r["sentence"] == rows[0]["sentence"]));
        }
    }
}

#[test]
fn references_to_unsettled_sentences_are_still_refused() {
    let refused = |s: &PipelineSnapshot, rows: Value, ids: &[u64]| {
        let a = answers(s, rows);
        let codes = ids
            .iter()
            .map(|id| json!({"id":id,"code":"reference_not_placed"}))
            .collect::<Vec<_>>();
        assert_eq!(message(&a)["placement_feedback"], json!(codes));
        a
    };
    let row =
        |id: u64, refs: Value| json!({"id":id,"kind":"point","numbers":[0.4,0.4],"refs":refs});
    for selection in [Some(vec![]), None] {
        let s = titled(true, selection);
        // Its own sentence, a later target, and numbers that name no sentence.
        for bad in [3, 4, 0, 5, 99] {
            refused(
                &s,
                json!([row(1, json!([1, bad])), row(2, json!([]))]),
                &[1],
            );
        }
        // A target refused in the same answer takes its dependents with it.
        let a = refused(&s, json!([row(1, json!([4])), row(2, json!([3]))]), &[1, 2]);
        let accepted = answers(&a, json!([row(1, json!([1])), row(2, json!([3]))]));
        assert_eq!(
            accepted.action.unwrap().tag,
            "commit_visible_normalized_ddl"
        );
        // A target the model gave up on has no position either.
        refused(
            &s,
            json!([{"id":1,"unplaceable":"no_place"}, row(2, json!([3]))]),
            &[2],
        );
    }
    // An unplaced phrase outside the selection.
    let source = format!("{}\n{SOURCE}", SOURCE.replace("above", "below"));
    let s = start(&source, Some(vec![1]), None);
    refused(&s, json!([row(1, json!([1]))]), &[1]);
    // A malformed reference is a malformed answer, not a missing position.
    let a = answers(&s, json!([row(1, json!(["1"]))]));
    assert_eq!(
        message(&a)["placement_feedback"][0]["code"],
        "schema_violation"
    );
}

#[test]
fn references_to_unmeasured_sentences_keep_only_what_a_record_can_follow() {
    // A plugin word is not measured, so the request does not list it, but a
    // written phrase and its numbers are in the text the model reads.
    let written = "place one {young leaves} at \"the left\" (horizontal 0.2, vertical 0.5).";
    let bare = "place one {young leaves} at the left.";
    for (sentence, kept) in [(written, 1), (bare, 0)] {
        let source = format!("{sentence}\n{SOURCE}");
        let index = usize::from(kept == 1);
        let s = start(&source, Some(vec![index]), None);
        assert_eq!(message(&s)["placed"], json!([]));
        let done = commit(&answer(
            &s,
            json!({"id":1,"kind":"point","numbers":[0.4,0.5],"refs":[1]}),
        ));
        let record = done.placement_record.unwrap();
        let row = record["placements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["by"] == "placer")
            .unwrap();
        assert_eq!(row["refs"].as_array().unwrap().len(), kept, "{record}");
    }
}

#[test]
fn dragging_an_unrecorded_path_translates_every_vertex() {
    use inku_pipeline::placement::{placement_rewrite_json, placement_states_json};
    for source in [
        "右の内側（横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで）に、白い点を4つ並べる。",
        "横0.2、縦0.2から横0.8、縦0.2から横0.8、縦0.4まで、白い点を4つ並べる。",
        "Line up 4 white points from horizontal 0.2, vertical 0.2 to horizontal 0.8, vertical 0.2 to horizontal 0.8, vertical 0.4.",
    ] {
        let input =
            json!({"source": source, "operation":"move", "index":0, "drag":[0,0,10,10,100,100]});
        let bytes = serde_json::to_vec(&input).unwrap();
        let state: Value = serde_json::from_slice(&placement_states_json(&bytes)).unwrap();
        assert_eq!(state["placements"][0]["overlay"]["shape"], "polyline");
        let moved: Value = serde_json::from_slice(&placement_rewrite_json(&bytes)).unwrap();
        assert_eq!(
            moved["placement_record"]["placements"][0]["by"],
            "drag_origin"
        );
        let updated: Value =
            serde_json::from_slice(&placement_states_json(&serde_json::to_vec(&moved).unwrap()))
                .unwrap();
        assert_eq!(updated["placements"][0]["state"], "numbers_changed");
        assert_eq!(
            moved["source"],
            source
                .replace("0.2", "0.3")
                .replace("0.8", "0.9")
                .replace("0.4", "0.5")
        );
    }
}
