//! Immutable, versioned Saijiki and relation source asset.

use std::{
    borrow::Cow,
    collections::{BTreeSet, HashMap},
    fmt,
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ResolvedInstructionLanguage;

/// Stable identity for the Saijiki asset semantics.
pub const SAIJIKI_ASSET_ID: &str = "inku.saijiki.v5";
pub const SAIJIKI_V4_ASSET_ID: &str = "inku.saijiki.v4";

/// The exact embedded UTF-8 source bytes for this asset edition.
pub const SAIJIKI_ASSET_BYTES: &[u8] = include_bytes!("../assets/saijiki-v5.json");

/// Identity of the retired first edition. Its asset is embedded only so that saved documents
/// and Macro definitions written with it can be migrated once to the current edition (SPEC
/// §3.3); nothing compiles against it.
pub const SAIJIKI_V1_ASSET_ID: &str = "inku.saijiki.v1";

const SAIJIKI_V1_ASSET_BYTES: &[u8] = include_bytes!("../assets/saijiki-v1.json");

/// Identity of the retired second edition (2026-09-29 to the touch reorganisation of
/// 2026-10-31). Like the first, it is embedded only for the one-time migration of saved
/// documents and Macro definitions, and to name the tools of saved Scores it drew.
pub const SAIJIKI_V2_ASSET_ID: &str = "inku.saijiki.v2";

const SAIJIKI_V2_ASSET_BYTES: &[u8] = include_bytes!("../assets/saijiki-v2.json");

/// Identity of the retired third edition (2026-10-31 to Saijiki v4). Like the others, it is
/// embedded only for the one-time migration of saved documents and Macro definitions.
pub const SAIJIKI_V3_ASSET_ID: &str = "inku.saijiki.v3";

const SAIJIKI_V3_ASSET_BYTES: &[u8] = include_bytes!("../assets/saijiki-v3.json");

/// Identities of the retired editions, oldest first. Each is embedded so a document or Macro
/// definition written with it can be migrated once to the current edition. A host or a
/// pipeline stage that must tell "a retired edition (migrate it)" from "not a Saijiki edition"
/// asks `saijiki_edition_status`; none keeps a list of its own.
pub const RETIRED_SAIJIKI_ASSET_IDS: [&str; 4] = [
    SAIJIKI_V1_ASSET_ID,
    SAIJIKI_V2_ASSET_ID,
    SAIJIKI_V3_ASSET_ID,
    SAIJIKI_V4_ASSET_ID,
];

/// What an edition identity names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaijikiEditionStatus {
    /// The edition every compilation reads (`SAIJIKI_ASSET_ID`).
    Current,
    /// An edition whose documents are migrated to the current one
    /// (`RETIRED_SAIJIKI_ASSET_IDS`).
    Retired,
}

/// Whether `id` names the current edition, a retired edition, or none that is known.
pub fn saijiki_edition_status(id: &str) -> Option<SaijikiEditionStatus> {
    if id == SAIJIKI_ASSET_ID {
        Some(SaijikiEditionStatus::Current)
    } else if RETIRED_SAIJIKI_ASSET_IDS.contains(&id) {
        Some(SaijikiEditionStatus::Retired)
    } else {
        None
    }
}

/// The Saijiki edition a reader recognizes words from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SaijikiEdition {
    /// The retired first edition, read only by the migration.
    V1,
    /// The retired second edition, read only by the migration.
    V2,
    /// The retired third edition, read only by the migration.
    V3,
    V4,
    V5,
}

// The synchronous migration is the only caller allowed to compile retired source.
// Restore the previous reader even on unwind; caches remain edition-specific.
//
// The reader is per thread, but a `static` is per process: never put a value that follows the
// reader (`reader()`, `core_modifier_surface_forms`, `project_macro_semantic_ref`,
// `parse_neutral_lexemes`) into a `static` that is not keyed by edition. Whichever reader asked
// first would decide the answer for the rest of the process, on every thread. A cache built once
// names its edition (`core_modifier_surface_forms_in(SaijikiEdition::CURRENT, ..)`,
// `project_macro_semantic_ref_in`) or holds one slot per edition.
thread_local! { static V4_READER: std::cell::Cell<bool> = const {std::cell::Cell::new(false)}; }
pub(crate) fn read_v4<T>(f: impl FnOnce() -> T) -> T {
    with_reader(true, f)
}
pub(crate) fn with_reader<T>(legacy: bool, f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            V4_READER.set(self.0);
        }
    }
    let _restore = Restore(V4_READER.replace(legacy));
    f()
}
pub(crate) fn reader() -> SaijikiEdition {
    if V4_READER.get() {
        SaijikiEdition::V4
    } else {
        SaijikiEdition::CURRENT
    }
}

/// What the DDL grammar of one Saijiki edition accepts or retires. The grammar changes with the
/// edition's words, so every place that tells editions' grammars apart asks here instead of
/// comparing the reader with one edition: `SaijikiEdition::grammar` matches every edition, so
/// adding one stops compiling until its grammar is stated, and an edition after v5 cannot
/// silently fall back to the old grammar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GrammarCapabilities {
    /// The quoted orientation phrase (`「傾けて」（回転20度）`) is retired.
    pub retires_orientation_phrase: bool,
    /// The retired phrases that connect to the middle or an end of a previous line
    /// (`前の線の途中につながる`) are not read as relations.
    pub retires_connected_phrases: bool,
    /// A crescent's width may stand alone, with no height.
    pub crescent_width_alone: bool,
    /// A numeric size keyword ends the Japanese word before it.
    pub numeric_size_boundary: bool,
    /// An explicit numeric dimension owns its keyword and number as source spans.
    pub numeric_dimension_spans: bool,
    /// The range before the first head of a coordinated group is carried to that head.
    pub group_leading_range: bool,
    /// An English `with` clause may start with a leading numeric range.
    pub english_with_leading_range: bool,
}

impl GrammarCapabilities {
    /// The grammar of Saijiki v1 to v4.
    const BEFORE_NUMERIC_PLACEMENT: Self = Self {
        retires_orientation_phrase: false,
        retires_connected_phrases: false,
        crescent_width_alone: false,
        numeric_size_boundary: false,
        numeric_dimension_spans: false,
        group_leading_range: false,
        english_with_leading_range: false,
    };
    /// The grammar of Saijiki v5.
    const NUMERIC_PLACEMENT: Self = Self {
        retires_orientation_phrase: true,
        retires_connected_phrases: true,
        crescent_width_alone: true,
        numeric_size_boundary: true,
        numeric_dimension_spans: true,
        group_leading_range: true,
        english_with_leading_range: true,
    };
}

impl SaijikiEdition {
    /// The edition every compilation reads.
    pub(crate) const CURRENT: Self = Self::V5;

    /// The grammar this edition's documents are read with.
    pub(crate) const fn grammar(self) -> GrammarCapabilities {
        match self {
            Self::V1 | Self::V2 | Self::V3 | Self::V4 => {
                GrammarCapabilities::BEFORE_NUMERIC_PLACEMENT
            }
            Self::V5 => GrammarCapabilities::NUMERIC_PLACEMENT,
        }
    }

    pub(crate) fn asset(self) -> &'static SaijikiAsset {
        match self {
            Self::V1 => SAIJIKI_V1_ASSET.get_or_init(|| {
                serde_json::from_slice(SAIJIKI_V1_ASSET_BYTES)
                    .expect("embedded inku.saijiki.v1 asset must remain valid JSON")
            }),
            Self::V2 => saijiki_v2_asset(),
            Self::V3 => SAIJIKI_V3_ASSET.get_or_init(|| {
                serde_json::from_slice(SAIJIKI_V3_ASSET_BYTES)
                    .expect("embedded inku.saijiki.v3 asset must remain valid JSON")
            }),
            Self::V4 => {
                static OLD: OnceLock<SaijikiAsset> = OnceLock::new();
                OLD.get_or_init(|| {
                    serde_json::from_slice(include_bytes!("../assets/saijiki-v4.json"))
                        .expect("Saijiki v4")
                })
            }
            Self::V5 => saijiki_asset(),
        }
    }

    pub(crate) fn asset_id(self) -> &'static str {
        match self {
            Self::V1 => SAIJIKI_V1_ASSET_ID,
            Self::V2 => SAIJIKI_V2_ASSET_ID,
            Self::V3 => SAIJIKI_V3_ASSET_ID,
            Self::V4 => SAIJIKI_V4_ASSET_ID,
            Self::V5 => SAIJIKI_ASSET_ID,
        }
    }
}

/// The retired second edition's asset, parsed once. Only the migration and the names of
/// the tools that saved Scores still carry read it.
pub fn saijiki_v2_asset() -> &'static SaijikiAsset {
    SAIJIKI_V2_ASSET.get_or_init(|| {
        serde_json::from_slice(SAIJIKI_V2_ASSET_BYTES)
            .expect("embedded inku.saijiki.v2 asset must remain valid JSON")
    })
}

/// Lossless bilingual representation of the versioned Saijiki source asset.
#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct SaijikiAsset {
    pub schema_version: u32,
    pub asset_id: String,
    pub languages: Vec<String>,
    pub categories: Vec<SaijikiCategoryAsset>,
    pub relations: Vec<RelationAsset>,
    pub relation_marker_order: MarkerOrder,
    pub relation_display_order: Vec<String>,
    pub marker_class_order: Vec<String>,
    /// The bundles a sentence is composed in, in the order the Saijiki screen shows them
    /// (Saijiki v4; earlier editions have none). Every category's `bundle` is one of them.
    #[serde(default)]
    pub bundles: Vec<SaijikiBundleAsset>,
    /// The bundle the relation words (あいだ) are shown in (Saijiki v4: `where`).
    #[serde(default)]
    pub relations_bundle: Option<String>,
}

/// One bundle of categories (Saijiki v4, RECUT-PLAN §3): its key and its heading.
#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct SaijikiBundleAsset {
    pub key: String,
    pub name_ja: String,
    pub name_en: String,
}

/// A named Saijiki category and its canonical word order.
#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct SaijikiCategoryAsset {
    pub key: String,
    pub name_ja: String,
    pub name_en: String,
    /// The group of categories a sentence is composed in (Saijiki v4; earlier editions have
    /// none): `what`, `with`, `face`, `sway`, `color`, `where`, `ground`.
    #[serde(default)]
    pub bundle: Option<String>,
    /// The syntactic modifier dimension the category's words are read as (Saijiki v4: ふとさ
    /// `thinness` and おおきさ `relative_scale`). Such words are carried as core modifiers,
    /// not as Saijiki words; the parser builds its modifier forms from them.
    #[serde(default)]
    pub core_modifier: Option<String>,
    pub marker_class: Option<String>,
    pub words: Vec<SaijikiWordAsset>,
    pub marker_order_ja: Option<Vec<String>>,
    pub marker_order_en: Option<Vec<String>>,
}

/// One bilingual Saijiki word, including all source flags and marker overrides.
#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct SaijikiWordAsset {
    /// The word's stable id (Saijiki v4, D1). Earlier editions have none; their id is derived
    /// from the Score value or the English surface, which is the id v4 keeps.
    #[serde(default)]
    pub id: Option<String>,
    pub surface_ja: String,
    pub surface_en: Option<String>,
    #[serde(default)]
    pub physical_description: Option<SaijikiPhysicalDescriptionAsset>,
    #[serde(default)]
    english_grammar: Option<EnglishGrammarAsset>,
    pub parser_surfaces_ja: Option<Vec<String>>,
    pub parser_surfaces_en: Option<Vec<String>>,
    pub default: bool,
    pub prompt: bool,
    pub display: bool,
    pub marker: Option<bool>,
    pub score_value: Option<String>,
    pub semantic_alias: Option<String>,
    pub marker_surfaces_ja: Option<Vec<String>>,
    pub marker_surfaces_en: Option<Vec<String>>,
    /// The slot of its category the word fills, where a category has several (Saijiki v4):
    /// one word per slot may stand on a mark.
    #[serde(default)]
    pub facet: Option<String>,
    /// What the word does, in both languages (Saijiki v4; written in V2).
    #[serde(default)]
    pub description: Option<SaijikiPhysicalDescriptionAsset>,
    /// The category whose word writes the same surfaces (Saijiki v4: the おもて メゾチント
    /// shares the じ メゾチント). The parser reads the surface once, as the partner's word;
    /// a sentence of the word alone is the partner's, and any other place is this word's.
    #[serde(default)]
    pub shared_surface_with: Option<String>,
    /// The core modifier value of a word of a `core_modifier` category, named as a Macro
    /// semantic reference names it (`extra_fine`, `very_small`, ...).
    #[serde(default)]
    pub core_modifier_value: Option<String>,
    /// The Macro semantic category of a word Saijiki v4 moved to another category
    /// (半円・三日月 `ratio`, にじみ `variation`, 下塗り `underlayer`). The author and the
    /// reader see the new category; Macro definitions and the compiler keep the name they
    /// have always used, so no saved definition changes.
    #[serde(default)]
    pub semantic_category: Option<String>,
}

/// Bilingual physical trace description attached to one Saijiki word.
#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct SaijikiPhysicalDescriptionAsset {
    pub ja: String,
    pub en: String,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
struct EnglishGrammarAsset {
    lemma: String,
    lexical_class: EnglishLexicalClass,
    canonical_form: EnglishGrammaticalForm,
    #[serde(default)]
    permitted_forms: Vec<EnglishGrammaticalForm>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "snake_case")]
enum EnglishLexicalClass {
    Adjective,
    Verb,
}

impl EnglishLexicalClass {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Adjective => "adjective",
            Self::Verb => "verb",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "snake_case")]
enum EnglishGrammaticalForm {
    Base,
    Adverb,
    PresentParticiple,
    ThirdPersonSingular,
}

impl EnglishGrammaticalForm {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Adverb => "adverb",
            Self::PresentParticiple => "present_participle",
            Self::ThirdPersonSingular => "third_person_singular",
        }
    }
}

/// The language-specific order used by a relation marker table.
#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct MarkerOrder {
    pub ja: Vec<String>,
    pub en: Vec<String>,
}

/// One relation type and its fixed bilingual previous-object literals.
#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct RelationAsset {
    pub relation_type: String,
    pub surface_ja: String,
    pub surface_en: String,
    pub literals_ja: Vec<String>,
    pub literals_en: Vec<String>,
    #[serde(default)]
    pub literal_targets: HashMap<String, TouchingLiteralTarget>,
    /// What the relation does to the drawing, as the Saijiki screen shows it (Saijiki v4,
    /// I-742; earlier editions have none).
    #[serde(default)]
    pub description: Option<SaijikiPhysicalDescriptionAsset>,
}

/// The primitive explicitly named by an existing full Touching literal.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TouchingLiteralTarget {
    Line,
    Arc,
}

impl TouchingLiteralTarget {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Arc => "arc",
        }
    }
}

/// Closed, language-independent identity of an accepted Saijiki relation row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CanonicalRelationKind {
    Along,
    NotTouching,
    Touching,
    Cutting,
    Between,
    Connected,
    RestingOn,
    Inside,
    Overlapping,
    Crossing,
    Mirrored,
}

impl CanonicalRelationKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Along => "along",
            Self::NotTouching => "not_touching",
            Self::Touching => "touching",
            Self::Cutting => "cutting",
            Self::Between => "between",
            Self::Connected => "connected",
            Self::RestingOn => "resting_on",
            Self::Inside => "inside",
            Self::Overlapping => "overlapping",
            Self::Crossing => "crossing",
            Self::Mirrored => "mirrored",
        }
    }
}

/// Candidate-time distinction between a short relation and a compound full literal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CanonicalRelationForm {
    Short,
    FullLiteral,
}

impl CanonicalRelationForm {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::FullLiteral => "full_literal",
        }
    }
}

/// Closed source-order reference depth carried only by accepted full literals.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CanonicalPreviousReference {
    PreviousOne,
    PreviousTwo,
}

impl CanonicalPreviousReference {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PreviousOne => "previous_one",
            Self::PreviousTwo => "previous_two",
        }
    }
}

/// One closed relation identity transported unchanged with the source occurrence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CanonicalRelationIdentity {
    pub kind: CanonicalRelationKind,
    pub form: CanonicalRelationForm,
    pub previous_reference: Option<CanonicalPreviousReference>,
    pub target: Option<TouchingLiteralTarget>,
    pub target_endpoint: Option<inku_score::Endpoint>,
    pub target_path_selection: Option<inku_score::TargetPathSelection>,
}

pub(crate) fn canonical_relation_identity(
    relation_type: &str,
    form: CanonicalRelationForm,
) -> Option<CanonicalRelationIdentity> {
    let kind = match relation_type {
        "along" => CanonicalRelationKind::Along,
        "not_touching" => CanonicalRelationKind::NotTouching,
        "touching" => CanonicalRelationKind::Touching,
        "cutting" => CanonicalRelationKind::Cutting,
        "between" => CanonicalRelationKind::Between,
        "connected" => CanonicalRelationKind::Connected,
        "resting_on" => CanonicalRelationKind::RestingOn,
        "inside" => CanonicalRelationKind::Inside,
        "overlapping" => CanonicalRelationKind::Overlapping,
        "crossing" => CanonicalRelationKind::Crossing,
        "mirrored" => CanonicalRelationKind::Mirrored,
        _ => return None,
    };
    let previous_reference = match form {
        CanonicalRelationForm::Short => None,
        CanonicalRelationForm::FullLiteral => Some(match kind {
            CanonicalRelationKind::Between => CanonicalPreviousReference::PreviousTwo,
            CanonicalRelationKind::Along
            | CanonicalRelationKind::NotTouching
            | CanonicalRelationKind::Touching
            | CanonicalRelationKind::Cutting
            | CanonicalRelationKind::Connected
            | CanonicalRelationKind::RestingOn
            | CanonicalRelationKind::Inside
            | CanonicalRelationKind::Overlapping
            | CanonicalRelationKind::Crossing
            | CanonicalRelationKind::Mirrored => CanonicalPreviousReference::PreviousOne,
        }),
    };
    Some(CanonicalRelationIdentity {
        kind,
        form,
        previous_reference,
        target: None,
        target_endpoint: None,
        target_path_selection: None,
    })
}

pub(crate) fn canonical_relation_identity_is_valid(
    relation_type: &str,
    identity: CanonicalRelationIdentity,
    surface: &str,
) -> bool {
    if identity.target_endpoint.is_some() && identity.target_path_selection.is_some() {
        return false;
    }
    if identity.target_endpoint.is_some() {
        return relation_type == "connected"
            && connected_endpoint_phrase(surface)
                .is_some_and(|(length, expected)| length == surface.len() && expected == identity);
    }
    if identity.target_path_selection.is_some() {
        return relation_type == "connected"
            && connected_path_phrase(surface)
                .is_some_and(|(length, expected)| length == surface.len() && expected == identity);
    }
    let Some(mut expected) = canonical_relation_identity(relation_type, identity.form) else {
        return false;
    };
    expected.target = reader()
        .asset()
        .relations
        .iter()
        .find(|row| row.relation_type == relation_type)
        .and_then(|row| {
            row.literal_targets
                .iter()
                .find(|(literal, _)| literal.eq_ignore_ascii_case(surface))
                .map(|(_, target)| target)
        })
        .copied();
    expected == identity
}

/// Parse one source-authored connection to an unspecified interior point of a prior path.
pub(crate) fn connected_path_phrase(source: &str) -> Option<(usize, CanonicalRelationIdentity)> {
    fn strip_ci<'a>(source: &'a str, prefix: &str) -> Option<&'a str> {
        source
            .get(..prefix.len())
            .filter(|head| head.eq_ignore_ascii_case(prefix))?;
        Some(&source[prefix.len()..])
    }
    let (remaining, target) =
        if source.starts_with("前の") || source.starts_with('線') || source.starts_with('弧') {
            let rest = source.strip_prefix("前の").unwrap_or(source);
            let (rest, target) = if let Some(rest) = rest.strip_prefix('線') {
                (rest, TouchingLiteralTarget::Line)
            } else {
                (rest.strip_prefix('弧')?, TouchingLiteralTarget::Arc)
            };
            (rest.strip_prefix("の途中につながる")?, target)
        } else {
            let rest = strip_ci(source, "connected partway along ")
                .or_else(|| strip_ci(source, "connects partway along "))?;
            let rest = strip_ci(rest, "the ").unwrap_or(rest);
            let rest = strip_ci(rest, "previous ").unwrap_or(rest);
            let (rest, target) = if let Some(rest) = strip_ci(rest, "line") {
                (rest, TouchingLiteralTarget::Line)
            } else {
                (strip_ci(rest, "arc")?, TouchingLiteralTarget::Arc)
            };
            if rest
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                return None;
            }
            (rest, target)
        };
    let mut identity =
        canonical_relation_identity("connected", CanonicalRelationForm::FullLiteral)?;
    identity.target = Some(target);
    identity.target_path_selection = Some(inku_score::TargetPathSelection::Interior);
    Some((source.len() - remaining.len(), identity))
}

/// Parse a finite target-reference grammar, retaining the whole source phrase as one
/// relation occurrence. Shape and endpoint are independent grammatical selections;
/// this does not add per-sentence literals or infer a reference from nearby geometry.
pub(crate) fn connected_endpoint_phrase(
    source: &str,
) -> Option<(usize, CanonicalRelationIdentity)> {
    use inku_score::Endpoint;
    fn strip_ci<'a>(source: &'a str, prefix: &str) -> Option<&'a str> {
        source
            .get(..prefix.len())
            .filter(|head| head.eq_ignore_ascii_case(prefix))?;
        Some(&source[prefix.len()..])
    }
    let (remaining, target, endpoint) =
        if source.starts_with("前の") || source.starts_with('線') || source.starts_with('弧') {
            let rest = source.strip_prefix("前の").unwrap_or(source);
            let (rest, target) = if let Some(rest) = rest.strip_prefix('線') {
                (rest, TouchingLiteralTarget::Line)
            } else {
                (rest.strip_prefix('弧')?, TouchingLiteralTarget::Arc)
            };
            let rest = rest.strip_prefix('の')?;
            let (rest, endpoint) = if let Some(rest) = rest.strip_prefix("始点") {
                (rest, Endpoint::Start)
            } else {
                (rest.strip_prefix("終点")?, Endpoint::End)
            };
            (rest.strip_prefix("につながる")?, target, endpoint)
        } else {
            let rest =
                strip_ci(source, "connected to ").or_else(|| strip_ci(source, "connects to "))?;
            let rest = strip_ci(rest, "the ").unwrap_or(rest);
            let (rest, endpoint) = if let Some(rest) = strip_ci(rest, "start of ") {
                (rest, Endpoint::Start)
            } else {
                (strip_ci(rest, "end of ")?, Endpoint::End)
            };
            let rest = strip_ci(rest, "the ").unwrap_or(rest);
            let rest = strip_ci(rest, "previous ").unwrap_or(rest);
            let (rest, target) = if let Some(rest) = strip_ci(rest, "line") {
                (rest, TouchingLiteralTarget::Line)
            } else {
                (strip_ci(rest, "arc")?, TouchingLiteralTarget::Arc)
            };
            if rest
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                return None;
            }
            (rest, target, endpoint)
        };
    let mut identity =
        canonical_relation_identity("connected", CanonicalRelationForm::FullLiteral)?;
    identity.target = Some(target);
    identity.target_endpoint = Some(endpoint);
    Some((source.len() - remaining.len(), identity))
}

static SAIJIKI_ASSET: OnceLock<SaijikiAsset> = OnceLock::new();
static SAIJIKI_ASSET_SHA256_HEX: OnceLock<String> = OnceLock::new();
static SAIJIKI_V1_ASSET: OnceLock<SaijikiAsset> = OnceLock::new();
static SAIJIKI_V2_ASSET: OnceLock<SaijikiAsset> = OnceLock::new();
static SAIJIKI_V3_ASSET: OnceLock<SaijikiAsset> = OnceLock::new();

/// Return the parsed embedded asset, parsing it exactly once per process.
///
/// The embedded source is a build-time invariant. An invalid edition is a programmer
/// error and deliberately never falls back to an empty registry.
pub fn saijiki_asset() -> &'static SaijikiAsset {
    SAIJIKI_ASSET.get_or_init(|| {
        serde_json::from_slice(SAIJIKI_ASSET_BYTES)
            .expect("embedded inku.saijiki.v5 asset must remain valid JSON")
    })
}

/// Return the lowercase SHA-256 of the exact embedded asset bytes.
pub fn saijiki_asset_sha256_hex() -> &'static str {
    SAIJIKI_ASSET_SHA256_HEX
        .get_or_init(|| crate::lowercase_hex(&Sha256::digest(SAIJIKI_ASSET_BYTES)))
        .as_str()
}

/// Return the requested-language parser surfaces only when this asset row is eligible.
///
/// Candidate membership follows the accepted asset flags. A disabled tombstone remains in the
/// immutable asset but is never promoted into a recognized typed delivery.
/// Shape/aspect parser aliases share the row identity and do not enter runtime projections;
/// regularity and polygon side counts belong to the compiler's finite constraint grammar.
pub(crate) fn parser_candidate_surfaces(
    word: &SaijikiWordAsset,
    language: ResolvedInstructionLanguage,
) -> Vec<Cow<'_, str>> {
    let eligible = word.prompt || word.display || word.marker == Some(true);
    if !eligible {
        return Vec::new();
    }
    match language {
        ResolvedInstructionLanguage::Ja => std::iter::once(Cow::Borrowed(word.surface_ja.as_str()))
            .chain(
                word.parser_surfaces_ja
                    .iter()
                    .flatten()
                    .map(|surface| Cow::Borrowed(surface.as_str())),
            )
            .collect(),
        ResolvedInstructionLanguage::En => {
            let mut surfaces = word
                .surface_en
                .as_deref()
                .map(Cow::Borrowed)
                .into_iter()
                .collect::<Vec<_>>();
            if let Some(grammar) = &word.english_grammar {
                surfaces.extend(grammar.permitted_forms.iter().filter_map(|form| {
                    project_english_grammatical_form(grammar, *form).map(Cow::Owned)
                }));
            }
            surfaces.extend(
                word.parser_surfaces_en
                    .iter()
                    .flatten()
                    .map(|surface| Cow::Borrowed(surface.as_str())),
            );
            surfaces
        }
    }
}

/// Classify an attested English row form without inferring a role from a suffix.
pub(crate) fn is_angle_adverb(surface: &str, canonical_surface_ja: &str) -> bool {
    reader()
        .asset()
        .categories
        .iter()
        .filter(|category| category.key == "katamuki")
        .flat_map(|category| &category.words)
        .filter(|word| word.surface_ja == canonical_surface_ja)
        .filter_map(|word| word.english_grammar.as_ref())
        .any(|grammar| {
            grammar
                .permitted_forms
                .contains(&EnglishGrammaticalForm::Adverb)
                && project_english_grammatical_form(grammar, EnglishGrammaticalForm::Adverb)
                    .is_some_and(|adverb| adverb.eq_ignore_ascii_case(surface))
        })
}

fn english_form_is_compatible(
    lexical_class: EnglishLexicalClass,
    form: EnglishGrammaticalForm,
) -> bool {
    matches!(
        (lexical_class, form),
        (
            EnglishLexicalClass::Adjective,
            EnglishGrammaticalForm::Base | EnglishGrammaticalForm::Adverb
        ) | (
            EnglishLexicalClass::Verb,
            EnglishGrammaticalForm::Base
                | EnglishGrammaticalForm::PresentParticiple
                | EnglishGrammaticalForm::ThirdPersonSingular
        )
    )
}

fn project_english_grammatical_form(
    grammar: &EnglishGrammarAsset,
    form: EnglishGrammaticalForm,
) -> Option<String> {
    english_form_is_compatible(grammar.lexical_class, form).then(|| match form {
        EnglishGrammaticalForm::Base => grammar.lemma.clone(),
        EnglishGrammaticalForm::Adverb => format!("{}ly", grammar.lemma),
        EnglishGrammaticalForm::PresentParticiple => {
            let stem = grammar.lemma.strip_suffix('e').unwrap_or(&grammar.lemma);
            format!("{stem}ing")
        }
        EnglishGrammaticalForm::ThirdPersonSingular => format!("{}s", grammar.lemma),
    })
}

pub(crate) fn canonical_semantic_id(
    category_key: &str,
    lexical_id: &str,
) -> Result<Option<String>, SaijikiProjectionError> {
    canonical_semantic_id_in(SaijikiEdition::CURRENT, category_key, lexical_id)
}

/// A semantic id spelled as `edition` spelled it, for the identity a saved Macro definition
/// was locked by under a retired edition.
pub(crate) fn canonical_semantic_id_in(
    edition: SaijikiEdition,
    category_key: &str,
    lexical_id: &str,
) -> Result<Option<String>, SaijikiProjectionError> {
    type Ids = HashMap<String, HashMap<String, Result<Option<String>, SaijikiProjectionError>>>;
    static V1: OnceLock<Ids> = OnceLock::new();
    static V2: OnceLock<Ids> = OnceLock::new();
    static V3: OnceLock<Ids> = OnceLock::new();
    static V4: OnceLock<Ids> = OnceLock::new();
    static V5: OnceLock<Ids> = OnceLock::new();
    let cache = match edition {
        SaijikiEdition::V1 => &V1,
        SaijikiEdition::V2 => &V2,
        SaijikiEdition::V3 => &V3,
        SaijikiEdition::V4 => &V4,
        SaijikiEdition::V5 => &V5,
    };
    let asset = edition.asset();
    let categories = cache.get_or_init(|| {
        asset
            .categories
            .iter()
            .map(|category| {
                let mut words = HashMap::new();
                for word in &category.words {
                    if let Some(id) = semantic_wire_id(word) {
                        words.entry(id.clone()).or_insert_with(|| {
                            canonical_semantic_id_from_asset(asset, &category.key, &id)
                        });
                    }
                }
                (category.key.clone(), words)
            })
            .collect()
    });
    categories
        .get(category_key)
        .ok_or_else(|| SaijikiProjectionError::MissingCategory {
            key: category_key.to_owned(),
        })?
        .get(lexical_id)
        .cloned()
        .unwrap_or(Ok(None))
}

fn canonical_semantic_id_from_asset(
    asset: &SaijikiAsset,
    category_key: &str,
    lexical_id: &str,
) -> Result<Option<String>, SaijikiProjectionError> {
    let category = asset
        .categories
        .iter()
        .find(|candidate| candidate.key == category_key)
        .ok_or_else(|| SaijikiProjectionError::MissingCategory {
            key: category_key.to_owned(),
        })?;
    let mut identity = lexical_id.to_owned();
    let mut requires_alias_target = false;
    let mut visited = BTreeSet::new();

    loop {
        let matches = category
            .words
            .iter()
            .filter(|word| semantic_wire_id(word).as_deref() == Some(identity.as_str()))
            .collect::<Vec<_>>();
        if matches.is_empty() {
            if !requires_alias_target {
                return Ok(None);
            }
            let crosses_category = asset.categories.iter().any(|candidate| {
                candidate.key != category_key
                    && candidate
                        .words
                        .iter()
                        .any(|word| semantic_wire_id(word).as_deref() == Some(identity.as_str()))
            });
            return Err(if crosses_category {
                SaijikiProjectionError::SemanticAliasCategoryCrossing {
                    category_key: category_key.to_owned(),
                    alias: identity,
                }
            } else {
                SaijikiProjectionError::MissingSemanticAliasTarget {
                    category_key: category_key.to_owned(),
                    alias: identity,
                }
            });
        }
        if matches.len() != 1 {
            return Err(SaijikiProjectionError::ConflictingSemanticAlias {
                category_key: category_key.to_owned(),
                identity,
            });
        }
        if !visited.insert(identity.clone()) {
            return Err(SaijikiProjectionError::SemanticAliasCycle {
                category_key: category_key.to_owned(),
                identity,
            });
        }
        let word = matches[0];
        let Some(alias) = &word.semantic_alias else {
            return Ok(Some(identity));
        };
        identity = alias.clone();
        requires_alias_target = true;
    }
}

fn validate_semantic_aliases(asset: &SaijikiAsset) -> Result<(), SaijikiProjectionError> {
    for category in &asset.categories {
        for word in &category.words {
            if word.semantic_alias.is_none() {
                continue;
            }
            let identity = semantic_wire_id(word).ok_or_else(|| {
                SaijikiProjectionError::ConflictingSemanticAlias {
                    category_key: category.key.clone(),
                    identity: word.surface_ja.clone(),
                }
            })?;
            canonical_semantic_id_from_asset(asset, &category.key, &identity)?;
        }
    }
    Ok(())
}

fn validate_english_grammar(asset: &SaijikiAsset) -> Result<(), SaijikiProjectionError> {
    let mut owners = HashMap::<String, (String, String)>::new();
    for category in asset
        .categories
        .iter()
        .filter(|category| category.core_modifier.is_none())
    {
        for word in &category.words {
            if word.shared_surface_with.is_some() {
                // Its surfaces are its partner's; the partner registers them once.
                continue;
            }
            let eligible = word.prompt || word.display || word.marker == Some(true);
            let mut derived_forms = Vec::new();
            if let Some(grammar) = &word.english_grammar {
                if !eligible {
                    return Err(SaijikiProjectionError::IneligibleEnglishGrammar {
                        category_key: category.key.clone(),
                        surface_ja: word.surface_ja.clone(),
                    });
                }
                let Some(surface_en) = &word.surface_en else {
                    return Err(SaijikiProjectionError::MissingLanguageSurface {
                        category_key: category.key.clone(),
                        surface_ja: word.surface_ja.clone(),
                        language: ResolvedInstructionLanguage::En,
                    });
                };
                if grammar.lemma.is_empty()
                    || grammar.lemma.trim() != grammar.lemma
                    || !grammar.lemma.bytes().all(|byte| byte.is_ascii_lowercase())
                {
                    return Err(SaijikiProjectionError::InvalidEnglishLemma {
                        category_key: category.key.clone(),
                        surface_ja: word.surface_ja.clone(),
                        lemma: grammar.lemma.clone(),
                    });
                }
                if !english_form_is_compatible(grammar.lexical_class, grammar.canonical_form) {
                    return Err(SaijikiProjectionError::IncompatibleEnglishGrammarForm {
                        category_key: category.key.clone(),
                        surface_ja: word.surface_ja.clone(),
                        lexical_class: grammar.lexical_class.as_str(),
                        form: grammar.canonical_form.as_str(),
                    });
                }
                let projected_canonical =
                    project_english_grammatical_form(grammar, grammar.canonical_form).unwrap();
                if projected_canonical != *surface_en {
                    return Err(SaijikiProjectionError::CanonicalEnglishFormMismatch {
                        category_key: category.key.clone(),
                        surface_ja: word.surface_ja.clone(),
                        surface_en: surface_en.clone(),
                        projected: projected_canonical,
                    });
                }
                let mut permitted = BTreeSet::new();
                for form in &grammar.permitted_forms {
                    if !english_form_is_compatible(grammar.lexical_class, *form) {
                        return Err(SaijikiProjectionError::IncompatibleEnglishGrammarForm {
                            category_key: category.key.clone(),
                            surface_ja: word.surface_ja.clone(),
                            lexical_class: grammar.lexical_class.as_str(),
                            form: form.as_str(),
                        });
                    }
                    if *form == grammar.canonical_form || !permitted.insert(*form) {
                        return Err(SaijikiProjectionError::DuplicateEnglishGrammaticalForm {
                            category_key: category.key.clone(),
                            surface_ja: word.surface_ja.clone(),
                            form: form.as_str(),
                        });
                    }
                    derived_forms.push(project_english_grammatical_form(grammar, *form).unwrap());
                }
            }
            if let Some(surface) = &word.surface_en {
                register_parser_surface(
                    asset,
                    &mut owners,
                    &category.key,
                    &word.surface_ja,
                    surface,
                )?;
            }
            for surface in derived_forms {
                register_parser_surface(
                    asset,
                    &mut owners,
                    &category.key,
                    &word.surface_ja,
                    &surface,
                )?;
            }
            for surface in word.parser_surfaces_en.iter().flatten() {
                register_parser_surface(
                    asset,
                    &mut owners,
                    &category.key,
                    &word.surface_ja,
                    surface,
                )?;
            }
        }
    }
    Ok(())
}

/// One Japanese surface names one word (SPEC §3.3). The canonical and parser surfaces of every
/// row a reader can recognize are distinct across the asset, so no word is read by position.
fn validate_japanese_surfaces(asset: &SaijikiAsset) -> Result<(), SaijikiProjectionError> {
    let mut owners = HashMap::<&str, (&str, &str)>::new();
    // Core modifier words are read by the parser's modifier grammar, not as Saijiki words.
    for category in asset
        .categories
        .iter()
        .filter(|category| category.core_modifier.is_none())
    {
        for word in &category.words {
            if !(word.prompt || word.display || word.marker == Some(true)) {
                continue;
            }
            if let Some(partner_key) = &word.shared_surface_with {
                if shared_surface_partner(asset, partner_key, word).is_none() {
                    return Err(SaijikiProjectionError::SharedSurfaceWithoutPartner {
                        category_key: category.key.clone(),
                        surface_ja: word.surface_ja.clone(),
                        partner_category_key: partner_key.clone(),
                    });
                }
                continue;
            }
            for surface in std::iter::once(word.surface_ja.as_str())
                .chain(word.parser_surfaces_ja.iter().flatten().map(String::as_str))
            {
                if let Some((first_category_key, first_surface_ja)) =
                    owners.insert(surface, (&category.key, &word.surface_ja))
                {
                    return Err(SaijikiProjectionError::ParserSurfaceCollision {
                        surface: surface.to_owned(),
                        first_category_key: first_category_key.to_owned(),
                        first_surface_ja: first_surface_ja.to_owned(),
                        second_category_key: category.key.clone(),
                        second_surface_ja: word.surface_ja.clone(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// The word of `partner_key` that writes the same surfaces in both languages as `word`, a
/// word that shares its surface with that category (Saijiki v4: おもて and じ share
/// メゾチント). Which of the two a mark reads is decided by where the word stands, not by
/// the words around it (SPEC §3.3).
pub(crate) fn shared_surface_partner<'a>(
    asset: &'a SaijikiAsset,
    partner_key: &str,
    word: &SaijikiWordAsset,
) -> Option<&'a SaijikiWordAsset> {
    asset
        .categories
        .iter()
        .find(|category| category.key == partner_key)?
        .words
        .iter()
        .find(|partner| {
            partner.shared_surface_with.is_none()
                && partner.surface_ja == word.surface_ja
                && partner.surface_en == word.surface_en
                && partner.parser_surfaces_ja == word.parser_surfaces_ja
                && partner.parser_surfaces_en == word.parser_surfaces_en
        })
}

fn register_parser_surface(
    asset: &SaijikiAsset,
    owners: &mut HashMap<String, (String, String)>,
    category_key: &str,
    surface_ja: &str,
    surface: &str,
) -> Result<(), SaijikiProjectionError> {
    if crate::parser::is_reserved_english_non_asset_surface(surface)
        || asset.relations.iter().any(|relation| {
            std::iter::once(relation.surface_en.as_str())
                .chain(relation.literals_en.iter().map(String::as_str))
                .any(|reserved| reserved.eq_ignore_ascii_case(surface))
        })
    {
        return Err(SaijikiProjectionError::ReservedParserSurfaceCollision {
            category_key: category_key.to_owned(),
            surface_ja: surface_ja.to_owned(),
            surface: surface.to_owned(),
        });
    }

    let key = surface.to_ascii_lowercase();
    if let Some((first_category_key, first_surface_ja)) = owners.get(&key) {
        return Err(SaijikiProjectionError::ParserSurfaceCollision {
            surface: surface.to_owned(),
            first_category_key: first_category_key.clone(),
            first_surface_ja: first_surface_ja.clone(),
            second_category_key: category_key.to_owned(),
            second_surface_ja: surface_ja.to_owned(),
        });
    }
    owners.insert(key, (category_key.to_owned(), surface_ja.to_owned()));
    Ok(())
}

/// The slot of its category a current-edition word fills (`arc_form`, `spread`, `scale`,
/// `density`, `underlayer`, ...), or `None` for a word of a one-slot category.
pub(crate) fn word_facet(category_key: &str, canonical_surface_ja: &str) -> Option<&'static str> {
    reader()
        .asset()
        .categories
        .iter()
        .find(|category| category.key == category_key)?
        .words
        .iter()
        .find(|word| word.surface_ja == canonical_surface_ja)?
        .facet
        .as_deref()
}

/// The word's stable id (D1): the asset's `id`, or for an earlier edition the id derived
/// from its Score value or English surface.
pub(crate) fn word_id(word: &SaijikiWordAsset) -> Option<String> {
    semantic_wire_id(word)
}

fn semantic_wire_id(word: &SaijikiWordAsset) -> Option<String> {
    word.id
        .clone()
        .or_else(|| word.score_value.clone())
        .or_else(|| word.surface_en.as_deref().map(canonical_wire_id))
}

pub(crate) fn canonical_wire_id(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'-' | b' ' => '_',
            _ => byte as char,
        })
        .collect()
}

/// A stable failure while deriving a typed Saijiki projection from its asset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SaijikiProjectionError {
    MissingCategory {
        key: String,
    },
    MissingRelation {
        relation_type: String,
    },
    MissingLanguageSurface {
        category_key: String,
        surface_ja: String,
        language: ResolvedInstructionLanguage,
    },
    InvalidEnglishLemma {
        category_key: String,
        surface_ja: String,
        lemma: String,
    },
    IneligibleEnglishGrammar {
        category_key: String,
        surface_ja: String,
    },
    IncompatibleEnglishGrammarForm {
        category_key: String,
        surface_ja: String,
        lexical_class: &'static str,
        form: &'static str,
    },
    DuplicateEnglishGrammaticalForm {
        category_key: String,
        surface_ja: String,
        form: &'static str,
    },
    CanonicalEnglishFormMismatch {
        category_key: String,
        surface_ja: String,
        surface_en: String,
        projected: String,
    },
    ParserSurfaceCollision {
        surface: String,
        first_category_key: String,
        first_surface_ja: String,
        second_category_key: String,
        second_surface_ja: String,
    },
    ReservedParserSurfaceCollision {
        category_key: String,
        surface_ja: String,
        surface: String,
    },
    MarkerOrderMismatch {
        scope: String,
        language: ResolvedInstructionLanguage,
        missing: Vec<String>,
        unexpected: Vec<String>,
    },
    InvalidMarkerOrderEntry {
        scope: String,
        language: ResolvedInstructionLanguage,
        entry: String,
        matches: usize,
    },
    DuplicateMarkerMember {
        scope: String,
        language: ResolvedInstructionLanguage,
        marker: String,
    },
    MarkerClassOrderMismatch {
        missing: Vec<String>,
        unexpected: Vec<String>,
    },
    MissingScoreValue {
        category_key: String,
        surface_ja: String,
    },
    DuplicateScoreSurface {
        surface: String,
        first_value: String,
        second_value: String,
    },
    MissingSemanticAliasTarget {
        category_key: String,
        alias: String,
    },
    SemanticAliasCategoryCrossing {
        category_key: String,
        alias: String,
    },
    SemanticAliasCycle {
        category_key: String,
        identity: String,
    },
    ConflictingSemanticAlias {
        category_key: String,
        identity: String,
    },
    SharedSurfaceWithoutPartner {
        category_key: String,
        surface_ja: String,
        partner_category_key: String,
    },
}

impl SaijikiProjectionError {
    /// Stable machine-readable failure classification.
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::MissingCategory { .. } => "missing_category",
            Self::MissingRelation { .. } => "missing_relation",
            Self::MissingLanguageSurface { .. } => "missing_language_surface",
            Self::InvalidEnglishLemma { .. } => "invalid_english_lemma",
            Self::IneligibleEnglishGrammar { .. } => "ineligible_english_grammar",
            Self::IncompatibleEnglishGrammarForm { .. } => "incompatible_english_grammar_form",
            Self::DuplicateEnglishGrammaticalForm { .. } => "duplicate_english_grammatical_form",
            Self::CanonicalEnglishFormMismatch { .. } => "canonical_english_form_mismatch",
            Self::ParserSurfaceCollision { .. } => "parser_surface_collision",
            Self::ReservedParserSurfaceCollision { .. } => "reserved_parser_surface_collision",
            Self::MarkerOrderMismatch { .. } => "marker_order_mismatch",
            Self::InvalidMarkerOrderEntry { .. } => "invalid_marker_order_entry",
            Self::DuplicateMarkerMember { .. } => "duplicate_marker_member",
            Self::MarkerClassOrderMismatch { .. } => "marker_class_order_mismatch",
            Self::MissingScoreValue { .. } => "missing_score_value",
            Self::DuplicateScoreSurface { .. } => "duplicate_score_surface",
            Self::MissingSemanticAliasTarget { .. } => "missing_semantic_alias_target",
            Self::SemanticAliasCategoryCrossing { .. } => "semantic_alias_category_crossing",
            Self::SemanticAliasCycle { .. } => "semantic_alias_cycle",
            Self::ConflictingSemanticAlias { .. } => "conflicting_semantic_alias",
            Self::SharedSurfaceWithoutPartner { .. } => "shared_surface_without_partner",
        }
    }
}

impl fmt::Display for SaijikiProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingCategory { key } => {
                write!(formatter, "Saijiki category is missing: {key}")
            }
            Self::MissingRelation { relation_type } => {
                write!(formatter, "Saijiki relation is missing: {relation_type}")
            }
            Self::MissingLanguageSurface {
                category_key,
                surface_ja,
                language,
            } => write!(
                formatter,
                "Saijiki word has no {} surface: {category_key}/{surface_ja}",
                language.as_str()
            ),
            Self::InvalidEnglishLemma {
                category_key,
                surface_ja,
                lemma,
            } => write!(
                formatter,
                "Saijiki English lemma is invalid: {category_key}/{surface_ja}: {lemma:?}"
            ),
            Self::IneligibleEnglishGrammar {
                category_key,
                surface_ja,
            } => write!(
                formatter,
                "Saijiki English grammar belongs to an ineligible row: {category_key}/{surface_ja}"
            ),
            Self::IncompatibleEnglishGrammarForm {
                category_key,
                surface_ja,
                lexical_class,
                form,
            } => write!(
                formatter,
                "Saijiki English grammatical form is incompatible: {category_key}/{surface_ja}: {lexical_class}/{form}"
            ),
            Self::DuplicateEnglishGrammaticalForm {
                category_key,
                surface_ja,
                form,
            } => write!(
                formatter,
                "Saijiki English grammatical form is duplicated: {category_key}/{surface_ja}: {form}"
            ),
            Self::CanonicalEnglishFormMismatch {
                category_key,
                surface_ja,
                surface_en,
                projected,
            } => write!(
                formatter,
                "Saijiki canonical English form mismatch: {category_key}/{surface_ja}: surface={surface_en}, projected={projected}"
            ),
            Self::ParserSurfaceCollision {
                surface,
                first_category_key,
                first_surface_ja,
                second_category_key,
                second_surface_ja,
            } => write!(
                formatter,
                "Saijiki English parser surface is ambiguous: {surface} ({first_category_key}/{first_surface_ja}, {second_category_key}/{second_surface_ja})"
            ),
            Self::ReservedParserSurfaceCollision {
                category_key,
                surface_ja,
                surface,
            } => write!(
                formatter,
                "Saijiki English parser surface collides with a reserved grammar surface: {category_key}/{surface_ja}: {surface}"
            ),
            Self::MarkerOrderMismatch {
                scope,
                language,
                missing,
                unexpected,
            } => write!(
                formatter,
                "Saijiki marker order mismatch for {scope}/{}: missing={missing:?}, unexpected={unexpected:?}",
                language.as_str()
            ),
            Self::InvalidMarkerOrderEntry {
                scope,
                language,
                entry,
                matches,
            } => write!(
                formatter,
                "Saijiki marker order entry is not uniquely mapped for {scope}/{}: {entry} ({matches} matches)",
                language.as_str()
            ),
            Self::DuplicateMarkerMember {
                scope,
                language,
                marker,
            } => write!(
                formatter,
                "Saijiki enabled marker is duplicated for {scope}/{}: {marker}",
                language.as_str()
            ),
            Self::MarkerClassOrderMismatch {
                missing,
                unexpected,
            } => write!(
                formatter,
                "Saijiki marker class order mismatch: missing={missing:?}, unexpected={unexpected:?}"
            ),
            Self::MissingScoreValue {
                category_key,
                surface_ja,
            } => write!(
                formatter,
                "Saijiki score value is missing: {category_key}/{surface_ja}"
            ),
            Self::DuplicateScoreSurface {
                surface,
                first_value,
                second_value,
            } => write!(
                formatter,
                "Saijiki score surface maps to conflicting values: {surface} ({first_value}, {second_value})"
            ),
            Self::MissingSemanticAliasTarget {
                category_key,
                alias,
            } => write!(
                formatter,
                "Saijiki semantic alias target is missing: {category_key}/{alias}"
            ),
            Self::SemanticAliasCategoryCrossing {
                category_key,
                alias,
            } => write!(
                formatter,
                "Saijiki semantic alias crosses categories: {category_key}/{alias}"
            ),
            Self::SemanticAliasCycle {
                category_key,
                identity,
            } => write!(
                formatter,
                "Saijiki semantic alias cycle: {category_key}/{identity}"
            ),
            Self::ConflictingSemanticAlias {
                category_key,
                identity,
            } => write!(
                formatter,
                "Saijiki semantic alias declaration is conflicting: {category_key}/{identity}"
            ),
            Self::SharedSurfaceWithoutPartner {
                category_key,
                surface_ja,
                partner_category_key,
            } => write!(
                formatter,
                "Saijiki word {category_key}/{surface_ja} shares its surface with \
                 {partner_category_key}, which has no word of the same surfaces"
            ),
        }
    }
}

impl std::error::Error for SaijikiProjectionError {}

/// One ordered category row for the reference projection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ReferenceCategoryProjection {
    pub name: String,
    pub words: Vec<String>,
}

/// One ordered category row for the Saijiki display projection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DisplayCategoryProjection {
    pub key: String,
    pub name_ja: String,
    pub name_en: String,
    pub words: Vec<String>,
}

/// One ordered marker row for a marker class in one resolved language.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MarkerClassProjection {
    pub marker_class: String,
    pub markers: Vec<String>,
}

/// One relation's fixed literals, with Japanese literals before English literals.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RelationLiteralProjection {
    pub relation_type: String,
    pub literals: Vec<String>,
}

/// One ordered bilingual surface-to-Score-wire pair.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SaijikiSurfaceScoreProjection {
    pub surface: String,
    pub score_value: String,
}

/// Ordered Score wire maps derived from the embedded Saijiki asset.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SaijikiScoreWireMaps {
    pub weight: Vec<SaijikiSurfaceScoreProjection>,
    pub color: Vec<SaijikiSurfaceScoreProjection>,
    pub surface_texture: Vec<SaijikiSurfaceScoreProjection>,
}

/// All language-specific, ordered Saijiki projections consumed by a host.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SaijikiDerivedProjection {
    pub prompt_block: String,
    pub texture_material_enumeration: String,
    pub shape_markers: Vec<String>,
    pub core_grammar_markers: Vec<String>,
    pub reference_categories: Vec<ReferenceCategoryProjection>,
    pub display_categories: Vec<DisplayCategoryProjection>,
}

/// Derive every language-specific projection from the embedded typed asset.
pub fn saijiki_derived_projection(
    language: ResolvedInstructionLanguage,
) -> Result<SaijikiDerivedProjection, SaijikiProjectionError> {
    static JA: OnceLock<Result<SaijikiDerivedProjection, SaijikiProjectionError>> = OnceLock::new();
    static EN: OnceLock<Result<SaijikiDerivedProjection, SaijikiProjectionError>> = OnceLock::new();
    let cache = match language {
        ResolvedInstructionLanguage::Ja => &JA,
        ResolvedInstructionLanguage::En => &EN,
    };
    cache
        .get_or_init(|| saijiki_derived_projection_from_asset(saijiki_asset(), language))
        .clone()
}

/// Return neutral physical descriptions for prompt-visible tools in asset order.
pub fn saijiki_tool_guidance(
    language: ResolvedInstructionLanguage,
) -> Result<String, SaijikiProjectionError> {
    saijiki_tool_guidance_from_asset(saijiki_asset(), language)
}

fn saijiki_tool_guidance_from_asset(
    asset: &SaijikiAsset,
    language: ResolvedInstructionLanguage,
) -> Result<String, SaijikiProjectionError> {
    let category = required_category(asset, "tezawari")?;
    Ok(category
        .words
        .iter()
        .filter(|word| word.prompt)
        .filter_map(|word| {
            let surface = language_surface(word, language)?;
            let description = word.physical_description.as_ref()?;
            let description = match language {
                ResolvedInstructionLanguage::Ja => &description.ja,
                ResolvedInstructionLanguage::En => &description.en,
            };
            Some(format!("{surface}: {description}"))
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The categories whose words' meanings a DDL-writing request reads: what a surface is
/// (おもて), how heavily it is laid (さばき), its grain (きめ) and how a line sways (ゆらぎ).
/// Their names alone told a writer nothing of their meaning (M1, 2026-11-18).
const MEANING_CATEGORIES: [&str; 4] = ["omote", "sabaki", "kime", "yuragi"];

/// Return the screen description of each prompt-visible word of the meaning categories, in
/// category and asset order, as `word: description` lines. Within a category, sentences that
/// two or more words' descriptions share word for word are said once, on a line after the
/// category's words that names those words (`word・word: sentence`), when that line is shorter
/// than the sentences it removes (BIII ②-1, 2026-12-09). The asset is read as it is.
pub fn saijiki_word_meanings(
    language: ResolvedInstructionLanguage,
) -> Result<String, SaijikiProjectionError> {
    saijiki_word_meanings_from_asset(saijiki_asset(), language)
}

fn saijiki_word_meanings_from_asset(
    asset: &SaijikiAsset,
    language: ResolvedInstructionLanguage,
) -> Result<String, SaijikiProjectionError> {
    let mut lines = Vec::new();
    for key in MEANING_CATEGORIES {
        let category = required_category(asset, key)?;
        let mut words = Vec::new();
        for word in category.words.iter().filter(|word| word.prompt) {
            let (Some(surface), Some(description)) =
                (language_surface(word, language), word.description.as_ref())
            else {
                continue;
            };
            let description = match language {
                ResolvedInstructionLanguage::Ja => &description.ja,
                ResolvedInstructionLanguage::En => &description.en,
            };
            words.push((surface, without_figure_note(description)));
        }
        lines.extend(word_meaning_lines(&words, language));
    }
    Ok(lines.join("\n"))
}

/// The lines of one meaning category: each word's line without the sentences said once for
/// several words, then one line for each set of words sharing sentences, in the order those
/// sentences first appear. Sentences end after 「。」 (Japanese) or before ". " (English).
fn word_meaning_lines(
    words: &[(&str, &str)],
    language: ResolvedInstructionLanguage,
) -> Vec<String> {
    let (joiner, word_separator, sentence_gap) = match language {
        ResolvedInstructionLanguage::Ja => ("", "・", 0),
        ResolvedInstructionLanguage::En => (" ", ", ", 1),
    };
    let sentences = words
        .iter()
        .map(|(_, description)| meaning_sentences(description, language))
        .collect::<Vec<_>>();
    let holders = |sentence: &str, eligible: &[bool]| {
        (0..words.len())
            .filter(|&index| eligible[index] && sentences[index].contains(&sentence))
            .collect::<Vec<_>>()
    };
    // A word whose every sentence is shared keeps its own line whole.
    let all = vec![true; words.len()];
    let eligible = (0..words.len())
        .map(|index| {
            !sentences[index]
                .iter()
                .all(|sentence| holders(sentence, &all).len() >= 2)
        })
        .collect::<Vec<_>>();
    // Each set of words sharing sentences, with those sentences, in first-appearance order.
    let mut groups: Vec<(Vec<usize>, Vec<&str>)> = Vec::new();
    for index in (0..words.len()).filter(|&index| eligible[index]) {
        for sentence in &sentences[index] {
            let members = holders(sentence, &eligible);
            if members.len() < 2 {
                continue;
            }
            match groups.iter_mut().find(|(set, _)| *set == members) {
                Some((_, shared)) if shared.contains(sentence) => {}
                Some((_, shared)) => shared.push(sentence),
                None => groups.push((members, vec![sentence])),
            }
        }
    }
    let char_len = |text: &str| text.chars().count();
    groups.retain(|(members, shared)| {
        let line = format!(
            "{}: {}",
            members
                .iter()
                .map(|&index| words[index].0)
                .collect::<Vec<_>>()
                .join(word_separator),
            shared.join(joiner)
        );
        let removed = members.len()
            * shared
                .iter()
                .map(|sentence| char_len(sentence) + sentence_gap)
                .sum::<usize>();
        char_len(&line) + 1 < removed
    });
    let mut lines = words
        .iter()
        .zip(&sentences)
        .enumerate()
        .map(|(index, ((surface, _), own))| {
            let kept = own
                .iter()
                .filter(|sentence| {
                    !groups.iter().any(|(members, shared)| {
                        members.contains(&index) && shared.contains(sentence)
                    })
                })
                .copied()
                .collect::<Vec<_>>();
            format!("{surface}: {}", kept.join(joiner))
        })
        .collect::<Vec<_>>();
    lines.extend(groups.iter().map(|(members, shared)| {
        format!(
            "{}: {}",
            members
                .iter()
                .map(|&index| words[index].0)
                .collect::<Vec<_>>()
                .join(word_separator),
            shared.join(joiner)
        )
    }));
    lines
}

fn meaning_sentences(description: &str, language: ResolvedInstructionLanguage) -> Vec<&str> {
    let mut sentences = Vec::new();
    let mut rest = description;
    let (end, skip) = match language {
        ResolvedInstructionLanguage::Ja => ("。", 0),
        ResolvedInstructionLanguage::En => (". ", 1),
    };
    while let Some(at) = rest.find(end) {
        let cut = at + end.len() - skip;
        sentences.push(&rest[..cut]);
        rest = &rest[cut + skip..];
    }
    if !rest.is_empty() {
        sentences.push(rest);
    }
    sentences
}

/// Drop the closing sentence that names the Saijiki screen's figure (「図は…」, "Left: …",
/// "Both halves show …"): the writer sees no figure (the author's choice, 2026-11-18).
fn without_figure_note(description: &str) -> &str {
    ["図は", " Left: ", " Both halves show "]
        .iter()
        .filter_map(|marker| description.find(marker))
        .min()
        .map_or(description, |at| description[..at].trim_end())
}

/// Derive every language-specific projection from a typed Saijiki asset.
///
/// This is public so callers that validate a separately supplied typed asset can receive the
/// same stable errors as the embedded-asset path. It never performs I/O or language resolution.
pub fn saijiki_derived_projection_from_asset(
    asset: &SaijikiAsset,
    language: ResolvedInstructionLanguage,
) -> Result<SaijikiDerivedProjection, SaijikiProjectionError> {
    validate_semantic_aliases(asset)?;
    validate_english_grammar(asset)?;
    validate_japanese_surfaces(asset)?;
    let prompt_rows = prompt_rows(asset, language)?;
    let prompt_block = prompt_rows
        .iter()
        .zip(
            asset
                .categories
                .iter()
                .filter(|category| offers_prompt_word(category, language)),
        )
        .map(|(row, category)| {
            Ok(format!(
                "{}: {}",
                row.name,
                prompt_surfaces(category, language)?.join(word_joiner(language))
            ))
        })
        .collect::<Result<Vec<_>, SaijikiProjectionError>>()?
        .join("\n");

    let texture_words = prompt_surfaces(required_category(asset, "tezawari")?, language)?;
    let texture_material_enumeration = match language {
        ResolvedInstructionLanguage::Ja => texture_words.join("・"),
        ResolvedInstructionLanguage::En => match texture_words.as_slice() {
            [] => String::new(),
            [word] => word.clone(),
            words => format!(
                "{}, or {}",
                words[..words.len() - 1].join(", "),
                words.last().unwrap()
            ),
        },
    };

    let shape_markers = category_markers(required_category(asset, "katachi")?, language)?;
    let operation_markers = category_markers(required_category(asset, "ugoki")?, language)?;
    let relation_markers = relation_markers(asset, language)?;
    let mut core_grammar_markers = shape_markers.clone();
    core_grammar_markers.extend(operation_markers);
    core_grammar_markers.extend(relation_markers);

    let mut display_categories = Vec::with_capacity(asset.categories.len() + 1);
    for category in &asset.categories {
        let mut words: Vec<String> = category
            .words
            .iter()
            .filter(|word| word.display)
            .filter_map(|word| language_surface(word, language).map(str::to_owned))
            .collect();
        // The canvas ratio declaration (DDL 26) speaks of the canvas itself, as
        // a ground does, so じ lists it last. It is a sentence a host writes,
        // read before any word, so it is no Saijiki word: shown, never parsed
        // as one and never offered to a model.
        if category.key == "ji" {
            words.push(
                match language {
                    ResolvedInstructionLanguage::Ja => crate::CANVAS_RATIO_HEAD_JA,
                    ResolvedInstructionLanguage::En => "aspect ratio",
                }
                .to_owned(),
            );
        }
        display_categories.push(DisplayCategoryProjection {
            key: category.key.clone(),
            name_ja: category.name_ja.clone(),
            name_en: category.name_en.clone(),
            words,
        });
    }
    let relations_by_type: HashMap<&str, &RelationAsset> = asset
        .relations
        .iter()
        .map(|relation| (relation.relation_type.as_str(), relation))
        .collect();
    let relation_words = asset
        .relation_display_order
        .iter()
        .map(|relation_type| {
            relations_by_type
                .get(relation_type.as_str())
                .ok_or_else(|| SaijikiProjectionError::MissingRelation {
                    relation_type: relation_type.clone(),
                })
                .map(|relation| relation_surface(relation, language).to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    display_categories.push(DisplayCategoryProjection {
        key: "aida".to_owned(),
        name_ja: "あいだ".to_owned(),
        name_en: "relations".to_owned(),
        words: relation_words,
    });

    Ok(SaijikiDerivedProjection {
        prompt_block,
        texture_material_enumeration,
        shape_markers,
        core_grammar_markers,
        reference_categories: prompt_rows,
        display_categories,
    })
}

/// Return the ordered marker-class table for one resolved language.
pub fn saijiki_marker_class_table(
    language: ResolvedInstructionLanguage,
) -> Result<Vec<MarkerClassProjection>, SaijikiProjectionError> {
    let asset = saijiki_asset();
    let by_class: HashMap<&str, &SaijikiCategoryAsset> = asset
        .categories
        .iter()
        .filter_map(|category| match category.marker_class.as_deref() {
            Some("shape" | "operation") | None => None,
            Some(marker_class) => Some((marker_class, category)),
        })
        .collect();
    let expected: BTreeSet<&str> = asset
        .marker_class_order
        .iter()
        .map(String::as_str)
        .collect();
    let actual: BTreeSet<&str> = by_class.keys().copied().collect();
    if expected != actual {
        return Err(SaijikiProjectionError::MarkerClassOrderMismatch {
            missing: expected
                .difference(&actual)
                .map(|value| (*value).to_owned())
                .collect(),
            unexpected: actual
                .difference(&expected)
                .map(|value| (*value).to_owned())
                .collect(),
        });
    }
    asset
        .marker_class_order
        .iter()
        .map(|marker_class| {
            let category = by_class[marker_class.as_str()];
            Ok(MarkerClassProjection {
                marker_class: marker_class.clone(),
                markers: category_markers(category, language)?,
            })
        })
        .collect()
}

/// Return relation literals in their asset storage order.
pub fn saijiki_relation_literal_table() -> Vec<RelationLiteralProjection> {
    saijiki_asset()
        .relations
        .iter()
        .map(|relation| RelationLiteralProjection {
            relation_type: relation.relation_type.clone(),
            literals: relation
                .literals_ja
                .iter()
                .chain(&relation.literals_en)
                .cloned()
                .collect(),
        })
        .collect()
}

/// Return ordered Score wire maps, preserving category and Japanese-then-English surface order.
pub fn saijiki_score_wire_maps() -> Result<SaijikiScoreWireMaps, SaijikiProjectionError> {
    let asset = saijiki_asset();
    Ok(SaijikiScoreWireMaps {
        weight: surface_score_pairs(required_category(asset, "tezawari")?, &[])?,
        color: surface_score_pairs(required_category(asset, "iro")?, &[])?,
        surface_texture: surface_score_pairs(
            required_category(asset, "omote")?,
            &["濃い", "薄い"],
        )?,
    })
}

fn required_category<'a>(
    asset: &'a SaijikiAsset,
    key: &str,
) -> Result<&'a SaijikiCategoryAsset, SaijikiProjectionError> {
    asset
        .categories
        .iter()
        .find(|category| category.key == key)
        .ok_or_else(|| SaijikiProjectionError::MissingCategory {
            key: key.to_owned(),
        })
}

fn word_joiner(language: ResolvedInstructionLanguage) -> &'static str {
    match language {
        ResolvedInstructionLanguage::Ja => "、",
        ResolvedInstructionLanguage::En => ", ",
    }
}

fn language_surface(
    word: &SaijikiWordAsset,
    language: ResolvedInstructionLanguage,
) -> Option<&str> {
    match language {
        ResolvedInstructionLanguage::Ja => Some(word.surface_ja.as_str()),
        ResolvedInstructionLanguage::En => word.surface_en.as_deref(),
    }
}

fn required_language_surface<'a>(
    category: &SaijikiCategoryAsset,
    word: &'a SaijikiWordAsset,
    language: ResolvedInstructionLanguage,
) -> Result<&'a str, SaijikiProjectionError> {
    language_surface(word, language).ok_or_else(|| SaijikiProjectionError::MissingLanguageSurface {
        category_key: category.key.clone(),
        surface_ja: word.surface_ja.clone(),
        language,
    })
}

fn annotated_word(
    category: &SaijikiCategoryAsset,
    word: &SaijikiWordAsset,
    language: ResolvedInstructionLanguage,
) -> Result<String, SaijikiProjectionError> {
    let surface = required_language_surface(category, word, language)?;
    if word.default {
        Ok(match language {
            ResolvedInstructionLanguage::Ja => format!("{surface}(既定)"),
            ResolvedInstructionLanguage::En => format!("{surface} (default)"),
        })
    } else {
        Ok(surface.to_owned())
    }
}

fn prompt_words(
    category: &SaijikiCategoryAsset,
    language: ResolvedInstructionLanguage,
) -> Result<Vec<String>, SaijikiProjectionError> {
    category
        .words
        .iter()
        .filter(|word| word.prompt && language_surface(word, language).is_some())
        .map(|word| annotated_word(category, word, language))
        .collect()
}

fn prompt_surfaces(
    category: &SaijikiCategoryAsset,
    language: ResolvedInstructionLanguage,
) -> Result<Vec<String>, SaijikiProjectionError> {
    category
        .words
        .iter()
        .filter(|word| word.prompt && language_surface(word, language).is_some())
        .map(|word| required_language_surface(category, word, language).map(str::to_owned))
        .collect()
}

fn offers_prompt_word(
    category: &SaijikiCategoryAsset,
    language: ResolvedInstructionLanguage,
) -> bool {
    category
        .words
        .iter()
        .any(|word| word.prompt && language_surface(word, language).is_some())
}

fn prompt_rows(
    asset: &SaijikiAsset,
    language: ResolvedInstructionLanguage,
) -> Result<Vec<ReferenceCategoryProjection>, SaijikiProjectionError> {
    asset
        .categories
        .iter()
        // A category none of whose words is offered to a model (こうてい, Saijiki v4) has no
        // row: its name would otherwise reach every prompt that lists the categories.
        .filter(|category| offers_prompt_word(category, language))
        .map(|category| {
            Ok(ReferenceCategoryProjection {
                name: match language {
                    ResolvedInstructionLanguage::Ja => category.name_ja.clone(),
                    ResolvedInstructionLanguage::En => category.name_en.clone(),
                },
                words: prompt_words(category, language)?,
            })
        })
        .collect()
}

fn marker_names(word: &SaijikiWordAsset, language: ResolvedInstructionLanguage) -> Vec<String> {
    let override_names = match language {
        ResolvedInstructionLanguage::Ja => &word.marker_surfaces_ja,
        ResolvedInstructionLanguage::En => &word.marker_surfaces_en,
    };
    override_names.clone().unwrap_or_else(|| {
        language_surface(word, language)
            .map(|surface| vec![surface.to_owned()])
            .unwrap_or_default()
    })
}

fn category_markers(
    category: &SaijikiCategoryAsset,
    language: ResolvedInstructionLanguage,
) -> Result<Vec<String>, SaijikiProjectionError> {
    let enabled = category
        .words
        .iter()
        .filter(|word| word.marker.unwrap_or(word.prompt))
        .filter(|word| language_surface(word, language).is_some())
        .flat_map(|word| marker_names(word, language))
        .collect::<Vec<_>>();
    let enabled_set = unique_marker_members(category, language, &enabled)?;
    let order = match language {
        ResolvedInstructionLanguage::Ja => category.marker_order_ja.as_ref(),
        ResolvedInstructionLanguage::En => category.marker_order_en.as_ref(),
    };
    let Some(order) = order else {
        return Ok(enabled);
    };
    let mut selected = Vec::with_capacity(order.len());
    for entry in order {
        let matches = category
            .words
            .iter()
            .filter(|word| {
                marker_names(word, language)
                    .iter()
                    .any(|name| name == entry)
            })
            .collect::<Vec<_>>();
        let [word] = matches.as_slice() else {
            return Err(SaijikiProjectionError::InvalidMarkerOrderEntry {
                scope: category.key.clone(),
                language,
                entry: entry.clone(),
                matches: matches.len(),
            });
        };
        if word.marker.unwrap_or(word.prompt) && language_surface(word, language).is_some() {
            selected.push(entry.clone());
        }
    }
    let selected_set = unique_marker_members(category, language, &selected)?;
    if enabled_set != selected_set {
        return Err(SaijikiProjectionError::MarkerOrderMismatch {
            scope: category.key.clone(),
            language,
            missing: enabled_set
                .difference(&selected_set)
                .map(|value| (*value).to_owned())
                .collect(),
            unexpected: selected_set
                .difference(&enabled_set)
                .map(|value| (*value).to_owned())
                .collect(),
        });
    }
    Ok(selected)
}

fn unique_marker_members<'a>(
    category: &SaijikiCategoryAsset,
    language: ResolvedInstructionLanguage,
    markers: &'a [String],
) -> Result<BTreeSet<&'a str>, SaijikiProjectionError> {
    let mut unique = BTreeSet::new();
    for marker in markers {
        if !unique.insert(marker.as_str()) {
            return Err(SaijikiProjectionError::DuplicateMarkerMember {
                scope: category.key.clone(),
                language,
                marker: marker.clone(),
            });
        }
    }
    Ok(unique)
}

fn relation_surface(relation: &RelationAsset, language: ResolvedInstructionLanguage) -> &str {
    match language {
        ResolvedInstructionLanguage::Ja => &relation.surface_ja,
        ResolvedInstructionLanguage::En => &relation.surface_en,
    }
}

fn relation_markers(
    asset: &SaijikiAsset,
    language: ResolvedInstructionLanguage,
) -> Result<Vec<String>, SaijikiProjectionError> {
    let enabled = asset
        .relations
        .iter()
        .map(|relation| relation_surface(relation, language))
        .collect::<BTreeSet<_>>();
    let order = match language {
        ResolvedInstructionLanguage::Ja => &asset.relation_marker_order.ja,
        ResolvedInstructionLanguage::En => &asset.relation_marker_order.en,
    };
    let ordered: BTreeSet<&str> = order.iter().map(String::as_str).collect();
    if enabled != ordered {
        return Err(SaijikiProjectionError::MarkerOrderMismatch {
            scope: "relations".to_owned(),
            language,
            missing: enabled
                .difference(&ordered)
                .map(|value| (*value).to_owned())
                .collect(),
            unexpected: ordered
                .difference(&enabled)
                .map(|value| (*value).to_owned())
                .collect(),
        });
    }
    Ok(order.clone())
}

fn surface_score_pairs(
    category: &SaijikiCategoryAsset,
    explicit_exclusions: &[&str],
) -> Result<Vec<SaijikiSurfaceScoreProjection>, SaijikiProjectionError> {
    let mut pairs = Vec::new();
    let mut values_by_surface = HashMap::<&str, &str>::new();
    for word in &category.words {
        if explicit_exclusions.contains(&word.surface_ja.as_str()) {
            continue;
        }
        let value = word.score_value.as_deref().ok_or_else(|| {
            SaijikiProjectionError::MissingScoreValue {
                category_key: category.key.clone(),
                surface_ja: word.surface_ja.clone(),
            }
        })?;
        for surface in std::iter::once(word.surface_ja.as_str()).chain(word.surface_en.as_deref()) {
            if let Some(first_value) = values_by_surface.insert(surface, value)
                && first_value != value
            {
                return Err(SaijikiProjectionError::DuplicateScoreSurface {
                    surface: surface.to_owned(),
                    first_value: first_value.to_owned(),
                    second_value: value.to_owned(),
                });
            }
            pairs.push(SaijikiSurfaceScoreProjection {
                surface: surface.to_owned(),
                score_value: value.to_owned(),
            });
        }
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_grammar_has_every_v5_capability_and_the_retired_editions_none() {
        let v5 = SaijikiEdition::CURRENT.grammar();
        // Destructured in full, so a capability added later must be stated here.
        let GrammarCapabilities {
            retires_orientation_phrase,
            retires_connected_phrases,
            crescent_width_alone,
            numeric_size_boundary,
            numeric_dimension_spans,
            group_leading_range,
            english_with_leading_range,
        } = v5;
        assert!(
            retires_orientation_phrase
                && retires_connected_phrases
                && crescent_width_alone
                && numeric_size_boundary
                && numeric_dimension_spans
                && group_leading_range
                && english_with_leading_range
        );
        for edition in [
            SaijikiEdition::V1,
            SaijikiEdition::V2,
            SaijikiEdition::V3,
            SaijikiEdition::V4,
        ] {
            let GrammarCapabilities {
                retires_orientation_phrase,
                retires_connected_phrases,
                crescent_width_alone,
                numeric_size_boundary,
                numeric_dimension_spans,
                group_leading_range,
                english_with_leading_range,
            } = edition.grammar();
            assert!(
                !(retires_orientation_phrase
                    || retires_connected_phrases
                    || crescent_width_alone
                    || numeric_size_boundary
                    || numeric_dimension_spans
                    || group_leading_range
                    || english_with_leading_range),
                "{edition:?}"
            );
        }
        // The reader decides the grammar: the v4 reader reads the v4 grammar.
        assert_eq!(reader().grammar(), v5);
        assert_ne!(read_v4(|| reader().grammar()), v5);
    }

    #[test]
    fn the_retired_edition_list_matches_the_editions_and_their_embedded_assets() {
        let mut from_editions = Vec::new();
        for edition in [
            SaijikiEdition::V1,
            SaijikiEdition::V2,
            SaijikiEdition::V3,
            SaijikiEdition::V4,
            SaijikiEdition::V5,
        ] {
            // An exhaustive match: a new edition must say whether it is current or retired.
            match edition {
                SaijikiEdition::V1
                | SaijikiEdition::V2
                | SaijikiEdition::V3
                | SaijikiEdition::V4 => from_editions.push(edition.asset_id()),
                SaijikiEdition::V5 => assert_eq!(edition, SaijikiEdition::CURRENT),
            }
            assert_eq!(edition.asset().asset_id, edition.asset_id());
        }
        assert_eq!(from_editions, RETIRED_SAIJIKI_ASSET_IDS);
        assert_eq!(SaijikiEdition::CURRENT.asset_id(), SAIJIKI_ASSET_ID);
        for id in RETIRED_SAIJIKI_ASSET_IDS {
            assert_eq!(
                saijiki_edition_status(id),
                Some(SaijikiEditionStatus::Retired)
            );
        }
        assert_eq!(
            saijiki_edition_status(SAIJIKI_ASSET_ID),
            Some(SaijikiEditionStatus::Current)
        );
        assert_eq!(saijiki_edition_status("inku.saijiki.v6"), None);
        assert_eq!(saijiki_edition_status(""), None);
    }

    #[test]
    fn tool_guidance_is_bilingual_ordered_and_prompt_only() {
        let ja = saijiki_tool_guidance(ResolvedInstructionLanguage::Ja).unwrap();
        let en = saijiki_tool_guidance(ResolvedInstructionLanguage::En).unwrap();
        // Saijiki v5: the twelve tools in the asset's order.
        let expected_ja = [
            "銀筆",
            "鉛筆",
            "ペン",
            "チョーク",
            "オイルパステル",
            "ガッシュ",
            "水彩",
            "油彩",
            "ペインティングナイフ",
            "エッチング",
            "デジタル",
            "製図ペン",
        ];
        let expected_en = [
            "silverpoint",
            "pencil",
            "pen",
            "chalk",
            "oil pastel",
            "gouache",
            "watercolor",
            "oil paint",
            "painting knife",
            "etching",
            "digital",
            "technical pen",
        ];
        let ja_lines = ja.lines().collect::<Vec<_>>();
        let en_lines = en.lines().collect::<Vec<_>>();

        assert_eq!(ja_lines.len(), expected_ja.len());
        assert_eq!(en_lines.len(), expected_en.len());
        for ((ja_line, en_line), (ja_surface, en_surface)) in ja_lines
            .iter()
            .zip(&en_lines)
            .zip(expected_ja.iter().zip(expected_en))
        {
            assert!(ja_line.starts_with(&format!("{ja_surface}: ")));
            assert!(en_line.starts_with(&format!("{en_surface}: ")));
        }
        assert!(!ja.contains("既定"));
        assert!(!en.contains("default"));
        assert!(!ja.contains("brush_thin"));
        assert!(!en.contains("brush_thin"));

        let mut asset: SaijikiAsset = serde_json::from_slice(SAIJIKI_ASSET_BYTES).unwrap();
        let tools = asset
            .categories
            .iter_mut()
            .find(|category| category.key == "tezawari")
            .unwrap();
        tools
            .words
            .iter_mut()
            .find(|word| word.surface_ja == "デジタル")
            .unwrap()
            .prompt = false;

        let filtered_ja =
            saijiki_tool_guidance_from_asset(&asset, ResolvedInstructionLanguage::Ja).unwrap();
        let filtered_en =
            saijiki_tool_guidance_from_asset(&asset, ResolvedInstructionLanguage::En).unwrap();

        assert_eq!(filtered_ja.lines().count(), expected_ja.len() - 1);
        assert_eq!(filtered_en.lines().count(), expected_en.len() - 1);
        assert!(!filtered_ja.contains("デジタル"));
        assert!(!filtered_en.contains("digital"));
    }
}
