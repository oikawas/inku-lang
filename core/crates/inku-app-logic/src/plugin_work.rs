//! Work-local plugin decisions and portable DDL, behind the existing JSON entry.

use std::collections::{BTreeMap, BTreeSet};

use inku_ddl::{MacroDefinition, SAIJIKI_ASSET_ID, SAIJIKI_V2_ASSET_ID, SAIJIKI_V3_ASSET_ID};
use serde_json::{Map, Value, json};

use crate::shipping_defaults::{Refused, refused};

type ResultValue = Result<Value, String>;

/// Why `work_plugin_context` stops: a field it names, answered as `invalid`,
/// or a refusal with its own code (`definition_missing`, or the refusal of
/// the manifest it builds, passed on with that refusal's code and reason).
struct ContextRefusal(Refused);

impl From<String> for ContextRefusal {
    fn from(reason: String) -> Self {
        Self(refused("invalid", reason))
    }
}

impl From<&str> for ContextRefusal {
    fn from(reason: &str) -> Self {
        Self(refused("invalid", reason))
    }
}

/// The diagnostic reasons the core gives an imported plugin definition that is
/// missing from, or differs from, the installed one. The hosts word both; see
/// `fixtures/pipeline-diagnostic-reasons.json`.
pub const IMPORTED_PLUGIN_NOT_INSTALLED: &str = "imported_plugin_not_installed";
pub const IMPORTED_PLUGIN_DIFFERS_FROM_INSTALLED: &str = "imported_plugin_differs_from_installed";

fn required<'a>(request: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    request
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| key.into())
}

fn array(value: &Value, key: &str) -> Result<Vec<Value>, String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.clone()),
        _ => Err(key.into()),
    }
}

fn definition(value: &Value) -> Result<MacroDefinition, String> {
    MacroDefinition::from_json(&value.to_string()).map_err(|_| "invalid_definition".into())
}

fn identity(value: &Value) -> Result<(String, String, String), String> {
    let definition = definition(value)?;
    let id = definition.identity().map_err(|_| "invalid_definition")?;
    Ok((
        id.qualified_name().into(),
        id.version().into(),
        id.full_digest_hex().into(),
    ))
}

fn catalog(input: &Value) -> ResultValue {
    let bytes = serde_json::to_vec(input).map_err(|_| "catalog")?;
    let output: Value = serde_json::from_slice(&crate::macro_catalog::resolve_macro_catalog(bytes))
        .map_err(|_| "catalog")?;
    if output.get("error").is_some() {
        return Err("invalid_catalog".into());
    }
    Ok(output)
}

// PERSIST-DDL-BODY-001 fixes this set; it intentionally excludes U+FEFF
// and Python's U+001C..U+001F, and never changes the selected text.
fn has_ddl_body(text: &str) -> bool {
    text.chars().any(|c| {
        !matches!(c,
        '\u{0009}'..='\u{000D}' | '\u{0020}' | '\u{0085}' | '\u{00A0}' | '\u{1680}' |
        '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
    })
}

fn ddl_origin(value: Option<&Value>) -> Result<Option<&str>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if value == "legacy_expanded" => Ok(Some(value)),
        _ => Err("invalid_ddl_source_origin".into()),
    }
}

fn select_ddl(file: &Value) -> Result<(Option<String>, Option<String>), String> {
    if !["ddl", "normalized_ddl", "expanded_ddl"]
        .iter()
        .any(|key| file.get(*key).is_some())
    {
        return Err("ddl_export_without_ddl".into());
    }
    let read = |name: &str| -> Result<Option<&str>, String> {
        match file.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            _ => Err(format!("invalid_ddl_text:{name}")),
        }
    };
    let ddl = read(if file.get("ddl").is_some() {
        "ddl"
    } else {
        "normalized_ddl"
    })?;
    let expanded = read("expanded_ddl")?;
    let origin = ddl_origin(file.get("ddl_source_origin"))?;
    if !ddl.is_some_and(has_ddl_body) && expanded.is_some_and(has_ddl_body) {
        Ok((expanded.map(str::to_owned), Some("legacy_expanded".into())))
    } else {
        Ok((ddl.map(str::to_owned), origin.map(str::to_owned)))
    }
}

fn ddl_export(request: &Map<String, Value>) -> ResultValue {
    let ddl = match request.get("ddl") {
        Some(value @ (Value::Null | Value::String(_))) => value,
        _ => return Err("ddl".into()),
    };
    let origin = ddl_origin(request.get("ddl_source_origin"))?;
    let language = required(request, "language")?;
    if !["ja", "en"].contains(&language) {
        return Err("language".into());
    }
    let definitions = array(&json!(request), "definitions")?;
    let summaries = array(&json!(request), "summaries")?;
    let locks = array(&json!(request), "locks")?;
    let mut seen = BTreeSet::new();
    let mut plugins = Vec::new();
    for (index, value) in definitions.into_iter().enumerate() {
        let Ok((name, version, _)) = identity(&value) else {
            continue;
        };
        if locks
            .iter()
            .any(|lock| lock["qualified_name"] == name && lock["version"] == version)
            && seen.insert((name, version))
        {
            plugins.push(json!({"definition":value,"note":summaries.get(index).and_then(Value::as_str).unwrap_or("")}));
        }
    }
    let mut file = json!({"schema":"inku.ddl-export.v2","saijiki":SAIJIKI_ASSET_ID,
        "language":language,"ddl":ddl,"plugins":plugins,"exported_from":request.get("exported_from").cloned().unwrap_or_else(||json!({}))});
    if let Some(origin) = origin {
        file["ddl_source_origin"] = json!(origin);
    }
    Ok(json!({"outcome":"ok","file":file}))
}

fn ddl_import(request: &Map<String, Value>) -> ResultValue {
    let text = required(request, "text")?;
    if text.len() > 4 * 1024 * 1024 {
        return Err("ddl_import_too_large".into());
    }
    let plain = || {
        let language = request
            .get("language")
            .and_then(Value::as_str)
            .filter(|s| ["ja", "en"].contains(s))
            .unwrap_or_else(|| {
                inku_ddl::resolve_instruction_language(text, Some("auto"), "ja")
                    .map(|language| language.as_str())
                    .unwrap_or("ja")
            });
        json!({"outcome":"ok","ddl":text,"ddl_source_origin":null,"language":language,"plugins":[],"names":[],"migrated_edits":null,
            "approximated_words":[],"approximated_definition_reference_count":0})
    };
    let Ok(file) = serde_json::from_str::<Value>(text) else {
        return Ok(plain());
    };
    if file["schema"] == "inku.ddl-export.v1" {
        return Err("ddl_export_requires_v2".into());
    }
    if file["schema"] != "inku.ddl-export.v2" && file["schema"] != "inku.history_item" {
        return Ok(plain());
    }
    let (mut ddl, origin) = select_ddl(&file)?;
    let fallback = request
        .get("language")
        .and_then(Value::as_str)
        .filter(|s| ["ja", "en"].contains(s))
        .unwrap_or("ja");
    let language = file["language"]
        .as_str()
        .filter(|s| ["ja", "en"].contains(s))
        .unwrap_or_else(|| {
            inku_ddl::resolve_instruction_language(
                ddl.as_deref().unwrap_or(""),
                Some("auto"),
                fallback,
            )
            .map(|lang| lang.as_str())
            .unwrap_or(fallback)
        });
    let mut plugins = array(&file, "plugins")?;
    if plugins.len() > 64 {
        return Err("ddl_export_too_many_plugins".into());
    }
    for item in &plugins {
        if !item["definition"].is_object() {
            return Err("ddl_export_invalid_plugin".into());
        }
    }
    let edition = match file.get("saijiki") {
        None => SAIJIKI_V2_ASSET_ID,
        Some(Value::String(s)) => s,
        _ => return Err("edition_unknown".into()),
    };
    let mut edits = Value::Null;
    let mut approximated_words = json!([]);
    let mut approximated_definition_reference_count = 0usize;
    if edition != SAIJIKI_ASSET_ID {
        let migrate: fn(Vec<u8>) -> Vec<u8> = match edition {
            SAIJIKI_V2_ASSET_ID => crate::saijiki_migration::migrate_saijiki_v2,
            SAIJIKI_V3_ASSET_ID => crate::saijiki_migration::migrate_saijiki_v3,
            inku_ddl::SAIJIKI_V4_ASSET_ID => crate::saijiki_migration::migrate_saijiki_v4,
            _ => return Err("edition_unknown".into()),
        };
        let definitions: Vec<Value> = plugins
            .iter()
            .map(|item| item["definition"].clone())
            .collect();
        let ask = |v: Value| -> ResultValue {
            serde_json::from_slice(&migrate(serde_json::to_vec(&v).map_err(|_| "migration")?))
                .map_err(|_| "migration".into())
        };
        let first = ask(json!({"definitions":definitions}))?;
        let entries = first["definitions"].as_array().ok_or("migration_refused")?;
        if first.get("error").is_some() || entries.len() != plugins.len() {
            return Err("migration_refused".into());
        }
        let mut locks = Vec::new();
        for entry in entries {
            if entry.get("error").is_some() {
                return Err("migration_refused".into());
            }
            locks.push(json!({"qualified_name":entry["qualified_name"],"version":entry["version"],"digest":entry["old_digest"]}));
        }
        let result = ask(
            json!({"definitions":definitions,"document":{"source":ddl.as_deref().unwrap_or(""),"language":language,"saijiki":edition,"macro_locks":locks}}),
        )?;
        if result.get("error").is_some() || result["document"].get("error").is_some() {
            return Err("migration_refused".into());
        }
        let migrated_ddl = result["document"]["document"]["source"]
            .as_str()
            .ok_or("migration_refused")?;
        if ddl.is_some() {
            ddl = Some(migrated_ddl.into());
        }
        edits = json!(
            result["document"]["edits"]
                .as_array()
                .ok_or("migration_refused")?
                .len()
        );
        let migrated = result["definitions"]
            .as_array()
            .ok_or("migration_refused")?;
        let recovered = result["document"]["recovered_definitions"]
            .as_array()
            .ok_or("migration_refused")?;
        approximated_words = result["document"]["approximated_words"].clone();
        if approximated_words.is_null() {
            approximated_words = json!([]);
        }
        if !approximated_words.is_array() {
            return Err("migration_refused".into());
        }
        approximated_definition_reference_count = migrated
            .iter()
            .chain(recovered)
            .map(|entry| entry["approximated_refs"].as_array().map_or(0, Vec::len))
            .sum();
        if migrated.len() != plugins.len() || migrated.len() + recovered.len() > 64 {
            return Err("migration_refused".into());
        }
        for (item, entry) in plugins.iter_mut().zip(migrated) {
            if entry.get("error").is_some()
                || !entry["definition"].is_object()
                || !entry["digest"].is_string()
            {
                return Err("migration_refused".into());
            }
            item["definition"] = entry["definition"].clone();
        }
        for entry in recovered {
            if entry.get("error").is_some()
                || !entry["definition"].is_object()
                || !entry["digest"].is_string()
            {
                return Err("migration_refused".into());
            }
            plugins.push(json!({"definition":entry["definition"],"note":""}));
        }
    }
    let mut candidates = Vec::new();
    for (i, item) in plugins.iter_mut().enumerate() {
        let note = item[if file["schema"] == "inku.history_item" {
            "summary"
        } else {
            "note"
        }]
        .as_str()
        .unwrap_or("")
        .to_owned();
        *item = json!({"definition":item["definition"],"note":note});
        candidates.push(json!({"source_id":format!("imported:{i}"),"definition_json":item["definition"].to_string(),"summary":note}));
    }
    let resolved = catalog(
        &json!({"maximum_entries":64,"language":language,"canonical":candidates,"legacy":[],"bundled_packages":[]}),
    )?;
    if resolved["entries"].as_array().map_or(0, Vec::len) != plugins.len()
        || resolved["diagnostics"]
            .as_array()
            .is_none_or(|v| v.iter().any(|d| d["disposition"] == "omitted"))
    {
        return Err("ddl_export_invalid_plugin".into());
    }
    let mut names = Vec::new();
    let lang = inku_ddl::resolve_instruction_language(
        ddl.as_deref().unwrap_or(""),
        Some("auto"),
        language,
    )
    .map_err(|_| "language")?;
    for item in &plugins {
        names.push(inku_pipeline::plugin_offer::primary_name(
            &definition(&item["definition"])?,
            lang,
        ));
    }
    Ok(
        json!({"outcome":"ok","ddl":ddl,"ddl_source_origin":origin,"language":language,"plugins":plugins,"names":names,"migrated_edits":edits,"approximated_words":approximated_words,"approximated_definition_reference_count":approximated_definition_reference_count}),
    )
}

fn work_plugin_context(request: &Map<String, Value>) -> Result<Value, ContextRefusal> {
    let kind = required(request, "work_kind")?;
    if kind == "saved"
        && request
            .get("context_bytes")
            .and_then(Value::as_str)
            .and_then(|bytes| serde_json::from_str::<Value>(bytes).ok())
            .is_some_and(|context| {
                context["schema"] == crate::saved_work::STORED_WORK_CONTEXT_SCHEMA
            })
    {
        return Err(ContextRefusal(refused(
            "definition_missing",
            "definition_missing",
        )));
    }
    let language = required(request, "language")?;
    if !["ja", "en"].contains(&language) {
        return Err("language".into());
    }
    let input = Value::Object(request.clone());
    let packages = array(&input, "packages")?;
    let imported = if kind == "new" {
        array(&input, "imported")?
    } else {
        Vec::new()
    };
    let disabled: BTreeSet<String> = array(&input, "disabled_packages")?
        .iter()
        .map(|x| {
            x.as_str()
                .map(str::to_owned)
                .ok_or("disabled_packages".to_owned())
        })
        .collect::<Result<_, _>>()?;
    let mut canonical = Vec::new();
    let mut bundled = Vec::new();
    for package in &packages {
        let id = package["id"].as_str().ok_or("package.id")?;
        if disabled.contains(id) {
            continue;
        }
        if package["bundled"].as_bool() == Some(true) {
            bundled.push(json!(id));
        }
        for (index, item) in array(package, "words")?.iter().enumerate() {
            canonical.push(json!({"source_id":format!("{id}:{index}"),"definition_json":item["definition"].to_string(),"summary":item["summary"].as_str().unwrap_or("")}));
        }
    }
    for id in crate::macro_catalog::BUNDLED_PACKAGE_IDS {
        if !disabled.contains(*id) && !bundled.iter().any(|v| v == id) {
            bundled.push(json!(id));
        }
    }
    let max = request
        .get("maximum_entries")
        .and_then(Value::as_u64)
        .unwrap_or(64);
    if max == 0 {
        return Err("maximum_entries".into());
    }
    let legacy = array(&input, "legacy")?;
    let base = json!({"maximum_entries":max,"language":language,"canonical":canonical,"legacy":legacy,"bundled_packages":bundled});
    let current = catalog(&base)?;
    let mut combined = base.clone();
    let mut candidates = Vec::new();
    for (i, item) in imported.iter().enumerate() {
        if !item["definition"].is_object() {
            return Err("invalid_import".into());
        }
        let (name, _, _) = identity(&item["definition"])?;
        let note = item["note"].as_str().unwrap_or("").trim();
        candidates.push(json!({"source_id":format!("imported:{i}"),"definition_json":item["definition"].to_string(),"summary":if note.is_empty() { &name } else { note }}));
    }
    candidates.extend(
        base["canonical"]
            .as_array()
            .ok_or("canonical")?
            .iter()
            .cloned(),
    );
    combined["canonical"] = json!(candidates);
    let resolved = if imported.is_empty() {
        current.clone()
    } else {
        catalog(&combined)?
    };
    let mut diagnostics = array(&resolved, "diagnostics")?;
    if diagnostics.iter().any(|item| {
        item["disposition"] == "omitted"
            && item["source_id"]
                .as_str()
                .is_some_and(|s| s.starts_with("imported:"))
    }) {
        return Err("imported_macro_catalog_incomplete".into());
    }
    let installed: BTreeMap<String, String> = array(&current, "entries")?
        .iter()
        .filter_map(|e| {
            Some((
                e["qualified_name"].as_str()?.into(),
                e["digest"].as_str()?.into(),
            ))
        })
        .collect();
    let imported_ids: BTreeMap<String, String> = array(&resolved, "entries")?
        .iter()
        .filter(|e| {
            e["source_id"]
                .as_str()
                .is_some_and(|s| s.starts_with("imported:"))
        })
        .filter_map(|e| {
            Some((
                e["qualified_name"].as_str()?.into(),
                e["digest"].as_str()?.into(),
            ))
        })
        .collect();
    diagnostics.retain(|d| {
        !(d["reason"] == "duplicate_qualified_name"
            && d["qualified_name"]
                .as_str()
                .is_some_and(|s| imported_ids.contains_key(s))
            && !d["source_id"]
                .as_str()
                .is_some_and(|s| s.starts_with("imported:")))
    });
    for (name, digest) in imported_ids {
        let reason = match installed.get(&name) {
            None => IMPORTED_PLUGIN_NOT_INSTALLED,
            Some(found) if found != &digest => IMPORTED_PLUGIN_DIFFERS_FROM_INSTALLED,
            _ => continue,
        };
        diagnostics.push(json!({"source_id":"imported","qualified_name":name,"disposition":"used","reason":reason,"warnings":[],"findings":[]}));
    }
    let stored = match kind {
        "new" => None,
        "legacy" => {
            let value: Value = serde_json::from_str(required(request, "legacy_bytes")?)
                .map_err(|_| "legacy_bytes")?;
            if !value.is_object() {
                return Err("legacy_bytes".into());
            }
            Some(value)
        }
        "saved" | "execution" => {
            let field = if kind == "execution" {
                "snapshot_bytes"
            } else {
                "context_bytes"
            };
            let value: Value =
                serde_json::from_str(required(request, field)?).map_err(|_| field.to_owned())?;
            Some(value)
        }
        _ => return Err("work_kind".into()),
    };
    let refreshed = kind == "new"
        || kind == "legacy"
        || request.get("draw_kind").and_then(Value::as_str) == Some("description");
    let (config, locks) = if refreshed {
        let entries = array(&resolved, "entries")?;
        let definitions: Vec<_> = entries.iter().map(|e| e["definition"].clone()).collect();
        let summaries: Vec<_> = entries.iter().map(|e| e["summary"].clone()).collect();
        let mut manifest = request
            .get("manifest")
            .and_then(Value::as_object)
            .cloned()
            .ok_or("manifest")?;
        manifest.insert("action".into(), json!("pipeline_manifest"));
        manifest.insert("definitions".into(), json!(definitions));
        manifest.insert("macro_summaries".into(), json!(summaries));
        if kind == "saved" || kind == "execution" {
            if manifest.get("kind").and_then(Value::as_str) != Some("description") {
                return Err("manifest.kind".into());
            }
            let stored = stored.as_ref().ok_or("context")?;
            let record = if kind == "execution" && stored.get("snapshot").is_some() {
                &stored["snapshot"]
            } else {
                stored
            };
            if !record["config"].is_object() {
                return Err("config".into());
            }
            let parent = manifest
                .entry("parent")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or("parent")?;
            parent.insert("config".into(), record["config"].clone());
        } else if kind == "legacy" {
            let metadata = &stored.as_ref().ok_or("legacy_bytes")?["metadata"];
            if let Some(canvas) = metadata["render_canvas_aspect_id"]
                .as_str()
                .or_else(|| metadata["render_canvas_aspect"].as_str())
            {
                manifest.insert("canvas_format_id".into(), json!(canvas));
            }
            if let Some(limits) = metadata.get("render_limits") {
                let limits = if let Some(text) = limits.as_str() {
                    serde_json::from_str(text).map_err(|_| "render_limits")?
                } else {
                    limits.clone()
                };
                if !limits.is_null() {
                    manifest.insert("limits".into(), limits);
                }
            }
        }
        let result = crate::pipeline_manifest::answer("pipeline_manifest", &manifest)
            .ok_or("manifest")?
            .map_err(ContextRefusal)?;
        (result["config"].clone(), array(&resolved, "locks")?)
    } else {
        let stored = stored.as_ref().ok_or("context")?;
        let record = if kind == "execution" && stored.get("snapshot").is_some() {
            &stored["snapshot"]
        } else {
            stored
        };
        if !record["config"].is_object() {
            return Err("config".into());
        }
        let locks = record["document"]
            .get("macro_locks")
            .filter(|v| !v.is_null())
            .or_else(|| {
                record
                    .get("macro_catalog")
                    .and_then(|c| c.get("definition_locks"))
            })
            .or_else(|| {
                stored
                    .get("context")
                    .and_then(|c| c.get("macro_catalog"))
                    .and_then(|c| c.get("definition_locks"))
            })
            .cloned()
            .unwrap_or_else(|| json!([]));
        (
            record["config"].clone(),
            locks.as_array().ok_or("locks")?.clone(),
        )
    };
    let work_language = match (kind, stored.as_ref()) {
        ("saved" | "execution", Some(value)) => {
            let record = if kind == "execution" && value.get("snapshot").is_some() {
                &value["snapshot"]
            } else {
                value
            };
            record["config"]["language"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(language)
        }
        ("legacy", Some(value)) => value["metadata"]["instruction_lang_resolved"]
            .as_str()
            .or_else(|| value["instruction_lang_resolved"].as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| config["language"].as_str().filter(|s| !s.is_empty()))
            .unwrap_or(language),
        _ => language,
    };
    let definitions = array(&config, "definitions")?;
    let summaries = array(&config, "macro_summaries")?;
    let mut locks = locks;
    for lock in &mut locks {
        let digest = lock["digest"].as_str().ok_or("lock.digest")?;
        if !digest.starts_with("sha256:") {
            lock["digest"] = json!(format!("sha256:{digest}"));
        }
    }
    let current_digests: BTreeMap<String, String> = array(&current, "locks")?
        .iter()
        .filter_map(|l| {
            Some((
                l["qualified_name"].as_str()?.into(),
                l["digest"].as_str()?.trim_start_matches("sha256:").into(),
            ))
        })
        .collect();
    let mut pictures = BTreeMap::new();
    for lock in &locks {
        if let (Some(name), Some(digest)) =
            (lock["qualified_name"].as_str(), lock["digest"].as_str())
        {
            pictures.insert(
                name.to_owned(),
                current_digests
                    .get(name)
                    .is_some_and(|d| d == digest.trim_start_matches("sha256:")),
            );
        }
    }
    let mut enabled = BTreeSet::new();
    let mut disabled_names = BTreeSet::new();
    let mut plugin_names = Vec::new();
    let bundled_catalog = catalog(
        &json!({"maximum_entries":64,"language":language,"canonical":[],"legacy":[],"bundled_packages":crate::macro_catalog::BUNDLED_PACKAGE_IDS}),
    )?;
    for entry in array(&bundled_catalog, "entries")? {
        let value = &entry["definition"];
        let def = definition(value)?;
        let (name, _, _) = identity(value)?;
        let package_id = entry["source_id"]
            .as_str()
            .and_then(|id| id.strip_prefix("bundled:"))
            .ok_or("bundled source")?;
        let active = !disabled.contains(package_id);
        if active {
            enabled.insert(name.clone());
        } else {
            disabled_names.insert(name.clone());
        }
        let (ja, en) = inku_pipeline::plugin_offer::visible_names(&def);
        for word in ja.into_iter().chain(en) {
            let normalized = inku_ddl::plugin_names::normalize_plugin_name(&word);
            if active {
                enabled.insert(normalized.clone());
            } else {
                disabled_names.insert(normalized.clone());
            }
            plugin_names.push(json!({"name":normalized,"qualified_name":name,"enabled":active}));
        }
    }
    for package in &packages {
        let id = package["id"].as_str().ok_or("package.id")?;
        if package["bundled"].as_bool() == Some(true) {
            continue;
        }
        let active = !disabled.contains(id);
        for item in array(package, "words")? {
            let value = &item["definition"];
            let definition = definition(value)?;
            let (name, _, _) = identity(value)?;
            if active {
                enabled.insert(name.clone());
            } else {
                disabled_names.insert(name.clone());
            }
            let (ja, en) = inku_pipeline::plugin_offer::visible_names(&definition);
            for word in ja.into_iter().chain(en) {
                let normalized = inku_ddl::plugin_names::normalize_plugin_name(&word);
                if active {
                    enabled.insert(normalized.clone());
                } else {
                    disabled_names.insert(normalized.clone());
                }
                plugin_names
                    .push(json!({"name":normalized,"qualified_name":name,"enabled":active}));
            }
        }
    }
    let lock_ids: BTreeSet<&str> = locks
        .iter()
        .filter_map(|l| l["qualified_name"].as_str())
        .collect();
    for value in &definitions {
        let def = definition(value)?;
        let (name, _, _) = identity(value)?;
        if !lock_ids.contains(name.as_str()) {
            continue;
        }
        enabled.insert(name.clone());
        let (ja, en) = inku_pipeline::plugin_offer::visible_names(&def);
        for word in ja.into_iter().chain(en) {
            plugin_names.push(json!({"name":word,"qualified_name":name,"enabled":true}));
        }
    }
    Ok(
        json!({"outcome":"ok","language":work_language,"definitions":definitions,"summaries":summaries,"locks":locks,"compiler":config["compiler"],"enabled":enabled,"disabled":disabled_names,"plugin_names":plugin_names,"diagnostics":diagnostics,"pictures_allowed":pictures}),
    )
}

fn migrate_ddl_v2_export(request: &Map<String, Value>) -> ResultValue {
    let source = required(request, "source")?;
    let language = required(request, "language")?;
    let edition = required(request, "saijiki")?;
    let migrate = match edition {
        "inku.saijiki.v2" => crate::saijiki_migration::migrate_saijiki_v2,
        "inku.saijiki.v3" => crate::saijiki_migration::migrate_saijiki_v3,
        "inku.saijiki.v4" => crate::saijiki_migration::migrate_saijiki_v4,
        _ => return Err("invalid_saijiki_edition".into()),
    };
    let plugins = array(&json!(request), "plugins")?;
    let definitions: Vec<Value> = plugins.iter().map(|p| p["definition"].clone()).collect();
    let call = |value: &Value| -> Value {
        serde_json::from_slice(&migrate(value.to_string().into_bytes())).unwrap_or(Value::Null)
    };
    let first_input = json!({"definitions": definitions});
    let first = call(&first_input);
    let mut journal = vec![json!({"kind":"definitions","input":first_input,"answer":first})];
    let entries = first["definitions"].as_array();
    let fail = |code: &str, journal: Vec<Value>| {
        Ok(json!({"outcome":"ok","error":code,"journal":journal}))
    };
    if first.get("error").is_some()
        || entries.is_none_or(|e| {
            e.len() != definitions.len()
                || e.iter().any(|v| !v.is_object() || v.get("error").is_some())
        })
    {
        return fail("invalid_export_definitions", journal);
    }
    let entries = entries.unwrap();
    if entries.iter().any(|e| !e["old_digest"].is_string()) {
        return fail("invalid_export_original_digest", journal);
    }
    let locks: Vec<Value> = entries.iter().map(|e| json!({"qualified_name":e["qualified_name"],"version":e["version"],"digest":e["old_digest"]})).collect();
    let input = json!({"document":{"source":source,"language":language,"macro_locks":locks,"saijiki":edition},"definitions":definitions});
    let result = call(&input);
    journal.push(json!({"kind":"document","input":input,"answer":result}));
    let document = &result["document"];
    let migrated = result["definitions"].as_array();
    if result.get("error").is_some()
        || !document.is_object()
        || document.get("error").is_some()
        || !document["document"].is_object()
        || migrated
            .is_none_or(|m| m.len() != plugins.len() || m.iter().any(|e| e.get("error").is_some()))
    {
        return fail("saijiki_export_migration_refused", journal);
    }
    let converted: Vec<Value> = migrated.unwrap().iter().zip(&plugins).map(|(m,p)| json!({"definition":m["definition"],"note":p.get("note").unwrap_or(&json!(""))})).collect();
    let edits = document["edits"].as_array().map_or(0, Vec::len);
    let mut response = json!({"ddl":document["document"]["source"],"plugins":converted,"edits":edits,"approximated_words":document.get("approximated_words").unwrap_or(&json!([]))});
    if request["include_details"] == true {
        for key in ["edits", "unassociated_tools", "unassociated_sweeps"] {
            let target = if key == "edits" { "edit_details" } else { key };
            response[target] = document.get(key).cloned().unwrap_or(json!([]));
        }
    }
    Ok(json!({"outcome":"ok","response":response,"journal":journal}))
}

/// The answer to one of the actions of this module. A refusal is `invalid`
/// with the field it names, unless it carries its own code.
pub(crate) fn answer(action: &str, request: &Map<String, Value>) -> Result<Value, Refused> {
    let invalid = |reason: String| refused("invalid", reason);
    match action {
        "work_plugin_context" => work_plugin_context(request).map_err(|refusal| refusal.0),
        "ddl_export" => ddl_export(request).map_err(invalid),
        "ddl_import" => ddl_import(request).map_err(invalid),
        "migrate_ddl_v2_export" => migrate_ddl_v2_export(request).map_err(invalid),
        _ => Err(invalid("action".into())),
    }
}

#[cfg(test)]
mod ddl_body_contract_tests {
    use super::has_ddl_body;
    use std::collections::HashSet;

    #[test]
    fn whitespace_matches_persistence_contract_for_every_unicode_scalar() {
        let contract: serde_json::Value =
            serde_json::from_str(include_str!("../../../../persistence/contract.json")).unwrap();
        let whitespace: HashSet<u32> = contract["ddl_body_whitespace_codepoints"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| u32::try_from(value.as_u64().unwrap()).unwrap())
            .collect();
        assert_eq!(
            whitespace.len(),
            contract["ddl_body_whitespace_codepoints"]
                .as_array()
                .unwrap()
                .len()
        );
        assert!(
            whitespace
                .iter()
                .all(|value| char::from_u32(*value).is_some())
        );
        for value in 0..=char::MAX as u32 {
            if let Some(ch) = char::from_u32(value) {
                let mut bytes = [0; 4];
                assert_eq!(
                    !has_ddl_body(ch.encode_utf8(&mut bytes)),
                    whitespace.contains(&value),
                    "U+{value:04X}"
                );
            }
        }
    }
}

#[cfg(test)]
mod diagnostic_reason_fixture_tests {
    use super::{IMPORTED_PLUGIN_DIFFERS_FROM_INSTALLED, IMPORTED_PLUGIN_NOT_INSTALLED};
    use std::collections::BTreeSet;
    use std::path::Path;

    fn rust_sources(dir: &Path, out: &mut String) {
        for entry in std::fs::read_dir(dir).expect("read source dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                rust_sources(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push_str(&std::fs::read_to_string(&path).expect("read source"));
                out.push('\n');
            }
        }
    }

    fn snake(name: &str) -> String {
        let mut out = String::new();
        for (index, ch) in name.chars().enumerate() {
            if ch.is_ascii_uppercase() {
                if index > 0 {
                    out.push('_');
                }
                out.push(ch.to_ascii_lowercase());
            } else {
                out.push(ch);
            }
        }
        out
    }

    /// The hosts word the diagnostic reasons the core gives; the shared fixture
    /// names every reason a host has copy for and the index fields their texts
    /// point at. Each must still be something the core produces: a string it
    /// writes, a serde name of one of its enum variants, or a field name.
    #[test]
    fn the_shared_diagnostic_fixture_names_only_what_the_core_produces() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../fixtures/pipeline-diagnostic-reasons.json"
        ))
        .expect("fixture parses");
        let reasons: Vec<&str> = fixture["reasons"]
            .as_array()
            .expect("reasons")
            .iter()
            .map(|value| value.as_str().expect("reason"))
            .collect();
        let fields: Vec<&str> = fixture["index_keys"]
            .as_array()
            .expect("index_keys")
            .iter()
            .map(|value| value["field"].as_str().expect("field"))
            .collect();
        assert_eq!(fields.len(), 7);
        assert_eq!(
            reasons.iter().collect::<BTreeSet<_>>().len(),
            reasons.len(),
            "reasons are unique"
        );

        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut source = String::new();
        for entry in std::fs::read_dir(&crates).expect("read crates") {
            let src = entry.expect("crate").path().join("src");
            if src.is_dir() {
                rust_sources(&src, &mut source);
            }
        }
        let tokens: BTreeSet<String> = source
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .filter(|token| !token.is_empty())
            .flat_map(|token| [token.to_owned(), snake(token)])
            .collect();
        for name in reasons.iter().chain(fields.iter()) {
            assert!(tokens.contains(*name), "the core never produces {name}");
        }

        for reason in [
            IMPORTED_PLUGIN_NOT_INSTALLED,
            IMPORTED_PLUGIN_DIFFERS_FROM_INSTALLED,
        ] {
            assert!(reasons.contains(&reason), "{reason}");
        }
    }
}
