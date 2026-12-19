//! Compatibility reader for saved Score artifacts.
//!
//! This module is intentionally not a validator for new Score input. It applies
//! only the bounded migrations required to replay saved JSON artifacts before
//! deserializing the shared typed [`crate::Score`].

use std::io::{Error as IoError, ErrorKind};

use serde_json::Value;

use crate::{Instruction, Score};

/// Reads a saved Score JSON artifact through its bounded compatibility changes.
///
/// The reader rejects malformed JSON, non-object roots, a version no edition
/// has, a Score newer fields than its edition, and payloads that do not
/// deserialize as a typed [`Score`]. It does not supply an empty Score or
/// otherwise recover invalid saved artifacts. A host that draws a saved Score
/// reads it with [`read_saved_score_value`] instead, which draws what it can
/// and says what it could not.
pub fn read_saved_score_json(bytes: &[u8]) -> serde_json::Result<Score> {
    let value: Value = serde_json::from_slice(bytes)?;
    let read = read_saved_score_value(value)?;
    if !matches!(
        crate::ScoreEdition::classify(&read.score.version),
        crate::ScoreVersionClass::Known(_)
    ) {
        return Err(invalid_saved_score("unsupported saved Score version"));
    }
    read.score
        .validate_schema_edition()
        .map_err(invalid_saved_score)?;
    Ok(read.score)
}

/// An instruction [`read_saved_score_value`] could not read and drew nothing
/// for: it names a value this core does not know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OmittedInstruction {
    /// The place of the instruction in the Score. A placeholder keeps it, so
    /// every group, anchor and relation that names it still holds.
    pub index: usize,
    /// Why it could not be read, from the reader, cut short.
    pub reason: String,
}

/// A saved Score as [`read_saved_score_value`] read it.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedScoreRead {
    pub score: Score,
    /// Fields of a newer or unknown edition that the core did not read: those
    /// of the Score and of its instructions (as `instructions.<name>`). Empty
    /// for a Score of an edition this core knows.
    pub ignored_fields: Vec<String>,
    /// Instructions of a Score newer than this core that name a value it does
    /// not know. Each is a placeholder in `score` that draws nothing; the
    /// caller hides it from the drawing.
    pub omitted_instructions: Vec<OmittedInstruction>,
}

/// Fields a host stores beside a Score in the same JSON object; they are not
/// fields of a newer edition.
const HOST_FIELDS: [&str; 3] = ["render_seed", "render_wild", "wild"];
/// Instruction fields the writer leaves out at their default: a saved Score
/// that names one is not a newer one.
const DEFAULT_SKIPPED_INSTRUCTION_FIELDS: [&str; 1] = ["surface_intensity"];
const MAX_IGNORED_FIELDS: usize = 16;
const MAX_NAME_CHARS: usize = 48;
const MAX_REASON_CHARS: usize = 200;

/// Reads a saved Score the way the hosts draw one.
///
/// It applies the same bounded changes as [`read_saved_score_json`] and reads
/// a Score with no `version` as 0.1.0 (a saved Score that predates the field).
/// It does not refuse for the version: a Score newer than this core, or of a
/// version no edition has, is read as far as it can be, and the render says so
/// in a warning. A Score newer than this core that names a value this core
/// does not know (a new media or shape) loses only the instructions that name
/// it, each left in place as a placeholder (`omitted_instructions`). A Score
/// of an edition the core knows that does not read is refused, as before.
pub fn read_saved_score_value(mut value: Value) -> serde_json::Result<SavedScoreRead> {
    let object = value
        .as_object_mut()
        .ok_or_else(|| invalid_saved_score("saved Score JSON must be an object"))?;

    match object.get("version") {
        None => {
            object.insert(
                "version".to_owned(),
                Value::String(crate::ScoreEdition::V0_1.as_str().to_owned()),
            );
        }
        Some(Value::String(_)) => {}
        _ => return Err(invalid_saved_score("unsupported saved Score version")),
    }

    if matches!(object.get("canvas"), Some(Value::Null)) {
        object.insert("canvas".to_owned(), Value::String("square".to_owned()));
    }
    if let Some(Value::Object(canvas)) = object.get_mut("canvas")
        && let Some(Value::Object(ground)) = canvas.get_mut("ground")
    {
        ground.remove("absorbency");
    }

    if let Some(Value::Array(instructions)) = object.get_mut("instructions") {
        for instruction in instructions {
            let Some(instruction) = instruction.as_object_mut() else {
                continue;
            };
            if let Some(Value::Object(relation)) = instruction.get_mut("relation") {
                relation.remove("contact");
            }
            if let Some(Value::Object(variation)) = instruction.get_mut("variation")
                && let Some(Value::Array(dimensions)) = variation.get_mut("dimensions")
            {
                dimensions.retain(
                    |dimension| !matches!(dimension, Value::String(value) if value == "thickness"),
                );
            }
            if matches!(instruction.get("weight"), Some(Value::String(weight)) if weight == "hair")
            {
                instruction.insert("weight".to_owned(), Value::String("silverpoint".to_owned()));
            }
        }
    }

    let class = match object.get("version") {
        Some(Value::String(version)) => crate::ScoreEdition::classify(version),
        _ => crate::ScoreVersionClass::Unsupported,
    };
    let known = matches!(class, crate::ScoreVersionClass::Known(_));
    // What the Score said, to find what the core did not read.
    let input_fields = (!known).then(|| object.clone());

    // A Score that stores a resource policy is a compact one: its instructions
    // each carry an arrangement, and a placeholder has to as well.
    let compact = object
        .get("resource_policy")
        .is_some_and(|policy| !policy.is_null());
    let mut omitted_instructions = Vec::new();
    let score = if class == crate::ScoreVersionClass::Newer
        && matches!(object.get("instructions"), Some(Value::Array(_)))
    {
        let Some(Value::Array(instructions)) =
            object.insert("instructions".to_owned(), Value::Array(Vec::new()))
        else {
            unreachable!("checked above")
        };
        let mut score: Score = serde_json::from_value(value)?;
        for (index, instruction) in instructions.into_iter().enumerate() {
            let arrangement = instruction.get("arrangement").cloned();
            let square = instruction.get("primitive").and_then(Value::as_str) == Some("square");
            match serde_json::from_value::<Instruction>(instruction) {
                Ok(instruction) => score.instructions.push(instruction),
                Err(error) => {
                    omitted_instructions.push(OmittedInstruction {
                        index,
                        reason: shortened(&error.to_string(), MAX_REASON_CHARS),
                    });
                    score.instructions.push(placeholder_instruction(
                        index,
                        arrangement,
                        compact,
                        square,
                    ));
                }
            }
        }
        score
    } else {
        serde_json::from_value(value)?
    };

    let ignored_fields = input_fields
        .map(|input| ignored_fields(&input, &score, &omitted_instructions))
        .unwrap_or_default();
    Ok(SavedScoreRead {
        score,
        ignored_fields,
        omitted_instructions,
    })
}

/// The instruction kept in place of one the core could not read. It is hidden
/// from the drawing; it only holds the place so that the indices of the groups,
/// anchors and relations of the Score stay what they say.
///
/// In a compact Score (one that stores a resource policy) every instruction
/// carries an arrangement, which the other fields' accounting and ordinals
/// rest on. The placeholder keeps the one the instruction had when that reads
/// on its own, and otherwise takes a single placement of its own.
///
/// A square stays a square: an object template needs a square for its owner.
fn placeholder_instruction(
    index: usize,
    arrangement: Option<Value>,
    compact: bool,
    square: bool,
) -> Instruction {
    let mut placeholder = if square {
        serde_json::json!({"primitive": "square", "position": [0.5, 0.5], "size": [0.01, 0.01]})
    } else {
        serde_json::json!({"primitive": "circle", "center": [0.5, 0.5], "radius": 0.01})
    };
    let kept = arrangement.filter(|arrangement| {
        serde_json::from_value::<crate::Arrangement>(arrangement.clone()).is_ok()
    });
    if let Some(arrangement) = kept {
        placeholder["arrangement"] = arrangement;
    } else if compact {
        placeholder["arrangement"] = serde_json::json!({"resolved": {
            "anchor": {"kind": "named", "region": [0.5, 0.5, 0.5, 0.5]},
            "count_origin": {"kind": "explicit"},
            "domain": [1.0, 1.0],
            "first_instance_ordinal": 0,
            "ordinal_scheme": "source_member_then_instance_v1",
            "owner": {"instruction_index": index, "kind": "source_instruction"},
            "recipe": {"kind": "place"}
        }});
    }
    serde_json::from_value(placeholder).expect("the placeholder instruction is a valid instruction")
}

fn shortened(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(limit.saturating_sub(1)).collect();
    cut.push('\u{2026}');
    cut
}

/// The keys the Score and its instructions had that reading did not keep,
/// leaving out the ones with nothing to say (null, empty).
fn ignored_fields(
    input: &serde_json::Map<String, Value>,
    score: &Score,
    omitted: &[OmittedInstruction],
) -> Vec<String> {
    fn says_something(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Array(items) => !items.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
            _ => true,
        }
    }
    let Ok(Value::Object(kept)) = serde_json::to_value(score) else {
        return Vec::new();
    };
    let mut names = std::collections::BTreeSet::new();
    for (key, value) in input {
        if !kept.contains_key(key) && !HOST_FIELDS.contains(&key.as_str()) && says_something(value)
        {
            names.insert(shortened(key, MAX_NAME_CHARS));
        }
    }
    if let Some(Value::Array(given)) = input.get("instructions")
        && let Some(Value::Array(read)) = kept.get("instructions")
    {
        for (index, (given, read)) in given.iter().zip(read).enumerate() {
            if omitted.iter().any(|omitted| omitted.index == index) {
                continue;
            }
            let (Value::Object(given), Value::Object(read)) = (given, read) else {
                continue;
            };
            for (key, value) in given {
                if !read.contains_key(key)
                    && !DEFAULT_SKIPPED_INSTRUCTION_FIELDS.contains(&key.as_str())
                    && says_something(value)
                {
                    names.insert(shortened(&format!("instructions.{key}"), MAX_NAME_CHARS));
                }
            }
        }
    }
    names.into_iter().take(MAX_IGNORED_FIELDS).collect()
}

fn invalid_saved_score(message: &'static str) -> serde_json::Error {
    serde_json::Error::io(IoError::new(ErrorKind::InvalidData, message))
}
