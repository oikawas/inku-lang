//! Cargo adds the features every crate asks of a dependency, so a crate high in
//! the tree could turn on `serde_json`'s `preserve_order` for all of them. The
//! Score digest sorts its keys either way, but other bytes the core writes from
//! a `serde_json` map (records, wire bodies, digests of them) rely on its keys
//! coming out in lexical order. This test, built with the pipeline's whole
//! dependency tree, fails if that order is lost.

use serde_json::{Map, Value, json};

#[test]
fn a_json_map_writes_its_keys_in_lexical_order() {
    let mut map = Map::new();
    map.insert("b".into(), json!(1));
    map.insert("a".into(), json!({"d": 1, "c": 2}));
    assert_eq!(
        serde_json::to_string(&Value::Object(map)).unwrap(),
        r#"{"a":{"c":2,"d":1},"b":1}"#
    );
}
