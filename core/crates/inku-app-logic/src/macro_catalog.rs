//! Canonical MacroDefinition catalog boundary for host package discovery.

use std::{
    collections::{BTreeSet, VecDeque},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, OnceLock},
};

use inku_ddl::{
    LegacyImportOutcome, MacroDefinition, NATURE_LEAVES_V2_JSON, ResolvedInstructionLanguage,
};
use serde::{Deserialize, Serialize};

const CATALOG_RESOLUTION_SCHEMA: &str = "inku.macro-catalog-resolution.v1";
const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;
const NATURE_LEAVES: &str = "Nature.leaves";
pub(crate) const BUNDLED_PACKAGE_IDS: &[&str] = &[NATURE_LEAVES];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogInput {
    maximum_entries: usize,
    #[serde(default)]
    canonical: Vec<CanonicalCandidate>,
    #[serde(default)]
    legacy: Vec<LegacyCandidate>,
    #[serde(default)]
    bundled_packages: Vec<String>,
    #[serde(default = "default_language")]
    language: ResolvedInstructionLanguage,
}

fn default_language() -> ResolvedInstructionLanguage {
    ResolvedInstructionLanguage::En
}

/// A bundled package: its words with their notes, and each word prepared once.
struct BundledPackage {
    words: Vec<BundledEntry>,
    prepared: Vec<Arc<Prepared>>,
}

#[derive(Deserialize)]
struct BundledEntry {
    definition: serde_json::Value,
    note_ja: String,
    note_en: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CanonicalCandidate {
    source_id: String,
    definition_json: String,
    summary: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyCandidate {
    source_id: String,
    qualified_name: String,
}

#[derive(Serialize)]
struct CatalogOutput {
    schema: &'static str,
    entries: Vec<CatalogEntry>,
    locks: Vec<DefinitionLock>,
    diagnostics: Vec<CatalogDiagnostic>,
}

#[derive(Serialize)]
struct CatalogEntry {
    source_id: String,
    definition: serde_json::Value,
    summary: String,
    qualified_name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    version: String,
    digest: String,
}

#[derive(Serialize)]
struct DefinitionLock {
    qualified_name: String,
    version: String,
    digest: String,
}

#[derive(Serialize)]
struct CatalogDiagnostic {
    source_id: String,
    qualified_name: Option<String>,
    disposition: &'static str,
    reason: String,
    warnings: Vec<&'static str>,
    findings: Vec<DefinitionFinding>,
}

#[derive(Clone, Serialize)]
struct DefinitionFinding {
    code: String,
    path: String,
}

/// What one definition's text alone decides: its parse, identity, names and
/// canonical form. The same text always gives the same value, so the bundled
/// words keep theirs between calls.
#[derive(Clone)]
enum Prepared {
    Ready(Box<Ready>),
    Invalid(Vec<DefinitionFinding>),
}

#[derive(Clone)]
struct Ready {
    qualified_name: String,
    aliases: Vec<String>,
    visible: Vec<String>,
    is_v2: bool,
    version: String,
    digest: String,
    canonical: Result<serde_json::Value, ()>,
}

fn prepare(definition_json: &str) -> Prepared {
    let definition = match MacroDefinition::from_json(definition_json) {
        Ok(definition) => definition,
        Err(error) => {
            return Prepared::Invalid(vec![DefinitionFinding {
                code: error.code().to_owned(),
                path: format!("{}:{}:{}", error.path(), error.line(), error.column()),
            }]);
        }
    };
    let identity = match definition.identity() {
        Ok(identity) => identity,
        Err(validation) => {
            return Prepared::Invalid(
                validation
                    .diagnostics()
                    .iter()
                    .map(|finding| DefinitionFinding {
                        code: finding.code().to_owned(),
                        path: finding.path().to_owned(),
                    })
                    .collect(),
            );
        }
    };
    let aliases = definition.alias_qualified_names();
    let visible = if let Some(v2) = &definition.plugin_v2 {
        v2.names
            .ja
            .iter()
            .chain(&v2.names.en)
            .map(|name| inku_ddl::plugin_names::normalize_plugin_name(name))
            .collect::<Vec<_>>()
    } else {
        let (ja, en) =
            inku_ddl::plugin_names::v1_plugin_names(&definition.heading, &definition.aliases);
        ja.into_iter()
            .chain(en)
            .map(|name| inku_ddl::plugin_names::normalize_plugin_name(&name))
            .collect::<Vec<_>>()
    };
    Prepared::Ready(Box::new(Ready {
        qualified_name: identity.qualified_name().to_owned(),
        aliases,
        visible,
        is_v2: definition.plugin_v2.is_some(),
        version: identity.version().to_owned(),
        digest: identity.full_digest_hex().to_owned(),
        canonical: serde_json::from_slice(identity.canonical_json_bytes()).map_err(|_| ()),
    }))
}

/// Keep only a bounded number of small imported definitions. The raw bytes are
/// part of the key as well as their digest, so collisions cannot change an answer.
fn prepared_import(
    source_id: &str,
    language: ResolvedInstructionLanguage,
    text: &str,
) -> Arc<Prepared> {
    use sha2::{Digest, Sha256};
    const MAX_ENTRIES: usize = 64;
    const MAX_KEY_BYTES: usize = 64 * 1024;
    type Key = (String, String, [u8; 32], String);
    type Cache = VecDeque<(Key, Arc<Prepared>)>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    if source_id.len().saturating_add(text.len()) > MAX_KEY_BYTES {
        return Arc::new(prepare(text));
    }
    let key = (
        source_id.to_owned(),
        language.as_str().to_owned(),
        Sha256::digest(text.as_bytes()).into(),
        text.to_owned(),
    );
    let cache = CACHE.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Some(value) = cache
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .iter()
        .find(|(found, _)| *found == key)
        .map(|(_, value)| Arc::clone(value))
    {
        return value;
    }
    let value = Arc::new(prepare(text));
    let mut cache = cache.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(existing) = cache.iter().find(|(found, _)| *found == key) {
        return Arc::clone(&existing.1);
    }
    if cache.len() == MAX_ENTRIES {
        cache.pop_front();
    }
    cache.push_back((key, Arc::clone(&value)));
    value
}

fn bundled_nature_leaves() -> Option<&'static BundledPackage> {
    static PACKAGE: std::sync::OnceLock<Option<BundledPackage>> = std::sync::OnceLock::new();
    PACKAGE
        .get_or_init(|| {
            #[derive(Deserialize)]
            struct Raw {
                words: Vec<BundledEntry>,
            }
            let raw: Raw = serde_json::from_str(NATURE_LEAVES_V2_JSON).ok()?;
            let prepared = raw
                .words
                .iter()
                .map(|entry| Arc::new(prepare(&entry.definition.to_string())))
                .collect();
            Some(BundledPackage {
                words: raw.words,
                prepared,
            })
        })
        .as_ref()
}

fn omitted(
    source_id: String,
    qualified_name: Option<String>,
    reason: impl Into<String>,
    warnings: Vec<&'static str>,
    findings: Vec<DefinitionFinding>,
) -> CatalogDiagnostic {
    CatalogDiagnostic {
        source_id,
        qualified_name,
        disposition: "omitted",
        reason: reason.into(),
        warnings,
        findings,
    }
}

fn resolve(input_bytes: &[u8]) -> Result<CatalogOutput, ()> {
    if input_bytes.len() > MAX_INPUT_BYTES {
        return Err(());
    }
    let input: CatalogInput = serde_json::from_slice(input_bytes).map_err(|_| ())?;
    if input.maximum_entries == 0 {
        return Err(());
    }
    let mut entries = Vec::new();
    let mut locks = Vec::new();
    let mut diagnostics = Vec::new();
    let mut names = BTreeSet::new();
    let mut plugin_names = BTreeSet::new();
    let mut v2_names = BTreeSet::new();

    // Explicit installation definitions precede bundled editions. Both travel
    // through the same parser, validation, identity and resource boundary.
    let mut candidates: Vec<(String, Arc<Prepared>, String)> = Vec::new();
    for candidate in input.canonical {
        candidates.push((
            candidate.source_id.clone(),
            prepared_import(
                &candidate.source_id,
                input.language,
                &candidate.definition_json,
            ),
            candidate.summary,
        ));
    }
    for package_id in input.bundled_packages {
        let package: &'static BundledPackage = match package_id.as_str() {
            NATURE_LEAVES => bundled_nature_leaves().ok_or(())?,
            _ => {
                diagnostics.push(omitted(
                    package_id,
                    None,
                    "unknown_bundled_package",
                    vec![],
                    vec![],
                ));
                continue;
            }
        };
        for (entry, prepared) in package.words.iter().zip(&package.prepared) {
            candidates.push((
                format!("bundled:{package_id}"),
                Arc::clone(prepared),
                match input.language {
                    ResolvedInstructionLanguage::Ja => entry.note_ja.clone(),
                    ResolvedInstructionLanguage::En => entry.note_en.clone(),
                },
            ));
        }
    }

    for (source_id, prepared, summary) in candidates {
        let ready = match prepared.as_ref() {
            Prepared::Ready(ready) => ready,
            Prepared::Invalid(findings) => {
                diagnostics.push(omitted(
                    source_id,
                    None,
                    "invalid_canonical_definition",
                    vec![],
                    findings.clone(),
                ));
                continue;
            }
        };
        let qualified_name = ready.qualified_name.clone();
        let aliases = ready.aliases.clone();
        let visible = &ready.visible;
        let conflict = if ready.is_v2 {
            visible.iter().any(|name| plugin_names.contains(name))
        } else {
            visible.iter().any(|name| v2_names.contains(name))
        };
        // A canonical name and every alias share one namespace of visible
        // names: the first definition to claim any of them keeps it.
        if conflict
            || std::iter::once(&qualified_name)
                .chain(&aliases)
                .any(|name| names.contains(name))
            || !names.insert(qualified_name.clone())
        {
            diagnostics.push(omitted(
                source_id,
                Some(qualified_name),
                "duplicate_qualified_name",
                vec![],
                vec![],
            ));
            continue;
        }
        if entries.len() == input.maximum_entries {
            diagnostics.push(omitted(
                source_id,
                Some(qualified_name),
                "catalog_entry_limit",
                vec![],
                vec![],
            ));
            continue;
        }
        names.extend(aliases.iter().cloned());
        plugin_names.extend(visible.iter().cloned());
        if ready.is_v2 {
            v2_names.extend(visible.iter().cloned());
        }
        let version = ready.version.clone();
        let digest = ready.digest.clone();
        let canonical = ready.canonical.clone()?;
        locks.push(DefinitionLock {
            qualified_name: qualified_name.clone(),
            version: version.clone(),
            digest: digest.clone(),
        });
        entries.push(CatalogEntry {
            source_id,
            definition: canonical,
            summary,
            qualified_name,
            aliases,
            version,
            digest,
        });
    }

    for candidate in input.legacy {
        // A successfully loaded edition from the same package needs no legacy
        // warning. Unmigrated entries still receive their explicit omission.
        if entries.iter().any(|entry| {
            entry.qualified_name == candidate.qualified_name
                && entry.source_id == candidate.source_id
        }) {
            continue;
        }
        let reason = if locks
            .iter()
            .any(|lock| lock.qualified_name == candidate.qualified_name)
        {
            "legacy_definition_replaced_by_canonical"
        } else {
            "legacy_semantics_require_authored_canonical_definition"
        };
        let outcome = LegacyImportOutcome::omitted(&candidate.qualified_name, reason);
        let warnings = outcome
            .warnings()
            .iter()
            .map(|warning| warning.code())
            .collect();
        let (qualified_name, reason) = match outcome {
            LegacyImportOutcome::Omitted {
                qualified_name,
                reason,
                ..
            } => (qualified_name, reason),
            LegacyImportOutcome::Imported { .. } => unreachable!(),
        };
        diagnostics.push(omitted(
            candidate.source_id,
            Some(qualified_name),
            reason,
            warnings,
            vec![],
        ));
    }

    Ok(CatalogOutput {
        schema: CATALOG_RESOLUTION_SCHEMA,
        entries,
        locks,
        diagnostics,
    })
}

/// Validate and identify host-discovered definitions without interpreting a package DSL.
pub fn resolve_macro_catalog(input_bytes: Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(|| resolve(&input_bytes)))
        .ok()
        .and_then(Result::ok)
        .and_then(|output| serde_json::to_vec(&output).ok())
        .unwrap_or_else(|| {
            br#"{"schema":"inku.macro-catalog-resolution.v1","error":"invalid_macro_catalog_input"}"#
                .to_vec()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sha256_hex(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn imported_outputs_baseline_four_cases() {
        let definition = json!({"schema":"inku.macro-definition.v1","namespace":"Example","heading":"Quiet","aliases":[],"version":"1.0.0","parameters":{},"components":{},"body":[]}).to_string();
        let expected = [
            (
                533,
                "c98988437e83a3dbe7a95509d43f9279ddea71d408d81848b0b3c4231751a15f",
            ),
            (
                48364,
                "9b98e5a12e25dee9e2ccf516a75cf59164e0ce81b44744f143b9b4a92f9eb82d",
            ),
            (
                533,
                "c98988437e83a3dbe7a95509d43f9279ddea71d408d81848b0b3c4231751a15f",
            ),
            (
                48222,
                "640f46b5ea125a7f83f69f1c46eddc968fd22c163e77dfda5d3e95705cdbd36e",
            ),
        ];
        let mut index = 0;
        for language in ["ja", "en"] {
            for bundled in [false, true] {
                let packages = if bundled {
                    vec!["Nature.leaves"]
                } else {
                    vec![]
                };
                let input = json!({"maximum_entries":64,"language":language,"bundled_packages":packages,
                    "canonical":[{"source_id":"imported","definition_json":definition,"summary":"note"}]});
                let answer = resolve_macro_catalog(serde_json::to_vec(&input).unwrap());
                assert_eq!(
                    (answer.len(), sha256_hex(&answer).as_str()),
                    expected[index]
                );
                assert_eq!(
                    answer,
                    resolve_macro_catalog(serde_json::to_vec(&input).unwrap())
                );
                index += 1;
            }
        }
    }

    /// The answers' bytes (length and SHA-256), recorded before the bundled
    /// words were prepared once: ja and en, with and without the bundle, with
    /// definitions of the host's own that clash with it, a limit that cuts the
    /// bundle, an unknown package, a legacy entry and unreadable definitions.
    /// The same input is asked twice: a cache hit answers as a miss did.
    #[test]
    fn answers_keep_their_bytes_whatever_the_bundle_cache_holds() {
        let v1 = |namespace: &str, heading: &str, aliases: &[&str]| {
            json!({"schema":"inku.macro-definition.v1","namespace":namespace,"heading":heading,"aliases":aliases,"version":"1.0.0","parameters":{},"components":{},"body":[]}).to_string()
        };
        let first_bundled: serde_json::Value = serde_json::from_str(NATURE_LEAVES_V2_JSON).unwrap();
        let mut clash = first_bundled["words"][0]["definition"].clone();
        clash["version"] = json!("2.0.0");
        let mut renamed = first_bundled["words"][2]["definition"].clone();
        renamed["id"] = json!("RenamedOne");
        let inputs = [
            json!({"maximum_entries":64,"bundled_packages":["Nature.leaves"],"language":"ja"}),
            json!({"maximum_entries":64,"bundled_packages":["Nature.leaves"],"language":"en"}),
            json!({"maximum_entries":64,"bundled_packages":["Nature.leaves","Nature.leaves"]}),
            json!({"maximum_entries":64,"language":"ja","canonical":[
                {"source_id":"one","definition_json":v1("Nature","YoungLeaves",&["若葉"]),"summary":"a"},
                {"source_id":"two","definition_json":v1("Garden","若葉",&[]),"summary":"b"},
                {"source_id":"bad","definition_json":"{","summary":"c"}]}),
            json!({"maximum_entries":3,"bundled_packages":["Nature.leaves"],"language":"en","canonical":[
                {"source_id":"installation","definition_json":clash.to_string(),"summary":"Custom"},
                {"source_id":"renamed","definition_json":renamed.to_string(),"summary":"Renamed"}]}),
            json!({"maximum_entries":2,"bundled_packages":["Nature.leaves"],"language":"ja","canonical":[
                {"source_id":"installation","definition_json":v1("Example","Quiet",&[]),"summary":"q"}]}),
            json!({"maximum_entries":9,"bundled_packages":["Nowhere","Nature.leaves"],"language":"en",
                "legacy":[{"source_id":"bundled:Nature.leaves","qualified_name":"Nature.YoungLeaves"},
                          {"source_id":"old.md","qualified_name":"Nature.若葉"}]}),
        ];
        let expected = [
            (EXPECTED_LEN[0], EXPECTED_SHA[0]),
            (EXPECTED_LEN[1], EXPECTED_SHA[1]),
            (EXPECTED_LEN[2], EXPECTED_SHA[2]),
            (EXPECTED_LEN[3], EXPECTED_SHA[3]),
            (EXPECTED_LEN[4], EXPECTED_SHA[4]),
            (EXPECTED_LEN[5], EXPECTED_SHA[5]),
            (EXPECTED_LEN[6], EXPECTED_SHA[6]),
        ];
        for _ in 0..2 {
            for (index, input) in inputs.iter().enumerate() {
                let answer = resolve_macro_catalog(serde_json::to_vec(input).unwrap());
                assert_eq!(
                    (answer.len(), sha256_hex(&answer).as_str()),
                    expected[index],
                    "input {index}"
                );
            }
        }
    }

    const EXPECTED_LEN: [usize; 7] = [47915, 47773, 48928, 1201, 19505, 9204, 48101];
    const EXPECTED_SHA: [&str; 7] = [
        "ffcdaddaa277e2c9177b533bf421941af231a6b91e88847017ea978871df3cbb",
        "d4ddfd19de97fe9a9d231fb1aa1d9a68ec564c9a6743d16b260bba1726d87574",
        "57d1670af48989835443ab715c61bd3d8e32ad23d9100102c6ea95d9e529f5a2",
        "4846ebe783565f28d76d51858197d80332d6ce7bf308acfcc58742293a24d72f",
        "8d081540d26f011280df016fe70bf20048f5ec4c7d02efcc1cba9975ab10c2d2",
        "2c84da30b9fcb8876b9a539406ca9148db826031051b3b941b535cb2f40d3335",
        "23d567a48085712fbadc78f59e36bbb7d5e6fb8e73cb84382bc3bc280cd8d0f7",
    ];

    #[test]
    fn v2_name_conflicts_with_v1_but_two_v1_generated_names_can_coexist() {
        let v1 = |namespace: &str| json!({"schema":"inku.macro-definition.v1","namespace":namespace,"heading":"YoungLeaves","aliases":["若葉"],"version":"1.0.0","parameters":{},"components":{},"body":[]});
        let v2 = json!({"schema":"inku.macro-definition.v2","namespace":"Other","id":"Leaf","names":{"ja":["若葉"],"en":["new leaf"]},"kind":"scene","version":"1.0.0","parameters":{},"components":{},"body":[]});
        let output = resolve(
            &serde_json::to_vec(&json!({"maximum_entries":10,"canonical":[
                {"source_id":"one","definition_json":v1("Nature").to_string(),"summary":"a"},
                {"source_id":"two","definition_json":v1("Garden").to_string(),"summary":"b"},
                {"source_id":"three","definition_json":v2.to_string(),"summary":"c"}
            ]}))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(output.entries.len(), 2);
        assert_eq!(output.diagnostics.len(), 1);
        assert_eq!(output.diagnostics[0].reason, "duplicate_qualified_name");
    }

    #[test]
    fn an_alias_may_not_claim_a_name_another_definition_already_holds() {
        let definition = |heading: &str, aliases: &[&str]| {
            serde_json::json!({
                "schema": "inku.macro-definition.v1", "namespace": "Nature", "heading": heading,
                "aliases": aliases, "version": "1.0.0", "parameters": {}, "components": {}, "body": []
            })
            .to_string()
        };
        let output = resolve(
            &serde_json::to_vec(&json!({
                "maximum_entries": 64,
                "canonical": [
                    {"source_id": "a", "definition_json": definition("YoungLeaves", &["若葉"]), "summary": "a"},
                    {"source_id": "b", "definition_json": definition("若葉", &[]), "summary": "b"},
                    {"source_id": "c", "definition_json": definition("NewLeaves", &["若葉"]), "summary": "c"},
                    {"source_id": "d", "definition_json": definition("Buds", &["芽"]), "summary": "d"}
                ]
            }))
            .unwrap(),
        )
        .unwrap();
        let kept: Vec<_> = output
            .entries
            .iter()
            .map(|entry| entry.source_id.as_str())
            .collect();
        assert_eq!(kept, ["a", "d"]);
        assert_eq!(output.entries[0].aliases, ["Nature.若葉"]);
        assert!(
            output
                .diagnostics
                .iter()
                .all(|item| item.reason == "duplicate_qualified_name")
        );
        assert_eq!(output.diagnostics.len(), 2);
    }

    #[test]
    fn bundled_content_has_language_independent_locks_and_respects_explicit_precedence() {
        let ja = resolve(
            &serde_json::to_vec(&json!({
                "maximum_entries": 64, "bundled_packages": ["Nature.leaves"], "language": "ja"
            }))
            .unwrap(),
        )
        .unwrap();
        let en = resolve(
            &serde_json::to_vec(&json!({
                "maximum_entries": 64, "bundled_packages": ["Nature.leaves"], "language": "en"
            }))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(ja.entries.len(), 7);
        assert!(ja.diagnostics.is_empty());
        assert!(en.diagnostics.is_empty());
        assert_eq!(
            serde_json::to_value(&ja.locks).unwrap(),
            serde_json::to_value(&en.locks).unwrap()
        );
        assert_ne!(ja.entries[0].summary, en.entries[0].summary);
        let mut explicit = ja.entries[0].definition.clone();
        explicit["version"] = json!("2.0.0");
        let overridden = resolve(&serde_json::to_vec(&json!({
            "maximum_entries": 1, "bundled_packages": ["Nature.leaves"],
            "canonical": [{"source_id": "installation", "definition_json": explicit.to_string(), "summary": "Custom edition"}]
        })).unwrap()).unwrap();
        assert_eq!(overridden.entries.len(), 1);
        assert_eq!(overridden.entries[0].source_id, "installation");
        assert_eq!(overridden.locks[0].version, "2.0.0");
        assert_eq!(overridden.diagnostics[0].reason, "duplicate_qualified_name");
        assert_eq!(
            overridden
                .diagnostics
                .iter()
                .filter(|d| d.reason == "catalog_entry_limit")
                .count(),
            // Seven bundled Nature entries, one admitted by the limit of one.
            6
        );
    }

    #[test]
    fn canonical_definition_is_identified_and_legacy_entry_is_typed_omission() {
        let input = json!({
            "maximum_entries": 2,
            "canonical": [{
                "source_id": "manifest:quiet",
                "definition_json": json!({
                    "schema": "inku.macro-definition.v1",
                    "namespace": "Example",
                    "heading": "Quiet",
                    "version": "1.0.0",
                    "parameters": {},
                    "components": {},
                    "body": []
                }).to_string(),
                "summary": "Quiet mark"
            }],
            "legacy": [{
                "source_id": "nature-leaves.inku-plugin.md",
                "qualified_name": "Nature.若葉"
            }]
        });
        let output: serde_json::Value =
            serde_json::from_slice(&resolve_macro_catalog(serde_json::to_vec(&input).unwrap()))
                .unwrap();
        assert_eq!(output["entries"][0]["qualified_name"], "Example.Quiet");
        assert_eq!(output["locks"][0]["version"], "1.0.0");
        assert_eq!(
            output["diagnostics"][0],
            json!({
                "source_id": "nature-leaves.inku-plugin.md",
                "qualified_name": "Nature.若葉",
                "disposition": "omitted",
                "reason": "legacy_semantics_require_authored_canonical_definition",
                "warnings": ["legacy_plugin_format"],
                "findings": []
            })
        );
    }
}
