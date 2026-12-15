use inku_ddl::*;
use inku_score::{
    Color, Endpoint, InkSpread, Quality, Score, SurfaceTexture, TargetPathPosition,
    TargetPathSelection,
};
use serde_json::json;

#[test]
fn consolidated_words_carry_their_meaning_and_self_endpoint_is_not_retargeted() {
    let spread = compile(
        "place red bleeding circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
        ResolvedInstructionLanguage::En,
        &[],
    );
    let spread_score = compact(&spread);
    assert_eq!(
        spread_score.instructions[0].ink_spread,
        Some(InkSpread::Bleed)
    );
    assert_eq!(spread_score.instructions[0].variation, None);

    // The v1 aliases (blurring, middle, 中央, 震える, 点 for stipple) were rewritten to
    // these words by the v2 migration, and v2 does not read them (SPEC §3.3).
    for (source, language, retired) in [
        (
            "place red blurring circle at middle.",
            ResolvedInstructionLanguage::En,
            &["blurring", "middle"][..],
        ),
        (
            "中央に赤い震える円を置く。",
            ResolvedInstructionLanguage::Ja,
            &["中央", "震える"][..],
        ),
    ] {
        let parsed = parse_neutral_lexemes(
            &NormalizedDdlDocument::new(source, language, Vec::new()).unwrap(),
        );
        for word in retired {
            assert!(
                parsed.diagnostics.iter().any(|diagnostic| {
                    diagnostic.kind == NeutralDiagnosticKind::Unknown
                        && diagnostic.surface.contains(word)
                }),
                "{source}: {word}"
            );
        }
    }

    let aliases = compile(
        "画面の横1/3〜2/3、縦1/3〜2/3の範囲に赤い揺れる点描の円を置く。",
        ResolvedInstructionLanguage::Ja,
        &[],
    );
    let alias_score = compact(&aliases);
    assert_eq!(
        alias_score.instructions[0]
            .variation
            .as_ref()
            .unwrap()
            .quality,
        Quality::Perlin
    );
    assert_eq!(
        alias_score.instructions[0]
            .surface
            .as_ref()
            .unwrap()
            .texture,
        SurfaceTexture::Stipple
    );

    let source = "赤い線を引く。青い弧の終点を引く、前の線の始点につながる。";
    let compiled = compile_typed_ddl(
        NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, Vec::new()).unwrap(),
        &[],
        Some(19),
        MacroExpansionLimits {
            max_invocations: 8,
            max_depth: 8,
            max_evaluation_steps: 512,
            max_nodes_per_invocation: 64,
            max_total_nodes: 128,
        },
    );
    if let Ok(input) = stage15_transformation_input(&compiled) {
        let transformed = transform_stage15(input).unwrap();
        let lowered = lower_verified_stage15_score(
            transformed.verified_effective_view(),
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        );
        assert!(
            !lowered.diagnostics().is_empty(),
            "unsupported self endpoint must be diagnosed"
        );
    } else {
        assert!(
            !compiled.holes.is_empty()
                || !compiled.conflicts.is_empty()
                || !compiled.blocking_diagnostics.is_empty()
        );
    }
}

fn compile(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Stage15TransformationResult {
    let compiled = typed_compilation(source, language, definitions);
    let input = stage15_transformation_input(&compiled).unwrap_or_else(|error| {
        panic!(
            "{source}: {error:?}; holes={:?}; conflicts={:?}; blocking={:?}; lexemes={:?}",
            compiled.holes,
            compiled.conflicts,
            compiled.blocking_diagnostics,
            parse_neutral_lexemes(
                &NormalizedDdlDocument::new(source, language, Vec::new()).unwrap()
            )
        )
    });
    transform_stage15(input).unwrap()
}

fn typed_compilation(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> TypedDdlCompilation {
    let locks = definitions
        .iter()
        .map(|definition| {
            let identity = definition.identity().unwrap();
            MacroLock::new(
                identity.qualified_name(),
                identity.version(),
                format!("sha256:{}", identity.full_digest_hex()),
            )
            .unwrap()
        })
        .collect();
    compile_typed_ddl(
        NormalizedDdlDocument::new(source, language, locks).unwrap(),
        definitions,
        Some(19),
        MacroExpansionLimits {
            max_invocations: 8,
            max_depth: 8,
            max_evaluation_steps: 512,
            max_nodes_per_invocation: 64,
            max_total_nodes: 128,
        },
    )
}

fn compact(transformed: &Stage15TransformationResult) -> Score {
    use inku_score::{
        HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand,
    };
    let plan = plan_verified_stage15(
        transformed.verified_effective_view(),
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
    );
    let budget = ResourceBudget {
        maximum: ResourceDemand {
            logical_objects: 128,
            primitive_marks: 128,
            object_templates: 64,
            maximum_per_template_primitive_marks: 128,
            maximum_resolved_count: 128,
            template_nodes: 128,
            anchor_instances: 128,
            transform_instances: 128,
            placement_instances: 128,
            fill_instances: 128,
        },
    };
    let selected = select_composition_plan_resources(
        &plan,
        HardResourcePolicy {
            identity: "endpoint-spread-test.v1".to_owned(),
            budget,
        },
        OperationalResourceBudget(budget),
    )
    .unwrap_or_else(|error| panic!("{error:?}: {:?}", plan.diagnostics()));
    materialize_selected_composition(&selected).unwrap().score
}

#[test]
fn saved_endpoints_and_interiors_keep_their_target() {
    for (id, endpoint) in [
        ("endpoint-0", None),
        ("endpoint-1", None),
        ("endpoint-2", None),
        ("endpoint-3", None),
        ("endpoint-4", Some(Endpoint::Start)),
        ("endpoint-5", Some(Endpoint::Start)),
        ("endpoint-6", Some(Endpoint::End)),
        ("endpoint-7", Some(Endpoint::End)),
    ] {
        let score = replay::saved(id);
        let relation = score.instructions[1].relation.as_ref().unwrap();
        assert_eq!(relation.target_instruction_index, Some(0));
        assert_eq!(relation.target_endpoint, endpoint);
        assert_eq!(
            relation.target_path_position,
            endpoint
                .is_none()
                .then_some(TargetPathPosition::Selection(TargetPathSelection::Interior))
        );
    }
}

#[test]
fn independent_spread_keeps_wave_perlin_and_stipple_without_implicit_motion() {
    let transformed = compile(
        "にじみの赤い円を置く。波打つにじみの青い線を引く。揺れる点描にじみの灰の円を置く。",
        ResolvedInstructionLanguage::Ja,
        &[],
    );
    let lowered = lower_verified_stage15_score(
        transformed.verified_effective_view(),
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
    );
    assert_eq!(
        lowered.outcome(),
        ScoreLoweringOutcome::Complete,
        "{:?}",
        lowered.diagnostics()
    );
    let compact = compact(&transformed);
    for score in [lowered.score().unwrap(), &compact] {
        assert_eq!(score.version, "0.12.0");
        assert!(
            score
                .instructions
                .iter()
                .all(|instruction| instruction.ink_spread == Some(InkSpread::Bleed))
        );
        assert_eq!(score.instructions[0].variation, None);
        assert_eq!(
            score.instructions[1].variation.as_ref().unwrap().quality,
            Quality::Wave
        );
        assert_eq!(
            score.instructions[2].variation.as_ref().unwrap().quality,
            Quality::Perlin
        );
        assert_eq!(
            score.instructions[2].surface.as_ref().unwrap().texture,
            SurfaceTexture::Stipple
        );
    }
}

#[test]
fn macro_endpoint_and_spread_survive_shared_transform_and_compact_materialization() {
    let emit = |name: &str, shape: &str| {
        json!({"op":"emit", "binding":name, "fields":{
            "shape":{"expr":"semantic_ref","category":"shape","id":shape},
            "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
            "color":{"expr":"semantic_ref","category":"color","id":"red"},
            "ink_spread":{"expr":"semantic_ref","category":"variation","id":"bleeding"}
        }})
    };
    let mut value = json!({"schema":"inku.macro-definition.v1", "namespace":"Test", "heading":"Endpoints", "version":"1.0.0", "parameters":{},"components":{}, "body":[
        {"op":"transform","transform":{"rotate_degrees":{"expr":"number","value":135},"scale_x":{"expr":"number","value":-1}},"body":[
            emit("host", "arc"), emit("follower", "line"),
            {"op":"relation","kind":"connected","from":"host","to":"follower","target_endpoint":"start"}
        ]}
    ]});
    let definition = MacroDefinition::from_json(&value.to_string()).unwrap();
    let transformed = compile(
        "｛Endpoints｝",
        ResolvedInstructionLanguage::En,
        &[definition],
    );
    let score = compact(&transformed);
    assert_eq!(score.version, "0.12.0");
    assert!(
        score
            .instructions
            .iter()
            .all(
                |instruction| instruction.ink_spread == Some(InkSpread::Bleed)
                    && instruction.variation.is_none()
            )
    );
    assert_eq!(
        score.instructions[1]
            .relation
            .as_ref()
            .unwrap()
            .target_endpoint,
        Some(Endpoint::Start)
    );
    assert_eq!(score.transform_groups.len(), 1);
    value["body"][0]["body"][2]["target_path_position"] = json!({"expr":"number","value":0.5});
    let conflict = MacroDefinition::from_json(&value.to_string()).unwrap();
    assert!(conflict.identity().is_err());
}

#[path = "fixtures/replay.rs"]
mod replay;
