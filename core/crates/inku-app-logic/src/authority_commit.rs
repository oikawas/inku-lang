//! The `authority_commit_check` action: whether a host may write a variation
//! authority commit, from the stored row and the commit's own origin and authority.
use inku_pipeline::authority::{
    CommitAuthorityFacts, CommitStep, StoredAuthorityFacts, check_commit_transition,
};
use serde_json::{Map, Value, json};

/// `{"current": null | {protocol_version, origin, authority}, "commit": {origin,
/// authority, expected_revision}, "create_if_missing": bool}`. The host compares the
/// revision first; this answers only the transition. Refusals are values:
/// `{"outcome":"refused","code":...}` (an input that is not this shape is `Err`).
pub(crate) fn answer(request: &Map<String, Value>) -> Result<Value, String> {
    let text = |map: &Map<String, Value>, name: &str| -> Result<String, String> {
        map.get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| name.to_owned())
    };
    let commit = request
        .get("commit")
        .and_then(Value::as_object)
        .ok_or("commit")?;
    let commit_origin = text(commit, "origin")?;
    let commit_authority = text(commit, "authority")?;
    let commit_revision = text(commit, "expected_revision")?;
    let create = request
        .get("create_if_missing")
        .and_then(Value::as_bool)
        .ok_or("create_if_missing")?;
    let stored = match request.get("current") {
        None | Some(Value::Null) => None,
        Some(Value::Object(map)) => Some((
            text(map, "protocol_version")?,
            text(map, "origin")?,
            text(map, "authority")?,
        )),
        Some(_) => return Err("current".into()),
    };
    let checked = check_commit_transition(
        stored.as_ref().map(
            |(protocol_version, origin, authority)| StoredAuthorityFacts {
                protocol_version,
                origin,
                authority,
            },
        ),
        CommitAuthorityFacts {
            origin: &commit_origin,
            authority: &commit_authority,
            expected_revision: &commit_revision,
        },
        create,
    );
    Ok(match checked {
        Ok(step) => json!({"outcome": "ok", "step": match step {
            CommitStep::Create => "create",
            CommitStep::Advance => "advance",
            CommitStep::NoRow => "no_row",
        }}),
        Err(refusal) => json!({"outcome": "refused", "code": refusal.code()}),
    })
}
