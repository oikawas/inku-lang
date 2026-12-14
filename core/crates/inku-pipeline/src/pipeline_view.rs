//! Shared projection of pipeline states for host presentation and next actions.
use crate::machine::{PipelinePhase, PipelineSnapshot};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Facts kept by the host, not by the core's durable snapshot. An omitted
/// boolean means unknown rather than false, including while a step is encoded.
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HostFacts {
    #[serde(default)]
    pub send_mark: Option<bool>,
    #[serde(default)]
    pub svg_refusal: Option<Value>,
    #[serde(default)]
    pub has_rendered: Option<bool>,
    #[serde(default)]
    pub image_sha256_present: Option<Vec<String>>,
    #[serde(default)]
    pub provider_failure: Option<Value>,
    #[serde(default)]
    pub saved_revision: Option<bool>,
}

impl HostFacts {
    /// `false` means known absent, an object means present, and null or an
    /// omitted field means unknown. Never silently interpret an unknown as no.
    pub fn valid(&self) -> bool {
        [&self.svg_refusal, &self.provider_failure]
            .into_iter()
            .all(|value| {
                value
                    .as_ref()
                    .is_none_or(|v| v == &Value::Bool(false) || v.is_object())
            })
    }
}

/// Project a validated snapshot. Hosts supply their own stored facts when
/// reopening it; a step has only the facts present in its own result.
pub fn project(snapshot: &PipelineSnapshot, facts: &HostFacts) -> (Value, Value) {
    let phase = serde_json::to_value(&snapshot.phase).expect("phase serializes");
    let tag = phase["tag"].as_str().unwrap_or("");
    let stopped = matches!(tag, "failed" | "needs_user_edit");
    let svg_known = facts.svg_refusal.is_some();
    let svg_refused = facts.svg_refusal.as_ref().is_some_and(Value::is_object);
    let reason = if svg_refused {
        Some("svg_output_too_large")
    } else if stopped && svg_known {
        phase["reason"].as_str()
    } else {
        None
    };
    let stage = reason.and_then(stopped_stage);
    let image_failure = reason.and_then(message_key).is_some();
    let failure = facts.provider_failure.as_ref().filter(|failure| {
        stage.is_some() && failure["stage"].as_str() == stage && failure["failure"].is_string()
    });
    let failed = tag == "failed" || svg_refused;
    let terminal = matches!(
        tag,
        "completed" | "needs_user_edit" | "failed" | "cancelled"
    );
    let action = snapshot.action.as_ref();
    let action_tag = action.map(|action| action.tag.as_str());
    let provider = action_tag.and_then(|tag| {
        crate::prompts::LlmStage::ALL
            .into_iter()
            .find(|stage| stage.action_name() == tag)
    });
    let required_images: Vec<Value> = action
        .into_iter()
        .flat_map(|action| {
            action.payload["prompt"]["images"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .filter_map(|image| image["sha256"].as_str().map(|value| json!(value)))
        .collect();
    let missing_images = if required_images.is_empty() {
        Some(Vec::new())
    } else {
        facts.image_sha256_present.as_ref().map(|present| {
            required_images
                .iter()
                .filter(|image| !present.iter().any(|known| image.as_str() == Some(known)))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let score_present = snapshot
        .delivery
        .as_ref()
        .is_some_and(|delivery| delivery.score.is_some());
    let render_possible = score_present
        && !(snapshot.config.reposition.is_some() && tag == "failed")
        && !svg_refused
        && (matches!(
            tag,
            "score_ready" | "completed" | "needs_user_edit" | "failed"
        ) || (tag == "awaiting_llm" && action_tag == Some("complete_visible_ddl_holes")));
    let render_needed = render_possible && facts.has_rendered == Some(false);
    let mut next_needs = Vec::new();
    if !svg_known {
        next_needs.push("svg_refusal");
    }
    if render_possible && facts.has_rendered.is_none() {
        next_needs.push("has_rendered");
    }
    if provider.is_some() && facts.send_mark.is_none() {
        next_needs.push("send_mark");
    }
    if !required_images.is_empty() && facts.image_sha256_present.is_none() {
        next_needs.push("image_sha256_present");
    }
    let kind = if provider.is_some() && facts.send_mark == Some(true) {
        "cancel_interrupted_send"
    } else if svg_refused {
        "stopped"
    } else if !next_needs.is_empty() {
        "host_facts_required"
    } else if render_needed {
        "render"
    } else if failed {
        "stopped"
    } else if action_tag == Some("commit_visible_normalized_ddl") {
        "commit"
    } else if action_tag == Some("draw_image_review") {
        "draw_image_review"
    } else if provider.is_some() {
        "send"
    } else if tag == "awaiting_patch_approval" || tag == "needs_user_edit" {
        "wait_for_author"
    } else if tag == "completed" || tag == "cancelled" {
        "finished"
    } else {
        "wait_for_author"
    };
    let sketch = if let Some(reading) = &snapshot.description_ddl {
        let record = serde_json::to_value(reading).expect("reading serializes");
        let state = record["reading_state"].as_str().unwrap_or("");
        match (state, record["reading_text"].as_str()) {
            ("read" | "supplied", Some(text)) if !text.is_empty() => {
                json!({"state":"supplemented","text":text})
            }
            ("fallback", _) => json!({"state":"fallback","text":null}),
            _ => json!({"state":"off","text":null}),
        }
    } else if let Some(sketch) = &snapshot.sketch {
        let record = serde_json::to_value(sketch).expect("sketch serializes");
        match (record["state"].as_str(), record["text"].as_str()) {
            (Some("pending"), _) => json!({"state":"pending","text":null}),
            (Some("supplemented" | "supplied"), Some(text)) if !text.is_empty() => {
                json!({"state":"supplemented","text":text})
            }
            (Some("not_needed"), _) => json!({"state":"not_needed","text":null}),
            _ => json!({"state":"fallback","text":null}),
        }
    } else {
        json!({"state":"off","text":null})
    };
    let proposal = matches!(snapshot.phase, PipelinePhase::AwaitingPatchApproval { .. })
        .then_some(phase.clone());
    let mut view_needs = Vec::new();
    if !svg_known {
        view_needs.push("svg_refusal");
    }
    if tag == "completed" && !svg_refused && facts.saved_revision.is_none() {
        view_needs.push("saved_revision");
    }
    if stopped
        && !svg_refused
        && phase["reason"].as_str().and_then(stopped_stage).is_some()
        && facts.provider_failure.is_none()
    {
        view_needs.push("provider_failure");
    }
    let view = json!({"needs":view_needs,
        "phase":if svg_refused {Some("failed")} else if svg_known || tag == "failed" {Some(tag)} else {None},
        "snapshot_phase":tag,"snapshot_reason":if stopped {phase["reason"].as_str()} else {None},
        "stage":provider.map(|stage| stage.observation_stage()),
        "running":if svg_known {Some(action.is_some() && !failed)} else if action.is_none() {Some(false)} else {None},
        "can_cancel":if terminal {Some(false)} else if svg_known {Some(!failed)} else {None},
        "log_closed":if matches!(tag, "completed" | "failed" | "cancelled") || svg_refused {Some(true)} else if svg_known {Some(false)} else {None},
        "can_resume": if svg_refused {Some(true)} else if !svg_known {None} else if tag == "score_ready" {Some(true)} else if tag == "completed" {facts.saved_revision.map(|saved| !saved)} else {Some(false)},
        "reason":reason,"reason_stage":stage,"provider_failure":failure,"provider_observation":facts.provider_failure,
        "message_key":reason.map(|reason| message_key(reason).unwrap_or(reason)),
        "display_provider_failure":if image_failure {None} else {failure},
        "show_provider_cause":if image_failure {Some(false)} else if !svg_known || (stage.is_some() && facts.provider_failure.is_none()) {None} else {Some(failure.is_some())},
        "proposal":proposal,"hole_completion_issues":if svg_refused {Some(Vec::new())} else if svg_known {Some(completion_issues(&phase, snapshot.hole_completion_check.as_ref()))} else {None},
        "sketch":sketch,"svg_refusal":facts.svg_refusal});
    let next = json!({"needs":next_needs,"kind":kind,"action":action_tag,"render_before_effect":if !svg_known {None} else if render_possible {facts.has_rendered.map(|rendered| !rendered)} else {Some(false)},
        "render_required_if_not_present":if svg_known {Some(render_possible)} else {None},
        "send_mark":if provider.is_some() {facts.send_mark} else {None},
        "cancel_interrupted_send":if provider.is_some() {facts.send_mark} else {None},
        "required_image_sha256":required_images,"missing_image_sha256":missing_images,
        "commit": if kind == "commit" {action.map(|action| &action.payload)} else {None}});
    (view, next)
}

/// The provider stage whose failure can explain a stopped phase.
fn stopped_stage(reason: &str) -> Option<&'static str> {
    match reason {
        "stage1_failed" => Some("stage1"),
        "hole_completion_failed" => Some("stage2"),
        "description_ddl_failed" | "description_ddl_undrawable" => Some("read_and_draw"),
        "image_ddl_failed" | "image_ddl_undrawable" => Some("image"),
        _ => None,
    }
}

fn message_key(reason: &str) -> Option<&'static str> {
    matches!(reason, "image_ddl_failed" | "image_ddl_undrawable").then_some("imageDdlFailed")
}

/// Issues retain the core's complete source text and the model's proposal
/// texts; each host decides how to persist them.
fn completion_issues(phase: &Value, check: Option<&Value>) -> Vec<Value> {
    let tag = phase["tag"].as_str().unwrap_or("");
    let reason = phase["reason"].as_str().unwrap_or("");
    if tag != "awaiting_patch_approval"
        && !(matches!(tag, "needs_user_edit" | "failed")
            && matches!(
                reason,
                "hole_completion_failed" | "hole_completion_context_limit"
            ))
    {
        return Vec::new();
    }
    check
        .and_then(|check| check["results"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            if !matches!(entry["status"].as_str(), Some("rejected" | "unresolved")) {
                return None;
            }
            let hole_id = entry["hole_id"].as_str()?;
            let mut issue = serde_json::json!({
                "hole_id":hole_id,
                "source":entry["source"].as_str().unwrap_or(""),
                "reason":entry["reason"].as_str().unwrap_or("unknown")
            });
            // The model's refused proposal is data for the owner, never shown or sent again.
            for field in ["replacement", "earlier_replacement", "earlier_reason"] {
                if let Some(text) = entry[field].as_str() {
                    issue[field] = Value::from(text);
                }
            }
            Some(issue)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sketch_view_keeps_pending_distinct_from_finished_results() {
        use crate::authority::VariationAuthorityState;
        use crate::focused_flow::{config, envelope, run};
        use crate::machine::{
            AuthoringInput, CompositionRequest, DescriptionRoute, PipelineInput, SketchRequest,
        };
        use crate::protocol::{DecimalU64, EffectResult, ProviderFailure};
        let start = envelope(
            None,
            PipelineInput::Start {
                variation_id: "sketch-view".into(),
                authoring_nonce: "sketch-view".into(),
                config: Box::new(config()),
                authority: VariationAuthorityState::new_description(),
                authoring: AuthoringInput::Description {
                    description: "A crane stands alone".into(),
                    auto_catalog: false,
                    sketch: SketchRequest::On,
                    route: DescriptionRoute::Stages,
                    source_labels: Vec::new(),
                    composition: CompositionRequest::Off,
                    auto_title: false,
                },
            },
        );
        let pending = run(None, &start).snapshot;
        assert_eq!(pending.action.as_ref().unwrap().tag, "generate_sketch");
        assert_eq!(
            project(&pending, &HostFacts::default()).0["sketch"],
            json!({"state":"pending","text":null})
        );
        let mut wire = serde_json::to_value(&start).unwrap();
        wire["payload"]["version"] = json!(1);
        let step: Value = serde_json::from_slice(&crate::byte_envelope::step_owned(
            &[],
            &serde_json::to_vec(&wire).unwrap(),
        ))
        .unwrap();
        assert_eq!(
            step["payload"]["view"]["sketch"],
            json!({"state":"pending","text":null})
        );
        for (response, expected) in [
            (
                json!({"sketch":"a wide marsh"}),
                json!({"state":"supplemented","text":"a wide marsh"}),
            ),
            (
                json!({"sketch":"  "}),
                json!({"state":"not_needed","text":null}),
            ),
        ] {
            let effect = PipelineInput::EffectResult {
                result: EffectResult::SketchGenerated {
                    identity: pending.action.as_ref().unwrap().identity.clone(),
                    response: response.to_string(),
                    elapsed_ms: DecimalU64::new(5),
                },
            };
            let result = run(Some(&pending), &envelope(Some(&pending), effect)).snapshot;
            assert_eq!(
                project(&result, &HostFacts::default()).0["sketch"],
                expected
            );
        }
        let mut failed = pending;
        for _ in 0..2 {
            let effect = PipelineInput::EffectResult {
                result: EffectResult::ProviderFailed {
                    identity: failed.action.as_ref().unwrap().identity.clone(),
                    failure: ProviderFailure::TransportUnavailable,
                    elapsed_ms: DecimalU64::new(5),
                    read: None,
                    http_status: None,
                    http_message: None,
                },
            };
            failed = run(Some(&failed), &envelope(Some(&failed), effect)).snapshot;
        }
        assert_eq!(
            project(&failed, &HostFacts::default()).0["sketch"],
            json!({"state":"fallback","text":null})
        );
    }

    #[test]
    fn shared_cases_project_the_recorded_hole_and_stopped_stages() {
        let fixture: Value =
            serde_json::from_str(include_str!("../tests/fixtures/pipeline-view-cases.json"))
                .unwrap();
        assert_eq!(fixture["schema"], "inku.pipeline-view-cases.v1");
        for case in fixture["cases"].as_array().unwrap() {
            if let Some(stage) = case["expected_stage"].as_str() {
                assert_eq!(
                    stopped_stage(case["phase"]["reason"].as_str().unwrap()),
                    Some(stage),
                    "{}",
                    case["id"]
                );
            }
            if let Some(expected) = case["expected_message_key"].as_str() {
                assert_eq!(
                    message_key(case["phase"]["reason"].as_str().unwrap()),
                    Some(expected)
                );
            }
            if !case["issues"].is_null() {
                assert_eq!(
                    json!(completion_issues(&case["phase"], case.get("check"))),
                    case["issues"],
                    "{}",
                    case["id"]
                );
            }
        }
    }

    #[test]
    fn completion_issues_keep_the_refused_proposals() {
        let phase = json!({"tag":"needs_user_edit","reason":"hole_completion_failed"});
        let check = json!({"results":[
            {"hole_id":"hole:a","status":"rejected","reason":"target_unresolved","source":"many square.",
             "replacement":"second","earlier_replacement":"first","earlier_reason":"target_unresolved"},
            {"hole_id":"hole:b","status":"unresolved","reason":"unsupported","source":"x"},
            {"hole_id":"hole:c","status":"validated","reason":null,"source":"y","replacement":"8"}
        ]});
        assert_eq!(
            json!(completion_issues(&phase, Some(&check))),
            json!([
                {"hole_id":"hole:a","source":"many square.","reason":"target_unresolved",
                 "replacement":"second","earlier_replacement":"first","earlier_reason":"target_unresolved"},
                {"hole_id":"hole:b","source":"x","reason":"unsupported"}
            ])
        );
    }

    #[test]
    fn interrupted_send_uses_the_host_mark_on_a_real_run() {
        use crate::authority::VariationAuthorityState;
        use crate::focused_flow::{config, envelope, run};
        use crate::machine::{
            AuthoringInput, CompositionRequest, DescriptionRoute, PipelineInput, SketchRequest,
        };
        let request = envelope(
            None,
            PipelineInput::Start {
                variation_id: "view-test".into(),
                authoring_nonce: "view-test".into(),
                config: Box::new(config()),
                authority: VariationAuthorityState::new_description(),
                authoring: AuthoringInput::Description {
                    description: "a red circle".into(),
                    auto_catalog: false,
                    sketch: SketchRequest::Off,
                    route: DescriptionRoute::Stages,
                    source_labels: Vec::new(),
                    composition: CompositionRequest::Off,
                    auto_title: false,
                },
            },
        );
        let snapshot = run(None, &request).snapshot;
        assert_eq!(
            snapshot.action.as_ref().unwrap().tag,
            "generate_normalized_ddl"
        );
        let (_, send) = project(
            &snapshot,
            &HostFacts {
                send_mark: Some(false),
                svg_refusal: Some(json!(false)),
                ..Default::default()
            },
        );
        let (_, cancel) = project(
            &snapshot,
            &HostFacts {
                send_mark: Some(true),
                svg_refusal: Some(json!(false)),
                ..Default::default()
            },
        );
        assert_eq!(send["kind"], "send");
        assert_eq!(cancel["kind"], "cancel_interrupted_send");

        let failed_request = envelope(
            Some(&snapshot),
            PipelineInput::EffectResult {
                result: crate::protocol::EffectResult::ProviderFailed {
                    identity: snapshot.action.as_ref().unwrap().identity.clone(),
                    failure: crate::protocol::ProviderFailure::ProviderRejected,
                    elapsed_ms: crate::protocol::DecimalU64::new(20),
                    read: None,
                    http_status: None,
                    http_message: None,
                },
            },
        );
        let mut wire = serde_json::to_value(failed_request).unwrap();
        wire["payload"]["version"] = json!(1);
        let answer: Value = serde_json::from_slice(&crate::byte_envelope::step_owned(
            &serde_json::to_vec(&snapshot).unwrap(),
            &serde_json::to_vec(&wire).unwrap(),
        ))
        .unwrap();
        assert_eq!(answer["kind"], "output", "{answer}");
        assert_eq!(
            answer["payload"]["view"]["snapshot_reason"],
            "stage1_failed"
        );
        assert!(
            answer["payload"]["view"]["needs"]
                .as_array()
                .unwrap()
                .contains(&json!("svg_refusal"))
        );
        assert_eq!(
            answer["payload"]["view"]["provider_observation"]["failure"],
            "provider_rejected"
        );
        let stopped: PipelineSnapshot =
            serde_json::from_value(answer["payload"]["result"]["snapshot"].clone()).unwrap();
        let matching = HostFacts {
            svg_refusal: Some(json!(false)),
            provider_failure: Some(
                json!({"stage":"stage1","failure":"provider_rejected","attempt":1}),
            ),
            ..Default::default()
        };
        let other = HostFacts {
            svg_refusal: Some(json!(false)),
            provider_failure: Some(
                json!({"stage":"stage2","failure":"provider_rejected","attempt":1}),
            ),
            ..Default::default()
        };
        assert_eq!(
            project(&stopped, &matching).0["provider_failure"]["failure"],
            "provider_rejected"
        );
        assert!(project(&stopped, &other).0["provider_failure"].is_null());
    }

    #[test]
    fn failure_stages_cover_description_and_image() {
        assert_eq!(stopped_stage("stage1_failed"), Some("stage1"));
        assert_eq!(stopped_stage("hole_completion_failed"), Some("stage2"));
        assert_eq!(
            stopped_stage("description_ddl_failed"),
            Some("read_and_draw")
        );
        assert_eq!(
            stopped_stage("description_ddl_undrawable"),
            Some("read_and_draw")
        );
        assert_eq!(stopped_stage("image_ddl_failed"), Some("image"));
        assert_eq!(stopped_stage("image_ddl_undrawable"), Some("image"));
        assert_eq!(stopped_stage("unrelated"), None);
    }

    #[test]
    fn completion_keeps_the_entire_source_only_when_it_is_shown() {
        let source = "x".repeat(9055);
        let check = json!({"results":[{"hole_id":"hole:abcd","source":source,"status":"unresolved"},
            {"hole_id":"hole:abcd","source":"kept","status":"validated"}]});
        for phase in [
            json!({"tag":"awaiting_patch_approval"}),
            json!({"tag":"failed","reason":"hole_completion_failed"}),
            json!({"tag":"needs_user_edit","reason":"hole_completion_context_limit"}),
        ] {
            let issues = completion_issues(&phase, Some(&check));
            assert_eq!(issues.len(), 1);
            assert_eq!(issues[0]["source"].as_str().unwrap().len(), 9055);
            assert_eq!(issues[0]["reason"], "unknown");
        }
        assert!(
            completion_issues(
                &json!({"tag":"failed","reason":"stage1_failed"}),
                Some(&check)
            )
            .is_empty()
        );
    }
}
