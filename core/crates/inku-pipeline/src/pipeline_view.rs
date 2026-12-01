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
    pub pending_provider_action: Option<bool>,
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

/// Project a validated snapshot. Hosts supply their own stored facts when
/// reopening it; a step has only the facts present in its own result.
pub fn project(snapshot: &PipelineSnapshot, facts: &HostFacts) -> (Value, Value) {
    let phase = serde_json::to_value(&snapshot.phase).expect("phase serializes");
    let tag = phase["tag"].as_str().unwrap_or("");
    let stopped = matches!(tag, "failed" | "needs_user_edit");
    let reason = if facts.svg_refusal.is_some() {
        Some("svg_output_too_large")
    } else if stopped {
        phase["reason"].as_str()
    } else {
        None
    };
    let stage = reason.and_then(stopped_stage);
    let failure = facts.provider_failure.as_ref().filter(|failure| {
        stage.is_some() && failure["stage"].as_str() == stage && failure["failure"].is_string()
    });
    let failed = tag == "failed" || facts.svg_refusal.is_some();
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
    let missing_images = facts.image_sha256_present.as_ref().map(|present| {
        required_images
            .iter()
            .filter(|image| !present.iter().any(|known| image.as_str() == Some(known)))
            .cloned()
            .collect::<Vec<_>>()
    });
    let score_present = snapshot
        .delivery
        .as_ref()
        .is_some_and(|delivery| delivery.score.is_some());
    let render_possible = score_present
        && facts.svg_refusal.is_none()
        && (matches!(
            tag,
            "score_ready" | "completed" | "needs_user_edit" | "failed"
        ) || (tag == "awaiting_llm" && action_tag == Some("complete_visible_ddl_holes")));
    let render_needed = render_possible && facts.has_rendered == Some(false);
    let kind = if render_needed {
        "render"
    } else if render_possible && facts.has_rendered.is_none() {
        "host_facts_required"
    } else if failed {
        "stopped"
    } else if action_tag == Some("commit_visible_normalized_ddl") {
        "commit"
    } else if action_tag == Some("draw_image_review") {
        "draw_image_review"
    } else if provider.is_some() && facts.pending_provider_action == Some(true) {
        "cancel_interrupted_send"
    } else if provider.is_some() && facts.pending_provider_action.is_none() {
        "host_facts_required"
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
    let view = json!({"phase":if facts.svg_refusal.is_some() {"failed"} else {tag},"running":action.is_some() && !failed,
        "can_cancel":!terminal && !failed,"log_closed":matches!(tag, "completed" | "failed" | "cancelled") || failed,
        "can_resume": if facts.svg_refusal.is_some() || tag == "score_ready" {Some(true)} else if tag == "completed" {facts.saved_revision.map(|saved| !saved)} else {Some(false)},
        "reason":reason,"reason_stage":stage,"provider_failure":failure,
        "proposal":proposal,"hole_completion_issues":if facts.svg_refusal.is_some() {Vec::new()} else {completion_issues(&phase, snapshot.hole_completion_check.as_ref())},
        "sketch":sketch,"svg_refusal":facts.svg_refusal});
    let next = json!({"kind":kind,"action":action_tag,"render_before_effect":render_needed,
        "render_required_if_not_present":render_possible,
        "pending_provider_action":if provider.is_some() {facts.pending_provider_action} else {None},
        "cancel_interrupted_send":if provider.is_some() {facts.pending_provider_action} else {None},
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

/// Issues retain the core's complete source text; each host decides how to persist it.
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
            Some(serde_json::json!({
                "hole_id":hole_id,
                "source":entry["source"].as_str().unwrap_or(""),
                "reason":entry["reason"].as_str().unwrap_or("unknown")
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
                pending_provider_action: Some(false),
                ..Default::default()
            },
        );
        let (_, cancel) = project(
            &snapshot,
            &HostFacts {
                pending_provider_action: Some(true),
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
        assert_eq!(answer["payload"]["view"]["reason"], "stage1_failed");
        assert_eq!(
            answer["payload"]["view"]["provider_failure"]["failure"],
            "provider_rejected"
        );
        let stopped: PipelineSnapshot =
            serde_json::from_value(answer["payload"]["result"]["snapshot"].clone()).unwrap();
        let matching = HostFacts {
            provider_failure: Some(
                json!({"stage":"stage1","failure":"provider_rejected","attempt":1}),
            ),
            ..Default::default()
        };
        let other = HostFacts {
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
