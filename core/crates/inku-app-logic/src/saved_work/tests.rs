use super::*;
use std::path::PathBuf;

#[test]
fn shared_library_search_cases() {
    let fixture: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../persistence/fixtures/library-search-cases.json"
    )))
    .unwrap();
    let reference_plan = call(&json!({"action":"library_search_plan", "query":""}));
    for item in fixture["items"].as_array().unwrap() {
        let answer = call(
            &json!({"action":"library_search_text", "history":item["history"], "annotation":item["annotation"]}),
        );
        assert_eq!(answer["outcome"], "ok");
        assert_eq!(answer["text"], item["text"], "{}", item["history"]["id"]);
        assert_eq!(answer["rule_version"], item["rule_version"]);
        assert_eq!(answer["rule_version"], reference_plan["rule_version"]);
    }
    for case in fixture["cases"].as_array().unwrap() {
        let plan = call(&json!({"action":"library_search_plan", "query":case["query"]}));
        assert_eq!(plan["outcome"], "ok");
        assert_eq!(plan["case"], "unicode_lowercase");
        assert_eq!(plan["match"], "contains_literal");
        assert_eq!(plan["missing_field"], "empty_string");
        assert_eq!(
            plan["fields"],
            json!([
                {"name":"id", "record":"history", "keys":["id"]},
                {"name":"description", "record":"history", "keys":["input"]},
                {"name":"ddl", "record":"history", "keys":["ddl"]},
                {"name":"render_hash", "record":"history", "keys":["render_hash"]},
                {"name":"render_hash_short", "record":"history", "keys":["render_hash"], "transform":"last_4_uppercase"},
                {"name":"stage1_model", "record":"history", "keys":["stage1_model"]},
                {"name":"stage2_model", "record":"history", "keys":["stage2_model"]},
                {"name":"color_catalog_id", "record":"history", "keys":["catalog_id"]},
                {"name":"canvas_aspect", "record":"history", "keys":["render_canvas_aspect"]},
                {"name":"annotation_note", "record":"annotation", "keys":["note"]},
                {"name":"title", "record":"history", "keys":["title"]}
            ])
        );
        let query = plan["query"].as_str().unwrap();
        let mut ids: Vec<&str> = fixture["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| {
                let searchable = item["text"].as_str().unwrap();
                let id = item["history"]["id"].as_str().unwrap().to_lowercase();
                searchable.contains(query)
                    || (plan["id_search"]["exact"] == true && id == query)
                    || (plan["id_search"]["prefix"] == true && id.starts_with(query))
                    || (plan["id_search"]["suffix"] == true && id.ends_with(query))
            })
            .map(|item| item["history"]["id"].as_str().unwrap())
            .collect();
        ids.sort_unstable();
        assert_eq!(json!(ids), case["ids"], "query: {}", case["query"]);
    }
}

#[test]
fn search_text_empty_fields_and_rule_changes() {
    let answer = call(&json!({"action":"library_search_text", "history":{"id":"A"}}));
    assert_eq!(answer["text"], "a\n\n\n\n\n\n\n\n\n\n");
    let invalid = call(&json!({"action":"library_search_text", "history":{"id":7}}));
    assert_eq!(invalid["outcome"], "refused");
    let fields = library_search_fields();
    let original = library_search_rule_version(&fields, (17, 0, 0));
    let mut changed_key = fields.clone();
    changed_key[0]["keys"][0] = json!("other");
    assert_ne!(
        original,
        library_search_rule_version(&changed_key, (17, 0, 0))
    );
    let mut reordered = fields.clone();
    reordered.as_array_mut().unwrap().swap(0, 1);
    assert_ne!(
        original,
        library_search_rule_version(&reordered, (17, 0, 0))
    );
    let mut changed_transform = fields.clone();
    changed_transform[4]["transform"] = json!("other");
    assert_ne!(
        original,
        library_search_rule_version(&changed_transform, (17, 0, 0))
    );
    assert_ne!(original, library_search_rule_version(&fields, (18, 0, 0)));
}

#[test]
fn shared_lineage_window_cases() {
    let fixture: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../persistence/fixtures/lineage-window-cases.json"
    )))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let answer = call(
            &json!({"action":"lineage_window", "focus":case["focus"], "edges":fixture["edges"],
            "descendant_depth":case["descendant_depth"], "node_limit":case["node_limit"], "path_only":case["path_only"]}),
        );
        assert_eq!(answer["outcome"], "ok", "{}", case["name"]);
        assert_eq!(answer["nodes"], case["nodes"], "{}", case["name"]);
        let edge_ids: Vec<_> = answer["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| edge["id"].as_str().unwrap())
            .collect();
        assert_eq!(json!(edge_ids), case["edge_ids"], "{}", case["name"]);
        for edge in answer["edges"].as_array().unwrap() {
            assert!(fixture["edges"].as_array().unwrap().contains(edge));
        }
        assert_eq!(answer["truncated"], case["truncated"], "{}", case["name"]);
        assert_eq!(
            answer["node_limit"],
            case["node_limit"].as_i64().unwrap().clamp(1, 200)
        );
        assert_eq!(
            answer["descendant_depth"],
            case["descendant_depth"].as_i64().unwrap().clamp(0, 200)
        );
    }
}

/// The shared fixture: each `<name>.request.json` and the answer every host must give.
/// `INKU_BLESS_SAVED_WORK=1` writes the answers; review them before committing.
fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../persistence/fixtures/saved-context")
}

fn call(request: &Value) -> Value {
    serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(request).unwrap())).unwrap()
}

fn request(name: &str) -> Value {
    let path = fixture_dir().join(format!("{name}.request.json"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn shared_fixture_answers() {
    let bless = std::env::var("INKU_BLESS_SAVED_WORK").is_ok_and(|value| value == "1");
    let mut names: Vec<String> = std::fs::read_dir(fixture_dir())
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".request.json").map(str::to_owned)
        })
        .collect();
    names.sort();
    assert!(names.len() >= 20, "{names:?}");
    for name in names {
        let bytes = std::fs::read(fixture_dir().join(format!("{name}.request.json"))).unwrap();
        let answer = saved_work_bytes(&bytes);
        let path = fixture_dir().join(format!("{name}.answer.json"));
        if bless {
            std::fs::write(&path, &answer).unwrap();
        } else {
            let expected = std::fs::read(&path).unwrap_or_else(|_| panic!("{name}: no answer"));
            assert_eq!(
                String::from_utf8(answer).unwrap(),
                String::from_utf8(expected).unwrap(),
                "{name}"
            );
        }
    }
}

fn ok(answer: &Value) -> &Value {
    assert_eq!(answer["outcome"], "ok", "{answer}");
    answer
}

#[test]
fn compact_read_v2_real_work_and_refusals() {
    let original = call(&request("import-mac-b409"));
    let original_bytes = original["context"]["bytes"].as_str().unwrap();
    let before = call(&json!({"action":"read", "bytes":original_bytes}));
    let compact_request = json!({"action":"compact", "bytes":original_bytes});
    let compact = call(&compact_request);
    assert_eq!(compact, call(&compact_request));
    assert_eq!(compact["outcome"], "ok", "{compact}");
    let stored: Value = serde_json::from_str(compact["bytes"].as_str().unwrap()).unwrap();
    assert_eq!(stored["schema"], STORED_WORK_CONTEXT_SCHEMA);
    assert_eq!(stored["config"]["catalogs"], json!([]));
    assert_eq!(
        stored["config"]["definitions"].as_array().unwrap().len(),
        before["context"]["config"]["definitions"]
            .as_array()
            .unwrap()
            .len()
    );
    let read_request = json!({"action":"read", "bytes":compact["bytes"], "bodies":compact["bodies"], "expected":{"digest":compact["digest"], "variation_id":before["context"]["variation_id"], "revision":before["context"]["revision"], "ddl_digest":before["context"]["ddl_digest"], "ddl":before["context"]["document"]["source"]}});
    let read = call(&read_request);
    assert_eq!(read["outcome"], "ok", "{read}");
    let mut expected = before["context"].clone();
    expected["config"]["catalogs"] = json!([]);
    assert_eq!(read["context"], expected);
    assert_eq!(read["bytes"], encode(&expected).unwrap().0);
    assert_eq!(
        before,
        call(&json!({"action":"read", "bytes":original_bytes}))
    );

    let missing = call(&json!({"action":"read", "bytes":compact["bytes"]}));
    assert_eq!(missing["code"], "definition_missing");
    assert_eq!(missing["need_bodies"][0], compact["bodies"][0]["sha256"]);
    let mut wrong = read_request.clone();
    wrong["bodies"][0]["text"] = json!("{}");
    assert_eq!(call(&wrong)["code"], "definition_mismatch");
    assert_eq!(
        call(
            &json!({"action":"export_refinement", "bytes":compact["bytes"], "bodies":wrong["bodies"], "history":{"id":"work"}})
        )["code"],
        "definition_mismatch"
    );
    let mut wrong_label = stored.clone();
    wrong_label["config"]["definitions"][0]["version"] = json!("different");
    assert_eq!(
        call(
            &json!({"action":"read", "bytes":encode(&wrong_label).unwrap().0, "bodies":compact["bodies"]})
        )["code"],
        "definition_mismatch"
    );
    let bad_digest = call(
        &json!({"action":"read", "bytes":compact["bytes"], "bodies":compact["bodies"], "expected":{"digest":"wrong"}}),
    );
    assert_eq!(bad_digest["code"], "digest_mismatch");
    let bad_link = call(
        &json!({"action":"read", "bytes":compact["bytes"], "bodies":compact["bodies"], "expected":{"revision":"99"}}),
    );
    assert_eq!(bad_link["code"], "link_mismatch");
    assert_eq!(
        call(
            &json!({"action":"export_refinement", "bytes":compact["bytes"], "history":{"id":"work"}})
        )["code"],
        "definition_missing"
    );
    assert_eq!(
        call(
            &json!({"action":"work_plugin_context", "work_kind":"saved", "context_bytes":compact["bytes"]})
        )["code"],
        "definition_missing"
    );
}

#[test]
fn mac_pack_import_records_sketch_on_and_composition_off() {
    let answer = call(&request("import-mac-b409"));
    let history = &ok(&answer)["history"];
    assert_eq!(history["draw_route"], "read_and_draw");
    assert_eq!(history["catalog_mode"], "auto");
    assert_eq!(history["sketch_requested"], "1");
    assert_eq!(history["composition_requested"], "0");
    assert!(answer["context"]["bytes"].is_string(), "{answer}");
    assert_eq!(answer["variation"]["revision"], "1");
    let read = call(&json!({"action":"read","bytes":answer["context"]["bytes"],
        "expected":{"digest":answer["context"]["digest"]}}));
    let context = &ok(&read)["context"];
    assert_eq!(context["host"], json!({}));
    assert_eq!(
        context["render"]["canvas"],
        json!({"width":1000.0,"height":1000.0})
    );
    assert_eq!(context["document"]["saijiki"], SAIJIKI_ASSET_ID);
}

#[test]
fn recorded_history_fields_win_over_the_refinement() {
    let answer = call(&request("import-recorded-facts"));
    let history = &ok(&answer)["history"];
    assert_eq!(history["draw_route"], "stages");
    assert_eq!(history["sketch_requested"], "0");
    assert_eq!(history["composition_requested"], "1");
    assert_eq!(history["catalog_mode"], "fixed");
}

#[test]
fn derived_facts_follow_the_drawing_rules() {
    let stages = call(&request("import-stages-sketch-off"));
    assert_eq!(ok(&stages)["history"]["sketch_requested"], "0");
    assert_eq!(stages["history"]["composition_requested"], "1");
    let image = call(&request("import-image-work"));
    assert_eq!(ok(&image)["history"]["composition_requested"], Value::Null);
    assert_eq!(image["history"]["image_provenance"], "fixture-image");
    let none = call(&request("import-no-refinement"));
    assert_eq!(ok(&none)["context_skipped"], "no_refinement");
    assert_eq!(none["history"]["draw_route"], Value::Null);
    let edition = call(&request("import-no-edition"));
    assert_eq!(ok(&edition)["context_skipped"], "no_edition");
    assert_eq!(edition["variation"], Value::Null);
}

#[test]
fn a_retired_edition_past_the_input_limit_is_not_migrated() {
    // The Mac pack work as a v3 work, its DDL filled out to a number of characters: each
    // added line is ten characters and twenty-eight bytes, so the bytes are far past the
    // limit while the characters reach it.
    let with_ddl = |characters: usize| {
        let mut import = request("import-mac-b409");
        import["refinement"]["saijiki"] = json!(inku_ddl::SAIJIKI_V3_ASSET_ID);
        let mut ddl = import["history"]["ddl"].as_str().unwrap().to_owned();
        while ddl.chars().count() + 10 <= characters {
            ddl.push_str("\n背景を灰で埋める。");
        }
        while ddl.chars().count() < characters {
            ddl.push('\n');
        }
        assert_eq!(ddl.chars().count(), characters);
        assert!(ddl.len() > 200_000);
        import["history"]["ddl"] = json!(ddl);
        call(&import)
    };
    let at_limit = with_ddl(100_000);
    assert!(
        ok(&at_limit)["context"]["bytes"].is_string(),
        "{}",
        at_limit["context_skipped"]
    );
    assert_eq!(at_limit["context_skipped"], Value::Null);
    let past = with_ddl(100_001);
    assert_eq!(ok(&past)["context_skipped"], "ddl_too_long");
    assert_eq!(
        past["context_skipped_reason"],
        "ddl: 100001 characters, at most 100000"
    );
    assert_eq!(past["context"], Value::Null);
    assert_eq!(past["variation"], Value::Null);
    // The work itself comes in, as for an edition that does not move.
    assert!(past["history"].is_object());
}

#[test]
fn upgrades_read_back_with_the_same_refinement_inputs() {
    let mut contexts = Vec::new();
    for name in [
        "upgrade-server-v1",
        "upgrade-server-v2",
        "upgrade-server-v3",
        "upgrade-android-v2",
        "upgrade-swift-performance-v1",
        "upgrade-swift-imported",
    ] {
        let answer = call(&request(name));
        let read = call(&json!({"action":"read","bytes":ok(&answer)["bytes"],
            "expected":{"digest":answer["digest"]}}));
        contexts.push((name, ok(&read)["context"].clone()));
    }
    // Every host's context names the same document, config and description record.
    let first = &contexts[0].1;
    for (name, context) in &contexts {
        assert_eq!(
            context["document"]["source"], first["document"]["source"],
            "{name}"
        );
        assert_eq!(context["config"], first["config"], "{name}");
        if *name != "upgrade-server-v1" && *name != "upgrade-server-v2" {
            assert!(context["description_ddl"].is_object(), "{name}");
        }
    }
    let android = call(&request("upgrade-android-v2"));
    assert_eq!(android["history_fill"]["draw_route"], "read_and_draw");
    assert_eq!(android["history_fill"]["sketch_requested"], "1");
    assert_eq!(android["history_fill"]["composition_requested"], "0");
    let imported = call(&request("upgrade-swift-imported"));
    assert_eq!(imported["revision"], "1");
    let server = call(&request("upgrade-server-v3-imported"));
    assert_eq!(
        server["history_fill"],
        json!({"draw_route":"read_and_draw",
        "sketch_requested":"1","composition_requested":"0"})
    );
    // A host that does not ask for the fill gets none.
    assert!(
        call(&request("upgrade-server-v3"))
            .get("history_fill")
            .is_none()
    );
}

#[test]
fn refusals_are_named() {
    for (name, code) in [
        ("refuse-locks-mismatch", "definition_locks_mismatch"),
        ("refuse-record-unreadable", "record_unreadable"),
        ("refuse-render-options-mismatch", "render_options_mismatch"),
        ("refuse-read-legacy", "legacy_saved_context"),
    ] {
        assert_eq!(call(&request(name))["code"], code, "{name}");
    }
}

#[test]
fn derive_keeps_records_unless_dropped() {
    let parent = call(&request("upgrade-server-v3"));
    let bytes = ok(&parent)["bytes"].clone();
    let child = call(&json!({"action":"derive","parent":bytes,"changes":{
        "variation_id":"child","source":"｛若葉｝。"}}));
    let read = call(&json!({"action":"read","bytes":ok(&child)["bytes"]}));
    let context = &ok(&read)["context"];
    assert!(context["description_ddl"].is_object());
    assert_eq!(context["ddl_digest"], sha256_hex("｛若葉｝。".as_bytes()));
    let dropped =
        call(&json!({"action":"derive","parent":bytes,"changes":{"drop":["description_ddl"]}}));
    let read = call(&json!({"action":"read","bytes":ok(&dropped)["bytes"]}));
    assert!(ok(&read)["context"].get("description_ddl").is_none());
    let unknown = call(&json!({"action":"derive","parent":bytes,"changes":{"drop":["config"]}}));
    assert_eq!(unknown["code"], "invalid");
}

#[test]
fn render_request_uses_the_history_columns() {
    let import = request("import-mac-b409");
    let answer = call(&import);
    let history = &import["history"];
    let render = call(
        &json!({"action":"render_request","bytes":answer["context"]["bytes"],
        "history":history}),
    );
    let options = &ok(&render)["request"]["request"]["options"];
    assert_eq!(options["catalog_id"], "dye_earth");
    assert_eq!(options["render_seed"], json!(6613567043918894_u64));
    assert_eq!(options["wild"], true);
    let wide = call(
        &json!({"action":"render_request","bytes":answer["context"]["bytes"],
        "history":history,"overrides":{"canvas_aspect_id":"hd_monitor","canvas_height":900}}),
    );
    let canvas = &ok(&wide)["request"]["request"]["options"]["canvas"];
    assert_eq!(canvas, &json!({"width":1600.0,"height":900.0}));
}

#[test]
fn placement_survives_build_compact_and_child_inheritance() {
    let imported = call(&request("import-mac-b409"));
    let parent = call(&json!({"action":"read","bytes":ok(&imported)["context"]["bytes"]}));
    let mut snapshot = ok(&parent)["context"].clone();
    let record = json!({"schema":"inku.placement-record.v1","placements":[
        {"by":"composition","kind":"range","words":"右下","numbers":["2/3","1","2/3","1"],
        "sentence":"example","refs":[],"layer":1}],"future_field":true});
    snapshot["placement_record"] = record.clone();
    snapshot["delivery"] = json!({"source_digest":sha256_hex(snapshot["document"]["source"].as_str().unwrap().as_bytes())});
    let built = call(&json!({"action":"build","snapshot":snapshot,"render":snapshot["render"]}));
    let compact = call(&json!({"action":"compact","bytes":ok(&built)["bytes"]}));
    for kind in ["layout_change", "placement_change", "ddl_edit"] {
        let read = call(
            &json!({"action":"read","bytes":ok(&compact)["bytes"],"bodies":compact["bodies"],
            "derivation_kind":kind,"history":{}}),
        );
        assert_eq!(ok(&read)["inherit"]["placement_record"], record);
    }
}

#[test]
fn placement_record_round_trips_through_the_pack() {
    let mut input = request("import-mac-b409");
    let rec = json!({"schema":"inku.placement-record.v1","placements":[{"kind":"future","by":"future"}],"extra":[1]});
    input["refinement"]["placement_record"] = rec.clone();
    let answer = call(&input);
    let exported = call(
        &json!({"action":"export_refinement","bytes":ok(&answer)["context"]["bytes"],"history":{"id":"w"}}),
    );
    assert_eq!(ok(&exported)["record"]["placement_record"], rec);
    let read = call(
        &json!({"action":"read","bytes":ok(&answer)["context"]["bytes"],"derivation_kind":"ddl_edit","history":{}}),
    );
    assert_eq!(ok(&read)["inherit"]["placement_record"], rec);
}

/// I-797: apps older than `stops` refuse a record that has it.
#[test]
fn the_pack_leaves_out_why_a_request_brought_no_answer() {
    let stops = json!([
        {"stage":"write_description_ddl","asked_again":true,"reason":"more_problems"},
        {"stage":"review_description_ddl","reason":"input_over_budget"}
    ]);
    let mut input = request("import-mac-b409");
    input["refinement"]["description_ddl"] =
        json!({"description":"d","reading_state":"off","stops":stops});
    let answer = call(&input);
    let context: Value =
        serde_json::from_str(ok(&answer)["context"]["bytes"].as_str().unwrap()).unwrap();
    assert_eq!(context["description_ddl"]["stops"], stops);
    let exported = call(
        &json!({"action":"export_refinement","bytes":answer["context"]["bytes"],"history":{"id":"w"}}),
    );
    assert_eq!(
        ok(&exported)["record"]["description_ddl"],
        json!({"description":"d","reading_state":"off"})
    );
}

/// Apps older than `held` refuse a record with a state they do not know.
#[test]
fn the_pack_writes_a_held_thing_as_off() {
    let record = |state: &str| {
        let mut measure =
            json!({"law":"B1","thing":1,"deviation":0.1,"unit":"place","state":state});
        if state == "off" {
            measure["detail"] = json!("held");
        }
        json!({"description":"d","reading_state":"off","composition":{"state":"used","measures":[
            {"stage":"write_description_ddl","written":[],"fit":[measure],"fit_kept":true,"after":[]}]}})
    };
    let mut input = request("import-mac-b409");
    input["refinement"]["description_ddl"] = record("held");
    let answer = call(&input);
    let context: Value =
        serde_json::from_str(ok(&answer)["context"]["bytes"].as_str().unwrap()).unwrap();
    assert_eq!(context["description_ddl"], record("held"));
    let exported = call(
        &json!({"action":"export_refinement","bytes":answer["context"]["bytes"],"history":{"id":"w"}}),
    );
    assert_eq!(ok(&exported)["record"]["description_ddl"], record("off"));
    input["refinement"]["description_ddl"] = record("off");
    ok(&call(&input));
}

#[test]
fn export_writes_the_pack_record_of_the_context() {
    let import = request("import-mac-b409");
    let answer = call(&import);
    let record = call(
        &json!({"action":"export_refinement","bytes":answer["context"]["bytes"],
        "history":{"id":"w","catalog_mode":"auto","draw_route":"read_and_draw","ui_lang":"ja"}}),
    );
    let record = &ok(&record)["record"];
    assert_eq!(record["saijiki"], SAIJIKI_ASSET_ID);
    assert_eq!(
        record["options"],
        json!({"catalog_mode":"auto","route":"read_and_draw","ui_lang":"ja"})
    );
    assert_eq!(
        record["authority"],
        json!({"authority":"description_authoritative","origin":"stage1_generated"})
    );
    assert_eq!(
        record["definition_locks"],
        import["refinement"]["definition_locks"]
    );
    let omitted = call(&json!({"action":"export_refinement","bytes":"{}","history":{"id":"w"}}));
    assert_eq!(omitted["outcome"], "omit");
}

#[test]
fn history_id_search_answers_both_id_shapes() {
    for (name, exact, prefix, suffix) in [
        ("search-uuid-prefix", false, true, true),
        ("search-uuid-full", true, true, true),
        ("search-uuid-suffix", false, true, true),
        ("search-native-full", true, true, true),
        ("search-native-prefix", false, true, true),
        ("search-native-suffix", false, true, true),
        ("search-text", false, false, false),
    ] {
        let answer = call(&request(name));
        assert_eq!(
            (
                answer["exact"].as_bool(),
                answer["prefix"].as_bool(),
                answer["suffix"].as_bool()
            ),
            (Some(exact), Some(prefix), Some(suffix)),
            "{name}"
        );
    }
}

#[test]
fn a_saved_document_with_the_same_locks_in_another_order_or_without_aliases_is_kept() {
    for name in ["upgrade-android-lock-order", "upgrade-android-alias"] {
        let request = request(name);
        let answer = call(&request);
        let context: Value = serde_json::from_str(ok(&answer)["bytes"].as_str().unwrap()).unwrap();
        let saved: Value = serde_json::from_str(
            request["facts"]["variation"]["document_json"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(context["document"], saved, "{name}");
    }
    // Another lock set is still refused.
    let mut request = request("upgrade-android-lock-order");
    let mut saved: Value = serde_json::from_str(
        request["facts"]["variation"]["document_json"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    saved["macro_locks"].as_array_mut().unwrap().pop();
    request["facts"]["variation"]["document_json"] = json!(saved.to_string());
    assert_eq!(call(&request)["code"], "document_mismatch");
}

#[test]
fn derive_replaces_the_config_and_records() {
    let answer = call(&request("derive-config"));
    let read = call(&json!({"action":"read","bytes":ok(&answer)["bytes"]}));
    let config = &ok(&read)["context"]["config"]["compiler"];
    assert_eq!(config["composition_seed"], "5");
    assert_eq!(config["host"]["canvas_fit"], "contain");
    let answer = call(&request("derive-records"));
    let read = call(&json!({"action":"read","bytes":ok(&answer)["bytes"]}));
    let context = &ok(&read)["context"];
    assert_eq!(
        context["laws_layers"],
        json!({"layers":[],"schema":"inku.laws-layers.v1"})
    );
    assert!(context.get("description_ddl").is_none());
    let parent = request("derive-records")["parent"].clone();
    let bad = call(
        &json!({"action":"derive","parent":parent,"changes":{"records":{"laws_layers":{"layers":1}}}}),
    );
    assert_eq!(bad["code"], "record_unreadable");
    let unknown =
        call(&json!({"action":"derive","parent":parent,"changes":{"records":{"config":{}}}}));
    assert_eq!(unknown["code"], "invalid");
}

#[test]
fn import_fills_an_empty_color_map_from_the_hosts_catalog() {
    let mut base = request("import-mac-b409");
    let stored = base["history"]["render_color_map"].clone();
    let catalog = base["history"]["render_color_catalog_id"]
        .as_str()
        .or_else(|| base["history"]["catalog_id"].as_str())
        .unwrap()
        .to_owned();
    let map: Value = serde_json::from_str(stored.as_str().unwrap()).unwrap();
    base["color_maps"] = json!({ catalog.clone(): map.clone() });
    // A recorded map is kept: the column is not in the answer to overwrite it.
    assert!(
        ok(&call(&base))["history"]
            .get("render_color_map")
            .is_none()
    );
    for empty in [Value::Null, json!(""), json!("  ")] {
        let mut request = base.clone();
        request["history"]["render_color_map"] = empty;
        let answer = call(&request);
        let filled = ok(&answer)["history"]["render_color_map"].as_str().unwrap();
        assert_eq!(serde_json::from_str::<Value>(filled).unwrap(), map);
    }
    let mut missing = base.clone();
    missing["history"]
        .as_object_mut()
        .unwrap()
        .remove("render_color_map");
    assert!(ok(&call(&missing))["history"]["render_color_map"].is_string());
    // Without the host's maps, or without the work's catalog among them, nothing is filled.
    let mut without = missing.clone();
    without.as_object_mut().unwrap().remove("color_maps");
    assert!(
        ok(&call(&without))["history"]
            .get("render_color_map")
            .is_none()
    );
    let mut other = missing.clone();
    other["color_maps"] = json!({"another-catalog": map});
    assert!(
        ok(&call(&other))["history"]
            .get("render_color_map")
            .is_none()
    );
    let mut bad = missing;
    bad["color_maps"] = json!({ catalog: {"white": 1} });
    assert_eq!(call(&bad)["code"], "invalid");
}

/// The shipping defaults and the roundings answer through the saved work entry
/// as the shared fixture of `inku-pipeline` says (written from the Server).
#[test]
fn shipping_defaults_answer_through_the_entry() {
    for text in [
        include_str!("../../../inku-pipeline/tests/fixtures/shipping-defaults.json"),
        include_str!("../../../inku-pipeline/tests/fixtures/settings-rules.json"),
        include_str!("../../../inku-pipeline/tests/fixtures/color-catalogs.json"),
        include_str!("../../../inku-pipeline/tests/fixtures/batch-lines.json"),
    ] {
        let fixture: Value = serde_json::from_str(text).unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let id = case["id"].as_str().unwrap();
            let answer = call(&case["request"]);
            if case["outcome"] == "refused" {
                assert_eq!(answer["outcome"], "refused", "{id}");
                assert_eq!(answer["code"], case["code"], "{id}");
                if let Some(reason) = case.get("reason") {
                    assert_eq!(&answer["reason"], reason, "{id}");
                }
            } else if let Some(at) = case.get("at") {
                for (pointer, expected) in at.as_object().unwrap() {
                    assert_eq!(answer.pointer(pointer), Some(expected), "{id} {pointer}");
                }
                if let Some(lengths) = case.get("map_lengths") {
                    for (pointer, expected) in lengths.as_object().unwrap() {
                        let object = answer.pointer(pointer).and_then(Value::as_object).unwrap();
                        assert_eq!(
                            object.len() as u64,
                            expected.as_u64().unwrap(),
                            "{id} {pointer}"
                        );
                    }
                }
            } else {
                let mut answer = answer;
                assert_eq!(answer["outcome"], "ok", "{id}");
                answer.as_object_mut().unwrap().remove("outcome");
                assert_eq!(answer, case["result"], "{id}");
            }
        }
    }
}

#[test]
fn pipeline_manifest_answers_through_saved_work() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../inku-pipeline/tests/fixtures/pipeline-manifest.json"
    ))
    .unwrap();
    let answer = call(&fixture["cases"][0]["request"]);
    assert_eq!(answer["outcome"], "ok", "{answer}");
    let _: inku_pipeline::machine::PipelineConfig =
        serde_json::from_value(answer["config"].clone()).unwrap();
    assert_eq!(answer["catalog_id"], "default");
    let rendered = call(&json!({"action":"render_options",
        "compiler_options":answer["config"]["compiler"], "color_maps":answer["color_maps"]}));
    assert_eq!(rendered["outcome"], "ok", "{rendered}");
    assert_eq!(rendered["options"]["catalog_id"], "default");
    assert_eq!(rendered["options"]["resolved_color_map"]["blue"], "#2c3e91");
    let custom = call(&json!({"action":"render_options",
        "compiler_options":answer["config"]["compiler"], "color_maps":answer["color_maps"],
        "render":{"options":{"canvas":{"width":800,"height":800},"svg_profile":"display"},
            "clip":{"max_nodes":"7"}}}));
    assert_eq!(custom["options"]["canvas"]["width"], 800);
    assert_eq!(custom["clip"]["max_nodes"], "7");
    let retired = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == "retired-snapshot")
        .unwrap();
    let child = call(&retired["request"]);
    assert_eq!(child["outcome"], "ok", "{child}");
    assert_eq!(child["catalog_id"], "desert_mineral");
    assert_eq!(
        child["color_maps"]["desert_mineral"],
        retired["request"]["parent"]["color_map"]
    );
}

#[test]
fn import_route_is_filled_from_the_description_record() {
    // The mac pack work has a description record; its options route is removed first.
    let route_of = |edit: &dyn Fn(&mut Value)| {
        let mut work = request("import-mac-b409");
        work["refinement"]["options"]
            .as_object_mut()
            .unwrap()
            .remove("route");
        edit(&mut work);
        let answer = call(&work);
        ok(&answer)["history"]["draw_route"].clone()
    };
    assert_eq!(route_of(&|_| {}), "read_and_draw");
    // No route and no description record: nothing is derived.
    assert_eq!(
        route_of(&|work| {
            work["refinement"]
                .as_object_mut()
                .unwrap()
                .remove("description_ddl");
            work["refinement"]["config"]
                .as_object_mut()
                .unwrap()
                .remove("description_ddl");
        }),
        Value::Null
    );
    // An option route is kept, and a recorded history route wins over both.
    assert_eq!(
        route_of(&|work| work["refinement"]["options"]["route"] = json!("stages")),
        "stages"
    );
    assert_eq!(
        route_of(&|work| {
            work["refinement"]["options"]["route"] = json!("stages");
            work["history"]["draw_route"] = json!("read_and_draw");
        }),
        "read_and_draw"
    );
    assert_eq!(
        route_of(&|work| work["history"]["draw_route"] = json!("stages")),
        "stages"
    );
}

#[test]
fn import_route_is_filled_from_the_config_flag_alone() {
    let route_of = |flag: bool| {
        let mut work = request("import-mac-b409");
        let refinement = work["refinement"].as_object_mut().unwrap();
        refinement["options"]
            .as_object_mut()
            .unwrap()
            .remove("route");
        refinement.remove("description_ddl");
        refinement["config"]["description_ddl"] = if flag {
            json!({"review": false, "colors": true})
        } else {
            Value::Null
        };
        ok(&call(&work))["history"]["draw_route"].clone()
    };
    assert_eq!(route_of(true), "read_and_draw");
    assert_eq!(route_of(false), Value::Null);
}

#[test]
fn upgrades_fill_the_route_from_the_config_flag_alone_in_every_host() {
    let fill_of = |name: &str, flag: bool| {
        let mut work = request(name);
        if let Some(options) = work["context"]["host_options"].as_object_mut() {
            options.remove("route");
        }
        if let Some(context) = work["context"].as_object_mut() {
            context.remove("route");
            context.remove("description_ddl");
        }
        if name == "upgrade-android-v2" {
            let text = work["facts"]["history"]["render_metadata"]
                .as_str()
                .unwrap();
            let mut metadata: Value = serde_json::from_str(text).unwrap();
            let object = metadata.as_object_mut().unwrap();
            object.remove("route");
            object.remove("description_ddl");
            work["facts"]["history"]["render_metadata"] = json!(metadata.to_string());
        }
        let key = if name == "upgrade-swift-imported" {
            "configuration"
        } else {
            "config"
        };
        let config = work["context"][key].as_object_mut().unwrap();
        config.remove("description_ddl");
        if flag {
            config.insert(
                "description_ddl".into(),
                json!({"review": false, "colors": true}),
            );
        }
        ok(&call(&work))["history_fill"]["draw_route"].clone()
    };
    for name in [
        "upgrade-server-v3-imported",
        "upgrade-swift-imported",
        "upgrade-android-v2",
    ] {
        assert_eq!(fill_of(name, true), "read_and_draw", "{name}");
        assert_eq!(fill_of(name, false), Value::Null, "{name}");
    }
}

#[test]
fn upgrades_fill_the_route_from_the_description_record_in_every_host() {
    let strip = |work: &mut Value, path: &[&str]| {
        let mut at = &mut work["context"];
        for key in path {
            at = &mut at[*key];
        }
        let object = at.as_object_mut().unwrap();
        object.remove("route");
    };
    let fill_of = |name: &str, edit: &dyn Fn(&mut Value)| {
        let mut work = request(name);
        edit(&mut work);
        let answer = call(&work);
        ok(&answer)["history_fill"]["draw_route"].clone()
    };
    // Server: the old route is in host_options; the description record is in the context.
    assert_eq!(
        fill_of("upgrade-server-v3-imported", &|w| strip(
            w,
            &["host_options"]
        )),
        "read_and_draw"
    );
    assert_eq!(
        fill_of("upgrade-server-v3-imported", &|w| {
            strip(w, &["host_options"]);
            w["context"]
                .as_object_mut()
                .unwrap()
                .remove("description_ddl");
            w["context"]["config"]
                .as_object_mut()
                .unwrap()
                .remove("description_ddl");
        }),
        Value::Null
    );
    // Swift: the old route is a top-level field.
    assert_eq!(
        fill_of("upgrade-swift-imported", &|w| strip(w, &[])),
        "read_and_draw"
    );
    assert_eq!(
        fill_of("upgrade-swift-imported", &|w| {
            strip(w, &[]);
            w["context"]
                .as_object_mut()
                .unwrap()
                .remove("description_ddl");
            w["context"]["configuration"]
                .as_object_mut()
                .unwrap()
                .remove("description_ddl");
        }),
        Value::Null
    );
    // Android: the old route is in the render metadata text of the history.
    let android = |keep_route: bool, keep_ddl: bool| {
        fill_of("upgrade-android-v2", &|w| {
            let text = w["facts"]["history"]["render_metadata"].as_str().unwrap();
            let mut metadata: Value = serde_json::from_str(text).unwrap();
            if !keep_route {
                metadata.as_object_mut().unwrap().remove("route");
            }
            if !keep_ddl {
                metadata.as_object_mut().unwrap().remove("description_ddl");
                w["context"]["config"]
                    .as_object_mut()
                    .unwrap()
                    .remove("description_ddl");
            }
            w["facts"]["history"]["render_metadata"] = json!(metadata.to_string());
        })
    };
    assert_eq!(android(true, true), "read_and_draw");
    assert_eq!(android(false, true), "read_and_draw");
    assert_eq!(android(false, false), Value::Null);
}

/// The action table in the head of `saved_work.rs` is the catalog a host
/// author reads, so it lists exactly the actions `dispatch` answers: every
/// arm (and every arm of the shipping defaults it hands the rest to) has a
/// row, and every row names an action the entry knows (S7, 04:S-9). A few rows
/// are answered by a module the shipping defaults hand on to, so the second half
/// is checked by calling the action, not by reading arms.
#[test]
fn the_action_table_lists_every_action_dispatch_answers() {
    let source = include_str!("../saved_work.rs");
    let rows: BTreeSet<String> = source
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .filter(|line| line.starts_with("//! | `"))
        .flat_map(|line| {
            let cell = line.trim_start_matches("//! | ");
            let cell = cell.split(" | ").next().unwrap_or_default();
            cell.split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();

    let arms = |text: &str| -> BTreeSet<String> {
        text.lines()
            .map(str::trim_start)
            .filter(|line| line.starts_with('"') || line.starts_with("| \""))
            .filter(|line| line.contains("=>") || line.ends_with('"'))
            .flat_map(|line| {
                let head = line.split("=>").next().unwrap_or(line);
                head.split('"')
                    .skip(1)
                    .step_by(2)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .filter(|name| {
                name.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            })
            .collect()
    };
    let dispatch = {
        let start = source.find("fn dispatch(").unwrap();
        let end = start + source[start..].find("\n}\n").unwrap();
        &source[start..end]
    };
    let shipping = {
        let text = include_str!("../shipping_defaults.rs");
        let start = text.find("pub fn answer(").unwrap();
        let end = start + text[start..].find("\n}\n").unwrap();
        &text[start..end]
    };
    let mut answered = arms(dispatch);
    answered.extend(arms(shipping));
    // The arms of a nested `match` over the payload are not actions.
    for not_an_action in ["snapshot", "input", "max_svg_bytes"] {
        answered.remove(not_an_action);
    }
    assert!(answered.contains("build") && answered.contains("pipeline_defaults"));

    let missing: Vec<_> = answered.difference(&rows).collect();
    assert!(missing.is_empty(), "actions with no row: {missing:?}");
    for row in &rows {
        let reply = call(&json!({"action": row}));
        assert!(
            !(reply["code"] == "invalid" && reply["reason"] == "action"),
            "{row} is a row but not an action"
        );
    }
}
