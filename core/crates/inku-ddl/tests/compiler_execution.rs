mod common;

#[path = "fixtures/replay.rs"]
mod replay;
use inku_ddl::{
    CompilerExecutionDisposition, CompilerExecutionOmissionUnit, CompilerLockState,
    MacroDefinition, MacroExpansionLimits, MacroLock, NormalizedDdlDocument,
    ResolvedInstructionLanguage, ScoreDiagnosticDisposition, ScoreErrorPolicy, ScoreFieldGap,
    ScoreInstructionOrigin, ScoreLoweringContext, ScoreLoweringOutcome, compile_typed_ddl,
    stage15_transformation_input,
};
use inku_render::performance::PerformanceRequest;
use inku_score::{Canvas, Color, GroundMaterial, Primitive, RelationType, ScoreExecutionReason};

const LIMITS: MacroExpansionLimits = MacroExpansionLimits {
    max_invocations: 8,
    max_depth: 8,
    max_evaluation_steps: 64,
    max_nodes_per_invocation: 32,
    max_total_nodes: 64,
};

#[test]
fn resource_geometry_omission_preserves_later_drawing_and_original_owner() {
    let invalid = "place one red rectangle width 1 height 1.2 at horizontal 1.1 vertical 0.5.";
    let valid = "place one green circle radius 0.05 at center.";
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 64,
            primitive_marks: 64,
            object_templates: 8,
            maximum_per_template_primitive_marks: 64,
            maximum_resolved_count: 64,
            template_nodes: 8,
            anchor_instances: 64,
            transform_instances: 64,
            placement_instances: 8,
            fill_instances: 8,
        },
    };
    for policy in [ScoreErrorPolicy::Stop, ScoreErrorPolicy::OmitAndContinue] {
        for later in ["", valid] {
            let source = format!("{invalid} {later}");
            let result = inku_ddl::compile_ddl_to_score_with_resources(
                document(&source, &[]),
                &[],
                Some(23),
                LIMITS,
                ScoreLoweringContext::resolve("square", Color::White).unwrap(),
                policy,
                inku_score::HardResourcePolicy {
                    identity: "geometry-recovery-test.v1".to_owned(),
                    budget,
                },
                inku_score::OperationalResourceBudget(budget),
            );
            let ordinary = execute(&source, &[], LIMITS, policy);
            assert!(result.failure().is_none(), "{:?}", result.failure());
            assert_eq!(result.outcome(), ordinary.outcome());
            assert_eq!(result.compilation().document.source(), source);
            assert_eq!(
                result.downstream_diagnostics(),
                ordinary.downstream_diagnostics()
            );
            assert_eq!(result.downstream_diagnostics().len(), 1);
            assert_eq!(
                result.downstream_diagnostics()[0].reason,
                ScoreFieldGap::PositionOutOfRange
            );
            if later.is_empty() {
                assert_eq!(result.outcome(), ScoreLoweringOutcome::Stopped);
                assert!(result.score().is_none());
            } else {
                assert_eq!(
                    result.outcome(),
                    ScoreLoweringOutcome::CompleteWithOmissions
                );
                let score = result.score().expect("the later circle survives");
                assert_eq!(score.instructions.len(), 1);
                assert_eq!(score.instructions[0].primitive, Primitive::Circle);
                assert_eq!(score.instructions[0].color, Color::Green);
                let expected = &ordinary.score().unwrap().instructions[0];
                assert_eq!(score.instructions[0].radius, expected.radius);
                assert_eq!(score.instructions[0].at, expected.at);
                assert_eq!(
                    result.instruction_origins(),
                    &[ScoreInstructionOrigin::SourceInstruction {
                        instruction_index: 1
                    }]
                );
            }
        }
    }
}

#[test]
fn a_sentence_without_a_shape_is_named_and_left_out_while_the_rest_draws() {
    // A surface word written as a shape (a Vision model's DDL, 2026-10-24): the
    // sentence has no head and its action no shape. With no hole to hold it,
    // it stopped the whole document unnamed until DDL engine 71.
    let headless = "画面の横0.0〜0.3、縦0.0〜1.0の範囲に、直径0.05の黒の薄い粒を30個散らす。";
    let drawn = "画面の横0.3、縦0.7の位置に、直径0.1の黄の塗りの円を1個置く。";
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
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
    let compile = |source: &str| {
        inku_ddl::compile_ddl_to_score_with_resources(
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, Vec::new())
                .unwrap(),
            &[],
            Some(23),
            LIMITS,
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
            ScoreErrorPolicy::OmitAndContinue,
            inku_score::HardResourcePolicy {
                identity: "headless-sentence-test.v1".to_owned(),
                budget,
            },
            inku_score::OperationalResourceBudget(budget),
        )
    };
    let source = format!("{drawn}{headless}");
    let result = compile(&source);
    let compilation = result.compilation();
    let named = |compilation: &inku_ddl::TypedDdlCompilation| {
        compilation
            .blocking_diagnostics
            .iter()
            .map(|diagnostic| {
                let span = diagnostic.span.expect("the sentence is named");
                let source = compilation.document.source();
                let line = source[..span.start_byte].matches('。').count();
                (diagnostic.kind.clone(), line)
            })
            .collect::<Vec<_>>()
    };
    // Once, by its missing head, though its action has no shape either.
    let once = |line| vec![("missing_entity_head".to_owned(), line)];
    assert_eq!(named(compilation), once(1));
    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{:?}",
        result.upstream_diagnostics()
    );
    let score = result.score().expect("the circle draws");
    assert_eq!(score.instructions.len(), 1);
    assert_eq!(score.instructions[0].primitive, Primitive::Circle);
    assert_eq!(score.instructions[0].color, Color::Yellow);

    // A word the compiler cannot read, or a conflict, in another sentence
    // hid it until DDL engine 89; the Score is the one without the sentence.
    for other in [
        "画面の横0.5、縦0.3の位置に、直径0.1の茶の円を1個置く。",
        "画面の横0.5、縦0.3の位置に、直径0.1の赤い青い円を1個置く。",
    ] {
        let result = compile(&format!("{other}{headless}{drawn}"));
        let without = compile(&format!("{other}{drawn}"));
        assert!(!without.upstream_diagnostics().is_empty(), "{other}");
        assert!(named(without.compilation()).is_empty(), "{other}");
        assert_eq!(named(result.compilation()), once(1), "{other}");
        assert_eq!(
            result.score().unwrap().instructions,
            without.score().unwrap().instructions,
            "{other}"
        );
    }
    // A word the compiler cannot read in the sentence itself is its notice.
    let held = compile(&format!("{drawn}{}", headless.replace("黒", "茶")));
    assert_eq!(
        named(held.compilation()),
        [("upstream_unknown".to_owned(), 1)]
    );

    // Alone, the sentence leaves nothing to draw, and is still named.
    let alone = compile(headless);
    assert!(
        alone
            .score()
            .is_none_or(|score| score.instructions.is_empty())
    );
    assert!(
        alone
            .compilation()
            .blocking_diagnostics
            .iter()
            .all(|diagnostic| diagnostic.span.is_some())
    );
}

#[test]
fn exact_decimal_macro_geometry_and_coordinates_share_direct_score_and_recovery() {
    use serde_json::json;
    for (shape, dimensions, direct) in [
        ("circle", vec![("radius", "0.1")], "radius 0.1"),
        ("point", vec![("diameter", "0.012")], "diameter 0.012"),
        ("line", vec![("length", "0.2")], "length 0.2"),
        ("square", vec![("side", "0.2")], "side length 0.2"),
        (
            "ellipse",
            vec![("width", "0.3"), ("height", "0.2")],
            "width 0.3 height 0.2",
        ),
        (
            "arc",
            vec![("chord", "0.2"), ("sagitta", "0.05")],
            "chord 0.2 sagitta 0.05",
        ),
        (
            "circle",
            vec![("radius", "0.2"), ("diameter", "0.1")],
            "radius 0.2 diameter 0.1",
        ),
    ] {
        let mut fields = json!({"shape":{"expr":"semantic_ref","category":"shape","id":shape},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"color":{"expr":"semantic_ref","category":"color","id":"red"},"position_x":{"expr":"exact_decimal","value":"0.5"},"position_y":{"expr":"exact_decimal","value":"0.5"}});
        for (key, value) in dimensions {
            fields[key] = json!({"expr":"exact_decimal","value":value});
        }
        let definition = MacroDefinition::from_json(&json!({"schema":"inku.macro-definition.v1","namespace":"Exact","heading":"Mark","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":fields}]}).to_string()).unwrap();
        let actual = execute_locked("｛Mark｝", &[definition], LIMITS, ScoreErrorPolicy::Stop);
        let expected = execute(
            &format!("place one red {shape} {direct} at horizontal 0.5 vertical 0.5."),
            &[],
            LIMITS,
            ScoreErrorPolicy::Stop,
        );
        assert!(
            actual.score().is_some(),
            "{shape}: {:?} {:?}",
            actual.upstream_diagnostics(),
            actual.downstream_diagnostics()
        );
        assert!(
            expected.score().is_some(),
            "{shape}: {:?} {:?}",
            expected.upstream_diagnostics(),
            expected.downstream_diagnostics()
        );
        assert_eq!(
            common::geometry(actual.score()),
            common::geometry(expected.score()),
            "{shape}: {direct}"
        );
        assert_eq!(
            actual.downstream_diagnostics().len(),
            expected.downstream_diagnostics().len()
        );
        assert!(matches!(
            actual.instruction_origins()[0],
            ScoreInstructionOrigin::MacroEmit { .. }
        ));
    }
}

#[test]
fn exact_decimal_declared_caller_geometry_is_consumed_once_and_numeric_place_conflicts() {
    use serde_json::json;
    let mut data = json!({"schema":"inku.macro-definition.v1","namespace":"Exact","heading":"Mark","version":"1.0.0",
        "parameters":{"r":{"type":"exact_decimal","dimension":"radius"},"y":{"type":"exact_decimal","dimension":"position_x"},"x":{"type":"exact_decimal","dimension":"position_y"}},"components":{},
        "body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"color":{"expr":"semantic_ref","category":"color","id":"red"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"radius":{"expr":"parameter","name":"r"},"position_x":{"expr":"parameter","name":"y"},"position_y":{"expr":"parameter","name":"x"}}}]});
    let definition = MacroDefinition::from_json(&data.to_string()).unwrap();
    for (r, x) in [("1/3", "2/6"), ("1/128", "1/3"), ("1/10", "0.50")] {
        let via_macro = execute_locked(
            &format!("｛Mark｝ radius {r} horizontal {x} vertical 0.5"),
            std::slice::from_ref(&definition),
            LIMITS,
            ScoreErrorPolicy::Stop,
        );
        let direct = execute(
            &format!("place one red circle radius {r} at horizontal {x} vertical 0.5."),
            &[],
            LIMITS,
            ScoreErrorPolicy::Stop,
        );
        assert!(direct.score().is_some(), "{r} {x}");
        assert_eq!(
            common::geometry(via_macro.score()),
            common::geometry(direct.score()),
            "{:?} {:?}",
            via_macro.upstream_diagnostics(),
            via_macro.downstream_diagnostics()
        );
    }
    let result = execute_locked(
        "｛Mark｝ radius 0.10 horizontal 0.3 vertical 0.7",
        &[definition],
        LIMITS,
        ScoreErrorPolicy::Stop,
    );
    assert!(
        result.score().is_some(),
        "{:?} {:?}",
        result.upstream_diagnostics(),
        result.downstream_diagnostics()
    );
    let expected = execute(
        "place one red circle radius 0.1 at horizontal 0.3 vertical 0.7.",
        &[],
        LIMITS,
        ScoreErrorPolicy::Stop,
    );
    assert_eq!(
        common::geometry(result.score()),
        common::geometry(expected.score())
    );
    data["body"][0]["fields"]["place"] =
        json!({"expr":"semantic_ref","category":"place","id":"center"});
    let definition = MacroDefinition::from_json(&data.to_string()).unwrap();
    let conflict = execute_locked(
        "｛Mark｝ radius 0.1 horizontal 0.3 vertical 0.7",
        &[definition],
        LIMITS,
        ScoreErrorPolicy::Stop,
    );
    assert!(conflict.score().is_none());
    assert!(
        conflict
            .downstream_diagnostics()
            .iter()
            .any(|diagnostic| matches!(
                diagnostic.reason,
                ScoreFieldGap::NamedAndNumericPositionConflict
            ))
    );
}

#[test]
fn touching_flat_macro_color_binding_has_same_effective_score_and_performance() {
    use serde_json::json;
    let mut body = Vec::new();
    for (index, (shape, color)) in [
        ("line", "red"),
        ("arc", "blue"),
        ("arc", "green"),
        ("line", "yellow"),
    ]
    .iter()
    .enumerate()
    {
        let mut fields = json!({
            "shape": {"expr":"semantic_ref", "category":"shape", "id":shape},
            "movement": {"expr":"semantic_ref", "category":"movement", "id":"place"},
            "place": {"expr":"semantic_ref", "category":"place", "id":"center"},
            "color": {"expr":"semantic_ref", "category":"color", "id":color}
        });
        if index == 0 {
            fields["angle"] = json!({"expr":"semantic_ref", "category":"angle", "id":"vertical"});
        }
        if index == 1 {
            fields["color"] = json!({"expr":"parameter", "name":"tone"});
        }
        body.push(json!({"op":"emit", "binding":format!("mark{index}"), "fields":fields}));
        if index > 0 {
            body.push(json!({"op":"relation", "kind":"touching", "from":format!("mark{}", index - 1), "to":format!("mark{index}")}));
        }
    }
    let mut definition_value = json!({"schema":"inku.macro-definition.v1", "namespace":"Touch", "heading":"Chain", "version":"1.0.0", "parameters":{"tone":{"type":"semantic_ref","category":"color"}}, "components":{}, "body":body});
    let definition = definition_from(&definition_value.to_string());
    let generated = execute_locked(
        "blue ｛Chain｝",
        &[definition],
        LIMITS,
        ScoreErrorPolicy::Stop,
    );
    {
        let execution = &generated;
        assert_eq!(
            execution.outcome(),
            ScoreLoweringOutcome::Complete,
            "{:?} {:?}",
            execution.upstream_diagnostics(),
            execution.downstream_diagnostics()
        );
        assert_eq!(
            execution.score().unwrap().instructions[1].color,
            Color::Blue
        );
    }
    let mut ordinary = replay::saved("touching_chain");
    let mut expanded = generated.score().unwrap().clone();
    // The two canonical meanings select their own focus; compare at the same effective focus.
    for instruction in ordinary
        .instructions
        .iter_mut()
        .chain(&mut expanded.instructions)
    {
        assert!(instruction.at.is_some());
        instruction.at = None;
    }
    assert_eq!(
        common::geometry(Some(&ordinary)),
        common::geometry(Some(&expanded))
    );
    let perform = |score: &inku_score::Score| {
        common::perform(
            PerformanceRequest {
                score,
                composition_seed: Some(23),
                performance_seed: Some(23),
                canvas: Some(inku_render::types::CanvasSize::new(1200.0, 700.0)),
            },
            ScoreErrorPolicy::Stop,
        )
        .unwrap()
    };
    // The frozen reference is a flat v4 Score, performed by the legacy path;
    // the compiler's compact Score is performed by its recipes, so the
    // performed coordinates are not compared. Both perform the same marks.
    assert_eq!(
        perform(&ordinary).original_instruction_indices(),
        perform(&expanded).original_instruction_indices()
    );
    assert!(
        generated
            .instruction_origins()
            .iter()
            .all(|owner| matches!(owner, ScoreInstructionOrigin::MacroEmit { .. }))
    );
    definition_value["body"][1]["fields"]["angle"] =
        json!({"expr":"semantic_ref", "category":"angle", "id":"horizontal"});
    let conflict = execute_locked(
        "blue ｛Chain｝",
        &[definition_from(&definition_value.to_string())],
        LIMITS,
        ScoreErrorPolicy::Stop,
    );
    let score = conflict.score().unwrap();
    let request = || PerformanceRequest {
        score,
        composition_seed: Some(23),
        performance_seed: Some(23),
        canvas: None,
    };
    let stopped = common::perform(request(), ScoreErrorPolicy::Stop).unwrap();
    assert_eq!(
        stopped.execution.as_ref().unwrap().diagnostics[0].reason,
        ScoreExecutionReason::TouchingDirectionConflict
    );
    let omitted = common::perform(request(), ScoreErrorPolicy::OmitAndContinue).unwrap();
    assert_eq!(
        stopped.original_instruction_indices(),
        omitted.original_instruction_indices()
    );
    // The conflicting touch removes only its relation edge; all four Macro
    // emits are still drawn.
    assert_eq!(omitted.original_instruction_indices(), [0, 1, 2, 3]);
    assert_eq!(
        omitted.execution.as_ref().unwrap().diagnostics[0].disposition,
        inku_score::ScoreExecutionDisposition::RelationOmitted
    );
}

#[test]
fn canonical_input_preserves_the_existing_score_in_both_modes() {
    let source = "place one red circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.";
    let stop = execute(source, &[], LIMITS, ScoreErrorPolicy::Stop);
    let continued = execute(source, &[], LIMITS, ScoreErrorPolicy::OmitAndContinue);

    assert_eq!(stop.outcome(), ScoreLoweringOutcome::Complete);
    assert_eq!(continued.outcome(), ScoreLoweringOutcome::Complete);
    assert_eq!(stop.score(), continued.score());
    assert!(stop.upstream_diagnostics().is_empty());
    assert!(continued.upstream_diagnostics().is_empty());
    assert_eq!(
        stop.compilation().compiler_lock.as_ref().unwrap().state,
        CompilerLockState::CanonicalReady
    );
}

#[test]
fn declared_normal_scale_is_fixed_for_touching_and_preserves_omission_owner() {
    use serde_json::json;
    for first_scale in ["normal", "very_large"] {
        let fields = |scale| {
            json!({
                "shape":{"expr":"semantic_ref","category":"shape","id":"line"},
                "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
                "place":{"expr":"semantic_ref","category":"place","id":"center"},
                "angle":{"expr":"semantic_ref","category":"angle","id":"horizontal"},
                "color":{"expr":"semantic_ref","category":"color","id":"red"},
                "relative_scale":scale
            })
        };
        let definition = definition_from(&json!({
            "schema":"inku.macro-definition.v1","namespace":"Touch","heading":"Scale","version":"1.0.0",
            "parameters":{},"components":{},
            "body":[
                {"op":"emit","binding":"first","fields":fields(json!({"expr":"semantic_ref","category":"relative_scale","id":first_scale}))},
                {"op":"emit","binding":"second","fields":fields(json!({"expr":"semantic_ref","category":"relative_scale","id":"normal"}))},
                {"op":"relation","kind":"touching","from":"first","to":"second"}
            ]
        }).to_string());
        let execution = execute_locked("｛Scale｝", &[definition], LIMITS, ScoreErrorPolicy::Stop);
        assert_eq!(
            execution.outcome(),
            ScoreLoweringOutcome::Complete,
            "{:?} {:?}",
            execution.upstream_diagnostics(),
            execution.downstream_diagnostics()
        );
        let score = execution.score().unwrap();
        assert!(
            score.instructions[1]
                .relation
                .as_ref()
                .unwrap()
                .touching_constraints
                .as_ref()
                .unwrap()
                .dimensions_fixed
        );
        let request = || PerformanceRequest {
            score,
            composition_seed: Some(23),
            performance_seed: Some(23),
            canvas: None,
        };
        if first_scale == "normal" {
            assert!(common::perform(request(), ScoreErrorPolicy::Stop).is_ok());
        } else {
            let stopped = common::perform(request(), ScoreErrorPolicy::Stop).unwrap();
            assert_eq!(
                stopped.execution.as_ref().unwrap().diagnostics[0].reason,
                ScoreExecutionReason::TouchingGeometryConflict
            );
            let continued = common::perform(request(), ScoreErrorPolicy::OmitAndContinue).unwrap();
            // Only the touch is removed; both emits are still drawn.
            assert_eq!(continued.original_instruction_indices(), [0, 1]);
        }
    }
}

#[test]
fn declared_core_binding_failure_keep_their_policy_owners() {
    use serde_json::json;
    let data = json!({
        "schema":"inku.macro-definition.v1","namespace":"Core","heading":"One","version":"1.0.0",
        "parameters":{"width":{"type":"semantic_ref","category":"thinness"}},"components":{},
        "body":[{"op":"emit","binding":null,"fields":{
            "shape":{"expr":"semantic_ref","category":"shape","id":"circle"},
            "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
            "place":{"expr":"semantic_ref","category":"place","id":"center"},
            "thinness":{"expr":"parameter","name":"width"}
        }}]
    });
    let definition = definition_from(&data.to_string());
    for source in [
        "place one red circle. ｛One｝",
        "place one red circle. thin very thin ｛One｝",
    ] {
        let stop = execute_locked(
            source,
            std::slice::from_ref(&definition),
            LIMITS,
            ScoreErrorPolicy::Stop,
        );
        let continued = execute_locked(
            source,
            std::slice::from_ref(&definition),
            LIMITS,
            ScoreErrorPolicy::OmitAndContinue,
        );
        // Legacy Stop input keeps the independent circle like OmitAndContinue.
        assert_eq!(stop.outcome(), continued.outcome());
        assert_eq!(stop.score(), continued.score());
        assert_eq!(
            continued.outcome(),
            ScoreLoweringOutcome::CompleteWithOmissions,
            "{:?}",
            continued.upstream_diagnostics()
        );
        assert_eq!(continued.score().unwrap().instructions.len(), 1);
        assert!(!continued.upstream_diagnostics().is_empty());
        assert!(continued.downstream_diagnostics().is_empty());
    }
}

#[test]
fn ground_is_drawable_content_for_both_facade_modes_and_continue_omissions() {
    for policy in [ScoreErrorPolicy::Stop, ScoreErrorPolicy::OmitAndContinue] {
        let ground_only = execute("paper.", &[], LIMITS, policy);
        assert_eq!(
            ground_only.outcome(),
            ScoreLoweringOutcome::Complete,
            "{policy:?}"
        );
        assert!(matches!(
            &ground_only.score().unwrap().canvas,
            Canvas::Spec(spec)
                if matches!(spec.ground.as_ref(), Some(ground) if ground.material == GroundMaterial::Paper)
        ));

        let ground_and_instruction = execute(
            "paper. place one red circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            &[],
            LIMITS,
            policy,
        );
        assert_eq!(
            ground_and_instruction.outcome(),
            ScoreLoweringOutcome::Complete,
            "{policy:?}"
        );
        assert_eq!(
            ground_and_instruction.score().unwrap().instructions.len(),
            1
        );
    }

    let continued = execute(
        "paper. place many red circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
        &[],
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert_eq!(
        continued.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions
    );
    assert!(continued.score().unwrap().instructions.is_empty());
    assert!(matches!(
        &continued.score().unwrap().canvas,
        Canvas::Spec(spec)
            if matches!(spec.ground.as_ref(), Some(ground) if ground.material == GroundMaterial::Paper)
    ));
    assert!(!continued.upstream_diagnostics().is_empty());

    let stopped = execute(
        "paper. place many red circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
        &[],
        LIMITS,
        ScoreErrorPolicy::Stop,
    );
    // The ground is drawable content, so legacy Stop input keeps it too.
    assert_eq!(stopped.outcome(), continued.outcome());
    assert_eq!(stopped.score(), continued.score());

    let all_omitted = execute(
        "paper washi. place many red circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
        &[],
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert_eq!(all_omitted.outcome(), ScoreLoweringOutcome::Stopped);
    assert!(all_omitted.score().is_none());
}

#[test]
fn background_keeps_macro_body_when_only_caller_position_is_omitted() {
    use serde_json::json;

    let definition = definition_from(
        &json!({
            "schema": "inku.macro-definition.v1",
            "namespace": "Guard",
            "heading": "Grass",
            "version": "1.0.0",
            "parameters": {},
            "components": {},
            "body": [{
                "op": "emit",
                "binding": null,
                "fields": {
                    "shape": {"expr": "semantic_ref", "category": "shape", "id": "line"},
                    "movement": {"expr": "semantic_ref", "category": "movement", "id": "place"},
                    "place": {"expr": "semantic_ref", "category": "place", "id": "center"},
                    "color": {"expr": "semantic_ref", "category": "color", "id": "green"}
                }
            }]
        })
        .to_string(),
    );
    let definitions = [definition];
    let locks = definitions.iter().map(lock_for).collect::<Vec<_>>();
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 8,
            primitive_marks: 8,
            object_templates: 8,
            maximum_per_template_primitive_marks: 8,
            maximum_resolved_count: 8,
            template_nodes: 8,
            anchor_instances: 8,
            transform_instances: 8,
            placement_instances: 8,
            fill_instances: 8,
        },
    };
    let resource = |source: &str| {
        inku_ddl::compile_ddl_to_score_with_resources(
            document(source, &locks),
            &definitions,
            Some(23),
            LIMITS,
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
            ScoreErrorPolicy::OmitAndContinue,
            inku_score::HardResourcePolicy {
                identity: "empty-residual-test.v1".to_owned(),
                budget,
            },
            inku_score::OperationalResourceBudget(budget),
        )
    };

    let omitted = "place ｛Grass｝ at bottom. fill background with white.";
    let ordinary = execute_locked(
        omitted,
        &definitions,
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    let compact = resource(omitted);
    for (outcome, score, diagnostics) in [
        (
            ordinary.outcome(),
            ordinary.score(),
            ordinary.downstream_diagnostics(),
        ),
        (
            compact.outcome(),
            compact.score(),
            compact.downstream_diagnostics(),
        ),
    ] {
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.reason == ScoreFieldGap::UnboundMacroCallerMeaning),
            "{diagnostics:?}"
        );
        assert_eq!(score.unwrap().instructions.len(), 1);
        assert_eq!(outcome, ScoreLoweringOutcome::CompleteWithOmissions);
    }

    let with_ground = "paper. place ｛Grass｝ at bottom. fill background with white.";
    let ordinary = execute_locked(
        with_ground,
        &definitions,
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    let compact = resource(with_ground);
    for (outcome, score) in [
        (ordinary.outcome(), ordinary.score()),
        (compact.outcome(), compact.score()),
    ] {
        assert_eq!(outcome, ScoreLoweringOutcome::CompleteWithOmissions);
        assert!(matches!(&score.unwrap().canvas, Canvas::Spec(spec) if spec.ground.is_some()));
    }

    let with_instruction =
        "place one red circle at center. place ｛Grass｝ at bottom. fill background with white.";
    let ordinary = execute_locked(
        with_instruction,
        &definitions,
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    let compact = resource(with_instruction);
    for (outcome, score) in [
        (ordinary.outcome(), ordinary.score()),
        (compact.outcome(), compact.score()),
    ] {
        assert_eq!(outcome, ScoreLoweringOutcome::CompleteWithOmissions);
        assert_eq!(score.unwrap().instructions.len(), 2);
    }
}

#[test]
fn all_omitted_stops_under_legacy_stop() {
    let result = execute(
        "place many red circle at horizontal 0.5, vertical 0.5.",
        &[],
        LIMITS,
        ScoreErrorPolicy::Stop,
    );

    assert_eq!(result.outcome(), ScoreLoweringOutcome::Stopped);
    assert!(result.score().is_none());
    assert!(result.instruction_origins().is_empty());
    assert!(!result.upstream_diagnostics().is_empty());
    assert!(
        result
            .upstream_diagnostics()
            .iter()
            .any(|diagnostic| matches!(
                diagnostic.disposition,
                CompilerExecutionDisposition::Omitted { .. }
            ))
    );
}

#[test]
fn resource_overage_draws_the_safe_prefix_and_reports_the_unexecuted_suffix() {
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 4096,
            primitive_marks: 400,
            object_templates: 64,
            maximum_per_template_primitive_marks: 240,
            maximum_resolved_count: 2000,
            template_nodes: 128,
            anchor_instances: 4096,
            transform_instances: 4096,
            placement_instances: 64,
            fill_instances: 64,
        },
    };
    for (count, later, expected_outcome, expected_origins) in [
        (
            300,
            "",
            ScoreLoweringOutcome::CompleteWithOmissions,
            &[0][..],
        ),
        (240, "", ScoreLoweringOutcome::Complete, &[0][..]),
        (
            300,
            " place one blue circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.",
            ScoreLoweringOutcome::CompleteWithOmissions,
            &[0, 1][..],
        ),
    ] {
        let source = format!(
            "scatter {count} red square in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3.{later}"
        );
        let result = inku_ddl::compile_ddl_to_score_with_resources(
            document(&source, &[]),
            &[],
            Some(23),
            LIMITS,
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
            ScoreErrorPolicy::Stop,
            inku_score::HardResourcePolicy {
                identity: "all-resource-omitted-test.v1".to_owned(),
                budget,
            },
            inku_score::OperationalResourceBudget(budget),
        );
        assert_eq!(
            result.outcome(),
            expected_outcome,
            "count={count}, later={later}"
        );
        assert_eq!(result.compilation().document.source(), source);
        let semantic = result.compilation().semantic_document.as_ref().unwrap();
        assert_eq!(
            semantic.ast.instructions[0]
                .entity
                .quantity
                .as_ref()
                .unwrap()
                .value,
            count
        );
        assert_eq!(result.resource_omissions().len(), usize::from(count > 240));
        if count > 240 {
            let omission = &result.resource_omissions()[0];
            assert_eq!(
                omission.owner,
                inku_ddl::PlanResourceOwner::SourceInstruction {
                    source_instruction_index: 0,
                }
            );
            assert!(matches!(
                omission.cause.reason,
                inku_ddl::PlanResourceFailure::BudgetExceeded(_)
            ));
            assert_eq!(
                omission.partial_execution,
                Some(inku_ddl::PlanResourcePartialExecution {
                    requested_count: 300,
                    executed_count: 240,
                })
            );
        }
        let score = result.score().expect("the safe drawable prefix survives");
        assert_eq!(
            score.instructions[0].arrangement.as_ref().unwrap().count,
            u32::try_from(count.min(240)).unwrap()
        );
        assert_eq!(
            result.instruction_origins(),
            expected_origins
                .iter()
                .map(
                    |&instruction_index| ScoreInstructionOrigin::SourceInstruction {
                        instruction_index,
                    }
                )
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn undelivered_occurrences_preserve_accepted_drawables_in_the_same_clause() {
    let source = concat!(
        "place red circle at horizontal 0.5, vertical 0.5 many mystery. ",
        "place one red square in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3."
    );
    let continued = execute(source, &[], LIMITS, ScoreErrorPolicy::OmitAndContinue);
    let stopped_policy = execute(source, &[], LIMITS, ScoreErrorPolicy::Stop);
    for result in [&continued, &stopped_policy] {
        assert_eq!(result.compilation().document.source(), source);
        assert_eq!(
            result.outcome(),
            ScoreLoweringOutcome::CompleteWithOmissions,
            "{:?} {:?}",
            result.upstream_diagnostics(),
            result.downstream_diagnostics()
        );
        let score = result.score().unwrap();
        assert_eq!(
            score.instructions.len(),
            2,
            "{:?}",
            result.downstream_diagnostics()
        );
        assert_eq!(score.instructions[0].primitive, Primitive::Circle);
        assert_eq!(score.instructions[1].primitive, Primitive::Square);
        assert_eq!(
            result.instruction_origins(),
            [0, 1].map(|instruction_index| {
                ScoreInstructionOrigin::SourceInstruction { instruction_index }
            })
        );
        let semantic = result.compilation().semantic_document.as_ref().unwrap();
        assert_eq!(semantic.ast.instructions[0].entity.quantity, None);
        // The undelivered words are reported once as the clause hole they sit
        // in; the accepted circle in that clause is still drawn.
        let [diagnostic] = result.upstream_diagnostics() else {
            panic!("{:?}", result.upstream_diagnostics());
        };
        assert_eq!(diagnostic.reason, "unresolved_clause");
        let span = diagnostic.span.unwrap();
        assert_eq!(
            &source[span.start_byte..span.end_byte],
            "place red circle at horizontal 0.5, vertical 0.5 many mystery"
        );
        assert_eq!(
            diagnostic.disposition,
            CompilerExecutionDisposition::Omitted {
                unit: CompilerExecutionOmissionUnit::SourceOccurrence { span }
            }
        );
    }
    assert_eq!(continued.score(), stopped_policy.score());
    assert_eq!(
        continued.upstream_diagnostics(),
        stopped_policy.upstream_diagnostics()
    );
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 8,
            primitive_marks: 8,
            object_templates: 8,
            maximum_per_template_primitive_marks: 8,
            maximum_resolved_count: 8,
            template_nodes: 8,
            anchor_instances: 8,
            transform_instances: 8,
            placement_instances: 8,
            fill_instances: 8,
        },
    };
    let resource_result = inku_ddl::compile_ddl_to_score_with_resources(
        document(source, &[]),
        &[],
        Some(23),
        LIMITS,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::Stop,
        inku_score::HardResourcePolicy {
            identity: "occurrence-recovery-test.v1".to_owned(),
            budget,
        },
        inku_score::OperationalResourceBudget(budget),
    );
    assert_eq!(resource_result.outcome(), continued.outcome());
    assert_eq!(resource_result.score().unwrap().instructions.len(), 2);
    assert_eq!(
        resource_result.instruction_origins(),
        continued.instruction_origins()
    );
    assert_eq!(
        resource_result.upstream_diagnostics(),
        continued.upstream_diagnostics()
    );
    assert_eq!(
        resource_result.effective_stage15_digest(),
        continued.effective_stage15_digest()
    );
}

#[test]
fn ja_unresolved_predicate_fragment_preserves_typed_drawing_in_both_resource_modes() {
    let source = "黒い細いペンの一辺0.12の四角を左から右へ横に二十四個並べる。";
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 64,
            primitive_marks: 64,
            object_templates: 8,
            maximum_per_template_primitive_marks: 64,
            maximum_resolved_count: 64,
            template_nodes: 8,
            anchor_instances: 64,
            transform_instances: 64,
            placement_instances: 8,
            fill_instances: 8,
        },
    };

    let mut scores = Vec::new();
    for policy in [ScoreErrorPolicy::Stop, ScoreErrorPolicy::OmitAndContinue] {
        let result = inku_ddl::compile_ddl_to_score_with_resources(
            NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, Vec::new())
                .unwrap(),
            &[],
            Some(23),
            LIMITS,
            ScoreLoweringContext::resolve("square", Color::White).unwrap(),
            policy,
            inku_score::HardResourcePolicy {
                identity: "ja-predicate-recovery-test.v1".to_owned(),
                budget,
            },
            inku_score::OperationalResourceBudget(budget),
        );
        assert_eq!(
            result.outcome(),
            ScoreLoweringOutcome::CompleteWithOmissions
        );
        assert_eq!(result.upstream_diagnostics().len(), 1);
        let diagnostic = &result.upstream_diagnostics()[0];
        assert_eq!(diagnostic.reason, "unresolved_clause");
        let span = diagnostic.span.unwrap();
        assert_eq!(
            &source[span.start_byte..span.end_byte],
            "黒い細いペンの一辺0.12の四角を左から右へ横に二十四個並べる"
        );
        let score = result.score().expect("the typed drawing survives");
        assert_eq!(score.instructions.len(), 1);
        let arrangement = score.instructions[0].arrangement.as_ref().unwrap();
        assert_eq!(arrangement.count, 24);
        assert_eq!(arrangement.layout, inku_score::Layout::Horizontal);
        scores.push(score.clone());
    }
    assert_eq!(scores[0], scores[1]);
}

#[test]
fn ja_unresolved_entity_fragment_preserves_typed_drawing() {
    let source = "中心付近に黒いチョークの楕円を一つ置く。";
    let result = execute_language(
        source,
        ResolvedInstructionLanguage::Ja,
        &[],
        ScoreErrorPolicy::OmitAndContinue,
    );

    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{result:#?}"
    );
    assert_eq!(result.upstream_diagnostics().len(), 1);
    let diagnostic = &result.upstream_diagnostics()[0];
    assert_eq!(diagnostic.reason, "unresolved_clause");
    let span = diagnostic.span.unwrap();
    // The unresolved part is reported as the whole clause hole it belongs to.
    assert_eq!(
        &source[span.start_byte..span.end_byte],
        "中心付近に黒いチョークの楕円を一つ置く"
    );
    assert_eq!(result.score().unwrap().instructions.len(), 1);
}

#[test]
fn ja_unresolved_layout_modifier_keeps_the_typed_line_up() {
    let source = "背景を黒で埋める。白い細いペンの長さ1の線を三十本並べる。等間隔に配置する。";
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 64,
            primitive_marks: 64,
            object_templates: 8,
            maximum_per_template_primitive_marks: 64,
            maximum_resolved_count: 64,
            template_nodes: 8,
            anchor_instances: 64,
            transform_instances: 64,
            placement_instances: 8,
            fill_instances: 8,
        },
    };
    let result = inku_ddl::compile_ddl_to_score_with_resources(
        NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, Vec::new()).unwrap(),
        &[],
        Some(23),
        LIMITS,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
        inku_score::HardResourcePolicy {
            identity: "ja-unresolved-layout-recovery-test.v1".to_owned(),
            budget,
        },
        inku_score::OperationalResourceBudget(budget),
    );

    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{result:#?}"
    );
    let score = result.score().expect("the typed line-up survives");
    assert_eq!(score.instructions.len(), 1, "{result:#?}");
    assert_eq!(
        score.instructions[0].arrangement.as_ref().unwrap().count,
        30
    );
}

#[test]
fn ja_unknown_fragment_keep_line_and_count() {
    let source = "黒いペンの実線の細い線を10本、とばらして置く。";
    let budget = inku_score::ResourceBudget {
        maximum: inku_score::ResourceDemand {
            logical_objects: 64,
            primitive_marks: 64,
            object_templates: 8,
            maximum_per_template_primitive_marks: 64,
            maximum_resolved_count: 64,
            template_nodes: 8,
            anchor_instances: 64,
            transform_instances: 64,
            placement_instances: 8,
            fill_instances: 8,
        },
    };
    let result = inku_ddl::compile_ddl_to_score_with_resources(
        NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::Ja, Vec::new()).unwrap(),
        &[],
        Some(23),
        LIMITS,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
        inku_score::HardResourcePolicy {
            identity: "ja-local-field-recovery-test.v1".to_owned(),
            budget,
        },
        inku_score::OperationalResourceBudget(budget),
    );

    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{result:#?}"
    );
    let unknown = result
        .upstream_diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.reason == "unresolved_clause")
        .expect("the unsupported fragment keeps one clause diagnostic");
    assert!(unknown.span.is_some());
    assert!(
        result
            .upstream_diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.reason != "missing_right_coordination_head")
    );
    let score = result
        .score()
        .expect("the line body survives local omissions");
    assert_eq!(score.instructions.len(), 1);
    assert_eq!(score.instructions[0].primitive, Primitive::Line);
    assert_eq!(
        score.instructions[0].arrangement.as_ref().unwrap().count,
        10
    );
}

#[test]
fn unknown_clause_and_conflicting_ground_candidates_are_locally_omitted() {
    for source in [
        "mystery. place one red square at center.",
        "paper washi. place one red square at center.",
    ] {
        let result = execute(source, &[], LIMITS, ScoreErrorPolicy::OmitAndContinue);
        assert_eq!(
            result.outcome(),
            ScoreLoweringOutcome::CompleteWithOmissions,
            "{source}: {:?}",
            result
        );
        assert_eq!(result.score().unwrap().instructions.len(), 1, "{source}");
    }
    let grounds = execute(
        "paper washi. place one red square at center.",
        &[],
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert!(
        grounds
            .upstream_diagnostics()
            .iter()
            .any(|diagnostic| matches!(
                diagnostic.disposition,
                CompilerExecutionDisposition::Omitted {
                    unit: CompilerExecutionOmissionUnit::GroundCandidates
                }
            ))
    );
}

#[test]
fn incomplete_macro_parameters_omit_the_owning_clause_and_failed_continuation_is_local() {
    let parameterized = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Param","heading":"Mark","version":"1.0.0","parameters":{"tone":{"type":"semantic_ref","category":"color"}},"components":{},"body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"parameter","name":"tone"}}}]}"#,
    );
    let parameter_result = execute_locked(
        "｛Mark｝; place one square in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3",
        std::slice::from_ref(&parameterized),
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert_eq!(parameter_result.outcome(), ScoreLoweringOutcome::Stopped);
    assert!(parameter_result.score().is_none());
    assert!(
        parameter_result
            .upstream_diagnostics()
            .iter()
            .any(|diagnostic| {
                diagnostic.reason == "macro_binding_missing_compatible_fact"
                    && matches!(
                        diagnostic.disposition,
                        CompilerExecutionDisposition::Omitted { .. }
                    )
            })
    );

    let continuation_result = execute(
        "place one red circle in the range horizontal 1/3 to 2/3, vertical 1/3 to 2/3. place the circle.",
        &[],
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert_eq!(
        continuation_result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{:?}",
        continuation_result
    );
    assert_eq!(continuation_result.score().unwrap().instructions.len(), 1);
}

#[test]
fn group_relation_without_a_previous_target_keeps_its_exact_group_owner() {
    let source = concat!(
        "place one gray circle and black square at bottom mirrored with the previous shape. ",
        "place one yellow ellipse at center."
    );
    let result = execute(source, &[], LIMITS, ScoreErrorPolicy::Stop);
    let semantic = result.compilation().semantic_document.as_ref().unwrap();
    assert_eq!(result.compilation().document.source(), source);
    assert_eq!(semantic.instruction_association.relation_issues.len(), 1);
    let issue = &semantic.instruction_association.relation_issues[0];
    assert_eq!(issue.kind.as_str(), "missing_previous_one");
    assert_eq!(
        issue.current_owner,
        Some(inku_ddl::SemanticRelationIssueOwner::CoordinatedGroup { group_index: 0 })
    );
    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions
    );
    let score = result.score().unwrap();
    assert_eq!(score.instructions.len(), 3);
    assert_eq!(score.placement_groups.len(), 1);
    assert!(score.mirror_relations.is_empty());
    assert_eq!(
        result.instruction_origins(),
        [0, 1, 2].map(
            |instruction_index| ScoreInstructionOrigin::SourceInstruction { instruction_index }
        )
    );
    assert!(
        result
            .upstream_diagnostics()
            .iter()
            .any(|diagnostic| matches!(
                &diagnostic.disposition,
                CompilerExecutionDisposition::RelationOmitted {
                    unit: CompilerExecutionOmissionUnit::CoordinatedGroup {
                        group_index: 0,
                        member_instruction_indices,
                    }
                } if member_instruction_indices == &[0, 1]
            ))
    );
}

#[test]
fn group_relation_does_not_retarget_an_earlier_surviving_group() {
    let result = execute(
        concat!(
            "place one blue circle and green square at top. ",
            "place many red circle and white square at center. ",
            "place one gray circle and black square at bottom mirrored with the previous shape. ",
            "place one yellow ellipse at center."
        ),
        &[],
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert!(
        result
            .compilation()
            .semantic_document
            .as_ref()
            .unwrap()
            .ast
            .group_predicates
            .iter()
            .any(|edge| edge.group_index == 2 && edge.relation.is_some())
    );
    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions
    );
    let score = result.score().unwrap();
    assert_eq!(score.instructions.len(), 5);
    assert_eq!(score.placement_groups.len(), 2);
    assert!(score.mirror_relations.is_empty());
    assert_eq!(
        result.instruction_origins(),
        [0, 1, 4, 5, 6].map(
            |instruction_index| ScoreInstructionOrigin::SourceInstruction { instruction_index }
        )
    );
    assert!(
        result
            .downstream_diagnostics()
            .iter()
            .any(|diagnostic| matches!(
                (&diagnostic.owner, &diagnostic.disposition),
                (
                    // The group's follower is its last member, as on the
                    // materialized path; the omitted group is its target.
                    inku_ddl::ScoreDiagnosticOwner::SourceInstruction {
                        instruction_index: 5,
                        ..
                    },
                    ScoreDiagnosticDisposition::RelationOmitted
                )
            ))
    );
}

#[test]
fn one_failed_macro_keeps_the_successful_expansion_with_original_seed_provenance() {
    let good = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Good","heading":"Mark","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"red"}}}]}"#,
    );
    let bad = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Bad","heading":"Pair","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"square"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"}}},{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"square"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"}}}]}"#,
    );
    let definitions = [good, bad];
    let limits = MacroExpansionLimits {
        max_nodes_per_invocation: 1,
        ..LIMITS
    };
    let result = execute_locked(
        "｛Mark｝ ｛Pair｝",
        &definitions,
        limits,
        ScoreErrorPolicy::OmitAndContinue,
    );

    assert_eq!(
        result.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{:?}",
        result
    );
    assert_eq!(result.score().unwrap().instructions.len(), 1);
    let ScoreInstructionOrigin::MacroEmit { provenance, .. } = &result.instruction_origins()[0]
    else {
        panic!("successful macro retains generated origin")
    };
    let original = &result
        .compilation()
        .macro_expansion
        .as_ref()
        .unwrap()
        .expanded[0]
        .provenance;
    assert_eq!(*provenance.invocation, *original);
    assert_eq!(provenance.invocation.invocation_ordinal, 0);
}

#[test]
fn global_macro_budget_stops_both_modes() {
    let definition = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Good","heading":"Mark","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"}}}]}"#,
    );
    let limits = MacroExpansionLimits {
        max_invocations: 1,
        ..LIMITS
    };
    for policy in [ScoreErrorPolicy::Stop, ScoreErrorPolicy::OmitAndContinue] {
        let result = execute_locked(
            "｛Mark｝ ｛Mark｝",
            std::slice::from_ref(&definition),
            limits,
            policy,
        );
        assert_eq!(result.outcome(), ScoreLoweringOutcome::Stopped);
        assert!(result.score().is_none());
        assert!(
            result
                .upstream_diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.reason == "expansion_invocation_budget"),
            "{:?}",
            result
        );
    }
}

#[test]
fn not_touching_full_literal_and_macro_use_the_same_score_consumer() {
    let definition = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Path","heading":"Separate","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":"first","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"red"}}},{"op":"emit","binding":"second","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"square"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"blue"}}},{"op":"relation","kind":"not_touching","from":"first","to":"second"}]}"#,
    );
    let macro_result = execute_locked(
        "｛Separate｝",
        std::slice::from_ref(&definition),
        LIMITS,
        ScoreErrorPolicy::Stop,
    );

    assert_eq!(macro_result.outcome(), ScoreLoweringOutcome::Complete);
    let mut ordinary_effective = replay::saved("not_touching_pair");
    let mut macro_effective = macro_result.score().unwrap().clone();
    for instruction in ordinary_effective
        .instructions
        .iter_mut()
        .chain(&mut macro_effective.instructions)
    {
        instruction.at = None;
    }
    assert_eq!(
        common::geometry(Some(&macro_effective)),
        common::geometry(Some(&ordinary_effective))
    );
    assert_eq!(
        macro_result.score().unwrap().instructions[1]
            .relation
            .as_ref()
            .unwrap()
            .kind,
        RelationType::NotTouching
    );
}

#[test]
fn macro_not_touching_preserves_emit_adjacency_and_omission_dependencies() {
    let unbound_between = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Path","heading":"UnboundBetween","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":"first","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"red"}}},{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"green"}}},{"op":"emit","binding":"second","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"square"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"blue"}}},{"op":"relation","kind":"not_touching","from":"first","to":"second"}]}"#,
    );
    let continued = execute_locked(
        "｛UnboundBetween｝",
        std::slice::from_ref(&unbound_between),
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert_eq!(
        continued.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{continued:?}"
    );
    assert_eq!(continued.score().unwrap().instructions.len(), 3);
    assert!(
        continued
            .score()
            .unwrap()
            .instructions
            .iter()
            .all(|instruction| instruction.relation.is_none())
    );
    assert!(continued.downstream_diagnostics().iter().any(|diagnostic| {
        matches!(
            (&diagnostic.reason, &diagnostic.disposition),
            (
                ScoreFieldGap::UnsupportedMacroRelation,
                ScoreDiagnosticDisposition::RelationOmitted
            )
        )
    }));

    let omitted_predecessor = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Path","heading":"OmittedPredecessor","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":null,"fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"circle"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"green"}}},{"op":"emit","binding":"first","fields":{"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"red"}}},{"op":"emit","binding":"second","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"square"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"blue"}}},{"op":"relation","kind":"not_touching","from":"first","to":"second"}]}"#,
    );
    let missing = execute_locked(
        "｛OmittedPredecessor｝",
        std::slice::from_ref(&omitted_predecessor),
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert_eq!(
        missing.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{missing:?}"
    );
    assert_eq!(missing.score().unwrap().instructions.len(), 2);
    assert!(missing.score().unwrap().instructions[0].relation.is_none());
    assert!(missing.downstream_diagnostics().iter().any(|diagnostic| {
        matches!(
            (&diagnostic.reason, &diagnostic.disposition),
            (
                ScoreFieldGap::UnavailableMacroRelationReference,
                ScoreDiagnosticDisposition::RelationOmitted
            )
        )
    }));
}

#[test]
fn nonadjacent_macro_connected_keeps_emits_and_reports_relation_omission_in_both_policies() {
    let definition = definition_from(
        r#"{"schema":"inku.macro-definition.v1","namespace":"Path","heading":"NonAdjacent","version":"1.0.0","parameters":{},"components":{},"body":[{"op":"emit","binding":"first","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"line"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"red"}}},{"op":"emit","binding":"middle","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"point"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"blue"}}},{"op":"emit","binding":"last","fields":{"shape":{"expr":"semantic_ref","category":"shape","id":"arc"},"movement":{"expr":"semantic_ref","category":"movement","id":"place"},"place":{"expr":"semantic_ref","category":"place","id":"center"},"color":{"expr":"semantic_ref","category":"color","id":"green"}}},{"op":"relation","kind":"connected","from":"first","to":"last"}]}"#,
    );
    for policy in [ScoreErrorPolicy::Stop, ScoreErrorPolicy::OmitAndContinue] {
        let result = execute_locked(
            "｛NonAdjacent｝",
            std::slice::from_ref(&definition),
            LIMITS,
            policy,
        );
        assert_eq!(
            result.outcome(),
            ScoreLoweringOutcome::CompleteWithOmissions,
            "{policy:?}: {result:?}"
        );
        let score = result.score().unwrap();
        assert_eq!(score.instructions.len(), 3);
        assert!(
            score
                .instructions
                .iter()
                .all(|instruction| instruction.relation.is_none())
        );
        assert!(result.downstream_diagnostics().iter().any(|diagnostic| {
            matches!(
                (
                    &diagnostic.owner,
                    &diagnostic.reason,
                    &diagnostic.disposition
                ),
                (
                    inku_ddl::ScoreDiagnosticOwner::GeneratedNode {
                        generated_ordinal: 2,
                        ..
                    },
                    ScoreFieldGap::UnsupportedMacroRelation,
                    ScoreDiagnosticDisposition::RelationOmitted,
                )
            )
        }));
    }
}

#[test]
fn strict_stage15_api_still_rejects_a_noncanonical_compilation() {
    let document = document("mystery. place one red square at center.", &[]);
    let compilation = compile_typed_ddl(document, &[], Some(23), LIMITS);
    assert!(stage15_transformation_input(&compilation).is_err());
}

#[test]
fn unsupported_surface_clause_preserves_the_independent_completed_drawing() {
    let source = "背景を黒で埋める。太いガッシュの黒い四角を中心に置く。面: 粗く塗りつぶす。";
    let continued = execute_language(
        source,
        ResolvedInstructionLanguage::Ja,
        &[],
        ScoreErrorPolicy::OmitAndContinue,
    );
    let stopped_policy = execute_language(
        source,
        ResolvedInstructionLanguage::Ja,
        &[],
        ScoreErrorPolicy::Stop,
    );
    for result in [&continued, &stopped_policy] {
        assert_eq!(
            result.compilation().compiler_lock.as_ref().unwrap().state,
            CompilerLockState::BlockedDiagnostic
        );
        assert_eq!(
            result.outcome(),
            ScoreLoweringOutcome::CompleteWithOmissions
        );
        assert!(
            result
                .upstream_diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.reason == "upstream_unknown"),
            "the unsupported surface clause remains visible as a diagnostic: {:?}",
            result.upstream_diagnostics()
        );
        assert_eq!(
            result
                .score()
                .map(|score| score.instructions.len())
                .unwrap_or_default(),
            1,
            "outcome={:?}; upstream={:?}; downstream={:?}",
            result.outcome(),
            result.upstream_diagnostics(),
            result.downstream_diagnostics()
        );
    }
    assert_eq!(continued.score(), stopped_policy.score());
    assert_eq!(
        continued.upstream_diagnostics(),
        stopped_policy.upstream_diagnostics()
    );
}

fn execute(
    source: &str,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
    policy: ScoreErrorPolicy,
) -> inku_ddl::CompilerResourceExecutionResult {
    common::compile_ddl_to_score(
        document(source, &[]),
        definitions,
        Some(23),
        limits,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        policy,
    )
}

fn execute_language(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    policy: ScoreErrorPolicy,
) -> inku_ddl::CompilerResourceExecutionResult {
    common::compile_ddl_to_score(
        NormalizedDdlDocument::new(source, language, Vec::new()).unwrap(),
        definitions,
        Some(23),
        LIMITS,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        policy,
    )
}

fn execute_locked(
    source: &str,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
    policy: ScoreErrorPolicy,
) -> inku_ddl::CompilerResourceExecutionResult {
    let locks = definitions.iter().map(lock_for).collect::<Vec<_>>();
    common::compile_ddl_to_score(
        document(source, &locks),
        definitions,
        Some(23),
        limits,
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        policy,
    )
}

fn document(source: &str, locks: &[MacroLock]) -> NormalizedDdlDocument {
    NormalizedDdlDocument::new(source, ResolvedInstructionLanguage::En, locks.to_vec()).unwrap()
}

fn definition_from(value: &str) -> MacroDefinition {
    MacroDefinition::from_json(value).unwrap()
}

fn lock_for(definition: &MacroDefinition) -> MacroLock {
    let identity = definition.identity().unwrap();
    MacroLock::new(
        identity.qualified_name(),
        identity.version(),
        format!("sha256:{}", identity.full_digest_hex()),
    )
    .unwrap()
}

#[test]
fn an_unavailable_group_is_omitted_as_a_unit() {
    let grouped = execute(
        "place many red circle and square. place one blue ellipse.",
        &[],
        LIMITS,
        ScoreErrorPolicy::OmitAndContinue,
    );
    assert_eq!(
        grouped.outcome(),
        ScoreLoweringOutcome::CompleteWithOmissions,
        "{:?}",
        grouped
    );
    assert_eq!(grouped.score().unwrap().instructions.len(), 1);
    assert!(grouped.downstream_diagnostics().iter().any(|diagnostic| {
        diagnostic.reason == ScoreFieldGap::UnsupportedCoordinatedGroup
            && matches!(
                &diagnostic.disposition,
                ScoreDiagnosticDisposition::Omitted {
                    unit: inku_ddl::ScoreOmissionUnit::CoordinatedGroup {
                        group_index: 0,
                        member_instruction_indices,
                    },
                    ..
                } if member_instruction_indices == &[0, 1]
            )
    }));
}
