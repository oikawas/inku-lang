//! Source-preserving DDL document foundation.

use std::{fmt, sync::OnceLock};

use crate::{
    MacroInvocation, ResolvedInstructionLanguage, validate_macro_definition_semantic_version,
};

/// Stable identity for the DDL document foundation.
pub const NORMALIZED_DDL_DOCUMENT_SCHEMA_ID: &str = "inku.normalized-ddl-document.v1";

/// A definition identity locked outside the visible DDL source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MacroLock {
    qualified_name: String,
    version: String,
    digest: String,
    /// Other visible names of the same locked definition (`Namespace.Alias`).
    aliases: Vec<String>,
    /// Names derived from the exact locked definition; not part of lock identity.
    plugin_names: Vec<String>,
}

impl MacroLock {
    /// Validate and retain one sidecar macro definition identity without rewriting it.
    pub fn new(
        qualified_name: impl Into<String>,
        version: impl Into<String>,
        digest: impl Into<String>,
    ) -> Result<Self, DdlDocumentDiagnostic> {
        let qualified_name = qualified_name.into();
        validate_qualified_name(&qualified_name)?;

        let version = version.into();
        if !validate_macro_definition_semantic_version(&version) {
            return Err(diagnostic("invalid_semantic_version"));
        }

        let digest = digest.into();
        if !is_full_sha256_digest(&digest) {
            return Err(diagnostic("invalid_digest"));
        }

        Ok(Self {
            qualified_name,
            version,
            digest,
            aliases: Vec::new(),
            plugin_names: Vec::new(),
        })
    }

    /// The same lock, also invoked in visible DDL by these qualified aliases.
    pub fn with_aliases(
        mut self,
        aliases: impl IntoIterator<Item = String>,
    ) -> Result<Self, DdlDocumentDiagnostic> {
        for alias in aliases {
            validate_qualified_name(&alias)?;
            if alias != self.qualified_name && !self.aliases.contains(&alias) {
                self.aliases.push(alias);
            }
        }
        Ok(self)
    }

    pub fn qualified_name(&self) -> &str {
        &self.qualified_name
    }

    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    pub(crate) fn plugin_names(&self) -> &[String] {
        &self.plugin_names
    }

    /// Every visible name that invokes this lock: the canonical name first.
    pub fn visible_names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.qualified_name.as_str()).chain(self.aliases.iter().map(String::as_str))
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }
}

/// A typed document container that preserves the author's visible source bytes exactly.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NormalizedDdlDocument {
    source: String,
    language: ResolvedInstructionLanguage,
    macro_locks: Vec<MacroLock>,
    legacy_names_for_migration: bool,
    pub(crate) normalized_lock_names: LockNamesCache,
}

// A cache is not part of document identity; clones may retain its valid value.
#[derive(Clone, Debug, Default)]
pub(crate) struct LockNamesCache(pub(crate) OnceLock<Vec<Option<Vec<String>>>>);
impl PartialEq for LockNamesCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for LockNamesCache {}

impl NormalizedDdlDocument {
    /// Enable the retired qualified spelling solely to locate migration edits.
    pub fn with_legacy_names_for_migration(mut self) -> Self {
        self.legacy_names_for_migration = true;
        self
    }
    pub(crate) const fn legacy_names_for_migration(&self) -> bool {
        self.legacy_names_for_migration
    }
    /// Attach visible names only from definitions matching the complete lock identity.
    pub fn with_definition_names(self, definitions: &[crate::MacroDefinition]) -> Self {
        let identities: Vec<_> = definitions
            .iter()
            .map(|definition| definition.identity())
            .collect();
        self.with_definition_names_and_identities(definitions, &identities)
    }

    pub(crate) fn with_definition_names_and_identities(
        mut self,
        definitions: &[crate::MacroDefinition],
        identities: &[Result<crate::MacroDefinitionIdentity, crate::MacroDefinitionValidation>],
    ) -> Self {
        self.normalized_lock_names.0.take();
        for lock in &mut self.macro_locks {
            let matches: Vec<_> = definitions
                .iter()
                .zip(identities)
                .filter_map(|(definition, identity)| {
                    let identity = identity.as_ref().ok()?;
                    (identity.qualified_name() == lock.qualified_name
                        && identity.version() == lock.version
                        && format!("sha256:{}", identity.full_digest_hex()) == lock.digest)
                        .then_some(definition)
                })
                .collect();
            if let [definition] = matches.as_slice() {
                let (ja, en) = if let Some(v2) = &definition.plugin_v2 {
                    (v2.names.ja.clone(), v2.names.en.clone())
                } else {
                    crate::plugin_names::v1_plugin_names(&definition.heading, &definition.aliases)
                };
                lock.plugin_names = ja.into_iter().chain(en).collect();
            }
        }
        self
    }
    /// Construct document metadata without parsing or normalizing visible DDL source.
    pub fn new(
        source: impl Into<String>,
        language: ResolvedInstructionLanguage,
        mut macro_locks: Vec<MacroLock>,
    ) -> Result<Self, DdlDocumentDiagnostic> {
        macro_locks.sort_by(|left, right| {
            left.qualified_name
                .as_bytes()
                .cmp(right.qualified_name.as_bytes())
        });

        for pair in macro_locks.windows(2) {
            if pair[0].qualified_name != pair[1].qualified_name {
                continue;
            }
            return Err(diagnostic(if pair[0] == pair[1] {
                "duplicate_macro_lock"
            } else {
                "conflicting_macro_lock"
            }));
        }

        Ok(Self {
            source: source.into(),
            language,
            macro_locks,
            legacy_names_for_migration: false,
            normalized_lock_names: LockNamesCache::default(),
        })
    }

    /// Return the author-provided visible DDL source without canonicalization.
    pub fn source(&self) -> &str {
        &self.source
    }

    pub const fn language(&self) -> ResolvedInstructionLanguage {
        self.language
    }

    pub fn macro_locks(&self) -> &[MacroLock] {
        &self.macro_locks
    }

    /// The same document over other bytes of the same length: its source with
    /// the title lines blanked, as the lexer reads it (DDL 27).
    pub(crate) fn with_source(&self, source: String) -> Self {
        debug_assert_eq!(source.len(), self.source.len());
        Self {
            source,
            language: self.language,
            macro_locks: self.macro_locks.clone(),
            legacy_names_for_migration: self.legacy_names_for_migration,
            normalized_lock_names: self.normalized_lock_names.clone(),
        }
    }
}

/// Stable metadata validation diagnostic.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DdlDocumentDiagnostic {
    code: &'static str,
}

impl DdlDocumentDiagnostic {
    pub const fn code(&self) -> &'static str {
        self.code
    }
}

impl fmt::Display for DdlDocumentDiagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code)
    }
}

impl std::error::Error for DdlDocumentDiagnostic {}

fn validate_qualified_name(value: &str) -> Result<(), DdlDocumentDiagnostic> {
    let Some((namespace, heading)) = value.split_once('.') else {
        return Err(diagnostic("invalid_qualified_name"));
    };
    MacroInvocation::new(namespace, heading, 0)
        .map(|_| ())
        .map_err(|_| diagnostic("invalid_qualified_name"))
}

fn is_full_sha256_digest(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

const fn diagnostic(code: &'static str) -> DdlDocumentDiagnostic {
    DdlDocumentDiagnostic { code }
}
