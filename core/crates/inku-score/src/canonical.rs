//! Canonical JSON serialization and digest identity for accepted Scores.

use std::io::{Error as IoError, ErrorKind};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::Score;

/// ASCII domain separator for canonical Score JSON digests.
pub const CANONICAL_SCORE_DIGEST_DOMAIN: &str = "inku.score.canonical-json.v1";

/// Returns the canonical, compact UTF-8 JSON bytes for an accepted [`Score`].
///
/// Object keys are ordered recursively by Unicode scalar lexical order while
/// array order, string escaping, and number formatting come from `serde_json`.
pub fn canonical_json_bytes(score: &Score) -> serde_json::Result<Vec<u8>> {
    score
        .validate_schema_edition()
        .map_err(|message| serde_json::Error::io(IoError::new(ErrorKind::InvalidData, message)))?;
    canonical_value_bytes(serde_json::to_value(score)?)
}

/// The compact bytes of `value` with every object's keys in lexical order.
///
/// `serde_json`'s map is a `BTreeMap` (no `preserve_order` in the build), so
/// its keys already come out in `String` order, which is Unicode scalar order;
/// `sort_all_objects` sorts them only if a dependency ever turns that feature
/// on, so the bytes stay the same either way.
fn canonical_value_bytes(mut value: Value) -> serde_json::Result<Vec<u8>> {
    value.sort_all_objects();
    serde_json::to_vec(&value)
}

/// Returns the lowercase hexadecimal SHA-256 digest for an accepted [`Score`].
///
/// The hash input is the ASCII domain, one NUL byte, the canonical JSON byte
/// length as an unsigned 64-bit big-endian integer, then the canonical bytes.
pub fn canonical_score_digest(score: &Score) -> serde_json::Result<String> {
    let canonical_json = canonical_json_bytes(score)?;
    Ok(domain_separated_sha256_digest(
        CANONICAL_SCORE_DIGEST_DOMAIN,
        &canonical_json,
    ))
}

pub(crate) fn domain_separated_sha256_digest(domain: &str, bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(domain.as_bytes());
    hasher.update([0]);
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hexadecimal = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hexadecimal.push(hexadecimal_digit(byte >> 4));
        hexadecimal.push(hexadecimal_digit(byte & 0x0f));
    }
    hexadecimal
}

const fn hexadecimal_digit(value: u8) -> char {
    match value {
        0..=9 => (b'0' + value) as char,
        10..=15 => (b'a' + value - 10) as char,
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    /// Keys put in out of order, at every depth, come out in lexical order.
    #[test]
    fn canonical_bytes_order_keys_put_in_any_order() {
        let mut inner = Map::new();
        inner.insert("z".into(), json!(1));
        inner.insert("y".into(), json!([{"d": 1, "c": 2}]));
        let mut outer = Map::new();
        outer.insert("b".into(), Value::Object(inner));
        outer.insert("a".into(), json!("é"));
        outer.insert("A".into(), json!(null));
        let bytes = super::canonical_value_bytes(Value::Object(outer)).unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            r#"{"A":null,"a":"é","b":{"y":[{"c":2,"d":1}],"z":1}}"#
        );
    }
}
