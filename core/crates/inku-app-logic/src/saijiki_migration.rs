//! Host entries for the one-time Saijiki migrations of a saved document and its definitions.
//!
//! A host passes one saved unit: a retired-edition visible document (v1, or v2 since the
//! touch reorganisation of 2026-10-31) and the Macro definitions its locks name, or
//! definitions alone. It gets the unit back in the current edition, with each lock moved
//! to its definition's new digest, and saves it over the old one (SPEC §3.3).
//!
//! A lock moves only to the definition it was saved with: the supplied definition whose
//! saved form has the lock's digest (`old_digest`), as the plugin-name migration checks. A
//! definition of the same name and version with another digest is another definition, and
//! the document is refused rather than rebound to it.
//!
//! A lock whose definition the host did not supply may name a built-in Nature leaf as an
//! earlier release shipped it (some old variations kept the lock without the definition).
//! Those earlier built-ins are kept here (`assets/nature-historical-definitions.json`, the
//! Server's table of 2026-10-31), and such a lock moves to one of them only when its saved
//! form has the lock's digest, as for a supplied one. A supplied definition is used first;
//! a name and version alone never choose one. The earlier built-ins a document's locks moved
//! to come back with the document (`recovered_definitions`, each in the shape of a
//! `definitions` entry), so a host that saves a work's definitions with it can save them.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

use inku_ddl::{
    InvalidDocumentStage, MacroDefinition, MacroLock, NormalizedDdlDocument, SAIJIKI_ASSET_ID,
    SAIJIKI_V1_MIGRATION_SCHEMA_ID, SAIJIKI_V2_ASSET_ID, SAIJIKI_V2_MIGRATION_SCHEMA_ID,
    SAIJIKI_V3_ASSET_ID, SAIJIKI_V3_MIGRATION_SCHEMA_ID, SaijikiDefinitionMigration,
    SaijikiDocumentMigration, SaijikiMigrationError, migrate_document_from_saijiki_v1,
    migrate_document_from_saijiki_v2, migrate_document_from_saijiki_v3,
    migrate_macro_definition_from_saijiki_v1, migrate_macro_definition_from_saijiki_v2,
    migrate_macro_definition_from_saijiki_v3,
};
use inku_pipeline::machine::{LockedDefinition, VisibleDocument};
use serde::Deserialize;
use serde_json::{Value, json};

const MAXIMUM_INPUT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MigrationInput {
    #[serde(default)]
    composition_seed: Option<u64>,
    #[serde(default)]
    canvas_aspect_id: Option<String>,
    #[serde(default)]
    document: Option<SavedDocument>,
    #[serde(default)]
    definitions: Vec<Value>,
}

/// A saved visible document of a retired edition. A v1 document has no edition field; a v2
/// document names `inku.saijiki.v2`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedDocument {
    source: String,
    language: inku_ddl::ResolvedInstructionLanguage,
    macro_locks: Vec<LockedDefinition>,
    #[serde(default)]
    saijiki: Option<String>,
}

/// The retired edition a host entry migrates from.
#[derive(Clone, Copy)]
enum Retired {
    V1,
    V2,
    V3,
    V4,
}

impl Retired {
    /// Every retired edition, oldest first, in the order of `inku_ddl::RETIRED_SAIJIKI_ASSET_IDS`.
    const ALL: [Self; 4] = [Self::V1, Self::V2, Self::V3, Self::V4];

    fn from_asset_id(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|retired| retired.asset_id() == id)
    }

    const fn schema(self) -> &'static str {
        match self {
            Self::V1 => SAIJIKI_V1_MIGRATION_SCHEMA_ID,
            Self::V2 => SAIJIKI_V2_MIGRATION_SCHEMA_ID,
            Self::V3 => SAIJIKI_V3_MIGRATION_SCHEMA_ID,
            Self::V4 => "inku.saijiki-v4-migration.v1",
        }
    }

    const fn asset_id(self) -> &'static str {
        match self {
            Self::V1 => inku_ddl::SAIJIKI_V1_ASSET_ID,
            Self::V2 => SAIJIKI_V2_ASSET_ID,
            Self::V3 => SAIJIKI_V3_ASSET_ID,
            Self::V4 => inku_ddl::SAIJIKI_V4_ASSET_ID,
        }
    }

    /// Whether a saved document's edition field names this edition.
    fn writes(self, saijiki: Option<&str>) -> bool {
        match self {
            Self::V1 => saijiki.is_none_or(|edition| edition == inku_ddl::SAIJIKI_V1_ASSET_ID),
            Self::V2 => saijiki == Some(SAIJIKI_V2_ASSET_ID),
            Self::V3 => saijiki == Some(SAIJIKI_V3_ASSET_ID),
            Self::V4 => saijiki == Some(inku_ddl::SAIJIKI_V4_ASSET_ID),
        }
    }

    fn migrate_document(
        self,
        document: &NormalizedDdlDocument,
    ) -> Result<SaijikiDocumentMigration, SaijikiMigrationError> {
        match self {
            Self::V1 => migrate_document_from_saijiki_v1(document),
            Self::V2 => migrate_document_from_saijiki_v2(document),
            Self::V3 => migrate_document_from_saijiki_v3(document),
            Self::V4 => Ok(SaijikiDocumentMigration {
                source: document.source().into(),
                edits: vec![],
                unassociated_sweeps: vec![],
                unassociated_tools: vec![],
                approximated_words: vec![],
            }),
        }
    }

    fn migrate_definition(
        self,
        definition: &Value,
    ) -> Result<SaijikiDefinitionMigration, SaijikiMigrationError> {
        match self {
            Self::V1 => migrate_macro_definition_from_saijiki_v1(definition),
            Self::V2 => migrate_macro_definition_from_saijiki_v2(definition),
            Self::V3 => migrate_macro_definition_from_saijiki_v3(definition),
            Self::V4 => {
                let typed = MacroDefinition::from_json(&definition.to_string())
                    .map_err(|_| SaijikiMigrationError::UnreadableDefinition)?;
                let identity = typed
                    .identity()
                    .map_err(|_| SaijikiMigrationError::UnreadableDefinition)?;
                Ok(SaijikiDefinitionMigration {
                    definition: definition.clone(),
                    identity,
                    changed: false,
                    unadjusted_thinness: vec![],
                    approximated_refs: vec![],
                })
            }
        }
    }
}

fn error_value(error: &SaijikiMigrationError) -> Value {
    serde_json::to_value(error).unwrap_or_else(|_| json!({"code": error.code()}))
}

/// One definition the host supplied, and its migration.
struct Supplied {
    /// The digest the definition's saved form is locked by (`sha256:<hex>`): its identity
    /// with its words spelled through the retired edition, before any rewrite. `None` when
    /// the saved form does not read as a definition of that edition.
    old_digest: Option<String>,
    migration: Result<SaijikiDefinitionMigration, SaijikiMigrationError>,
}

impl Supplied {
    fn new(retired: Retired, definition: &Value) -> Self {
        let old_digest = MacroDefinition::from_json(&definition.to_string())
            .ok()
            .and_then(|saved| {
                if matches!(retired, Retired::V4) {
                    saved.identity().ok()
                } else {
                    saved.identity_in_retired_saijiki(retired.asset_id())
                }
            })
            .map(|identity| format!("sha256:{}", identity.full_digest_hex()));
        Self {
            old_digest,
            migration: retired.migrate_definition(definition),
        }
    }
}

/// The built-in Nature leaves as earlier releases shipped them, with the digests the v1 and
/// v2 cores locked them by (`inku.saijiki-v3-historical-definitions.v1`).
const HISTORICAL_DEFINITIONS: &str = include_str!("../assets/nature-historical-definitions.json");

/// The earlier built-ins, read through the retired edition once per edition.
fn historical(retired: Retired) -> &'static [Supplied] {
    static V1: OnceLock<Vec<Supplied>> = OnceLock::new();
    static V2: OnceLock<Vec<Supplied>> = OnceLock::new();
    static V3: OnceLock<Vec<Supplied>> = OnceLock::new();
    let cell = match retired {
        Retired::V1 => &V1,
        Retired::V2 => &V2,
        Retired::V3 => &V3,
        Retired::V4 => return &[],
    };
    cell.get_or_init(|| {
        let table: Value = serde_json::from_str(HISTORICAL_DEFINITIONS).unwrap_or(Value::Null);
        table["definitions"]
            .as_array()
            .map(|definitions| {
                definitions
                    .iter()
                    .map(|definition| Supplied::new(retired, definition))
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// The migrated definition a lock was saved with: among `candidates`, one of the lock's name
/// and version whose saved form has the lock's digest.
fn saved_with<'a>(
    candidates: &'a [Supplied],
    lock: &LockedDefinition,
) -> Option<&'a SaijikiDefinitionMigration> {
    candidates.iter().find_map(|supplied| {
        let migration = supplied.migration.as_ref().ok()?;
        (migration.identity.qualified_name() == lock.qualified_name
            && migration.identity.version() == lock.version
            && supplied.old_digest.as_deref() == Some(lock.digest.as_str()))
        .then_some(migration)
    })
}

fn definition_value(old_digest: Option<&str>, migration: &SaijikiDefinitionMigration) -> Value {
    json!({
        "definition": migration.definition,
        "qualified_name": migration.identity.qualified_name(),
        "version": migration.identity.version(),
        "old_digest": old_digest,
        "digest": format!("sha256:{}", migration.identity.full_digest_hex()),
        "changed": migration.changed,
        "unadjusted_thinness": migration.unadjusted_thinness,
        "approximated_refs": migration.approximated_refs,
    })
}

fn migrate_document(
    retired: Retired,
    document: SavedDocument,
    definitions: &[Supplied],
    seed: Option<u64>,
    canvas: &str,
) -> Value {
    if !retired.writes(document.saijiki.as_deref()) {
        return json!({"error": {"code": "other_edition", "saijiki": document.saijiki}});
    }
    let v1 = document
        .macro_locks
        .iter()
        .enumerate()
        .map(|(index, lock)| {
            MacroLock::new(&lock.qualified_name, &lock.version, &lock.digest)
                .and_then(|macro_lock| macro_lock.with_aliases(lock.aliases.iter().cloned()))
                .map_err(|diagnostic| InvalidDocumentStage::V1Locks {
                    lock: index,
                    cause: diagnostic.code(),
                })
        })
        .collect::<Result<Vec<_>, _>>()
        .and_then(|v1_locks| {
            NormalizedDdlDocument::new(document.source, document.language, v1_locks).map_err(
                |diagnostic| InvalidDocumentStage::V1Document {
                    cause: diagnostic.code(),
                },
            )
        });
    let v1 = match v1 {
        Ok(v1) => v1,
        Err(stage) => {
            return json!({"error": error_value(&SaijikiMigrationError::InvalidDocument(stage))});
        }
    };
    // Each lock moves to the migrated definition it was saved with: a supplied definition of
    // the same name and version whose saved form has the lock's digest, or else an earlier
    // built-in with that digest.
    let mut locks = Vec::new();
    // The earlier built-ins a lock moved to: the host saves them with the work, as it saves
    // the supplied ones from `definitions`.
    let mut recovered = Vec::new();
    let mut defs = vec![];
    for lock in &document.macro_locks {
        let Some(migrated) = saved_with(definitions, lock).or_else(|| {
            let built_in = saved_with(historical(retired), lock)?;
            let value = definition_value(Some(lock.digest.as_str()), built_in);
            if !recovered.contains(&value) {
                recovered.push(value);
            }
            Some(built_in)
        }) else {
            let named = definitions
                .iter()
                .filter(|supplied| {
                    supplied.migration.as_ref().is_ok_and(|migration| {
                        migration.identity.qualified_name() == lock.qualified_name
                            && migration.identity.version() == lock.version
                    })
                })
                .map(|supplied| supplied.old_digest.as_deref())
                .collect::<Vec<_>>();
            if named.is_empty() {
                return json!({"error": {"code": "definition_not_supplied",
                    "qualified_name": lock.qualified_name, "version": lock.version}});
            }
            return json!({"error": {"code": "lock_digest_mismatch",
                "qualified_name": lock.qualified_name, "version": lock.version,
                "lock_digest": lock.digest, "old_digests": named}});
        };
        if let Ok(def) = MacroDefinition::from_json(&migrated.definition.to_string()) {
            defs.push(def);
        }
        locks.push(LockedDefinition {
            qualified_name: lock.qualified_name.clone(),
            version: lock.version.clone(),
            digest: format!("sha256:{}", migrated.identity.full_digest_hex()),
            aliases: lock.aliases.clone(),
        });
    }
    match retired.migrate_document(&v1) {
        Ok(migration) => {
            let Ok(palette) = inku_render::palette::work_palette_context(
                &Default::default(),
                seed.map(i128::from),
                Some("default"),
                inku_score::Color::White,
            ) else {
                return json!({"error":{"code":"invalid_palette"}});
            };
            let Ok(ctx) = inku_ddl::ScoreLoweringContext::resolve_with_palette(
                canvas,
                inku_score::Color::White,
                palette,
            ) else {
                return json!({"error":{"code":"unknown_canvas"}});
            };
            let Ok(v4) = NormalizedDdlDocument::new(
                migration.source,
                document.language,
                locks
                    .iter()
                    .map(|l| {
                        MacroLock::new(&l.qualified_name, &l.version, &l.digest)
                            .and_then(|m| m.with_aliases(l.aliases.clone()))
                            .expect("validated migrated lock")
                    })
                    .collect(),
            ) else {
                return json!({"error":{"code":"invalid_document"}});
            };
            let result = inku_ddl::migrate_document_from_saijiki_v4(&v4, &defs, seed, ctx);
            // A new quote on an old document must not suppress its seed-only
            // redraw. Pre-existing quoted works retain the missing-record rule.
            let phrases = inku_ddl::numeric_range::placement_phrase::phrases;
            let legacy_redraw = result.source != v4.source()
                && phrases(&result.source, document.language).any(|p| !p.angle)
                && !phrases(v4.source(), document.language).any(|p| !p.angle);
            json!({
                "migration":{"class":result.class,"reason":result.reason,"targets":result.targets,"legacy_redraw":legacy_redraw},
                "document": VisibleDocument {
                    source: result.source,
                    language: document.language,
                    macro_locks: locks,
                    saijiki: SAIJIKI_ASSET_ID.to_owned(),
                },
                "edits": migration.edits,
                "unassociated_sweeps": migration.unassociated_sweeps,
                "unassociated_tools": migration.unassociated_tools,
                "approximated_words": migration.approximated_words,
                "recovered_definitions": recovered,
            })
        }
        Err(error) => json!({"error": error_value(&error)}),
    }
}

fn migrate(retired: Retired, input_bytes: &[u8]) -> Option<Value> {
    if input_bytes.len() > MAXIMUM_INPUT_BYTES {
        return None;
    }
    let input: MigrationInput = serde_json::from_slice(input_bytes).ok()?;
    let definitions = input
        .definitions
        .iter()
        .map(|definition| Supplied::new(retired, definition))
        .collect::<Vec<_>>();
    let document = input.document.map(|document| {
        migrate_document(
            retired,
            document,
            &definitions,
            input.composition_seed,
            input.canvas_aspect_id.as_deref().unwrap_or("square"),
        )
    });
    Some(json!({
        "schema": retired.schema(),
        "saijiki": SAIJIKI_ASSET_ID,
        "document": document,
        "definitions": definitions
            .iter()
            .map(|supplied| match &supplied.migration {
                Ok(migration) => definition_value(supplied.old_digest.as_deref(), migration),
                Err(error) => json!({"error": error_value(error)}),
            })
            .collect::<Vec<_>>(),
    }))
}

fn migrate_bytes(retired: Retired, input_bytes: &[u8]) -> Vec<u8> {
    let answer = |error: &str| {
        format!(r#"{{"schema":"{}","error":"{error}"}}"#, retired.schema()).into_bytes()
    };
    // A panic is a core fault, which a host must tell from an unreadable input.
    let output = match catch_unwind(AssertUnwindSafe(|| migrate(retired, input_bytes))) {
        Ok(output) => output,
        Err(_) => return answer("internal_invariant"),
    };
    output
        .and_then(|output| serde_json::to_vec(&output).ok())
        .unwrap_or_else(|| answer("invalid_saijiki_migration_input"))
}

/// Migrate one saved Saijiki v1 unit (a document and its definitions) to the current edition.
pub fn migrate_saijiki_v1(input_bytes: Vec<u8>) -> Vec<u8> {
    migrate_bytes(Retired::V1, &input_bytes)
}

/// Migrate one saved Saijiki v2 unit (a document and its definitions) to the current edition
/// (the touch reorganisation of 2026-10-31, PLAN-PRODUCT §3.3). The output has the v1 entry's
/// shape, with the spans of tools whose thinness could not follow (`unassociated_tools`) and,
/// per definition, the emits whose thinness could not follow (`unadjusted_thinness`). Both
/// entries give each definition the digest its saved form is locked by (`old_digest`), and
/// refuse a document whose lock names a supplied definition by another digest
/// (`lock_digest_mismatch`).
pub fn migrate_saijiki_v2(input_bytes: Vec<u8>) -> Vec<u8> {
    migrate_bytes(Retired::V2, &input_bytes)
}

/// Migrate one saved Saijiki v3 unit (a document and its definitions) to the current edition
/// (Saijiki v4, 2026-11-17). The output has the v2 entry's shape.
pub fn migrate_saijiki_v3(input_bytes: Vec<u8>) -> Vec<u8> {
    migrate_bytes(Retired::V3, &input_bytes)
}
/// Migrate one saved v4 unit. The host carries migration.targets and the
/// one-shot placement state with the work independently of placement records.
pub fn migrate_saijiki_v4(input_bytes: Vec<u8>) -> Vec<u8> {
    migrate_bytes(Retired::V4, &input_bytes)
}

/// The host entry that migrates a document written with the retired edition `id`, or none
/// when `id` names no retired edition. Every dispatch on an edition identity goes through this.
pub(crate) fn migrator_for_edition(id: &str) -> Option<fn(Vec<u8>) -> Vec<u8>> {
    Some(match Retired::from_asset_id(id)? {
        Retired::V1 => migrate_saijiki_v1,
        Retired::V2 => migrate_saijiki_v2,
        Retired::V3 => migrate_saijiki_v3,
        Retired::V4 => migrate_saijiki_v4,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_editions_match_the_ddl_list() {
        let ids: Vec<&str> = Retired::ALL
            .iter()
            .map(|retired| retired.asset_id())
            .collect();
        assert_eq!(ids, inku_ddl::RETIRED_SAIJIKI_ASSET_IDS);
        for id in inku_ddl::RETIRED_SAIJIKI_ASSET_IDS {
            assert!(migrator_for_edition(id).is_some(), "{id}");
            assert_eq!(
                inku_ddl::saijiki_edition_status(id),
                Some(inku_ddl::SaijikiEditionStatus::Retired)
            );
        }
        assert!(migrator_for_edition(inku_ddl::SAIJIKI_ASSET_ID).is_none());
        assert!(migrator_for_edition("inku.saijiki.v6").is_none());
        assert!(migrator_for_edition("").is_none());
    }

    const PACKAGE_1_0: &str =
        include_str!("../../inku-ddl/tests/fixtures/nature-leaves-1.0-package.json");

    #[test]
    fn a_saved_unit_comes_back_in_the_current_edition_with_its_locks_moved() {
        let package: Value = serde_json::from_str(PACKAGE_1_0).unwrap();
        let definition = package["entries"][0]["definition"].clone();
        let name = format!(
            "{}.{}",
            definition["namespace"].as_str().unwrap(),
            definition["heading"].as_str().unwrap()
        );
        let version = definition["version"].as_str().unwrap().to_owned();
        // The digest the v1 core (7ba01022) locked this 若葉 1.0.1 by.
        let v1_digest =
            "sha256:82ffc5c348a82ba927b315acaaa5ce4bc4c3998e2497deecd91535fb3005c8f4".to_owned();
        let output: Value = serde_json::from_slice(&migrate_saijiki_v1(
            serde_json::to_vec(&json!({
                "document": {
                    "source": format!("{name}。薄墨の円を中央に置く。"),
                    "language": "ja",
                    "macro_locks": [{"qualified_name": name, "version": version, "digest": v1_digest}]
                },
                "definitions": [definition]
            }))
            .unwrap(),
        ))
        .unwrap();
        assert_eq!(output["schema"], SAIJIKI_V1_MIGRATION_SCHEMA_ID);
        assert_eq!(output["saijiki"], SAIJIKI_ASSET_ID);
        let migrated = &output["definitions"][0];
        assert_eq!(migrated["changed"], true);
        assert_eq!(migrated["version"], version.as_str());
        let document: VisibleDocument =
            serde_json::from_value(output["document"]["document"].clone()).unwrap();
        assert_eq!(document.saijiki, SAIJIKI_ASSET_ID);
        assert_eq!(
            document.source,
            format!("{name}。薄い刷きの円を「中心」（横1/3〜2/3、縦1/3〜2/3）に置く。")
        );
        assert_eq!(
            document.macro_locks[0].digest,
            migrated["digest"].as_str().unwrap()
        );
        assert_ne!(document.macro_locks[0].digest, v1_digest);
        // The migrated unit is read by the current pipeline without a further migration.
        document.document().unwrap();
    }

    /// Change the first exact decimal, so the definition keeps its name and version but is
    /// another definition.
    fn edit_first_decimal(value: &mut Value) -> bool {
        match value {
            Value::Object(object) if object.get("expr") == Some(&json!("exact_decimal")) => {
                object.insert("value".to_owned(), json!("0.123"));
                true
            }
            Value::Object(object) => object.values_mut().any(edit_first_decimal),
            Value::Array(items) => items.iter_mut().any(edit_first_decimal),
            _ => false,
        }
    }

    #[test]
    fn a_lock_moves_only_from_the_digest_its_definition_was_saved_with() {
        // The digest the v2 core (main 783fd7a81, render engine 94) locked 下草 1.0.0 by.
        const SAVED: &str =
            "sha256:88046b24987a2600eeb8b985f36bc15222202a5758a0f4a7638e514dd6af2aea";
        let package: Value = serde_json::from_str(PACKAGE_1_0).unwrap();
        let undergrowth = package["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["definition"].clone())
            .find(|definition| definition["heading"] == "下草")
            .unwrap();
        let migrate = |digest: &str, definitions: &[&Value]| -> Value {
            serde_json::from_slice(&migrate_saijiki_v2(
                serde_json::to_vec(&json!({
                    "document": {
                        "source": "黒い太筆の線を引く。",
                        "language": "ja",
                        "saijiki": SAIJIKI_V2_ASSET_ID,
                        "macro_locks": [{"qualified_name": "Nature.下草", "version": "1.0.0",
                            "digest": digest}]
                    },
                    "definitions": definitions
                }))
                .unwrap(),
            ))
            .unwrap()
        };

        let moved = migrate(SAVED, &[&undergrowth]);
        assert_eq!(moved["definitions"][0]["old_digest"], SAVED);
        let document: VisibleDocument =
            serde_json::from_value(moved["document"]["document"].clone()).unwrap();
        assert_eq!(document.source, "黒い太いガッシュの線を引く。");
        assert_eq!(
            document.macro_locks[0].digest,
            moved["definitions"][0]["digest"].as_str().unwrap()
        );
        assert_ne!(document.macro_locks[0].digest, SAVED);

        // A lock with another digest names another definition: the document is refused,
        // not rebound to the supplied one (the Server's report of 2026-10-31).
        let zeros = format!("sha256:{}", "0".repeat(64));
        assert_eq!(
            migrate(&zeros, &[&undergrowth])["document"]["error"],
            json!({"code": "lock_digest_mismatch", "qualified_name": "Nature.下草",
                "version": "1.0.0", "lock_digest": zeros, "old_digests": [SAVED]})
        );

        // Of two supplied definitions with the lock's name and version, the lock moves to
        // the one it was saved with, whichever comes first.
        let mut edited = undergrowth.clone();
        assert!(edit_first_decimal(&mut edited));
        for definitions in [[&edited, &undergrowth], [&undergrowth, &edited]] {
            let output = migrate(SAVED, &definitions);
            let saved = output["definitions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|definition| definition["old_digest"] == SAVED)
                .unwrap();
            assert_eq!(
                output["document"]["document"]["macro_locks"][0]["digest"],
                saved["digest"]
            );
            assert_eq!(
                output["definitions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|definition| definition["old_digest"] == SAVED)
                    .count(),
                1
            );
        }
    }

    #[test]
    fn the_earlier_built_ins_are_the_servers_table_and_reproduce_its_digests() {
        use sha2::{Digest, Sha256};
        // The same bytes the Server pins (`saijiki_v3_migration._historic_nature_definitions`).
        assert_eq!(
            Sha256::digest(HISTORICAL_DEFINITIONS.as_bytes())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
            "ee0458950424483d6078b34452891baece5b6c410f6a1bc36ef8869cb4e0d636"
        );
        let table: Value = serde_json::from_str(HISTORICAL_DEFINITIONS).unwrap();
        assert_eq!(table["schema"], "inku.saijiki-v3-historical-definitions.v1");
        let entries = table["original_locks"].as_array().unwrap();
        assert_eq!(entries.len(), 20);
        assert_eq!(historical(Retired::V1).len(), 20);
        assert_eq!(historical(Retired::V2).len(), 20);
        // A digest the table lists is one a definition of the table is saved with, read
        // through v1 or v2, but for two: 2.1.0 of FallenLeaves and Undergrowth also shipped
        // as another definition under the same version, which the table does not hold. A
        // lock by those digests is refused (`lock_digest_mismatch`), as on the Server.
        let mut digests = 0;
        let mut unreproduced = Vec::new();
        for entry in entries {
            for digest in entry["digests"].as_array().unwrap() {
                let lock = LockedDefinition {
                    qualified_name: entry["qualified_name"].as_str().unwrap().to_owned(),
                    version: entry["version"].as_str().unwrap().to_owned(),
                    digest: digest.as_str().unwrap().to_owned(),
                    aliases: Vec::new(),
                };
                if saved_with(historical(Retired::V1), &lock).is_none()
                    && saved_with(historical(Retired::V2), &lock).is_none()
                {
                    unreproduced.push(format!("{} {}", lock.qualified_name, &lock.digest[..13]));
                }
                digests += 1;
            }
        }
        assert_eq!(digests, 22);
        assert_eq!(
            unreproduced,
            [
                "Nature.FallenLeaves sha256:e3a829",
                "Nature.Undergrowth sha256:0f3702"
            ]
        );
        for retired in [Retired::V1, Retired::V2] {
            assert!(
                historical(retired)
                    .iter()
                    .all(|supplied| supplied.migration.is_ok())
            );
        }
    }

    #[test]
    fn a_lock_without_its_definition_moves_to_the_earlier_built_in_it_was_saved_with() {
        // The digests the v2 core (783fd7a81) locked 下草 1.0.0 by and the v1 core (7ba01022)
        // locked 若葉 1.0.1 by; neither definition is supplied.
        const UNDERGROWTH: &str =
            "sha256:88046b24987a2600eeb8b985f36bc15222202a5758a0f4a7638e514dd6af2aea";
        const YOUNG_LEAVES: &str =
            "sha256:82ffc5c348a82ba927b315acaaa5ce4bc4c3998e2497deecd91535fb3005c8f4";
        let package: Value = serde_json::from_str(PACKAGE_1_0).unwrap();
        let supplied = |heading: &str| {
            package["entries"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| entry["definition"].clone())
                .find(|definition| definition["heading"] == heading)
                .unwrap()
        };
        let cases = [
            (
                migrate_saijiki_v2 as fn(Vec<u8>) -> Vec<u8>,
                json!(SAIJIKI_V2_ASSET_ID),
                "Nature.下草",
                "1.0.0",
                UNDERGROWTH,
                supplied("下草"),
            ),
            (
                migrate_saijiki_v1,
                Value::Null,
                "Nature.若葉",
                "1.0.1",
                YOUNG_LEAVES,
                supplied("若葉"),
            ),
        ];
        for (entry, saijiki, name, version, digest, definition) in cases {
            let unit = |definitions: Vec<Value>| -> Value {
                let mut document = json!({
                    "source": format!("{name}。黒い太筆の線を引く。"),
                    "language": "ja",
                    "macro_locks": [{"qualified_name": name, "version": version,
                        "digest": digest}]
                });
                if !saijiki.is_null() {
                    document["saijiki"] = saijiki.clone();
                }
                serde_json::from_slice(&entry(
                    serde_json::to_vec(&json!({"document": document, "definitions": definitions}))
                        .unwrap(),
                ))
                .unwrap()
            };
            // The lock moves as it would with its definition supplied, and the migrated
            // definition comes back with the document for the host to save with the work.
            let with = unit(vec![definition.clone()]);
            let without = unit(Vec::new());
            assert_eq!(without["definitions"], json!([]), "{name}");
            assert_eq!(
                with["document"]["recovered_definitions"],
                json!([]),
                "{name}"
            );
            assert_eq!(
                without["document"]["recovered_definitions"], with["definitions"],
                "{name}"
            );
            assert_eq!(
                without["document"]["document"], with["document"]["document"],
                "{name}"
            );
            assert_eq!(
                without["document"]["document"]["macro_locks"][0]["digest"],
                with["definitions"][0]["digest"],
                "{name}"
            );
            // A supplied definition of the same name and version saved with another digest
            // does not hide the earlier built-in the lock names.
            let mut edited = definition.clone();
            assert!(edit_first_decimal(&mut edited));
            assert_eq!(
                unit(vec![edited])["document"]["document"],
                with["document"]["document"],
                "{name}"
            );
        }
    }

    #[test]
    fn a_lock_without_its_definition_is_not_moved_silently() {
        let output: Value = serde_json::from_slice(&migrate_saijiki_v1(
            serde_json::to_vec(&json!({
                "document": {
                    "source": "Nature.若葉。",
                    "language": "ja",
                    "macro_locks": [{"qualified_name": "Nature.YoungLeaves", "version": "1.0.0",
                        "digest": format!("sha256:{}", "0".repeat(64))}]
                }
            }))
            .unwrap(),
        ))
        .unwrap();
        assert_eq!(
            output["document"]["error"]["code"],
            "definition_not_supplied"
        );
        assert_eq!(
            migrate_saijiki_v1(b"{}".to_vec()),
            serde_json::to_vec(&json!({
                "schema": SAIJIKI_V1_MIGRATION_SCHEMA_ID,
                "saijiki": SAIJIKI_ASSET_ID,
                "document": null,
                "definitions": []
            }))
            .unwrap()
        );
        assert!(
            String::from_utf8(migrate_saijiki_v1(b"not json".to_vec()))
                .unwrap()
                .contains("invalid_saijiki_migration_input")
        );
    }

    #[test]
    fn an_invalid_document_says_where_it_stopped_and_why() {
        let package: Value = serde_json::from_str(PACKAGE_1_0).unwrap();
        let definition = package["entries"][0]["definition"].clone();
        let lock = json!({
            "qualified_name": format!(
                "{}.{}",
                definition["namespace"].as_str().unwrap(),
                definition["heading"].as_str().unwrap()
            ),
            "version": definition["version"],
            "digest": format!("sha256:{}", "0".repeat(64)),
        });
        let mut unreadable = lock.clone();
        unreadable["digest"] = json!("sha256:0");
        let refusal = |macro_locks: Value| {
            let output: Value = serde_json::from_slice(&migrate_saijiki_v1(
                serde_json::to_vec(&json!({
                    "document": {"source": "円を置く。", "language": "ja", "macro_locks": macro_locks},
                    "definitions": [definition]
                }))
                .unwrap(),
            ))
            .unwrap();
            output["document"]["error"].clone()
        };
        assert_eq!(
            refusal(json!([lock, unreadable])),
            json!({"code": "invalid_document", "stage": "v1_locks", "lock": 1,
                "cause": "invalid_digest"})
        );
        assert_eq!(
            refusal(json!([lock, lock])),
            json!({"code": "invalid_document", "stage": "v1_document",
                "cause": "duplicate_macro_lock"})
        );
    }
}
