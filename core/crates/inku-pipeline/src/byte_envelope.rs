//! Owned UTF-8 JSON boundary. Binding adapters copy bytes and do not branch on meaning.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::machine::{
    PipelineInput, PipelineSnapshot, StepOutput, advance, advance_with_svg_limit,
};
use crate::protocol::{Envelope, PROTOCOL_NAME, PROTOCOL_VERSION, ProtocolError};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvelopeLimits {
    pub max_input_bytes: usize,
    pub max_snapshot_bytes: usize,
    pub max_output_bytes: usize,
}

impl EnvelopeLimits {
    pub fn validate(self) -> Result<(), ProtocolError> {
        if self.max_input_bytes == 0 || self.max_snapshot_bytes == 0 || self.max_output_bytes == 0 {
            return Err(ProtocolError::InvalidPolicy);
        }
        Ok(())
    }
}

// These projections skip unrelated fields without allocating their contents.
// The complete input and snapshot are validated by `step` after the size check.
#[derive(Deserialize)]
struct LimitConfig {
    envelope_limits: EnvelopeLimits,
}

#[derive(Deserialize)]
struct LimitStart {
    config: LimitConfig,
}

#[derive(Deserialize)]
struct LimitInput {
    payload: LimitStart,
}

#[derive(Deserialize)]
struct LimitSnapshot {
    config: LimitConfig,
}

/// The two-byte-buffer ABI uses explicit limits in the start configuration and
/// retains them in its snapshot. Hosts must enforce their transport byte cap
/// before allocating an ABI input buffer.
pub fn step_owned(snapshot_bytes: &[u8], input_bytes: &[u8]) -> Vec<u8> {
    match limits_for(snapshot_bytes, input_bytes) {
        Ok(limits) => {
            step(snapshot_bytes, input_bytes, limits).unwrap_or_else(crate::protocol::error_bytes)
        }
        Err(error) => crate::protocol::error_bytes(error),
    }
}

/// Server-only transport: render SVG bytes do not consume the JSON envelope cap.
/// A refusal returns no SVG; the host validates any returned SVG before saving.
pub fn step_owned_with_svg_limit(
    snapshot_bytes: &[u8],
    input_bytes: &[u8],
    max_svg_bytes: usize,
) -> (Vec<u8>, Option<String>) {
    limits_for(snapshot_bytes, input_bytes)
        .and_then(|limits| step_with_svg_limit(snapshot_bytes, input_bytes, limits, max_svg_bytes))
        .unwrap_or_else(|error| (crate::protocol::error_bytes(error), None))
}

fn limits_for(snapshot_bytes: &[u8], input_bytes: &[u8]) -> Result<EnvelopeLimits, ProtocolError> {
    let limits = if snapshot_bytes.is_empty() {
        serde_json::from_slice::<LimitInput>(input_bytes)
            .map(|input| input.payload.config.envelope_limits)
    } else {
        serde_json::from_slice::<LimitSnapshot>(snapshot_bytes)
            .map(|snapshot| snapshot.config.envelope_limits)
    };
    limits.map_err(|_| ProtocolError::MalformedPayload)
}

/// The provider attempt in flight for a stored snapshot, as
/// `{"provider_attempt": {...}}` or `{"provider_attempt": null}`, or
/// `{"error": "invalid_snapshot"}` for a snapshot that `step` would refuse.
pub fn provider_attempt_owned(snapshot_bytes: &[u8]) -> Vec<u8> {
    let attempt = serde_json::from_slice::<LimitSnapshot>(snapshot_bytes)
        .ok()
        .filter(|limits| {
            let limits = limits.config.envelope_limits;
            limits.validate().is_ok() && snapshot_bytes.len() <= limits.max_snapshot_bytes
        })
        .and_then(|_| serde_json::from_slice::<PipelineSnapshot>(snapshot_bytes).ok())
        .and_then(|snapshot| snapshot.provider_attempt().ok());
    match attempt {
        Some(attempt) => serde_json::to_vec(&json!({ "provider_attempt": attempt }))
            .expect("provider attempt serializes"),
        None => br#"{"error":"invalid_snapshot"}"#.to_vec(),
    }
}

/// Progress from a validated stored snapshot; no events or clock are required.
pub fn run_progress_owned(snapshot_bytes: &[u8]) -> Vec<u8> {
    let progress = serde_json::from_slice::<LimitSnapshot>(snapshot_bytes)
        .ok()
        .filter(|limits| {
            let limits = limits.config.envelope_limits;
            limits.validate().is_ok() && snapshot_bytes.len() <= limits.max_snapshot_bytes
        })
        .and_then(|_| serde_json::from_slice::<PipelineSnapshot>(snapshot_bytes).ok())
        .and_then(|snapshot| snapshot.run_progress().ok());
    match progress {
        Some(progress) => serde_json::to_vec(&json!({ "run_progress": progress }))
            .expect("run progress serializes"),
        None => br#"{"error":"invalid_snapshot"}"#.to_vec(),
    }
}

/// The SVG a host makes the `draw_image_review` drawing from, for a stored
/// snapshot waiting for it (the image stages, 2026-10-24). The request gives
/// the host's render options and clip policy, and its SVG allowance when it
/// has one. The answer is `{"svg": ...}`; a snapshot or request that cannot be
/// read answers `{"error": "invalid_snapshot" | "invalid_request"}`, and a
/// drawing the core refuses `{"error": <pipeline error code>}`.
pub fn image_review_svg_owned(snapshot_bytes: &[u8], request_bytes: &[u8]) -> Vec<u8> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        options: crate::machine::PipelineRenderOptions,
        clip: crate::core_boundary::SerializableClipPolicy,
        #[serde(default)]
        max_svg_bytes: Option<usize>,
    }
    let snapshot = serde_json::from_slice::<LimitSnapshot>(snapshot_bytes)
        .ok()
        .filter(|limits| {
            let limits = limits.config.envelope_limits;
            limits.validate().is_ok() && snapshot_bytes.len() <= limits.max_snapshot_bytes
        })
        .and_then(|_| serde_json::from_slice::<PipelineSnapshot>(snapshot_bytes).ok());
    let Some(snapshot) = snapshot else {
        return br#"{"error":"invalid_snapshot"}"#.to_vec();
    };
    let Ok(request) = serde_json::from_slice::<Request>(request_bytes) else {
        return br#"{"error":"invalid_request"}"#.to_vec();
    };
    let answer =
        match snapshot.image_review_svg(request.options, request.clip, request.max_svg_bytes) {
            Ok(svg) => json!({ "svg": svg }),
            Err(error) => json!({ "error": error }),
        };
    serde_json::to_vec(&answer).expect("a JSON value serializes")
}

/// Empty snapshot bytes create an execution. A start reply assigns the execution
/// identity; subsequent inputs must echo it and advance the returned sequence.
/// The host must serialize calls per execution and store the returned snapshot.
pub fn step(
    snapshot_bytes: &[u8],
    input_bytes: &[u8],
    limits: EnvelopeLimits,
) -> Result<Vec<u8>, ProtocolError> {
    step_impl(snapshot_bytes, input_bytes, limits, None, false).map(|(bytes, _)| bytes)
}

/// Keep input/snapshot limits and separate only a newly produced render SVG.
pub fn step_with_svg_limit(
    snapshot_bytes: &[u8],
    input_bytes: &[u8],
    limits: EnvelopeLimits,
    max_svg_bytes: usize,
) -> Result<(Vec<u8>, Option<String>), ProtocolError> {
    step_impl(
        snapshot_bytes,
        input_bytes,
        limits,
        Some(max_svg_bytes),
        false,
    )
}

/// Version 2 reports SVG allowance exhaustion as a transient step result.
pub fn step_with_svg_limit_v2(
    snapshot_bytes: &[u8],
    input_bytes: &[u8],
    limits: EnvelopeLimits,
    max_svg_bytes: usize,
) -> Result<(Vec<u8>, Option<String>), ProtocolError> {
    step_impl(
        snapshot_bytes,
        input_bytes,
        limits,
        Some(max_svg_bytes),
        true,
    )
}

pub fn step_owned_with_svg_limit_v2(
    snapshot_bytes: &[u8],
    input_bytes: &[u8],
    max_svg_bytes: usize,
) -> (Vec<u8>, Option<String>) {
    limits_for(snapshot_bytes, input_bytes)
        .and_then(|limits| {
            step_with_svg_limit_v2(snapshot_bytes, input_bytes, limits, max_svg_bytes)
        })
        .unwrap_or_else(|error| (crate::protocol::error_bytes(error), None))
}

fn step_impl(
    snapshot_bytes: &[u8],
    input_bytes: &[u8],
    limits: EnvelopeLimits,
    max_svg_bytes: Option<usize>,
    v2: bool,
) -> Result<(Vec<u8>, Option<String>), ProtocolError> {
    limits.validate()?;
    if input_bytes.len() > limits.max_input_bytes
        || snapshot_bytes.len() > limits.max_snapshot_bytes
    {
        return Err(ProtocolError::SchemaViolation);
    }
    let snapshot = if snapshot_bytes.is_empty() {
        None
    } else {
        Some(
            serde_json::from_slice::<PipelineSnapshot>(snapshot_bytes)
                .map_err(|_| ProtocolError::SchemaViolation)?,
        )
    };
    let mut input: serde_json::Value =
        serde_json::from_slice(input_bytes).map_err(|_| ProtocolError::MalformedPayload)?;
    let payload = input
        .get_mut("payload")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or(ProtocolError::SchemaViolation)?;
    if payload.remove("version") != Some(json!(1)) {
        return Err(ProtocolError::ProtocolMismatch);
    }
    let input: Envelope<PipelineInput> =
        serde_json::from_value(input).map_err(|_| ProtocolError::SchemaViolation)?;
    let message_id = input.message_id.clone();
    let prior_document = snapshot.as_ref().map(|value| value.document.clone());
    let prior_action = snapshot
        .as_ref()
        .and_then(|value| value.action.as_ref())
        .and_then(|action| {
            crate::prompts::LlmStage::ALL
                .into_iter()
                .find(|stage| stage.action_name() == action.tag)
                .map(|stage| (stage, action.identity.attempt))
        });
    let (output, refusal) = match max_svg_bytes {
        Some(maximum) if v2 => crate::machine::advance_with_svg_limit_v2(snapshot, input, maximum)?,
        Some(maximum) => (advance_with_svg_limit(snapshot, input, maximum)?, None),
        None => (advance(snapshot, input)?, None),
    };
    let invalidated = refusal.is_some()
        || (output.rendered.is_none()
            && prior_document.as_ref().is_some_and(|previous| {
                previous != &output.snapshot.document
                    || output.snapshot.delivery.is_none()
                    || matches!(
                        output.snapshot.phase,
                        crate::machine::PipelinePhase::Failed { .. }
                    )
            }));
    let failure = prior_action.and_then(|(stage, attempt)| {
        let event = output
            .events
            .iter()
            .rev()
            .find(|event| event.tag == "failed")?;
        let reason = event.payload["reason"].as_str()?;
        Some(json!({"stage":stage.observation_stage(),"failure":reason,
            "attempt":attempt,"detail":event.payload["detail"]}))
    });
    let facts = crate::pipeline_view::HostFacts {
        has_rendered: output.rendered.as_ref().map(|_| true),
        svg_refusal: refusal.map(|measured| json!({"reason":"svg_output_too_large","limit_bytes":max_svg_bytes.expect("v2 has a limit"),"measured":measured})),
        provider_failure: failure,
        ..Default::default()
    };
    encode_output_with_view(
        output,
        message_id,
        limits,
        max_svg_bytes.is_some(),
        invalidated,
        &facts,
        v2,
    )
}

#[cfg(test)]
fn encode_output(
    output: StepOutput,
    message_id: String,
    limits: EnvelopeLimits,
    separate_svg: bool,
) -> Result<(Vec<u8>, Option<String>), ProtocolError> {
    encode_output_with_view(
        output,
        message_id,
        limits,
        separate_svg,
        false,
        &Default::default(),
        false,
    )
}

fn encode_output_with_view(
    mut output: StepOutput,
    message_id: String,
    limits: EnvelopeLimits,
    separate_svg: bool,
    invalidated: bool,
    facts: &crate::pipeline_view::HostFacts,
    v2: bool,
) -> Result<(Vec<u8>, Option<String>), ProtocolError> {
    let svg = if separate_svg {
        output
            .rendered
            .as_mut()
            .map(|rendered| std::mem::take(&mut rendered.svg))
    } else {
        None
    };
    // The host reads progress and the attempt from the step itself rather than
    // reading the snapshot back through `run_progress` / `provider_attempt`
    // (I-732, 2026-11-07); the separate calls stay for stored snapshots.
    let run_progress = output.snapshot.sealed_run_progress();
    let provider_attempt = output.snapshot.sealed_provider_attempt();
    let (view, next) = crate::pipeline_view::project(&output.snapshot, facts);
    let mut result = json!({
        "protocol": PROTOCOL_NAME, "version": PROTOCOL_VERSION, "kind": "output",
        "execution_id": output.snapshot.execution_id, "message_id": message_id,
        "sequence": output.snapshot.sequence,
        "payload": {
            "tag": "step_result", "version": 1, "result": output,
            "run_progress": run_progress, "provider_attempt": provider_attempt,
            "view": view, "next": next, "render_invalidated": invalidated,
        },
    });
    if v2 {
        result["payload"]["svg_refusal"] =
            facts.svg_refusal.clone().unwrap_or(serde_json::Value::Null);
    }
    let bytes = serde_json::to_vec(&result).map_err(|_| ProtocolError::InternalInvariant)?;
    if bytes.len() > limits.max_output_bytes {
        return Err(ProtocolError::SchemaViolation);
    }
    // The snapshot is a part of the whole, so it fits whenever the whole does.
    // Only a whole longer than the snapshot's limit needs the snapshot's size,
    // as the tree prints it (the size of the struct's bytes, only the order of
    // keys differs), counted without allocating them a second time.
    if bytes.len() > limits.max_snapshot_bytes
        && serialized_len(&result["payload"]["result"]["snapshot"])? > limits.max_snapshot_bytes
    {
        return Err(ProtocolError::SchemaViolation);
    }
    Ok((bytes, svg))
}

fn serialized_len(value: &serde_json::Value) -> Result<usize, ProtocolError> {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    serde_json::to_writer(&mut count, value).map_err(|_| ProtocolError::InternalInvariant)?;
    Ok(count.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start_input() -> Vec<u8> {
        let mut config = crate::focused_flow::config();
        let definition = json!({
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
        });
        config.definitions =
            vec![inku_ddl::MacroDefinition::from_json(&definition.to_string()).unwrap()];
        config.macro_summaries = vec!["One black circle at the center".into()];
        serde_json::to_vec(&json!({
            "protocol": PROTOCOL_NAME, "version": PROTOCOL_VERSION, "kind": "input",
            "execution_id": "new", "sequence": "0", "message_id": "svg-limit-start",
            "payload": {"tag": "start", "version": 1, "variation_id": "svg-limit",
                "authoring_nonce": "svg-limit-1", "config": config,
                "authority": crate::authority::VariationAuthorityState::new_direct_ddl(),
                "authoring": {"tag": "direct_ddl", "source": "Example.Circle."}},
        }))
        .unwrap()
    }

    fn pending_output(input: &[u8]) -> StepOutput {
        let bytes = step_owned(&[], input);
        let envelope: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(envelope["kind"], "output", "{envelope}");
        serde_json::from_value(envelope["payload"]["result"].clone()).unwrap()
    }

    #[test]
    fn a_step_reports_the_progress_and_attempt_its_snapshot_reads_back() {
        let bytes = step_owned(&[], &start_input());
        let envelope: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(envelope["kind"], "output", "{envelope}");
        let snapshot = serde_json::to_vec(&envelope["payload"]["result"]["snapshot"]).unwrap();
        let progress: serde_json::Value =
            serde_json::from_slice(&run_progress_owned(&snapshot)).unwrap();
        let attempt: serde_json::Value =
            serde_json::from_slice(&provider_attempt_owned(&snapshot)).unwrap();
        assert!(progress.get("run_progress").is_some(), "{progress}");
        assert!(attempt.get("provider_attempt").is_some(), "{attempt}");
        assert_eq!(
            envelope["payload"]["run_progress"],
            progress["run_progress"]
        );
        assert_eq!(
            envelope["payload"]["provider_attempt"],
            attempt["provider_attempt"]
        );
    }

    #[test]
    fn svg_limit_no_render_keeps_the_old_envelope_bytes_and_identity() {
        let input = start_input();
        let old = step_owned(&[], &input);
        let (separated, svg) = step_owned_with_svg_limit(&[], &input, 32 << 20);
        assert_eq!(separated, old);
        assert_eq!(svg, None);
    }

    #[test]
    fn svg_limit_separates_svg_before_the_json_output_budget() {
        let mut output = pending_output(&start_input());
        let score = serde_json::from_str(r#"{"instructions":[]}"#).unwrap();
        let raw = "<svg data-x=\"\\\">\n墨\u{0000}</svg>".repeat(32);
        output.rendered = Some(inku_render::types::RenderOutput {
            svg: raw.clone(),
            metadata: inku_render::render::build_render_metadata(
                &score,
                inku_render::types::SvgProfile::Display,
            ),
        });
        let mut limits = output.snapshot.config.envelope_limits;
        let (full, _) = encode_output(output.clone(), "render".into(), limits, false).unwrap();
        let (separated, svg) =
            encode_output(output.clone(), "render".into(), limits, true).unwrap();
        assert_eq!(svg.as_deref(), Some(raw.as_str()));
        assert!(full.len() > separated.len() + raw.len());
        limits.max_output_bytes = separated.len();
        assert!(matches!(
            encode_output(output.clone(), "render".into(), limits, false),
            Err(ProtocolError::SchemaViolation)
        ));
        let (bounded, svg) = encode_output(output, "render".into(), limits, true).unwrap();
        assert_eq!(bounded, separated);
        let mut restored: serde_json::Value = serde_json::from_slice(&bounded).unwrap();
        restored["payload"]["result"]["rendered"]["svg"] = json!(svg.unwrap());
        assert_eq!(serde_json::to_vec(&restored).unwrap(), full);
    }

    #[test]
    fn the_snapshot_and_output_limits_cut_at_the_same_edges_as_counting_both() {
        let input = start_input();
        let output = pending_output(&input);
        let base = output.snapshot.config.envelope_limits;
        let (bytes, _) = encode_output(output.clone(), "start".into(), base, false).unwrap();
        let snapshot = serde_json::to_vec(&output.snapshot).unwrap().len();
        assert!(snapshot < bytes.len());
        let with = |snapshot_limit: usize, output_limit: usize| {
            let mut limits = base;
            limits.max_snapshot_bytes = snapshot_limit;
            limits.max_output_bytes = output_limit;
            encode_output(output.clone(), "start".into(), limits, false).map(|(sent, _)| sent)
        };
        // At the snapshot's own size, below it, and with the whole's size as
        // the snapshot limit (the snapshot cannot be larger than the whole).
        assert_eq!(with(snapshot, bytes.len()).unwrap(), bytes);
        assert!(matches!(
            with(snapshot - 1, bytes.len()),
            Err(ProtocolError::SchemaViolation)
        ));
        assert_eq!(with(bytes.len(), bytes.len()).unwrap(), bytes);
        assert_eq!(with(usize::MAX, bytes.len()).unwrap(), bytes);
        assert!(matches!(
            with(snapshot, bytes.len() - 1),
            Err(ProtocolError::SchemaViolation)
        ));
        assert!(matches!(with(0, 0), Err(ProtocolError::SchemaViolation)));
    }

    #[test]
    fn svg_limit_transport_keeps_input_snapshot_and_non_svg_caps() {
        let input = start_input();
        let output = pending_output(&input);
        let mut limits = output.snapshot.config.envelope_limits;
        limits.max_input_bytes = input.len() - 1;
        assert!(matches!(
            step_with_svg_limit(&[], &input, limits, 32 << 20),
            Err(ProtocolError::SchemaViolation)
        ));
        limits = output.snapshot.config.envelope_limits;
        limits.max_snapshot_bytes = serde_json::to_vec(&output.snapshot).unwrap().len() - 1;
        assert!(matches!(
            encode_output(output.clone(), "start".into(), limits, true),
            Err(ProtocolError::SchemaViolation)
        ));
        limits = output.snapshot.config.envelope_limits;
        let (bytes, _) = encode_output(output.clone(), "start".into(), limits, true).unwrap();
        limits.max_output_bytes = bytes.len() - 1;
        assert!(matches!(
            encode_output(output, "start".into(), limits, true),
            Err(ProtocolError::SchemaViolation)
        ));
        let (error, svg) = step_owned_with_svg_limit(&[], b"{", 32 << 20);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&error).unwrap()["kind"],
            "error"
        );
        assert_eq!(svg, None);
    }
}
