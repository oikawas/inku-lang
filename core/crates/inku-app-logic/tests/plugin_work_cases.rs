//! Shared cases are addressed through the existing saved-work JSON boundary.
use inku_app_logic::saved_work_bytes;
use serde_json::{Value, json};

fn ask(request: Value) -> Value {
    serde_json::from_slice(&saved_work_bytes(&serde_json::to_vec(&request).unwrap())).unwrap()
}

fn bundled_word() -> (Value, Value) {
    let package: Value = serde_json::from_str(inku_ddl::NATURE_LEAVES_V2_JSON).unwrap();
    let definition = package["words"][0]["definition"].clone();
    let parsed = inku_ddl::MacroDefinition::from_json(&definition.to_string()).unwrap();
    let identity = parsed.identity().unwrap();
    let lock = json!({"qualified_name":identity.qualified_name(),"version":identity.version(),"digest":format!("sha256:{}",identity.full_digest_hex())});
    (definition, lock)
}

#[test]
fn shared_plugin_work_cases() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/plugin-work-cases.json"
    ))
    .unwrap();
    assert_eq!(fixture["schema"], "inku.plugin-work-cases.v1");
    for case in fixture["cases"].as_array().unwrap() {
        let answer: Value = serde_json::from_slice(&saved_work_bytes(
            &serde_json::to_vec(&case["request"]).unwrap(),
        ))
        .unwrap();
        for (pointer, expected) in case["at"].as_object().unwrap() {
            assert_eq!(
                answer.pointer(pointer),
                Some(expected),
                "{} {pointer}: {answer}",
                case["id"]
            );
        }
        if case["round_trip"] == true {
            let imported = ask(json!({"action":"ddl_import","text":answer["file"].to_string()}));
            assert_eq!(imported["outcome"], "ok", "{}: {imported}", case["id"]);
            assert_eq!(imported["ddl"], answer["file"]["ddl"]);
            assert_eq!(
                imported["ddl_source_origin"],
                answer["file"]["ddl_source_origin"]
            );
            if case["request"]["ddl_source_origin"].is_null() {
                assert!(answer["file"].get("ddl_source_origin").is_none());
            }
        }
    }
}

#[test]
fn server_export_for_the_same_locked_work() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/plugin-work-host-export.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let answer = ask(case["request"].clone());
        assert_eq!(answer["outcome"], "ok", "{answer}");
        assert_eq!(answer["file"], case["expected_file"]);
    }
}

#[test]
fn server_nonempty_work_contexts_and_author_redraw_rule() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/plugin-work-host-context.json"
    ))
    .unwrap();
    assert_eq!(fixture["schema"], "inku.plugin-work-host-context.v1");
    let base = &fixture["base"];
    for case in fixture["cases"].as_array().unwrap() {
        let kind = case["work_kind"].as_str().unwrap();
        let mut context = base["context"].clone();
        if let Some(digest) = case["lock_digest"].as_str() {
            context["document"]["macro_locks"][0]["digest"] = json!(digest);
        }
        let mut request = json!({"action":"work_plugin_context","work_kind":kind,"language":"ja",
            "disabled_packages":case["disabled_packages"]});
        match kind {
            "saved" => request["context_bytes"] = json!(context.to_string()),
            "execution" => request["snapshot_bytes"] = json!(context.to_string()),
            "legacy" => request["legacy_bytes"] = json!(r#"{"metadata":{}}"#),
            _ => panic!("unknown fixture work kind"),
        }
        if let Some(draw_kind) = case["draw_kind"].as_str() {
            request["draw_kind"] = json!(draw_kind);
        }
        if kind == "legacy" || case["draw_kind"] == "description" {
            request["manifest"] = base["manifest"].clone();
        }
        let mut expected = base["expected"].clone();
        for (key, value) in case["expected_overrides"].as_object().unwrap() {
            expected[key] = value.clone();
        }
        let answer = ask(request);
        assert_eq!(answer["outcome"], "ok", "{}: {answer}", case["id"]);
        for (key, value) in expected.as_object().unwrap() {
            assert_eq!(&answer[key], value, "{}: {key}", case["id"]);
        }
    }
}

#[test]
fn locked_definitions_are_exported_once_and_imported_as_a_whole() {
    let (definition, lock) = bundled_word();
    let exported = ask(
        json!({"action":"ddl_export","ddl":"draw a line.","language":"en",
        "definitions":[definition,definition],"summaries":["note","duplicate"],"locks":[lock]}),
    );
    assert_eq!(exported["outcome"], "ok");
    assert_eq!(exported["file"]["plugins"].as_array().unwrap().len(), 1);
    assert_eq!(exported["file"]["plugins"][0]["note"], "note");
    let imported = ask(json!({"action":"ddl_import","text":exported["file"].to_string()}));
    assert_eq!(imported["outcome"], "ok", "{imported}");
    assert_eq!(imported["plugins"][0]["definition"], definition);
    let mut file = exported["file"].clone();
    file["plugins"]
        .as_array_mut()
        .unwrap()
        .push(json!({"definition":{},"note":""}));
    let refused = ask(json!({"action":"ddl_import","text":file.to_string()}));
    assert_eq!(refused["outcome"], "refused");
    assert!(refused.get("plugins").is_none());
}

#[test]
fn saved_picture_requires_current_digest_and_saved_lock_enables_word() {
    let (definition, mut lock) = bundled_word();
    let name = lock["qualified_name"].as_str().unwrap().to_owned();
    let context = |lock: &Value| {
        json!({"config":{"definitions":[definition],"macro_summaries":["note"],"compiler":null},"document":{"macro_locks":[lock]}}).to_string()
    };
    let matching = ask(
        json!({"action":"work_plugin_context","work_kind":"saved","language":"ja","context_bytes":context(&lock)}),
    );
    assert_eq!(matching["outcome"], "ok", "{matching}");
    assert_eq!(matching["pictures_allowed"][&name], true);
    lock["digest"] = json!(format!("sha256:{}", "0".repeat(64)));
    let changed = ask(
        json!({"action":"work_plugin_context","work_kind":"saved","language":"ja","context_bytes":context(&lock)}),
    );
    assert_eq!(changed["pictures_allowed"][&name], false);
    let disabled = ask(
        json!({"action":"work_plugin_context","work_kind":"saved","language":"ja","disabled_packages":["Nature.leaves"],"context_bytes":context(&lock)}),
    );
    assert!(
        disabled["enabled"]
            .as_array()
            .unwrap()
            .contains(&json!(name))
    );
    assert_eq!(disabled["pictures_allowed"][&name], false);
}

#[test]
fn old_editions_migrate_and_unknown_editions_refuse() {
    for edition in [None, Some("inku.saijiki.v2"), Some("inku.saijiki.v3")] {
        let mut file = json!({"schema":"inku.ddl-export.v2","ddl":"draw a line.","language":"en","plugins":[]});
        if let Some(edition) = edition {
            file["saijiki"] = json!(edition);
        }
        let answer = ask(json!({"action":"ddl_import","text":file.to_string()}));
        assert_eq!(answer["outcome"], "ok", "{edition:?}: {answer}");
    }
}

#[test]
fn legacy_body_selection_uses_persistence_contract_whitespace() {
    let contract: Value =
        serde_json::from_str(include_str!("../../../../persistence/contract.json")).unwrap();
    let import = |ddl: Value, expanded: &str| {
        let file = json!({"schema":"inku.ddl-export.v2","saijiki":"inku.saijiki.v4",
            "ddl":ddl,"expanded_ddl":expanded,"plugins":[]});
        ask(json!({"action":"ddl_import","text":file.to_string()}))
    };
    for codepoint in contract["ddl_body_whitespace_codepoints"]
        .as_array()
        .unwrap()
    {
        let ch = char::from_u32(codepoint.as_u64().unwrap() as u32).unwrap();
        let answer = import(json!(ch.to_string()), " expanded\r\n");
        assert_eq!(answer["ddl"], " expanded\r\n", "U+{:04X}", ch as u32);
        assert_eq!(answer["ddl_source_origin"], "legacy_expanded");
    }
    for ch in [
        '\u{feff}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{1f}', '\u{200b}',
    ] {
        let answer = import(json!(ch.to_string()), "expanded");
        assert_eq!(answer["ddl"], ch.to_string(), "U+{:04X}", ch as u32);
        assert!(answer["ddl_source_origin"].is_null());
    }
    let answer = import(Value::Null, " \n");
    assert!(answer["ddl"].is_null());
    assert!(answer["ddl_source_origin"].is_null());
}

fn manifest() -> Value {
    json!({"action":"pipeline_manifest","kind":"description","language":"en",
        "catalog":{"id":"default","mode":"fixed"},"render_seed":"42",
        "composition_read":true,"route":"stages","reads_images":false})
}

#[test]
fn description_redraw_reresolves_but_direct_ddl_keeps_the_old_catalog() {
    let (definition, lock) = bundled_word();
    let initial = ask(manifest());
    assert_eq!(initial["outcome"], "ok");
    let mut config = initial["config"].clone();
    config["definitions"] = json!([definition]);
    config["macro_summaries"] = json!(["old"]);
    let context = json!({"config":config,"document":{"macro_locks":[lock]}}).to_string();
    let retained = ask(
        json!({"action":"work_plugin_context","work_kind":"saved","language":"en",
        "disabled_packages":["Nature.leaves"],"context_bytes":context}),
    );
    assert_eq!(retained["outcome"], "ok", "{retained}");
    assert_eq!(retained["summaries"], json!(["old"]));
    let redrawn = ask(
        json!({"action":"work_plugin_context","work_kind":"saved","draw_kind":"description","language":"en",
        "disabled_packages":["Nature.leaves"],"context_bytes":context,"manifest":manifest()}),
    );
    assert_eq!(redrawn["outcome"], "ok", "{redrawn}");
    assert_eq!(redrawn["definitions"], json!([]));
    assert_eq!(redrawn["locks"], json!([]));
}

#[test]
fn imported_winner_reports_content_difference_and_duplicates_refuse() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../persistence/fixtures/plugin-work-host-catalog.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let (mut definition, _) = bundled_word();
        definition["version"] = case["input"]["version"].clone();
        if let Some(changes) = case["input"]["definition_changes"].as_object() {
            for (key, value) in changes {
                definition[key] = value.clone();
            }
        }
        let answer = ask(
            json!({"action":"work_plugin_context","work_kind":"new","language":"en","manifest":manifest(),
            "imported":[{"definition":definition,"note":""}]}),
        );
        assert_eq!(answer["outcome"], "ok", "{answer}");
        assert_eq!(answer["diagnostics"], case["expected"]["diagnostics"]);
        assert_eq!(answer["summaries"][0], case["expected"]["summary"]);
        assert_eq!(
            answer["locks"][0]["qualified_name"],
            case["expected"]["qualified_name"]
        );
        let file = json!({"schema":"inku.ddl-export.v2","saijiki":"inku.saijiki.v4","ddl":"x",
            "plugins":[{"definition":definition},{"definition":definition}]});
        assert_eq!(
            ask(json!({"action":"ddl_import","text":file.to_string()}))["outcome"],
            "refused"
        );
    }
}

#[test]
fn manifest_refusal_reaches_the_host_with_its_code() {
    for id in ["japanese", "unknown"] {
        let mut selected = manifest();
        selected["catalog"]["id"] = json!(id);
        let answer = ask(
            json!({"action":"work_plugin_context","work_kind":"new","language":"en","manifest":selected}),
        );
        assert_eq!(answer["outcome"], "refused", "{id}: {answer}");
        assert_eq!(answer["code"], "unknown_color_catalog", "{id}: {answer}");
        assert_eq!(answer["reason"], id, "{id}: {answer}");
    }
}

#[test]
fn shared_manifest_refusals_keep_their_code_through_plugin_work() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/pipeline-manifest.json"
    ))
    .unwrap();
    let mut seen = 0;
    for case in fixture["cases"].as_array().unwrap() {
        if case["outcome"] != "refused" || case["request"]["action"] != "pipeline_manifest" {
            continue;
        }
        let direct = ask(case["request"].clone());
        let answer = ask(
            json!({"action":"work_plugin_context","work_kind":"new","language":case["request"]["language"],
            "manifest":case["request"]}),
        );
        assert_eq!(answer["outcome"], "refused", "{}: {answer}", case["id"]);
        assert_eq!(answer["code"], case["code"], "{}: {answer}", case["id"]);
        assert_eq!(
            answer["reason"], direct["reason"],
            "{}: {answer}",
            case["id"]
        );
        seen += 1;
    }
    assert_eq!(seen, 6);
}
