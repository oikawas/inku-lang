//! Meaning-neutral lexeme recognition over a source-preserving DDL document.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use serde::Serialize;

use crate::{
    CanonicalRelationForm, CanonicalRelationIdentity, ExactDecimal, GeometryKeyword, MarkerId,
    NormalizedDdlDocument, ResolvedInstructionLanguage,
    grammar_markers::{MarkerMatchKind, grammar_marker_definitions},
    saijiki::{SaijikiEdition, canonical_relation_identity, parser_candidate_surfaces},
};

/// Stable identity for the neutral parser foundation.
pub const NEUTRAL_LEXEME_PARSER_SCHEMA_ID: &str = "inku.neutral-lexeme-parser.v16";

/// A half-open UTF-8 byte span into the source document.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct SourceSpan {
    pub start_byte: usize,
    pub end_byte: usize,
}

/// One meaning-neutral recognized lexical item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NeutralToken {
    pub span: SourceSpan,
    pub surface: String,
    pub kind: NeutralTokenKind,
}

/// Closed core modifier dimension independent of the Saijiki asset.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreModifierDimension {
    ShapeForm,
    ShapeSides,
    Thinness,
    RelativeScale,
}

impl CoreModifierDimension {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ShapeForm => "shape_form",
            Self::ShapeSides => "shape_sides",
            Self::Thinness => "thinness",
            Self::RelativeScale => "relative_scale",
        }
    }
}

/// Closed core modifier value independent of localized source spelling.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum CoreModifierValue {
    Regular,
    Sides(u64),
    Fine,
    ExtraFine,
    Thick,
    ExtraThick,
    SlightlySmall,
    Small,
    VerySmall,
    Normal,
    SlightlyLarge,
    Large,
    VeryLarge,
    ExtraLarge,
    Huge,
}

impl CoreModifierValue {
    pub const fn dimension(self) -> CoreModifierDimension {
        match self {
            Self::Regular => CoreModifierDimension::ShapeForm,
            Self::Sides(_) => CoreModifierDimension::ShapeSides,
            Self::Fine | Self::ExtraFine | Self::Thick | Self::ExtraThick => {
                CoreModifierDimension::Thinness
            }
            _ => CoreModifierDimension::RelativeScale,
        }
    }

    pub fn from_semantic_ref(category: &str, id: &str) -> Option<Self> {
        let value = match id {
            "regular" => Self::Regular,
            "fine" => Self::Fine,
            "extra_fine" => Self::ExtraFine,
            "thick" => Self::Thick,
            "extra_thick" => Self::ExtraThick,
            "slightly_small" => Self::SlightlySmall,
            "small" => Self::Small,
            "very_small" => Self::VerySmall,
            "normal" => Self::Normal,
            "slightly_large" => Self::SlightlyLarge,
            "large" => Self::Large,
            "very_large" => Self::VeryLarge,
            "extra_large" => Self::ExtraLarge,
            "huge" => Self::Huge,
            _ => return None,
        };
        (value.dimension().as_str() == category).then_some(value)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Sides(_) => "sides",
            Self::Fine => "fine",
            Self::ExtraFine => "extra_fine",
            Self::Thick => "thick",
            Self::ExtraThick => "extra_thick",
            Self::SlightlySmall => "slightly_small",
            Self::Small => "small",
            Self::VerySmall => "very_small",
            Self::Normal => "normal",
            Self::SlightlyLarge => "slightly_large",
            Self::Large => "large",
            Self::VeryLarge => "very_large",
            Self::ExtraLarge => "extra_large",
            Self::Huge => "huge",
        }
    }
}

/// Language-independent identity of one recognized core modifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CoreModifierIdentity {
    pub dimension: CoreModifierDimension,
    pub value: CoreModifierValue,
}

/// The lexical identity of a recognized item, before typed composition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NeutralTokenKind {
    ConstrainedShape {
        canonical_surface_ja: String,
        constraint: crate::ShapeConstraint,
    },
    CoreModifier(CoreModifierIdentity),
    SaijikiWord {
        asset_id: String,
        category_key: String,
        canonical_surface_ja: String,
    },
    SaijikiRelation {
        asset_id: String,
        relation_type: String,
        canonical_identity: CanonicalRelationIdentity,
    },
    GrammarMarker(MarkerId),
    FunctionWord,
    GeometryKeyword {
        keyword: GeometryKeyword,
    },
    ExactNumber {
        value: u64,
    },
    ExactDecimal {
        value: ExactDecimal,
    },
}

/// Stable parser diagnostic classes without an aggregate resolution policy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NeutralDiagnosticKind {
    InvalidNumericPosition,
    InvalidExactDecimal,
    Hole,
    Conflict,
    Unknown,
}

impl NeutralDiagnosticKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidNumericPosition => "invalid_numeric_position",
            Self::InvalidExactDecimal => "invalid_exact_decimal",
            Self::Hole => "hole",
            Self::Conflict => "conflict",
            Self::Unknown => "unknown",
        }
    }
}

/// One source-preserving parser diagnostic.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NeutralDiagnostic {
    pub span: SourceSpan,
    pub surface: String,
    pub kind: NeutralDiagnosticKind,
    /// Whether the surface was recognized but deliberately delivered as a diagnostic.
    pub recognized: bool,
}

/// Ordered, partial lexical recognition without defaults or typed composition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NeutralParseResult {
    pub tokens: Vec<NeutralToken>,
    pub diagnostics: Vec<NeutralDiagnostic>,
    pub recognized_delivery_count: usize,
}

// V1 closed Japanese morphology classes. These are grammatical classes over accepted
// canonical rows, not aliases or independent semantic vocabulary.
const JAPANESE_COLOR_I_ADJECTIVE_STEMS_V1: &[&str] = &["白", "黒", "青", "赤"];
// The color nouns that take い only after 色 (`黄色い`), DDL 42.
const JAPANESE_COLOR_IROI_ADJECTIVE_STEMS_V1: &[&str] = &["黄"];
const JAPANESE_COUNTERS_V1: &[&str] = &["本", "個", "枚"];

pub(crate) fn is_japanese_counter_surface(surface: &str) -> bool {
    JAPANESE_COUNTERS_V1.contains(&surface) || surface == "つ"
}

/// A size keyword takes the number after it as one dimension of its shape;
/// canvas, axis, position, and range keywords place rather than size.
pub(crate) fn is_numeric_size_keyword(keyword: GeometryKeyword) -> bool {
    matches!(
        keyword,
        GeometryKeyword::Radius
            | GeometryKeyword::Diameter
            | GeometryKeyword::StrokeWidth
            | GeometryKeyword::Length
            | GeometryKeyword::Chord
            | GeometryKeyword::Sagitta
            | GeometryKeyword::Width
            | GeometryKeyword::Height
            | GeometryKeyword::Side
    )
}
const GROUP_LAYOUT_FUNCTION_WORDS_JA: &[&str] = &["重ねて", "並べて"];
const GROUP_LAYOUT_FUNCTION_WORDS_EN: &[&str] = &["overlapping", "side by side"];
const NATIVE_TSU_CARDINALS_JA: &[(&str, u64)] = &[
    ("ひとつ", 1),
    ("ふたつ", 2),
    ("みっつ", 3),
    ("よっつ", 4),
    ("いつつ", 5),
    ("むっつ", 6),
    ("ななつ", 7),
    ("やっつ", 8),
    ("ここのつ", 9),
    ("とお", 10),
];
const QUALITATIVE_QUANTITIES_JA: &[&str] =
    &["少し", "数個", "いくつか", "たくさん", "多数", "無数"];
const QUALITATIVE_QUANTITIES_EN: &[&str] = &["a few", "several", "many", "numerous", "countless"];
const THINNESS_SURFACES_JA: &[(&str, CoreModifierValue)] = &[
    ("ごく細い", CoreModifierValue::ExtraFine),
    ("細い", CoreModifierValue::Fine),
    ("ごく太い", CoreModifierValue::ExtraThick),
    ("太い", CoreModifierValue::Thick),
];
const THINNESS_SURFACES_EN: &[(&str, CoreModifierValue)] = &[
    ("extra-fine", CoreModifierValue::ExtraFine),
    ("thin", CoreModifierValue::Fine),
    ("extra-thick", CoreModifierValue::ExtraThick),
    ("thick", CoreModifierValue::Thick),
];
const RELATIVE_SCALE_SURFACES_JA: &[(&str, CoreModifierValue)] = &[
    ("とても小さな", CoreModifierValue::VerySmall),
    ("とても小さい", CoreModifierValue::VerySmall),
    ("普通の大きさ", CoreModifierValue::Normal),
    ("とても大きな", CoreModifierValue::VeryLarge),
    ("とても大きい", CoreModifierValue::VeryLarge),
    ("特大の", CoreModifierValue::ExtraLarge),
    ("巨大な", CoreModifierValue::Huge),
    ("小さめ", CoreModifierValue::SlightlySmall),
    ("小さな", CoreModifierValue::Small),
    ("小さい", CoreModifierValue::Small),
    ("大きめ", CoreModifierValue::SlightlyLarge),
    ("大きな", CoreModifierValue::Large),
    ("大きい", CoreModifierValue::Large),
];
const RELATIVE_SCALE_SURFACES_EN: &[(&str, CoreModifierValue)] = &[
    ("slightly small", CoreModifierValue::SlightlySmall),
    ("very small", CoreModifierValue::VerySmall),
    ("normal-sized", CoreModifierValue::Normal),
    ("slightly large", CoreModifierValue::SlightlyLarge),
    ("very large", CoreModifierValue::VeryLarge),
    ("extra-large", CoreModifierValue::ExtraLarge),
    ("huge", CoreModifierValue::Huge),
    ("small", CoreModifierValue::Small),
    ("large", CoreModifierValue::Large),
];

/// A read-only projection of the existing non-Saijiki modifier forms.
/// Recognition still requires the parser's original boundary and head context.
pub struct CoreModifierSurfaceForms {
    pub regular: &'static str,
    pub sides_prefix: &'static str,
    pub thinness: &'static [(&'static str, CoreModifierValue)],
    pub relative_scale: &'static [(&'static str, CoreModifierValue)],
}

/// The modifier forms the current edition reads.
pub fn core_modifier_surface_forms(
    language: ResolvedInstructionLanguage,
) -> CoreModifierSurfaceForms {
    core_modifier_surface_forms_in(crate::saijiki::reader(), language)
}

/// The modifier forms one edition reads. Saijiki v4 and v5 own their thinness words (ふとさ)
/// and v4 also its relative-scale words (おおきさ); each edition's forms are built from its own
/// asset. The editions before v4 read the fixed tables the migration needs to recognize their
/// documents.
pub(crate) fn core_modifier_surface_forms_in(
    edition: SaijikiEdition,
    language: ResolvedInstructionLanguage,
) -> CoreModifierSurfaceForms {
    let (regular, sides_prefix) = match language {
        ResolvedInstructionLanguage::Ja => ("正形", "辺数"),
        ResolvedInstructionLanguage::En => ("regular", "sides "),
    };
    let (thinness, relative_scale) = match (edition, language) {
        (SaijikiEdition::V5, _) => (
            asset_core_modifier_forms(SaijikiEdition::V5, language, "thinness"),
            asset_core_modifier_forms(SaijikiEdition::V5, language, "relative_scale"),
        ),
        (SaijikiEdition::V4, _) => (
            asset_core_modifier_forms(SaijikiEdition::V4, language, "thinness"),
            asset_core_modifier_forms(SaijikiEdition::V4, language, "relative_scale"),
        ),
        (_, ResolvedInstructionLanguage::Ja) => (THINNESS_SURFACES_JA, RELATIVE_SCALE_SURFACES_JA),
        (_, ResolvedInstructionLanguage::En) => (THINNESS_SURFACES_EN, RELATIVE_SCALE_SURFACES_EN),
    };
    CoreModifierSurfaceForms {
        regular,
        sides_prefix,
        thinness,
        relative_scale,
    }
}

/// The surfaces of one edition's asset words of one core modifier dimension, longest first
/// so a longer form is tried before a shorter one it contains (`very small` before `small`).
/// The canonical surface of a word comes before its other forms. Each edition builds from its
/// own asset: an edition whose asset changes a word is read with the changed word.
fn asset_core_modifier_forms(
    edition: SaijikiEdition,
    language: ResolvedInstructionLanguage,
    dimension: &str,
) -> &'static [(&'static str, CoreModifierValue)] {
    use std::sync::OnceLock;
    type Forms = [Vec<(&'static str, CoreModifierValue)>; 4];
    static V4_FORMS: OnceLock<Forms> = OnceLock::new();
    static V5_FORMS: OnceLock<Forms> = OnceLock::new();
    let build_all = |edition: SaijikiEdition| -> Forms {
        let build = |language: ResolvedInstructionLanguage, dimension: &str| {
            let mut forms = edition
                .asset()
                .categories
                .iter()
                .filter(|category| category.core_modifier.as_deref() == Some(dimension))
                .flat_map(|category| &category.words)
                .flat_map(|word| {
                    let value = word
                        .core_modifier_value
                        .as_deref()
                        .and_then(|id| CoreModifierValue::from_semantic_ref(dimension, id))
                        .expect("embedded core modifier words must name a modifier value");
                    parser_candidate_surfaces(word, language)
                        .into_iter()
                        .map(move |surface| match surface {
                            std::borrow::Cow::Borrowed(surface) => (surface, value),
                            std::borrow::Cow::Owned(_) => {
                                unreachable!("core modifier words have no derived English forms")
                            }
                        })
                })
                .collect::<Vec<_>>();
            forms.sort_by_key(|(surface, _)| std::cmp::Reverse(surface.chars().count()));
            forms
        };
        [
            build(ResolvedInstructionLanguage::Ja, "thinness"),
            build(ResolvedInstructionLanguage::Ja, "relative_scale"),
            build(ResolvedInstructionLanguage::En, "thinness"),
            build(ResolvedInstructionLanguage::En, "relative_scale"),
        ]
    };
    let forms = match edition {
        SaijikiEdition::V4 => V4_FORMS.get_or_init(|| build_all(SaijikiEdition::V4)),
        SaijikiEdition::V5 => V5_FORMS.get_or_init(|| build_all(SaijikiEdition::V5)),
        SaijikiEdition::V1 | SaijikiEdition::V2 | SaijikiEdition::V3 => {
            unreachable!("the retired editions read fixed tables, not asset words")
        }
    };
    let index = match (language, dimension) {
        (ResolvedInstructionLanguage::Ja, "thinness") => 0,
        (ResolvedInstructionLanguage::Ja, _) => 1,
        (ResolvedInstructionLanguage::En, "thinness") => 2,
        (ResolvedInstructionLanguage::En, _) => 3,
    };
    &forms[index]
}

const PRIORITY_FUNCTION: u8 = 1;
const PRIORITY_NUMBER: u8 = 2;
const PRIORITY_ASSET: u8 = 3;
const PRIORITY_CORE_MODIFIER: u8 = 3;
const PRIORITY_RELATIVE_SCALE: u8 = 4;

pub(crate) fn is_reserved_english_non_asset_surface(surface: &str) -> bool {
    THINNESS_SURFACES_EN
        .iter()
        .map(|(surface, _)| *surface)
        .chain(["slightly", "very", "normal-sized", "small"])
        .chain(
            grammar_marker_definitions(ResolvedInstructionLanguage::En)
                .map(|definition| definition.id.surface()),
        )
        .chain(QUALITATIVE_QUANTITIES_EN.iter().copied())
        .any(|reserved| reserved.eq_ignore_ascii_case(surface))
        || (!surface.is_empty() && surface.bytes().all(|byte| byte.is_ascii_digit()))
        || english_cardinal_at(surface, 0).is_some_and(|(end_byte, _)| end_byte == surface.len())
}

/// Whether a color or touch word of the reading edition spans exactly
/// `start..end`.
fn instrument_word_between(source: &str, start: usize, end: usize) -> bool {
    candidates_at(
        crate::saijiki::reader(),
        source,
        start,
        ResolvedInstructionLanguage::Ja,
        false,
    )
    .iter()
    .any(|candidate| {
        candidate.end_byte == end
            && (candidate.identity.starts_with("word:iro:")
                || candidate.identity.starts_with("word:tezawari:"))
    })
}

/// Whether Japanese color or touch words, joined as `赤いチョークの`, run from
/// `start` up to the particle `で` (`赤で`, `チョークの赤で`). Such a phrase is read
/// as words of its own, so a place annotation never starts inside it.
pub(crate) fn japanese_instrument_phrase_then_de(source: &str, start: usize) -> bool {
    fn from(source: &str, start: usize, depth: u8) -> bool {
        if depth == 0 || start >= source.len() {
            return false;
        }
        for end in source[start..]
            .char_indices()
            .map(|(offset, character)| start + offset + character.len_utf8())
            .take(16)
        {
            if !instrument_word_between(source, start, end) {
                continue;
            }
            let rest = &source[end..];
            if rest.starts_with('で') {
                return true;
            }
            let next = end + rest.strip_prefix('の').map_or(0, |_| 'の'.len_utf8());
            if from(source, next, depth - 1) {
                return true;
            }
        }
        false
    }
    from(source, start, 3)
}

/// Whether a Japanese color or touch word ends exactly at `end`, where the
/// particle `で` starts.
pub(crate) fn japanese_instrument_word_ends_at(source: &str, end: usize) -> bool {
    source[..end]
        .char_indices()
        .rev()
        .take(16)
        .any(|(start, _)| instrument_word_between(source, start, end))
}

/// Recognize source lexemes without rewriting source or completing their meaning.
pub fn parse_neutral_lexemes(document: &NormalizedDdlDocument) -> NeutralParseResult {
    parse_neutral_lexemes_in(crate::saijiki::reader(), document)
}

/// Recognize source lexemes with the words of one Saijiki edition. Only the current edition
/// compiles; a retired edition is read solely to migrate a saved document (SPEC §3.3).
pub(crate) fn parse_neutral_lexemes_in(
    edition: SaijikiEdition,
    document: &NormalizedDdlDocument,
) -> NeutralParseResult {
    let _memo = ParseMemoGuard::new();
    let plain = read_lexemes(edition, document, &[]);
    if !plain.tokens.iter().any(|t| {
        matches!(
            t.kind,
            NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::Width
            }
        )
    }) {
        return plain;
    }
    let widths = stroke_width_offsets(document.source(), &plain.tokens);
    if widths.is_empty() {
        plain
    } else {
        read_lexemes(edition, document, &widths)
    }
}

fn read_lexemes(
    edition: SaijikiEdition,
    document: &NormalizedDdlDocument,
    widths: &[usize],
) -> NeutralParseResult {
    let source = document.source();
    let language = document.language();
    let mut tokens: Vec<NeutralToken> = Vec::new();
    let mut diagnostics = Vec::new();
    let mut recognized_delivery_count = 0;
    let mut cursor = 0;
    let mut pending = None;

    while cursor < source.len() {
        match pending
            .take()
            .or_else(|| {
                let previous = tokens.last()?;
                let NeutralTokenKind::GeometryKeyword { keyword } = previous.kind else {
                    return None;
                };
                if !(is_numeric_size_keyword(keyword)
                    || matches!(keyword, GeometryKeyword::AxisX | GeometryKeyword::AxisY))
                    || !source[previous.span.end_byte..cursor].trim().is_empty()
                {
                    return None;
                }
                let (end_byte, value) =
                    crate::numeric_range::bare_measure(source, cursor, language)?;
                use crate::numeric_range::BareMeasure;
                Some(match value {
                    BareMeasure::Decimal(value) => Selection::Token {
                        end_byte,
                        kind: NeutralTokenKind::ExactDecimal { value },
                    },
                    BareMeasure::InvalidSpelling => Selection::InvalidMeasure {
                        end_byte,
                        kind: if is_numeric_size_keyword(keyword) {
                            NeutralDiagnosticKind::InvalidExactDecimal
                        } else {
                            NeutralDiagnosticKind::InvalidNumericPosition
                        },
                    },
                })
            })
            .or_else(|| selection_at(edition, document, cursor, language))
        {
            Some(Selection::Token {
                mut end_byte,
                mut kind,
            }) => {
                if widths.binary_search(&cursor).is_ok() {
                    kind = NeutralTokenKind::GeometryKeyword {
                        keyword: GeometryKeyword::StrokeWidth,
                    };
                    if let Some((end, _)) =
                        crate::numeric_range::stroke_at(source, end_byte, language)
                    {
                        end_byte = end;
                    }
                }
                tokens.push(NeutralToken {
                    span: SourceSpan {
                        start_byte: cursor,
                        end_byte,
                    },
                    surface: source[cursor..end_byte].to_owned(),
                    kind,
                });
                recognized_delivery_count += 1;
                cursor = end_byte;
            }
            Some(Selection::InvalidMeasure { end_byte, kind }) => {
                diagnostics.push(diagnostic(source, cursor, end_byte, kind, true));
                recognized_delivery_count += 1;
                cursor = end_byte;
            }
            Some(Selection::Hole { end_byte }) => {
                diagnostics.push(diagnostic(
                    source,
                    cursor,
                    end_byte,
                    NeutralDiagnosticKind::Hole,
                    true,
                ));
                recognized_delivery_count += 1;
                cursor = end_byte;
            }
            Some(Selection::Conflict { end_byte }) => {
                diagnostics.push(diagnostic(
                    source,
                    cursor,
                    end_byte,
                    NeutralDiagnosticKind::Conflict,
                    true,
                ));
                recognized_delivery_count += 1;
                cursor = end_byte;
            }
            Some(Selection::Unknown { end_byte }) => {
                diagnostics.push(diagnostic(
                    source,
                    cursor,
                    end_byte,
                    NeutralDiagnosticKind::Unknown,
                    false,
                ));
                cursor = end_byte;
            }
            None => {
                let character = source[cursor..]
                    .chars()
                    .next()
                    .expect("cursor is inside source");
                if is_separator(character) {
                    cursor += character.len_utf8();
                    continue;
                }

                let (end_byte, next) = unknown_end(edition, document, cursor, language);
                diagnostics.push(diagnostic(
                    source,
                    cursor,
                    end_byte,
                    NeutralDiagnosticKind::Unknown,
                    false,
                ));
                cursor = end_byte;
                pending = next;
            }
        }
    }
    read_shared_surfaces_by_place(edition, source, &mut tokens, &diagnostics);

    NeutralParseResult {
        tokens,
        diagnostics,
        recognized_delivery_count,
    }
}

fn selection_at(
    edition: SaijikiEdition,
    document: &NormalizedDdlDocument,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> Option<Selection> {
    let source = document.source();
    if let Some(p) = crate::numeric_range::placement_phrase::at(source, start_byte, language) {
        return Some(Selection::Token {
            end_byte: p.span.end_byte,
            kind: NeutralTokenKind::GeometryKeyword { keyword: p.keyword },
        });
    }
    // A numeric segment and a numeric range are each one lexeme (a range may hold
    // the author's own words), so they are tried before any word inside them could be.
    if let Some(segment) = crate::numeric_range::numeric_segment_at(source, start_byte, language) {
        return Some(Selection::Token {
            end_byte: segment.span.end_byte,
            kind: NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::NumericSegment,
            },
        });
    }
    if let Some(range) = crate::numeric_range::numeric_range_at(source, start_byte, language) {
        return Some(Selection::Token {
            end_byte: range.span.end_byte,
            kind: NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::NumericRange,
            },
        });
    }
    if let Some(end_byte) = crate::numeric_range::follows_at(source, start_byte, language) {
        return Some(Selection::Token {
            end_byte,
            kind: NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::FollowPath,
            },
        });
    }
    // A numeric angle is one lexeme too, so its whole number is not read as a
    // count and the angle word it starts with is not read alone.
    if let Some(angle) = crate::numeric_range::numeric_angle_at(source, start_byte, language) {
        return Some(Selection::Token {
            end_byte: angle.span.end_byte,
            kind: NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::NumericAngle,
            },
        });
    }
    // A fade is one lexeme, so the place words inside it are not read alone.
    if let Some(fade) = crate::numeric_range::fade_at(source, start_byte, language) {
        return Some(Selection::Token {
            end_byte: fade.span.end_byte,
            kind: NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::Fade,
            },
        });
    }
    if let Some((end_byte, keyword)) = geometry_keyword_at(edition, source, start_byte, language) {
        return Some(Selection::Token {
            end_byte,
            kind: NeutralTokenKind::GeometryKeyword { keyword },
        });
    }
    if let Some(end_byte) = exact_decimal_end(source, start_byte, language) {
        return Some(match ExactDecimal::parse(&source[start_byte..end_byte]) {
            Ok(value) => Selection::Token {
                end_byte,
                kind: NeutralTokenKind::ExactDecimal { value },
            },
            Err(_) => Selection::Hole { end_byte },
        });
    }
    if let Some(end_byte) = unsupported_numeric_end(source, start_byte) {
        return Some(Selection::Hole { end_byte });
    }
    if let Some(macro_match) = qualified_macro_match(document, start_byte) {
        return Some(match macro_match {
            QualifiedMacroMatch::Unlocked { end_byte }
            | QualifiedMacroMatch::ExactLock { end_byte, .. } => Selection::Unknown { end_byte },
            QualifiedMacroMatch::AmbiguousLocks { end_byte, .. } => {
                Selection::Conflict { end_byte }
            }
        });
    }
    let candidates =
        candidates_at_with_locked_macro_boundary(edition, document, start_byte, language);
    select_candidate(resolve_declared_point_homograph(
        edition, document, start_byte, language, candidates,
    ))
}

/// The retired v1 edition also read 点 as stipple and told it from the Point shape by the
/// words after it. The current edition has no such homograph, so only a migration reads this.
fn resolve_declared_point_homograph(
    edition: SaijikiEdition,
    document: &NormalizedDdlDocument,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
    candidates: Vec<Candidate>,
) -> Vec<Candidate> {
    if edition != SaijikiEdition::V1
        || language != ResolvedInstructionLanguage::Ja
        || document.source()[start_byte..].starts_with("点描")
    {
        return candidates;
    }
    let has_point_head = candidates
        .iter()
        .any(|candidate| candidate.identity == "word:katachi:点");
    let has_stipple = candidates
        .iter()
        .any(|candidate| candidate.identity == "word:omote:点描");
    if !has_point_head || !has_stipple {
        return candidates;
    }

    let source = document.source();
    let end_byte = start_byte + '点'.len_utf8();
    let prefix = source[..start_byte].trim_end();
    let explicit_surface_predicate = prefix.ends_with("面:") || prefix.ends_with("面：");
    let suffix = source[end_byte..].trim_start();
    let modifier_of_other_shape = suffix.strip_prefix('の').is_some_and(|after_particle| {
        let after_particle = after_particle.trim_start();
        edition
            .asset()
            .categories
            .iter()
            .find(|category| category.key == "katachi")
            .is_some_and(|category| {
                category
                    .words
                    .iter()
                    .any(|word| after_particle.starts_with(&word.surface_ja))
            })
    });
    let selected = if explicit_surface_predicate || modifier_of_other_shape {
        "word:omote:点描"
    } else {
        "word:katachi:点"
    };
    candidates
        .into_iter()
        .filter(|candidate| {
            candidate.identity != "word:katachi:点" && candidate.identity != "word:omote:点描"
                || candidate.identity == selected
        })
        .collect()
}

fn candidates_at_with_locked_macro_boundary(
    edition: SaijikiEdition,
    document: &NormalizedDdlDocument,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> Vec<Candidate> {
    let source = document.source();
    // With the boundary required the memo is not used, so this is the same work.
    let mut candidates = candidates_at_uncached(edition, source, start_byte, language, true);
    if document.macro_locks().is_empty() {
        return candidates;
    }
    // A sidecar-locked Macro is also a recognized left boundary for Japanese
    // particles. The ordinary asset-only boundary scan cannot see that head.
    let preceded = std::cell::OnceCell::new();
    let preceded_by_locked_macro = || {
        *preceded.get_or_init(|| {
        let left_end = source[..start_byte].trim_end_matches(is_separator).len();
        let bracket_end = source[..start_byte]
            .trim_end_matches(|ch| is_separator(ch) && !matches!(ch, '}' | '｝'))
            .len();
        let preceded_by_bracket_macro = language == ResolvedInstructionLanguage::Ja
            && source[..bracket_end].rfind(['{', '｛']).is_some_and(|start| {
                matches!(qualified_macro_match(document, start), Some(QualifiedMacroMatch::ExactLock { end_byte, .. }) if end_byte == bracket_end)
            });
        preceded_by_bracket_macro || document.legacy_names_for_migration()
            && language == ResolvedInstructionLanguage::Ja
            && document.macro_locks().iter().any(|macro_lock| {
                macro_lock.visible_names().any(|name| {
                    left_end
                        .checked_sub(name.len())
                        .filter(|left_start| source.is_char_boundary(*left_start))
                        .and_then(|left_start| qualified_macro_match(document, left_start))
                        .is_some_and(|matched| {
                            matches!(matched, QualifiedMacroMatch::ExactLock { end_byte, .. }
                            if end_byte == left_end)
                        })
                })
            })
    })
    };
    // Also allow a locked left head and legacy names during migration.
    if language == ResolvedInstructionLanguage::Ja
        && source[start_byte..].starts_with('と')
        && (preceded_by_locked_macro()
            || has_japanese_recognized_left_candidate(edition, source, start_byte)
            || has_japanese_recognized_left_candidate_across_separators(
                edition, source, start_byte,
            ))
    {
        let end_byte = start_byte + 'と'.len_utf8();
        let right = end_byte + source[end_byte..].len()
            - source[end_byte..]
                .trim_start_matches(char::is_whitespace)
                .len();
        if (document.legacy_names_for_migration() || source[right..].starts_with(['{', '｛']))
            && matches!(
                qualified_macro_match(document, right),
                Some(
                    QualifiedMacroMatch::ExactLock { .. }
                        | QualifiedMacroMatch::AmbiguousLocks { .. }
                )
            )
        {
            let candidate = Candidate {
                end_byte,
                priority: crate::grammar_markers::GRAMMAR_MARKER_PRIORITY,
                identity: "function:と".into(),
                delivery: CandidateDelivery::Token(NeutralTokenKind::GrammarMarker(MarkerId::JaTo)),
            };
            if !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        }
    }
    for candidate in candidates_at(edition, source, start_byte, language, false).iter() {
        // A braced right operand alone cannot license と inside another
        // word. The coordination check above requires a valid left head.
        let followed_by_locked_macro = !matches!(
            candidate.delivery,
            CandidateDelivery::Token(NeutralTokenKind::GrammarMarker(MarkerId::JaTo))
        ) && (document.legacy_names_for_migration()
            || source[candidate.end_byte..].starts_with(['{', '｛']))
            && matches!(
                qualified_macro_match(document, candidate.end_byte),
                Some(QualifiedMacroMatch::ExactLock { .. })
                    | Some(QualifiedMacroMatch::AmbiguousLocks { .. })
            );
        let already_present = candidates.iter().any(|existing| existing == candidate);
        if !already_present && (followed_by_locked_macro || preceded_by_locked_macro()) {
            candidates.push(candidate.clone());
        }
    }
    candidates
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum CandidateDelivery {
    Token(NeutralTokenKind),
    Hole,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Candidate {
    end_byte: usize,
    priority: u8,
    identity: String,
    delivery: CandidateDelivery,
}

struct AssetWordCandidate {
    surface: String,
    suffix: Option<&'static str>,
    identity: String,
    delivery: CandidateDelivery,
}

struct AssetRelationCandidate {
    surface: &'static str,
    identity: String,
    delivery: CandidateDelivery,
}

fn asset_relation_candidates(
    edition: SaijikiEdition,
    language: ResolvedInstructionLanguage,
) -> &'static [AssetRelationCandidate] {
    use std::sync::OnceLock;
    static V1_JA: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V1_EN: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V2_JA: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V2_EN: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V3_JA: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V3_EN: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V4_JA: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V5_JA: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V4_EN: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    static V5_EN: OnceLock<Vec<AssetRelationCandidate>> = OnceLock::new();
    let cache = match (edition, language) {
        (SaijikiEdition::V1, ResolvedInstructionLanguage::Ja) => &V1_JA,
        (SaijikiEdition::V1, ResolvedInstructionLanguage::En) => &V1_EN,
        (SaijikiEdition::V2, ResolvedInstructionLanguage::Ja) => &V2_JA,
        (SaijikiEdition::V2, ResolvedInstructionLanguage::En) => &V2_EN,
        (SaijikiEdition::V3, ResolvedInstructionLanguage::Ja) => &V3_JA,
        (SaijikiEdition::V3, ResolvedInstructionLanguage::En) => &V3_EN,
        (SaijikiEdition::V4, ResolvedInstructionLanguage::Ja) => &V4_JA,
        (SaijikiEdition::V5, ResolvedInstructionLanguage::Ja) => &V5_JA,
        (SaijikiEdition::V4, ResolvedInstructionLanguage::En) => &V4_EN,
        (SaijikiEdition::V5, ResolvedInstructionLanguage::En) => &V5_EN,
    };
    cache.get_or_init(|| {
        let mut entries = Vec::new();
        for relation in &edition.asset().relations {
            let (surface, literals) = match language {
                ResolvedInstructionLanguage::Ja => {
                    (relation.surface_ja.as_str(), &relation.literals_ja)
                }
                ResolvedInstructionLanguage::En => {
                    (relation.surface_en.as_str(), &relation.literals_en)
                }
            };
            for (surface, form) in std::iter::once((surface, CanonicalRelationForm::Short)).chain(
                literals
                    .iter()
                    .map(|literal| (literal.as_str(), CanonicalRelationForm::FullLiteral)),
            ) {
                let delivery = canonical_relation_identity(&relation.relation_type, form)
                    .map(|mut canonical_identity| {
                        canonical_identity.target = relation.literal_targets.get(surface).copied();
                        CandidateDelivery::Token(NeutralTokenKind::SaijikiRelation {
                            asset_id: edition.asset_id().to_owned(),
                            relation_type: relation.relation_type.clone(),
                            canonical_identity,
                        })
                    })
                    .unwrap_or(CandidateDelivery::Hole);
                entries.push(AssetRelationCandidate {
                    surface,
                    identity: format!("relation:{}:{}", relation.relation_type, form.as_str()),
                    delivery,
                });
            }
        }
        entries
    })
}

/// Read each word whose surface two categories share (Saijiki v4: じ and おもて メゾチント)
/// by where it stands (SPEC §3.3): a sentence of the word alone, like `メゾチント。`, is the
/// partner's word (the ground), and the word anywhere else, like `メゾチントの円`, is the
/// sharing word (the surface). The lexer delivered the partner's word.
fn read_shared_surfaces_by_place(
    edition: SaijikiEdition,
    source: &str,
    tokens: &mut [NeutralToken],
    diagnostics: &[NeutralDiagnostic],
) {
    let asset = edition.asset();
    let sharing = asset
        .categories
        .iter()
        .flat_map(|category| {
            category.words.iter().filter_map(move |word| {
                let partner_key = word.shared_surface_with.as_deref()?;
                crate::saijiki::shared_surface_partner(asset, partner_key, word)?;
                Some((partner_key, category.key.as_str(), word.surface_ja.as_str()))
            })
        })
        .collect::<Vec<_>>();
    if sharing.is_empty() {
        return;
    }
    let sentence_of = |byte: usize| {
        let start = source[..byte]
            .char_indices()
            .rev()
            .find(|(index, character)| ends_sentence(source, *index, *character))
            .map_or(0, |(index, character)| index + character.len_utf8());
        let end = source[byte..]
            .char_indices()
            .find(|(offset, character)| ends_sentence(source, byte + offset, *character))
            .map_or(source.len(), |(offset, _)| byte + offset);
        (start, end)
    };
    let readings = tokens
        .iter()
        .enumerate()
        .filter_map(|(index, token)| {
            let NeutralTokenKind::SaijikiWord {
                category_key,
                canonical_surface_ja,
                ..
            } = &token.kind
            else {
                return None;
            };
            let (_, sharing_key, _) = sharing.iter().find(|(partner_key, _, surface_ja)| {
                partner_key == category_key && surface_ja == canonical_surface_ja
            })?;
            let (start, end) = sentence_of(token.span.start_byte);
            let inside = |span: SourceSpan| start <= span.start_byte && span.end_byte <= end;
            let alone = tokens.iter().enumerate().all(|(other, candidate)| {
                other == index
                    || !inside(candidate.span)
                    || matches!(candidate.kind, NeutralTokenKind::FunctionWord)
            }) && !diagnostics
                .iter()
                .any(|diagnostic| diagnostic.recognized && inside(diagnostic.span));
            (!alone).then_some((index, *sharing_key))
        })
        .collect::<Vec<_>>();
    for (index, sharing_key) in readings {
        if let NeutralTokenKind::SaijikiWord { category_key, .. } = &mut tokens[index].kind {
            *category_key = sharing_key.to_owned();
        }
    }
}

// Decide ownership from the words the edition actually recognized. A movement
// ("line up"), a material or a modifier cannot supply a shape head.
fn stroke_width_offsets(source: &str, tokens: &[NeutralToken]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut start = 0;
    for (i, t) in tokens.iter().enumerate() {
        let next = tokens
            .get(i + 1)
            .map_or(source.len(), |n| n.span.start_byte);
        if i + 1 < tokens.len()
            && !matches!(
                t.kind,
                NeutralTokenKind::GrammarMarker(MarkerId::JaTo | MarkerId::EnAnd)
            )
            && !source[t.span.end_byte..next]
                .char_indices()
                .any(|(j, c)| ends_sentence(source, t.span.end_byte + j, c))
        {
            continue;
        }
        let sentence = &tokens[start..=i];
        start = i + 1;
        for group in list_items(source, sentence) {
            offsets.extend(width_offsets(source, group));
        }
    }
    offsets
}

/// The head a token names, if it names a shape that can be drawn.
fn shape_head(token: &NeutralToken) -> Option<&str> {
    match &token.kind {
        NeutralTokenKind::SaijikiWord {
            category_key,
            canonical_surface_ja,
            ..
        } if category_key == "katachi" && canonical_surface_ja != "半円" => {
            Some(canonical_surface_ja.as_str())
        }
        NeutralTokenKind::ConstrainedShape { .. } => Some(""),
        _ => None,
    }
}

/// A list of shapes written with commas or middle dots (「A、B、Cの順に」), cut
/// into one run of tokens for each shape so each width finds its own head. A
/// Japanese item ends with its head, so the first separator after a head ends
/// it. An English item may state its size after the head, so the boundary is the
/// last separator before the next head that does not carry on with a size.
fn list_items<'a>(source: &str, tokens: &'a [NeutralToken]) -> Vec<&'a [NeutralToken]> {
    let heads: Vec<usize> = (0..tokens.len())
        .filter(|&at| shape_head(&tokens[at]).is_some())
        .collect();
    let mut items = Vec::new();
    let mut start = 0;
    for pair in heads.windows(2) {
        let mut boundaries = (pair[0]..pair[1]).filter(|&at| {
            source[tokens[at].span.start_byte..tokens[at + 1].span.start_byte]
                .contains(['、', '，', ',', '・'])
        });
        // The head's own spelling tells the language of its item.
        let english = source.as_bytes()[tokens[pair[0]].span.start_byte].is_ascii();
        let boundary = if english {
            boundaries
                .filter(|&at| {
                    !matches!(
                        tokens[at + 1].kind,
                        NeutralTokenKind::GeometryKeyword { .. }
                    )
                })
                .last()
        } else {
            boundaries.next()
        };
        if let Some(at) = boundary {
            items.push(&tokens[start..=at]);
            start = at + 1;
        }
    }
    items.push(&tokens[start..]);
    items
}

/// Where in one shape's run of tokens a 幅 is that shape's own width.
fn width_offsets(source: &str, group: &[NeutralToken]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let is_width = |token: &NeutralToken| {
        matches!(
            token.kind,
            NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::Width
            }
        )
    };
    // A height makes this a conventional size pair in either order.
    // Leave both dimensions and their diagnostics to the geometry reader,
    // except for an ellipse, whose other width is the width of its ring.
    let has_height = group.iter().any(|token| {
        matches!(
            token.kind,
            NeutralTokenKind::GeometryKeyword {
                keyword: GeometryKeyword::Height
            }
        )
    });
    let mut heads = group.iter().filter_map(shape_head);
    match (heads.next(), heads.next()) {
        (Some("線" | "自由線"), None) if !has_height => offsets.extend(
            group
                .iter()
                .filter(|t| is_width(t))
                .map(|t| t.span.start_byte),
        ),
        (Some(head @ ("円" | "楕円" | "弧")), None) => {
            offsets.extend(ring_width_offset(source, head, group, has_height));
        }
        _ => {}
    }
    offsets
}

/// The one width of a sentence's circle, ellipse or arc that is the width of
/// its ring (I-875), or `None` where the sentence keeps the reading it had: a
/// painted or textured shape, a width range, or an ellipse without its
/// width-and-height pair.
fn ring_width_offset(
    source: &str,
    head: &str,
    group: &[NeutralToken],
    has_height: bool,
) -> Option<usize> {
    let mut empty = false;
    for token in group {
        if let NeutralTokenKind::SaijikiWord {
            category_key,
            canonical_surface_ja,
            ..
        } = &token.kind
            && category_key == "omote"
        {
            if canonical_surface_ja != "空" {
                return None;
            }
            empty = true;
        }
    }
    // A circle or an ellipse is filled unless it is said to be empty; an arc
    // is a stroke without a word.
    if head != "弧" && !empty || head != "楕円" && has_height {
        return None;
    }
    let keywords: Vec<(usize, GeometryKeyword)> = group
        .iter()
        .enumerate()
        .filter_map(|(at, token)| match token.kind {
            NeutralTokenKind::GeometryKeyword { keyword } => Some((at, keyword)),
            _ => None,
        })
        .collect();
    let mut paired = false;
    let mut alone = Vec::new();
    for (k, &(at, keyword)) in keywords.iter().enumerate() {
        if keyword != GeometryKeyword::Width {
            continue;
        }
        if keywords
            .get(k + 1)
            .is_some_and(|next| next.1 == GeometryKeyword::Height)
        {
            paired = true;
        } else {
            alone.push(group[at].span);
        }
    }
    let [span] = alone.as_slice() else {
        return None;
    };
    if head == "楕円" && !paired {
        return None;
    }
    let (_, width) = crate::numeric_range::stroke_at(
        source,
        span.end_byte,
        if source[span.start_byte..].starts_with('幅') {
            ResolvedInstructionLanguage::Ja
        } else {
            ResolvedInstructionLanguage::En
        },
    )?;
    width.filter(|[a, b]| a == b).map(|_| span.start_byte)
}

/// A full stop between digits is a decimal point.
fn ends_sentence(source: &str, index: usize, character: char) -> bool {
    match character {
        '。' | '！' | '!' | '？' | '?' | '\n' | '\r' => true,
        '.' => {
            let before = source[..index].chars().next_back();
            let after = source[index + 1..].chars().next();
            !(before.is_some_and(|c| c.is_ascii_digit())
                && after.is_some_and(|c| c.is_ascii_digit()))
        }
        _ => false,
    }
}

fn asset_word_candidates(
    edition: SaijikiEdition,
    language: ResolvedInstructionLanguage,
) -> &'static [AssetWordCandidate] {
    use std::sync::OnceLock;
    static V1_JA: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V1_EN: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V2_JA: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V2_EN: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V3_JA: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V3_EN: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V4_JA: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V5_JA: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V4_EN: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    static V5_EN: OnceLock<Vec<AssetWordCandidate>> = OnceLock::new();
    let cache = match (edition, language) {
        (SaijikiEdition::V1, ResolvedInstructionLanguage::Ja) => &V1_JA,
        (SaijikiEdition::V1, ResolvedInstructionLanguage::En) => &V1_EN,
        (SaijikiEdition::V2, ResolvedInstructionLanguage::Ja) => &V2_JA,
        (SaijikiEdition::V2, ResolvedInstructionLanguage::En) => &V2_EN,
        (SaijikiEdition::V3, ResolvedInstructionLanguage::Ja) => &V3_JA,
        (SaijikiEdition::V3, ResolvedInstructionLanguage::En) => &V3_EN,
        (SaijikiEdition::V4, ResolvedInstructionLanguage::Ja) => &V4_JA,
        (SaijikiEdition::V5, ResolvedInstructionLanguage::Ja) => &V5_JA,
        (SaijikiEdition::V4, ResolvedInstructionLanguage::En) => &V4_EN,
        (SaijikiEdition::V5, ResolvedInstructionLanguage::En) => &V5_EN,
    };
    cache.get_or_init(|| {
        let mut entries = Vec::new();
        // Core modifier words (ふとさ・おおきさ) are read by the modifier grammar.
        for category in edition
            .asset()
            .categories
            .iter()
            .filter(|category| category.core_modifier.is_none())
        {
            for word in &category.words {
                if word.shared_surface_with.is_some() {
                    // Delivered as its partner's word and read by place afterwards.
                    continue;
                }
                let surfaces = parser_candidate_surfaces(word, language);
                let mut add = |surface: String, suffix| {
                    entries.push(AssetWordCandidate {
                        surface,
                        suffix,
                        identity: format!("word:{}:{}", category.key, word.surface_ja),
                        delivery: CandidateDelivery::Token(NeutralTokenKind::SaijikiWord {
                            asset_id: edition.asset_id().to_owned(),
                            category_key: category.key.clone(),
                            canonical_surface_ja: word.surface_ja.clone(),
                        }),
                    })
                };
                for surface in &surfaces {
                    add(surface.to_string(), None);
                }
                let Some(surface) = surfaces.first().map(|surface| surface.as_ref()) else {
                    continue;
                };
                if language == ResolvedInstructionLanguage::En && category.key == "katachi" {
                    add(format!("{surface}s"), None);
                }
                if language == ResolvedInstructionLanguage::Ja && category.key == "iro" {
                    if JAPANESE_COLOR_I_ADJECTIVE_STEMS_V1.contains(&word.surface_ja.as_str()) {
                        add(surface.to_owned(), Some("い"));
                    }
                    if JAPANESE_COLOR_IROI_ADJECTIVE_STEMS_V1.contains(&word.surface_ja.as_str()) {
                        add(surface.to_owned(), Some("色い"));
                    }
                    add(surface.to_owned(), Some("色"));
                }
            }
        }
        entries
    })
}

#[derive(Default)]
struct ParseMemo {
    candidates: HashMap<(usize, &'static str), Rc<[Candidate]>>,
    relative_heads: HashMap<(usize, &'static str), bool>,
    /// The languages whose relative-scale heads were all evaluated, last first.
    relative_heads_filled: Vec<&'static str>,
    left_ends: Option<Rc<LeftCandidateEnds>>,
    /// A dot-free macro-character run, valid only for this source during this parse.
    dotless_macro_run: Option<(usize, usize, usize, usize)>,
}

thread_local! {
    static PARSE_MEMO: RefCell<Option<Rc<RefCell<ParseMemo>>>> = const { RefCell::new(None) };
}

struct ParseMemoGuard(Option<Rc<RefCell<ParseMemo>>>);

impl ParseMemoGuard {
    fn new() -> Self {
        Self(
            PARSE_MEMO.with(|slot| slot.replace(Some(Rc::new(RefCell::new(ParseMemo::default()))))),
        )
    }
}

impl Drop for ParseMemoGuard {
    fn drop(&mut self) {
        PARSE_MEMO.with(|slot| {
            slot.replace(self.0.take());
        });
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Selection {
    InvalidMeasure {
        end_byte: usize,
        kind: NeutralDiagnosticKind,
    },
    Token {
        end_byte: usize,
        kind: NeutralTokenKind,
    },
    Hole {
        end_byte: usize,
    },
    Conflict {
        end_byte: usize,
    },
    Unknown {
        end_byte: usize,
    },
}

/// A visible qualified term and the byte-exact sidecar locks that start at its cursor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum QualifiedMacroMatch {
    Unlocked {
        end_byte: usize,
    },
    ExactLock {
        end_byte: usize,
        lock_index: usize,
    },
    AmbiguousLocks {
        end_byte: usize,
        lock_indices: Vec<usize>,
    },
}

/// Return only current-cursor, byte-exact lock prefixes without normalization or precedence.
pub(crate) fn qualified_macro_match(
    document: &NormalizedDdlDocument,
    start_byte: usize,
) -> Option<QualifiedMacroMatch> {
    let source = document.source();
    if let Some((end_byte, name)) = bracketed_plugin_at(source, start_byte) {
        let normalized = crate::plugin_names::normalize_plugin_name(name);
        let names = document.normalized_lock_names.0.get_or_init(|| {
            document
                .macro_locks()
                .iter()
                .map(|lock| {
                    let (_, heading) = lock.qualified_name().split_once('.')?;
                    let names = if lock.plugin_names().is_empty() {
                        let aliases = lock
                            .aliases()
                            .iter()
                            .filter_map(|alias| {
                                alias.split_once('.').map(|(_, name)| name.to_owned())
                            })
                            .collect::<Vec<_>>();
                        let (ja, en) = crate::plugin_names::v1_plugin_names(heading, &aliases);
                        ja.into_iter().chain(en).collect::<Vec<_>>()
                    } else {
                        lock.plugin_names().to_vec()
                    };
                    Some(
                        names
                            .iter()
                            .map(|name| crate::plugin_names::normalize_plugin_name(name))
                            .collect(),
                    )
                })
                .collect::<Vec<_>>()
        });
        let lock_indices: Vec<usize> = names
            .iter()
            .enumerate()
            .filter_map(|(index, names)| names.as_ref()?.contains(&normalized).then_some(index))
            .collect();
        return Some(match lock_indices.as_slice() {
            [] => QualifiedMacroMatch::Unlocked { end_byte },
            [index] => QualifiedMacroMatch::ExactLock {
                end_byte,
                lock_index: *index,
            },
            _ => QualifiedMacroMatch::AmbiguousLocks {
                end_byte,
                lock_indices,
            },
        });
    }
    let unlocked_end = qualified_macro_end(source, start_byte)?;
    // A lock is invoked by its canonical name or by any of its aliases; the
    // longest visible name that starts here decides the invocation's extent.
    let matched = document
        .macro_locks()
        .iter()
        .enumerate()
        .filter_map(|(index, macro_lock)| {
            macro_lock
                .visible_names()
                .filter(|name| {
                    is_visible_qualified_name(name)
                        && source.get(start_byte..start_byte + name.len()) == Some(*name)
                })
                .map(str::len)
                .max()
                .map(|length| (index, length))
        })
        .collect::<Vec<_>>();
    let lock_indices = matched.iter().map(|(index, _)| *index).collect::<Vec<_>>();

    if !document.legacy_names_for_migration()
        && let [(.., length)] = matched.as_slice()
        && source
            .get(start_byte + length..)
            .and_then(|tail| tail.chars().next())
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
    {
        return Some(QualifiedMacroMatch::Unlocked {
            end_byte: unlocked_end,
        });
    }

    match matched.as_slice() {
        [] => Some(QualifiedMacroMatch::Unlocked {
            end_byte: unlocked_end,
        }),
        [(lock_index, length)] => Some(QualifiedMacroMatch::ExactLock {
            end_byte: start_byte + length,
            lock_index: *lock_index,
        }),
        _ => Some(QualifiedMacroMatch::AmbiguousLocks {
            end_byte: unlocked_end,
            lock_indices,
        }),
    }
}

/// Recognize only a nonempty, unnested pair wholly within one sentence.
/// Shared by parsing, plugin offers, and author-facing diagnostics.
pub fn bracketed_plugin_at(source: &str, start: usize) -> Option<(usize, &str)> {
    let mut chars = source.get(start..)?.char_indices();
    let (_, open) = chars.next()?;
    if !matches!(open, '{' | '｛') {
        return None;
    }
    let content_start = start + open.len_utf8();
    for (offset, ch) in chars {
        if matches!(
            ch,
            '{' | '｛' | '。' | '.' | '！' | '!' | '？' | '?' | '\n' | '\r'
        ) {
            return None;
        }
        if matches!(ch, '}' | '｝') {
            let end = start + offset;
            let name = &source[content_start..end];
            // JSON documents were historically read as ordinary source; do not
            // turn their object syntax into a plugin reference.
            return (!name.trim().is_empty() && !name.contains(['"', ':']))
                .then_some((end + ch.len_utf8(), name));
        }
    }
    None
}

fn candidates_at(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
    require_boundary: bool,
) -> Rc<[Candidate]> {
    let memo = if require_boundary {
        None
    } else {
        PARSE_MEMO.with(|slot| slot.borrow().clone())
    };
    if let Some(cached) = memo.as_ref().and_then(|memo| {
        memo.borrow()
            .candidates
            .get(&(start_byte, language.as_str()))
            .cloned()
    }) {
        return cached;
    }
    // Shared, not copied: a position's candidates are read many times a parse.
    let candidates: Rc<[Candidate]> =
        candidates_at_uncached(edition, source, start_byte, language, require_boundary).into();
    if let Some(memo) = memo {
        memo.borrow_mut()
            .candidates
            .insert((start_byte, language.as_str()), Rc::clone(&candidates));
    }
    candidates
}

fn candidates_at_uncached(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
    require_boundary: bool,
) -> Vec<Candidate> {
    let mut candidates = Vec::new();

    match language {
        ResolvedInstructionLanguage::Ja => {
            for surface in GROUP_LAYOUT_FUNCTION_WORDS_JA {
                push_japanese_function_candidate(
                    edition,
                    &mut candidates,
                    source,
                    start_byte,
                    require_boundary,
                    surface,
                    format!("function:group_layout:{surface}"),
                );
            }
        }
        ResolvedInstructionLanguage::En => {
            for surface in GROUP_LAYOUT_FUNCTION_WORDS_EN {
                push_surface_candidate(
                    edition,
                    &mut candidates,
                    source,
                    start_byte,
                    language,
                    require_boundary,
                    surface,
                    PRIORITY_FUNCTION,
                    format!("function:group_layout:{surface}"),
                    CandidateDelivery::Token(NeutralTokenKind::FunctionWord),
                );
            }
        }
    }

    let shape_heads = match language {
        ResolvedInstructionLanguage::Ja => crate::shape_constraint::SHAPE_HEADS_JA,
        ResolvedInstructionLanguage::En => crate::shape_constraint::SHAPE_HEADS_EN,
    };
    let modifier_forms = core_modifier_surface_forms_in(edition, language);
    push_surface_candidate(
        edition,
        &mut candidates,
        source,
        start_byte,
        language,
        require_boundary,
        modifier_forms.regular,
        PRIORITY_CORE_MODIFIER,
        "shape_form:regular".to_owned(),
        CandidateDelivery::Token(NeutralTokenKind::CoreModifier(CoreModifierIdentity {
            dimension: CoreModifierDimension::ShapeForm,
            value: CoreModifierValue::Regular,
        })),
    );
    let sides_prefix = modifier_forms.sides_prefix;
    if let Some(rest) = source[start_byte..].strip_prefix(sides_prefix) {
        let number = rest.trim_start();
        let digits = number.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0
            && let Ok(value) = number[..digits].parse::<u64>()
        {
            let surface = &source
                [start_byte..start_byte + sides_prefix.len() + rest.len() - number.len() + digits];
            push_surface_candidate(
                edition,
                &mut candidates,
                source,
                start_byte,
                language,
                require_boundary,
                surface,
                PRIORITY_CORE_MODIFIER,
                format!("shape_sides:{value}"),
                CandidateDelivery::Token(NeutralTokenKind::CoreModifier(CoreModifierIdentity {
                    dimension: CoreModifierDimension::ShapeSides,
                    value: CoreModifierValue::Sides(value),
                })),
            );
        }
    }
    for (surface, base, constraint) in shape_heads {
        push_surface_candidate(
            edition,
            &mut candidates,
            source,
            start_byte,
            language,
            require_boundary,
            surface,
            PRIORITY_CORE_MODIFIER,
            format!("shape_constraint:{surface}"),
            CandidateDelivery::Token(NeutralTokenKind::ConstrainedShape {
                canonical_surface_ja: (*base).to_owned(),
                constraint: *constraint,
            }),
        );
    }

    for (surface, value) in modifier_forms.thinness {
        if language == ResolvedInstructionLanguage::Ja
            && require_boundary
            && source.get(start_byte..start_byte + surface.len()) == Some(*surface)
            && !has_japanese_recognized_left_boundary(edition, source, start_byte)
        {
            continue;
        }
        push_surface_candidate(
            edition,
            &mut candidates,
            source,
            start_byte,
            language,
            require_boundary,
            surface,
            PRIORITY_CORE_MODIFIER,
            format!("core_modifier:thinness:{}", value.as_str()),
            CandidateDelivery::Token(NeutralTokenKind::CoreModifier(CoreModifierIdentity {
                dimension: CoreModifierDimension::Thinness,
                value: *value,
            })),
        );
    }

    for (relative_scale_surface, value) in modifier_forms.relative_scale {
        let relative_scale_end = start_byte + relative_scale_surface.len();
        let surface_matches = source
            .get(start_byte..relative_scale_end)
            .is_some_and(|actual| match language {
                ResolvedInstructionLanguage::Ja => actual == *relative_scale_surface,
                ResolvedInstructionLanguage::En => {
                    actual.eq_ignore_ascii_case(relative_scale_surface)
                }
            });
        if !surface_matches
            || (language == ResolvedInstructionLanguage::Ja
                && require_boundary
                && !has_japanese_typed_left_boundary(edition, source, start_byte))
            || !has_relative_scale_head_context(edition, source, relative_scale_end, language)
        {
            continue;
        }
        push_surface_candidate(
            edition,
            &mut candidates,
            source,
            start_byte,
            language,
            require_boundary,
            relative_scale_surface,
            PRIORITY_RELATIVE_SCALE,
            format!("core_modifier:relative_scale:{}", value.as_str()),
            CandidateDelivery::Token(NeutralTokenKind::CoreModifier(CoreModifierIdentity {
                dimension: CoreModifierDimension::RelativeScale,
                value: *value,
            })),
        );
    }

    for entry in asset_word_candidates(edition, language) {
        let suffix = entry.suffix.unwrap_or("");
        let end = start_byte + entry.surface.len() + suffix.len();
        let Some(actual) = source.get(start_byte..end) else {
            continue;
        };
        let matches = if entry.suffix.is_some() {
            actual.starts_with(&entry.surface) && &actual[entry.surface.len()..] == suffix
        } else {
            match language {
                ResolvedInstructionLanguage::Ja => actual == entry.surface,
                ResolvedInstructionLanguage::En => actual.eq_ignore_ascii_case(&entry.surface),
            }
        };
        if !matches {
            continue;
        }
        if let Some(suffix) = entry.suffix {
            push_japanese_derived_surface_candidate(
                edition,
                &mut candidates,
                source,
                start_byte,
                require_boundary,
                &entry.surface,
                suffix,
                PRIORITY_ASSET,
                entry.identity.clone(),
                entry.delivery.clone(),
            );
        } else {
            push_surface_candidate(
                edition,
                &mut candidates,
                source,
                start_byte,
                language,
                require_boundary,
                &entry.surface,
                PRIORITY_ASSET,
                entry.identity.clone(),
                entry.delivery.clone(),
            );
        }
    }

    if !edition.grammar().retires_connected_phrases
        && let Some((length, canonical_identity)) =
            crate::saijiki::connected_endpoint_phrase(&source[start_byte..])
                .or_else(|| crate::saijiki::connected_path_phrase(&source[start_byte..]))
    {
        push_surface_candidate(
            edition,
            &mut candidates,
            source,
            start_byte,
            language,
            require_boundary,
            &source[start_byte..start_byte + length],
            PRIORITY_ASSET,
            format!(
                "relation:connected:target:{:?}:{:?}",
                canonical_identity.target_endpoint, canonical_identity.target_path_selection
            ),
            CandidateDelivery::Token(NeutralTokenKind::SaijikiRelation {
                asset_id: edition.asset_id().to_owned(),
                relation_type: "connected".to_owned(),
                canonical_identity,
            }),
        );
    }

    for entry in asset_relation_candidates(edition, language) {
        let matches = source
            .get(start_byte..start_byte + entry.surface.len())
            .is_some_and(|actual| match language {
                ResolvedInstructionLanguage::Ja => actual == entry.surface,
                ResolvedInstructionLanguage::En => actual.eq_ignore_ascii_case(entry.surface),
            });
        if matches {
            push_surface_candidate(
                edition,
                &mut candidates,
                source,
                start_byte,
                language,
                require_boundary,
                entry.surface,
                PRIORITY_ASSET,
                entry.identity.clone(),
                entry.delivery.clone(),
            );
        }
    }

    for definition in grammar_marker_definitions(language) {
        let surface = definition.id.surface();
        let matches = source
            .get(start_byte..start_byte + surface.len())
            .is_some_and(|actual| match language {
                ResolvedInstructionLanguage::Ja => actual == surface,
                ResolvedInstructionLanguage::En => actual.eq_ignore_ascii_case(surface),
            });
        if !matches {
            continue;
        }
        let candidate_identity = if definition.id == MarkerId::JaBackground {
            "document:background".to_owned()
        } else {
            format!("function:{}", definition.id.surface())
        };
        match definition.match_kind {
            MarkerMatchKind::JapaneseAttached => push_japanese_grammar_marker_candidate(
                edition,
                &mut candidates,
                source,
                start_byte,
                require_boundary,
                definition.id,
                candidate_identity,
            ),
            MarkerMatchKind::JapaneseDocumentHead | MarkerMatchKind::EnglishWord => {
                push_surface_candidate(
                    edition,
                    &mut candidates,
                    source,
                    start_byte,
                    language,
                    require_boundary,
                    definition.id.surface(),
                    definition.priority,
                    candidate_identity,
                    CandidateDelivery::Token(NeutralTokenKind::GrammarMarker(definition.id)),
                )
            }
        }
    }
    if language == ResolvedInstructionLanguage::Ja {
        for counter in JAPANESE_COUNTERS_V1 {
            push_japanese_counter_candidate(&mut candidates, source, start_byte, counter);
        }
        push_japanese_native_tsu_counter_candidate(&mut candidates, source, start_byte);
    }

    if language == ResolvedInstructionLanguage::Ja {
        for (surface, value) in NATIVE_TSU_CARDINALS_JA {
            push_surface_candidate(
                edition,
                &mut candidates,
                source,
                start_byte,
                language,
                require_boundary,
                surface,
                PRIORITY_NUMBER,
                format!("number:{value}"),
                CandidateDelivery::Token(NeutralTokenKind::ExactNumber { value: *value }),
            );
        }
    }
    let word_cardinal = match language {
        ResolvedInstructionLanguage::Ja => japanese_kanji_cardinal_at(source, start_byte),
        ResolvedInstructionLanguage::En => english_cardinal_at(source, start_byte),
    };
    if let Some((end_byte, value)) = word_cardinal
        && (!require_boundary
            || has_candidate_boundary(edition, source, start_byte, end_byte, language))
    {
        candidates.push(Candidate {
            end_byte,
            priority: PRIORITY_NUMBER,
            identity: format!("number:{value}"),
            delivery: CandidateDelivery::Token(NeutralTokenKind::ExactNumber { value }),
        });
    }

    let qualitative_quantities = match language {
        ResolvedInstructionLanguage::Ja => QUALITATIVE_QUANTITIES_JA,
        ResolvedInstructionLanguage::En => QUALITATIVE_QUANTITIES_EN,
    };
    for surface in qualitative_quantities {
        push_surface_candidate(
            edition,
            &mut candidates,
            source,
            start_byte,
            language,
            require_boundary,
            surface,
            PRIORITY_NUMBER,
            format!("qualitative:{surface}"),
            CandidateDelivery::Hole,
        );
    }

    if source.as_bytes()[start_byte].is_ascii_digit() {
        let end_byte = source.as_bytes()[start_byte..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
            + start_byte;
        if !require_boundary
            || has_candidate_boundary(edition, source, start_byte, end_byte, language)
        {
            let surface = &source[start_byte..end_byte];
            let delivery = match surface.parse::<u64>() {
                Ok(value) => CandidateDelivery::Token(NeutralTokenKind::ExactNumber { value }),
                Err(_) => CandidateDelivery::Hole,
            };
            candidates.push(Candidate {
                end_byte,
                priority: PRIORITY_NUMBER,
                identity: format!("decimal:{surface}"),
                delivery,
            });
        }
    } else if language == ResolvedInstructionLanguage::Ja
        && let Some((end_byte, value)) = japanese_fullwidth_decimal_at(source, start_byte)
        && (!require_boundary
            || has_candidate_boundary(edition, source, start_byte, end_byte, language))
    {
        let surface = &source[start_byte..end_byte];
        candidates.push(Candidate {
            end_byte,
            priority: PRIORITY_NUMBER,
            identity: format!("decimal:{surface}"),
            delivery: value.map_or(CandidateDelivery::Hole, |value| {
                CandidateDelivery::Token(NeutralTokenKind::ExactNumber { value })
            }),
        });
    }

    candidates
}

pub(crate) fn is_group_layout_function_word(surface: &str) -> bool {
    GROUP_LAYOUT_FUNCTION_WORDS_JA.contains(&surface)
        || GROUP_LAYOUT_FUNCTION_WORDS_EN
            .iter()
            .any(|candidate| surface.eq_ignore_ascii_case(candidate))
}

const GEOMETRY_KEYWORDS_JA: &[(&str, GeometryKeyword)] = &[
    ("画面の", GeometryKeyword::Canvas),
    ("位置に", GeometryKeyword::Position),
    ("半径", GeometryKeyword::Radius),
    ("直径", GeometryKeyword::Diameter),
    ("弦長", GeometryKeyword::Chord),
    ("矢高", GeometryKeyword::Sagitta),
    ("高さ", GeometryKeyword::Height),
    ("一辺", GeometryKeyword::Side),
    ("長さ", GeometryKeyword::Length),
    ("画面", GeometryKeyword::Canvas),
    ("位置", GeometryKeyword::Position),
    ("幅", GeometryKeyword::Width),
    ("横", GeometryKeyword::AxisX),
    ("縦", GeometryKeyword::AxisY),
];
const GEOMETRY_KEYWORDS_EN: &[(&str, GeometryKeyword)] = &[
    ("side length", GeometryKeyword::Side),
    ("horizontal", GeometryKeyword::AxisX),
    ("vertical", GeometryKeyword::AxisY),
    ("diameter", GeometryKeyword::Diameter),
    ("sagitta", GeometryKeyword::Sagitta),
    ("position", GeometryKeyword::Position),
    ("radius", GeometryKeyword::Radius),
    ("length", GeometryKeyword::Length),
    ("height", GeometryKeyword::Height),
    ("chord", GeometryKeyword::Chord),
    ("canvas", GeometryKeyword::Canvas),
    ("width", GeometryKeyword::Width),
];

fn geometry_keyword_at(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> Option<(usize, GeometryKeyword)> {
    let candidates = match language {
        ResolvedInstructionLanguage::Ja => GEOMETRY_KEYWORDS_JA,
        ResolvedInstructionLanguage::En => GEOMETRY_KEYWORDS_EN,
    };
    for (surface, keyword) in candidates {
        let end_byte = start_byte.checked_add(surface.len())?;
        let Some(actual) = source.get(start_byte..end_byte) else {
            continue;
        };
        let matches = match language {
            ResolvedInstructionLanguage::Ja => actual == *surface,
            ResolvedInstructionLanguage::En => actual.eq_ignore_ascii_case(surface),
        };
        if !matches
            || !(geometry_keyword_left_boundary(source, start_byte, language)
                // A Japanese size may directly follow a recognized word, e.g.
                // `赤い 長さ 0.6 の 線`.
                || (language == ResolvedInstructionLanguage::Ja
                    && is_numeric_size_keyword(*keyword)
                    && has_japanese_recognized_left_candidate(edition, source, start_byte)))
        {
            continue;
        }
        if language == ResolvedInstructionLanguage::En
            && source[end_byte..]
                .chars()
                .next()
                .is_some_and(|character| character.is_ascii_alphanumeric())
        {
            continue;
        }
        if (*keyword == GeometryKeyword::Canvas
            && axis_x_follows_context(source, end_byte, language))
            || *keyword == GeometryKeyword::Position
            || numeric_follows_keyword(source, end_byte, language)
        {
            return Some((end_byte, *keyword));
        }
    }
    None
}

fn axis_x_follows_context(
    source: &str,
    end_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    let remainder = source[end_byte..].trim_start_matches(is_separator);
    match language {
        ResolvedInstructionLanguage::Ja => remainder.starts_with('横'),
        ResolvedInstructionLanguage::En => remainder
            .get(.."horizontal".len())
            .is_some_and(|surface| surface.eq_ignore_ascii_case("horizontal")),
    }
}

fn geometry_keyword_left_boundary(
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    let Some(previous) = source[..start_byte].chars().next_back() else {
        return true;
    };
    match language {
        ResolvedInstructionLanguage::En => !previous.is_ascii_alphanumeric(),
        ResolvedInstructionLanguage::Ja => {
            is_separator(previous)
                || matches!(
                    previous,
                    'を' | 'に' | 'で' | 'の' | 'は' | 'が' | 'へ' | 'と'
                )
        }
    }
}

/// Where the keyword of a Japanese numeric size (`長さ0.6`) starting at `start_byte` ends.
fn japanese_numeric_size_keyword_end(source: &str, start_byte: usize) -> Option<usize> {
    GEOMETRY_KEYWORDS_JA.iter().find_map(|(surface, keyword)| {
        let end_byte = start_byte.checked_add(surface.len())?;
        (is_numeric_size_keyword(*keyword)
            && source.get(start_byte..end_byte) == Some(*surface)
            && numeric_follows_keyword(source, end_byte, ResolvedInstructionLanguage::Ja))
        .then_some(end_byte)
    })
}

fn numeric_follows_keyword(
    source: &str,
    end_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    source[end_byte..]
        .trim_start()
        .chars()
        .next()
        .is_some_and(|c| {
            c.is_ascii_digit()
                || crate::numeric_range::MEASURE_SIGNS.contains(&c)
                || (language == ResolvedInstructionLanguage::Ja && matches!(c, '０'..='９'))
        })
}

fn exact_decimal_end(
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut cursor = start_byte;
    let mut signed = false;
    if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
        signed = true;
        cursor += 1;
    }
    let integer_start = cursor;
    while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
    }
    if cursor == integer_start {
        return None;
    }
    let mut decimal = false;
    if bytes.get(cursor) == Some(&b'.') && bytes.get(cursor + 1).is_some_and(u8::is_ascii_digit) {
        decimal = true;
        cursor += 2;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
        }
    }
    (decimal || (signed && signed_integer_has_geometry_prefix(source, start_byte, language)))
        .then_some(cursor)
}

fn signed_integer_has_geometry_prefix(
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    let prefix = source[..start_byte].trim_end();
    let surfaces: &[&str] = match language {
        ResolvedInstructionLanguage::Ja => &["半径", "直径", "高さ", "一辺", "幅", "横", "縦"],
        ResolvedInstructionLanguage::En => &[
            "side length",
            "horizontal",
            "vertical",
            "diameter",
            "radius",
            "height",
            "width",
        ],
    };
    surfaces.iter().any(|surface| prefix.ends_with(surface))
}

fn has_japanese_recognized_left_boundary(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
) -> bool {
    start_byte == 0
        || source[..start_byte]
            .chars()
            .next_back()
            .is_some_and(is_separator)
        || has_japanese_recognized_left_candidate(edition, source, start_byte)
}

/// Where Japanese candidates that start earlier in one source end: each end byte with the
/// first byte a candidate ending there starts at. A reading asks whether a candidate ends
/// at a position for every particle and marker it meets, and the answer depends only on
/// the source, so it is found once per source instead of from the start of the source at
/// each question (I-705).
struct LeftCandidateEnds {
    edition: SaijikiEdition,
    source: String,
    earliest_start: HashMap<usize, usize>,
}

thread_local! {
    static LEFT_CANDIDATE_ENDS: RefCell<Option<Rc<LeftCandidateEnds>>> =
        const { RefCell::new(None) };
}

fn left_candidate_ends(edition: SaijikiEdition, source: &str) -> Rc<LeftCandidateEnds> {
    let memo = PARSE_MEMO.with(|cell| cell.borrow().clone());
    if let Some(ends) = memo
        .as_ref()
        .and_then(|memo| memo.borrow().left_ends.clone())
        && ends.edition == edition
    {
        return ends;
    }
    let cached = LEFT_CANDIDATE_ENDS.with(|cell| cell.borrow().clone());
    if let Some(ends) = cached.filter(|ends| ends.edition == edition && ends.source == source) {
        if let Some(memo) = &memo {
            memo.borrow_mut().left_ends = Some(Rc::clone(&ends));
        }
        return ends;
    }
    let mut earliest_start = HashMap::new();
    for (candidate_start, _) in source.char_indices() {
        let candidates = candidates_at(
            edition,
            source,
            candidate_start,
            ResolvedInstructionLanguage::Ja,
            false,
        );
        // A numeric range, segment or angle and a fade are each one recognized
        // lexeme, so the particle after it (`…の範囲に`, `…）に`, `回転30度の`) is
        // recognized too.
        let range = crate::numeric_range::numeric_range_at(
            source,
            candidate_start,
            ResolvedInstructionLanguage::Ja,
        );
        let segment = crate::numeric_range::numeric_segment_at(
            source,
            candidate_start,
            ResolvedInstructionLanguage::Ja,
        );
        let angle = crate::numeric_range::numeric_angle_at(
            source,
            candidate_start,
            ResolvedInstructionLanguage::Ja,
        );
        let fade =
            crate::numeric_range::fade_at(source, candidate_start, ResolvedInstructionLanguage::Ja);
        for end_byte in candidates
            .iter()
            .map(|candidate| candidate.end_byte)
            .chain(
                crate::numeric_range::placement_phrase::at(
                    source,
                    candidate_start,
                    ResolvedInstructionLanguage::Ja,
                )
                .map(|p| p.span.end_byte),
            )
            .chain(range.map(|range| range.span.end_byte))
            .chain(segment.map(|segment| segment.span.end_byte))
            .chain(crate::numeric_range::follows_at(
                source,
                candidate_start,
                ResolvedInstructionLanguage::Ja,
            ))
            .chain(angle.map(|angle| angle.span.end_byte))
            .chain(fade.map(|fade| fade.span.end_byte))
        {
            earliest_start.entry(end_byte).or_insert(candidate_start);
        }
    }
    let ends = Rc::new(LeftCandidateEnds {
        edition,
        source: source.to_owned(),
        earliest_start,
    });
    LEFT_CANDIDATE_ENDS.with(|cell| *cell.borrow_mut() = Some(Rc::clone(&ends)));
    if let Some(memo) = memo {
        memo.borrow_mut().left_ends = Some(Rc::clone(&ends));
    }
    ends
}

fn has_japanese_recognized_left_candidate(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
) -> bool {
    left_candidate_ends(edition, source)
        .earliest_start
        .get(&start_byte)
        .is_some_and(|&candidate_start| candidate_start < start_byte)
}

fn has_japanese_recognized_left_candidate_across_separators(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
) -> bool {
    let mut candidate_end = start_byte;
    while let Some(character) = source[..candidate_end].chars().next_back() {
        if !is_separator(character) {
            break;
        }
        candidate_end -= character.len_utf8();
    }
    candidate_end < start_byte
        && has_japanese_recognized_left_candidate(edition, source, candidate_end)
}

fn has_japanese_typed_left_boundary(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
) -> bool {
    start_byte == 0
        || has_japanese_recognized_left_candidate(edition, source, start_byte)
        || has_japanese_recognized_left_candidate_across_separators(edition, source, start_byte)
}

fn has_primitive_candidate_at(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    start_byte < source.len()
        && candidates_at(edition, source, start_byte, language, false)
            .iter()
            .any(|candidate| {
                matches!(
                    &candidate.delivery,
                    CandidateDelivery::Token(NeutralTokenKind::ConstrainedShape { .. })
                ) || matches!(
                    &candidate.delivery,
                    CandidateDelivery::Token(NeutralTokenKind::SaijikiWord {
                        category_key,
                        ..
                    }) if category_key == "katachi"
                )
            })
}

fn has_relative_scale_head_context(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    let memo = PARSE_MEMO.with(|slot| slot.borrow().clone());
    if let Some(cached) = memo.as_ref().and_then(|memo| {
        memo.borrow()
            .relative_heads
            .get(&(start_byte, language.as_str()))
            .copied()
    }) {
        return cached;
    }
    if let Some(memo) = memo.as_ref() {
        let first = !memo
            .borrow()
            .relative_heads_filled
            .contains(&language.as_str());
        if first {
            memo.borrow_mut()
                .relative_heads_filled
                .push(language.as_str());
            // Each head reads the candidates after it, and a relative-scale word
            // among them reads its own head, so a long run of such words recursed
            // once per word and overflowed a host thread's stack. Evaluating every
            // head after such a word from the last to the first finds the later
            // heads in the memo; the answer depends only on the source, the
            // position and the language, so the order changes no answer.
            for end in relative_scale_ends(edition, source, language)
                .into_iter()
                .rev()
            {
                let key = (end, language.as_str());
                if memo.borrow().relative_heads.contains_key(&key) {
                    continue;
                }
                let result =
                    has_relative_scale_head_context_uncached(edition, source, end, language);
                memo.borrow_mut().relative_heads.insert(key, result);
            }
            let cached = memo
                .borrow()
                .relative_heads
                .get(&(start_byte, language.as_str()))
                .copied();
            if let Some(cached) = cached {
                return cached;
            }
        }
    }
    let result = has_relative_scale_head_context_uncached(edition, source, start_byte, language);
    if let Some(memo) = memo {
        memo.borrow_mut()
            .relative_heads
            .insert((start_byte, language.as_str()), result);
    }
    result
}

/// Every byte where a relative-scale word of `language` could end in `source`,
/// ascending, matched as [`candidates_at`] matches the word's surface.
fn relative_scale_ends(
    edition: SaijikiEdition,
    source: &str,
    language: ResolvedInstructionLanguage,
) -> Vec<usize> {
    let forms = core_modifier_surface_forms_in(edition, language).relative_scale;
    let mut ends = Vec::new();
    for (start, _) in source.char_indices() {
        for (surface, _) in forms {
            let end = start + surface.len();
            let matches = source.get(start..end).is_some_and(|actual| match language {
                ResolvedInstructionLanguage::Ja => actual == *surface,
                ResolvedInstructionLanguage::En => actual.eq_ignore_ascii_case(surface),
            });
            if matches {
                ends.push(end);
            }
        }
    }
    ends.sort_unstable();
    ends.dedup();
    ends
}

fn has_relative_scale_head_context_uncached(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    let memo = PARSE_MEMO.with(|slot| slot.borrow().clone());
    let mut cursor = start_byte;
    loop {
        // The walk depends on the cursor alone, so from a position whose head
        // is known it ends as that head's walk ended.
        if cursor != start_byte
            && let Some(known) = memo.as_ref().and_then(|memo| {
                memo.borrow()
                    .relative_heads
                    .get(&(cursor, language.as_str()))
                    .copied()
            })
        {
            return known;
        }
        while let Some(character) = source[cursor..].chars().next() {
            if !character.is_whitespace() {
                break;
            }
            cursor += character.len_utf8();
        }
        if has_primitive_candidate_at(edition, source, cursor, language)
            || qualified_macro_end(source, cursor).is_some()
            || bracketed_plugin_at(source, cursor).is_some()
        {
            return true;
        }
        if cursor >= source.len() {
            return false;
        }
        // A numeric size between the scale and its head keeps the phrase, e.g.
        // `大きな 長さ 0.6 の 線` and `大きな 幅 0.3、高さ 0.2 の 四角`.
        if language == ResolvedInstructionLanguage::Ja
            && let Some(keyword_end) = japanese_numeric_size_keyword_end(source, cursor)
        {
            let number_start = source.len() - source[keyword_end..].trim_start().len();
            let Some(number_end) =
                crate::numeric_range::bare_measure(source, number_start, language)
                    .map(|v| v.0)
                    .or_else(|| exact_decimal_end(source, number_start, language))
            else {
                return false;
            };
            cursor = number_end;
            let after_comma = cursor + '、'.len_utf8();
            if source[cursor..].starts_with('、')
                && japanese_numeric_size_keyword_end(source, after_comma).is_some()
            {
                cursor = after_comma;
            }
            continue;
        }
        let next = candidates_at(edition, source, cursor, language, false);
        let next = next
            .iter()
            .filter(|candidate| match &candidate.delivery {
                CandidateDelivery::Token(
                    NeutralTokenKind::GrammarMarker(_) | NeutralTokenKind::FunctionWord,
                ) => true,
                CandidateDelivery::Token(NeutralTokenKind::CoreModifier(_)) => true,
                // A count between the scale and its head keeps the phrase, e.g.
                // `大きな 四つ の 円`.
                CandidateDelivery::Token(NeutralTokenKind::ExactNumber { .. }) => true,
                CandidateDelivery::Token(NeutralTokenKind::SaijikiWord {
                    category_key, ..
                }) => category_key != "katachi",
                _ => false,
            })
            .max_by_key(|candidate| candidate.end_byte);
        let Some(next) = next else {
            return false;
        };
        if next.end_byte <= cursor {
            return false;
        }
        cursor = next.end_byte;
    }
}

#[allow(clippy::too_many_arguments)]
fn push_surface_candidate(
    edition: SaijikiEdition,
    candidates: &mut Vec<Candidate>,
    source: &str,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
    require_boundary: bool,
    surface: &str,
    priority: u8,
    identity: String,
    delivery: CandidateDelivery,
) {
    let end_byte = start_byte + surface.len();
    let Some(actual) = source.get(start_byte..end_byte) else {
        return;
    };
    let matches = match language {
        ResolvedInstructionLanguage::Ja => actual == surface,
        ResolvedInstructionLanguage::En => actual.eq_ignore_ascii_case(surface),
    };
    if !matches
        || (require_boundary
            && !has_candidate_boundary(edition, source, start_byte, end_byte, language))
    {
        return;
    }
    candidates.push(Candidate {
        end_byte,
        priority,
        identity,
        delivery,
    });
}

#[allow(clippy::too_many_arguments)]
fn push_japanese_derived_surface_candidate(
    edition: SaijikiEdition,
    candidates: &mut Vec<Candidate>,
    source: &str,
    start_byte: usize,
    require_boundary: bool,
    stem: &str,
    suffix: &str,
    priority: u8,
    identity: String,
    delivery: CandidateDelivery,
) {
    let end_byte = start_byte + stem.len() + suffix.len();
    let Some(actual) = source.get(start_byte..end_byte) else {
        return;
    };
    if !actual.starts_with(stem)
        || &actual[stem.len()..] != suffix
        || (require_boundary && !has_japanese_recognized_left_boundary(edition, source, start_byte))
    {
        return;
    }
    candidates.push(Candidate {
        end_byte,
        priority,
        identity,
        delivery,
    });
}

fn push_japanese_function_candidate(
    edition: SaijikiEdition,
    candidates: &mut Vec<Candidate>,
    source: &str,
    start_byte: usize,
    require_boundary: bool,
    surface: &str,
    identity: String,
) {
    let end_byte = start_byte + surface.len();
    if source.get(start_byte..end_byte) != Some(surface)
        || (require_boundary
            && !has_japanese_recognized_left_candidate(edition, source, start_byte)
            && !has_japanese_recognized_left_candidate_across_separators(
                edition, source, start_byte,
            ))
    {
        return;
    }
    candidates.push(Candidate {
        end_byte,
        priority: PRIORITY_FUNCTION,
        identity,
        delivery: CandidateDelivery::Token(NeutralTokenKind::FunctionWord),
    });
}

fn push_japanese_grammar_marker_candidate(
    edition: SaijikiEdition,
    candidates: &mut Vec<Candidate>,
    source: &str,
    start_byte: usize,
    require_boundary: bool,
    marker_id: MarkerId,
    identity: String,
) {
    let surface = marker_id.surface();
    let end_byte = start_byte + surface.len();
    if source.get(start_byte..end_byte) != Some(surface)
        || (marker_id == MarkerId::JaTo
            && !has_japanese_coordination_right_boundary(edition, source, end_byte))
        || (require_boundary
            && !has_japanese_recognized_left_candidate(edition, source, start_byte)
            && !has_japanese_recognized_left_candidate_across_separators(
                edition, source, start_byte,
            ))
    {
        return;
    }
    candidates.push(Candidate {
        end_byte,
        priority: crate::grammar_markers::GRAMMAR_MARKER_PRIORITY,
        identity,
        delivery: CandidateDelivery::Token(NeutralTokenKind::GrammarMarker(marker_id)),
    });
}

fn has_japanese_coordination_right_boundary(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
) -> bool {
    if start_byte == source.len() {
        return true;
    }
    let Some(character) = source[start_byte..].chars().next() else {
        return true;
    };
    if is_separator(character)
        || matches!(character, 'と' | '｛' | '{')
        || (edition.grammar().numeric_size_boundary
            && japanese_numeric_size_keyword_end(source, start_byte).is_some())
        || qualified_macro_end(source, start_byte).is_some()
    {
        return true;
    }
    !candidates_at(
        edition,
        source,
        start_byte,
        ResolvedInstructionLanguage::Ja,
        false,
    )
    .is_empty()
}

fn push_japanese_counter_candidate(
    candidates: &mut Vec<Candidate>,
    source: &str,
    start_byte: usize,
    surface: &str,
) {
    let end_byte = start_byte + surface.len();
    if source.get(start_byte..end_byte) != Some(surface)
        || !japanese_exact_number_ends_at(source, start_byte)
    {
        return;
    }
    candidates.push(Candidate {
        end_byte,
        priority: PRIORITY_FUNCTION,
        identity: format!("function:counter:{surface}"),
        delivery: CandidateDelivery::Token(NeutralTokenKind::FunctionWord),
    });
}

fn push_japanese_native_tsu_counter_candidate(
    candidates: &mut Vec<Candidate>,
    source: &str,
    start_byte: usize,
) {
    let end_byte = start_byte + 'つ'.len_utf8();
    if source.get(start_byte..end_byte) != Some("つ") {
        return;
    }
    let Some(value) = japanese_exact_number_before(source, start_byte) else {
        return;
    };
    if !(1..=9).contains(&value) {
        return;
    }
    candidates.push(Candidate {
        end_byte,
        priority: PRIORITY_FUNCTION,
        identity: "function:counter:つ".to_owned(),
        delivery: CandidateDelivery::Token(NeutralTokenKind::FunctionWord),
    });
}

fn japanese_number_run_start(source: &str, end_byte: usize) -> usize {
    let mut start = end_byte;
    for (index, ch) in source[..end_byte].char_indices().rev() {
        if ch.is_ascii_digit()
            || ('０'..='９').contains(&ch)
            || kanji_digit(ch).is_some()
            || japanese_small_unit(ch).is_some()
            || japanese_large_unit(ch).is_some()
            || NATIVE_TSU_CARDINALS_JA
                .iter()
                .any(|(surface, _)| surface.contains(ch))
        {
            start = index;
        } else {
            break;
        }
    }
    start
}

fn japanese_exact_number_before(source: &str, end_byte: usize) -> Option<u64> {
    let run_start = japanese_number_run_start(source, end_byte);
    source[run_start..end_byte]
        .char_indices()
        .find_map(|(offset, _)| {
            let start_byte = run_start + offset;
            NATIVE_TSU_CARDINALS_JA
                .iter()
                .find_map(|(surface, value)| {
                    (start_byte + surface.len() == end_byte
                        && source.get(start_byte..end_byte) == Some(*surface))
                    .then_some(*value)
                })
                .or_else(|| {
                    japanese_kanji_cardinal_at(source, start_byte)
                        .filter(|(candidate_end, _)| *candidate_end == end_byte)
                        .map(|(_, value)| value)
                })
                .or_else(|| {
                    let candidate = source.get(start_byte..end_byte)?;
                    (!candidate.is_empty() && candidate.bytes().all(|byte| byte.is_ascii_digit()))
                        .then(|| candidate.parse::<u64>().ok())
                        .flatten()
                })
                .or_else(|| {
                    japanese_fullwidth_decimal_at(source, start_byte)
                        .filter(|(candidate_end, _)| *candidate_end == end_byte)
                        .and_then(|(_, value)| value)
                })
        })
}

fn japanese_exact_number_ends_at(source: &str, end_byte: usize) -> bool {
    let run_start = japanese_number_run_start(source, end_byte);
    source[run_start..end_byte]
        .char_indices()
        .any(|(offset, _)| {
            let start_byte = run_start + offset;
            NATIVE_TSU_CARDINALS_JA.iter().any(|(surface, _)| {
                start_byte + surface.len() == end_byte
                    && source.get(start_byte..end_byte) == Some(*surface)
            }) || japanese_kanji_cardinal_at(source, start_byte)
                .is_some_and(|(candidate_end, _)| candidate_end == end_byte)
                || japanese_fullwidth_decimal_at(source, start_byte).is_some_and(
                    |(candidate_end, value)| candidate_end == end_byte && value.is_some(),
                )
                || (source.as_bytes()[start_byte].is_ascii_digit()
                    && source.as_bytes()[start_byte..end_byte]
                        .iter()
                        .all(u8::is_ascii_digit)
                    && source[start_byte..end_byte].parse::<u64>().is_ok())
        })
}

fn japanese_fullwidth_decimal_at(source: &str, start_byte: usize) -> Option<(usize, Option<u64>)> {
    let mut end_byte = start_byte;
    let mut value = Some(0_u64);
    let mut found = false;
    for (offset, character) in source[start_byte..].char_indices() {
        let digit = match character {
            '０'..='９' => u64::from(character as u32 - '０' as u32),
            _ => break,
        };
        found = true;
        end_byte = start_byte + offset + character.len_utf8();
        value = value.and_then(|value| value.checked_mul(10)?.checked_add(digit));
    }
    found.then_some((end_byte, value))
}

fn has_candidate_boundary(
    edition: SaijikiEdition,
    source: &str,
    start_byte: usize,
    end_byte: usize,
    language: ResolvedInstructionLanguage,
) -> bool {
    match language {
        ResolvedInstructionLanguage::En => {
            let left_ok = start_byte == 0
                || source[..start_byte]
                    .chars()
                    .next_back()
                    .is_none_or(|character| !character.is_ascii_alphanumeric());
            let right_ok = end_byte == source.len()
                || source[end_byte..]
                    .chars()
                    .next()
                    .is_none_or(|character| !character.is_ascii_alphanumeric());
            left_ok && right_ok
        }
        ResolvedInstructionLanguage::Ja => {
            end_byte == source.len()
                || source[end_byte..].chars().next().is_some_and(is_separator)
                || !candidates_at(edition, source, end_byte, language, false).is_empty()
                // A numeric size between a modifier and its head, e.g.
                // `細い 長さ 0.6 の 線`.
                || japanese_numeric_size_keyword_end(source, end_byte).is_some()
        }
    }
}

fn select_candidate(candidates: Vec<Candidate>) -> Option<Selection> {
    let longest_end = candidates
        .iter()
        .map(|candidate| candidate.end_byte)
        .max()?;
    let highest_priority = candidates
        .iter()
        .filter(|candidate| candidate.end_byte == longest_end)
        .map(|candidate| candidate.priority)
        .max()
        .expect("longest candidate exists");
    let finalists = candidates
        .into_iter()
        .filter(|candidate| {
            candidate.end_byte == longest_end && candidate.priority == highest_priority
        })
        .collect::<Vec<_>>();
    let identities = finalists
        .iter()
        .map(|candidate| candidate.identity.as_str())
        .collect::<HashSet<_>>();
    if identities.len() > 1 {
        return Some(Selection::Conflict {
            end_byte: longest_end,
        });
    }

    match finalists
        .into_iter()
        .next()
        .expect("selected candidate exists")
        .delivery
    {
        CandidateDelivery::Token(kind) => Some(Selection::Token {
            end_byte: longest_end,
            kind,
        }),
        CandidateDelivery::Hole => Some(Selection::Hole {
            end_byte: longest_end,
        }),
    }
}

fn diagnostic(
    source: &str,
    start_byte: usize,
    end_byte: usize,
    kind: NeutralDiagnosticKind,
    recognized: bool,
) -> NeutralDiagnostic {
    NeutralDiagnostic {
        span: SourceSpan {
            start_byte,
            end_byte,
        },
        surface: source[start_byte..end_byte].to_owned(),
        kind,
        recognized,
    }
}

fn japanese_kanji_cardinal_at(source: &str, start_byte: usize) -> Option<(usize, u64)> {
    let mut end_byte = start_byte;
    for (offset, character) in source[start_byte..].char_indices() {
        if kanji_digit(character).is_none()
            && japanese_small_unit(character).is_none()
            && japanese_large_unit(character).is_none()
        {
            break;
        }
        end_byte = start_byte + offset + character.len_utf8();
    }
    if end_byte == start_byte {
        return None;
    }
    let value = parse_japanese_kanji_cardinal(&source[start_byte..end_byte])?;
    if source[end_byte..].starts_with('つ') {
        if value == 0 {
            return None;
        }
        end_byte += 'つ'.len_utf8();
    }
    Some((end_byte, value))
}

fn parse_japanese_kanji_cardinal(surface: &str) -> Option<u64> {
    if matches!(surface, "零" | "〇") {
        return Some(0);
    }

    let mut total = 0_u64;
    let mut section = 0_u64;
    let mut pending_digit = None;
    let mut last_small_unit = u64::MAX;
    let mut last_large_unit = u64::MAX;

    for character in surface.chars() {
        if let Some(digit) = kanji_digit(character) {
            if digit == 0 || pending_digit.replace(digit).is_some() {
                return None;
            }
            continue;
        }
        if let Some(unit) = japanese_small_unit(character) {
            if unit >= last_small_unit {
                return None;
            }
            let factor = pending_digit.take().unwrap_or(1);
            section = section.checked_add(factor.checked_mul(unit)?)?;
            last_small_unit = unit;
            continue;
        }
        let unit = japanese_large_unit(character)?;
        if unit >= last_large_unit {
            return None;
        }
        section = section.checked_add(pending_digit.take().unwrap_or(0))?;
        let factor = if section == 0 { 1 } else { section };
        total = total.checked_add(factor.checked_mul(unit)?)?;
        section = 0;
        last_small_unit = u64::MAX;
        last_large_unit = unit;
    }

    section = section.checked_add(pending_digit.unwrap_or(0))?;
    let value = total.checked_add(section)?;
    (value > 0).then_some(value)
}

fn kanji_digit(character: char) -> Option<u64> {
    match character {
        '零' | '〇' => Some(0),
        '一' => Some(1),
        '二' => Some(2),
        '三' => Some(3),
        '四' => Some(4),
        '五' => Some(5),
        '六' => Some(6),
        '七' => Some(7),
        '八' => Some(8),
        '九' => Some(9),
        _ => None,
    }
}

fn japanese_small_unit(character: char) -> Option<u64> {
    match character {
        '十' => Some(10),
        '百' => Some(100),
        '千' => Some(1_000),
        _ => None,
    }
}

fn japanese_large_unit(character: char) -> Option<u64> {
    match character {
        '万' => Some(10_000),
        '億' => Some(100_000_000),
        '兆' => Some(1_000_000_000_000),
        '京' => Some(10_000_000_000_000_000),
        _ => None,
    }
}

fn english_cardinal_at(source: &str, start_byte: usize) -> Option<(usize, u64)> {
    let bytes = source.as_bytes();
    if !bytes.get(start_byte).is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }

    let mut cursor = start_byte;
    let mut words = Vec::new();
    let mut best = None;
    for _ in 0..5 {
        let word_start = cursor;
        while bytes.get(cursor).is_some_and(u8::is_ascii_alphabetic) {
            cursor += 1;
        }
        if cursor == word_start {
            break;
        }
        words.push(source[word_start..cursor].to_ascii_lowercase());
        if let Some(value) = parse_english_cardinal(&words) {
            let hyphen_continues_word = bytes.get(cursor) == Some(&b'-')
                && bytes.get(cursor + 1).is_some_and(u8::is_ascii_alphabetic);
            if !hyphen_continues_word {
                best = Some((cursor, value));
            }
        }

        let Some(next_word) = english_number_separator_end(source, cursor) else {
            break;
        };
        cursor = next_word;
    }
    best
}

fn english_number_separator_end(source: &str, start_byte: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut cursor = start_byte;
    match bytes.get(cursor) {
        Some(b'-') => cursor += 1,
        Some(b' ') => {
            while bytes.get(cursor) == Some(&b' ') {
                cursor += 1;
            }
        }
        _ => return None,
    }
    bytes
        .get(cursor)
        .is_some_and(u8::is_ascii_alphabetic)
        .then_some(cursor)
}

fn parse_english_cardinal(words: &[String]) -> Option<u64> {
    if let Some(value) = english_under_hundred(words) {
        return Some(value);
    }
    let multiplier = english_one_to_nine(words.first()?)?;
    if words.get(1).map(String::as_str) != Some("hundred") {
        return None;
    }
    let hundreds = multiplier.checked_mul(100)?;
    match words.len() {
        2 => Some(hundreds),
        3 | 4 if words.get(2).map(String::as_str) != Some("and") => {
            hundreds.checked_add(english_under_hundred(&words[2..])?)
        }
        4 | 5 if words.get(2).map(String::as_str) == Some("and") => {
            hundreds.checked_add(english_under_hundred(&words[3..])?)
        }
        _ => None,
    }
}

fn english_under_hundred(words: &[String]) -> Option<u64> {
    match words {
        [single] => english_zero_to_nineteen(single).or_else(|| english_tens(single)),
        [tens, ones] => english_tens(tens)?.checked_add(english_one_to_nine(ones)?),
        _ => None,
    }
}

fn english_zero_to_nineteen(word: &str) -> Option<u64> {
    match word {
        "zero" => Some(0),
        "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        "eleven" => Some(11),
        "twelve" => Some(12),
        "thirteen" => Some(13),
        "fourteen" => Some(14),
        "fifteen" => Some(15),
        "sixteen" => Some(16),
        "seventeen" => Some(17),
        "eighteen" => Some(18),
        "nineteen" => Some(19),
        _ => None,
    }
}

fn english_one_to_nine(word: &str) -> Option<u64> {
    english_zero_to_nineteen(word).filter(|value| (1..=9).contains(value))
}

fn english_tens(word: &str) -> Option<u64> {
    match word {
        "twenty" => Some(20),
        "thirty" => Some(30),
        "forty" => Some(40),
        "fifty" => Some(50),
        "sixty" => Some(60),
        "seventy" => Some(70),
        "eighty" => Some(80),
        "ninety" => Some(90),
        _ => None,
    }
}

fn unsupported_numeric_end(source: &str, start_byte: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut cursor = start_byte;
    if matches!(bytes[cursor], b'+' | b'-') {
        cursor += 1;
        if cursor == bytes.len() || !bytes[cursor].is_ascii_digit() {
            return None;
        }
    } else if !bytes[cursor].is_ascii_digit() {
        return None;
    }

    while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
        cursor += 1;
    }
    if start_byte != cursor && matches!(bytes[start_byte], b'+' | b'-') {
        return Some(cursor);
    }
    if cursor < bytes.len() && matches!(bytes[cursor], b'.' | b'-') {
        let separator = cursor;
        cursor += 1;
        let digit_start = cursor;
        while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor > digit_start {
            return Some(cursor);
        }
        cursor = separator;
    }
    let _ = cursor;
    None
}

fn qualified_macro_end(source: &str, start_byte: usize) -> Option<usize> {
    if !source
        .get(start_byte..)?
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic())
    {
        return None;
    }
    let memo = PARSE_MEMO.with(|slot| slot.borrow().clone());
    let source_key = (source.as_ptr() as usize, source.len());
    if memo.as_ref().is_some_and(|memo| {
        memo.borrow()
            .dotless_macro_run
            .is_some_and(|(ptr, len, start, end)| {
                (ptr, len) == source_key && start <= start_byte && start_byte < end
            })
    }) {
        return None;
    }
    let mut end_byte = start_byte;
    let mut dot = false;
    for (offset, character) in source[start_byte..].char_indices() {
        if is_macro_segment_character(character) || character == '.' {
            dot |= character == '.';
            end_byte = start_byte + offset + character.len_utf8();
        } else {
            break;
        }
    }
    if !dot {
        if let Some(memo) = memo {
            memo.borrow_mut().dotless_macro_run =
                Some((source_key.0, source_key.1, start_byte, end_byte));
        }
        return None;
    }
    // A single sentence-final period is a clause boundary, not an empty
    // qualified-name segment. Keep the Macro's exact spelling for lock lookup.
    if source.as_bytes()[end_byte - 1] == b'.' {
        end_byte -= 1;
    }
    let candidate = &source[start_byte..end_byte];
    is_visible_qualified_name(candidate).then_some(end_byte)
}

fn is_visible_qualified_name(candidate: &str) -> bool {
    let Some((namespace, heading)) = candidate.split_once('.') else {
        return false;
    };
    !namespace.is_empty()
        && namespace
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_alphabetic())
        && namespace.chars().all(is_macro_namespace_character)
        && heading
            .split('.')
            .all(|segment| !segment.is_empty() && segment.chars().all(is_macro_segment_character))
}

fn is_macro_namespace_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
}

fn is_macro_segment_character(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '-')
}

fn unknown_end(
    edition: SaijikiEdition,
    document: &NormalizedDdlDocument,
    start_byte: usize,
    language: ResolvedInstructionLanguage,
) -> (usize, Option<Selection>) {
    let source = document.source();
    let first = source[start_byte..]
        .chars()
        .next()
        .expect("unknown starts inside source");
    let mut end_byte = start_byte + first.len_utf8();
    while end_byte < source.len() {
        let character = source[end_byte..]
            .chars()
            .next()
            .expect("unknown resynchronization remains inside source");
        if is_separator(character) {
            return (end_byte, None);
        }
        if let Some(next) = selection_at(edition, document, end_byte, language) {
            return (end_byte, Some(next));
        }
        end_byte += character.len_utf8();
    }
    (end_byte, None)
}

fn is_separator(character: char) -> bool {
    character.is_whitespace()
        || character.is_ascii_punctuation()
        || matches!(
            character,
            '、' | '。'
                | '，'
                | '．'
                | '・'
                | '：'
                | '；'
                | '！'
                | '？'
                | '（'
                | '）'
                | '［'
                | '］'
                | '「'
                | '」'
                | '『'
                | '』'
        )
}

#[cfg(test)]
mod tests {
    /// A long run of relative-scale words compiles on a thread with the stack
    /// of a host's background thread (512 KiB); 400 such words overflowed it.
    ///
    /// Only Saijiki v4 reads relative-scale words, and the v4 migration still does, so the
    /// compile runs under the v4 reader (the reader is per thread, hence inside the spawned
    /// thread). The same guard for v5's own constructs is `tests/parser_worst_case.rs`.
    #[test]
    fn a_long_run_of_scale_words_compiles_on_a_small_stack() {
        use crate::{
            MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage,
            compile_typed_ddl,
        };
        let compiled = std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(|| {
                for (source, language) in [
                    (
                        format!("{}円を置く。", "大きな".repeat(5000)),
                        ResolvedInstructionLanguage::Ja,
                    ),
                    (
                        format!("place one {}circle.", "big ".repeat(5000)),
                        ResolvedInstructionLanguage::En,
                    ),
                ] {
                    let document = NormalizedDdlDocument::new(source, language, vec![]).unwrap();
                    let limits = MacroExpansionLimits {
                        max_invocations: 16,
                        max_depth: 16,
                        max_evaluation_steps: 1000,
                        max_nodes_per_invocation: 100,
                        max_total_nodes: 500,
                    };
                    let _ =
                        crate::saijiki::read_v4(|| compile_typed_ddl(document, &[], None, limits));
                }
            })
            .unwrap()
            .join();
        assert!(compiled.is_ok());
    }

    /// Under the v4 reader, like the test above: v5 reads no size words.
    #[test]
    fn p0_repeated_size_words_compile_in_both_languages() {
        use crate::{
            MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage,
            compile_typed_ddl,
        };
        if let Some(count) = std::env::var_os("INKU_P0_SCALE_COUNT") {
            let count: usize = count.to_string_lossy().parse().unwrap();
            for (source, language) in [
                (
                    format!("{}円を置く。", "小さい".repeat(count)),
                    ResolvedInstructionLanguage::Ja,
                ),
                (
                    format!("place one {}circle.", "small ".repeat(count)),
                    ResolvedInstructionLanguage::En,
                ),
            ] {
                let start = std::time::Instant::now();
                let doc = NormalizedDdlDocument::new(source, language, vec![]).unwrap();
                let limits = MacroExpansionLimits {
                    max_invocations: 16,
                    max_depth: 16,
                    max_evaluation_steps: 1000,
                    max_nodes_per_invocation: 100,
                    max_total_nodes: 500,
                };
                let _ = crate::saijiki::read_v4(|| compile_typed_ddl(doc, &[], None, limits));
                eprintln!("p0 size words {language:?} {count}: {:?}", start.elapsed());
            }
            return;
        }
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "parser::tests::p0_repeated_size_words_compile_in_both_languages",
            ])
            .env("INKU_P0_SCALE_COUNT", "20")
            .spawn()
            .unwrap();
        let start = std::time::Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if start.elapsed() > std::time::Duration::from_secs(10) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("repeated size words timed out");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    /// The v5 thickness forms come from the v5 asset's ふとさ words, read here straight from the
    /// embedded JSON (not through the asset type the forms are built from).
    #[test]
    fn v5_thickness_forms_are_the_surfaces_of_the_v5_futosa_words() {
        use super::*;
        let asset: serde_json::Value =
            serde_json::from_slice(include_bytes!("../assets/saijiki-v5.json")).unwrap();
        let futosa = asset["categories"]
            .as_array()
            .unwrap()
            .iter()
            .find(|category| category["key"] == "futosa")
            .unwrap();
        for (language, surface, parser_surfaces) in [
            (
                ResolvedInstructionLanguage::Ja,
                "surface_ja",
                "parser_surfaces_ja",
            ),
            (
                ResolvedInstructionLanguage::En,
                "surface_en",
                "parser_surfaces_en",
            ),
        ] {
            let mut expected = std::collections::BTreeSet::new();
            for word in futosa["words"].as_array().unwrap() {
                expected.insert(word[surface].as_str().unwrap().to_owned());
                for extra in word[parser_surfaces].as_array().into_iter().flatten() {
                    expected.insert(extra.as_str().unwrap().to_owned());
                }
            }
            let forms = core_modifier_surface_forms_in(SaijikiEdition::V5, language);
            let actual: std::collections::BTreeSet<_> = forms
                .thinness
                .iter()
                .map(|(surface, _)| (*surface).to_owned())
                .collect();
            assert_eq!(actual, expected, "{language:?}");
            assert!(forms.relative_scale.is_empty(), "v5 has no size words");
        }
    }

    #[test]
    fn v4_keeps_its_size_words_beside_the_thickness_words() {
        use super::*;
        let forms =
            core_modifier_surface_forms_in(SaijikiEdition::V4, ResolvedInstructionLanguage::En);
        let sizes: Vec<_> = forms.relative_scale.iter().map(|(s, _)| *s).collect();
        for word in ["small", "very small", "normal-sized", "large", "very large"] {
            assert!(sizes.contains(&word), "{word} in {sizes:?}");
        }
        assert!(forms.thinness.iter().any(|(s, _)| *s == "thin"));
    }

    #[test]
    fn only_braced_words_supply_a_japanese_coordination_boundary() {
        use super::*;
        let lock = crate::MacroLock::new(
            "Nature.YoungLeaves",
            "1.0.0",
            format!("sha256:{}", "a".repeat(64)),
        )
        .unwrap()
        .with_aliases(["Nature.若葉".to_owned()])
        .unwrap();
        for (source, expected) in [
            ("｛若葉｝と円を置く。", true),
            ("Nature.若葉と円を置く。", false),
            ("ふと｛若葉｝を置く。", false),
            ("ふと｛知らない名｝を置く。", false),
            ("｛知らない名｝と円を置く。", false),
        ] {
            let doc = NormalizedDdlDocument::new(
                source,
                ResolvedInstructionLanguage::Ja,
                vec![lock.clone()],
            )
            .unwrap();
            let at = source.find('と').unwrap();
            let candidates = candidates_at_with_locked_macro_boundary(
                SaijikiEdition::V2,
                &doc,
                at,
                ResolvedInstructionLanguage::Ja,
            );
            assert_eq!(
                candidates
                    .iter()
                    .any(|candidate| candidate.identity == "function:と"),
                expected,
                "{source}: {candidates:?}"
            );
        }
    }
    #[test]
    fn qualified_scan_preserves_boundaries_with_and_without_dots() {
        for (source, expected) in [
            ("ordinaryword", None),
            ("Nature.Leaf", Some(11)),
            ("Nature.Leaf.", Some(11)),
            ("Nature..Leaf", None),
            ("Nature.葉、次", Some(10)),
            ("Nature later.Leaf", None),
            ("1Nature.Leaf", None),
            ("Nature.", None),
        ] {
            assert_eq!(qualified_macro_end(source, 0), expected, "{source}");
        }
    }
    #[test]
    fn dotless_run_is_scoped_to_the_word_and_current_parse() {
        let text = "longword other words Nature.Leaf tail.";
        let guard = ParseMemoGuard::new();
        assert_eq!(qualified_macro_end(text, 0), None);
        assert_eq!(qualified_macro_end(text, 4), None);
        let run =
            PARSE_MEMO.with(|slot| slot.borrow().as_ref().unwrap().borrow().dotless_macro_run);
        assert_eq!(run.map(|(_, _, start, end)| (start, end)), Some((0, 8)));
        assert_eq!(qualified_macro_end(text, 9), None);
        let at = text.find("Nature").unwrap();
        assert_eq!(
            qualified_macro_end(text, at),
            Some(at + "Nature.Leaf".len())
        );
        let other = "Nature.Leaf";
        assert_eq!(qualified_macro_end(other, 0), Some(other.len()));
        drop(guard);
        assert_eq!(
            qualified_macro_end(text, at),
            Some(at + "Nature.Leaf".len())
        );
    }
    #[test]
    fn changed_lock_names_match_a_fresh_calculation() {
        let package: serde_json::Value =
            serde_json::from_str(crate::NATURE_LEAVES_V2_JSON).unwrap();
        let definition: crate::MacroDefinition =
            serde_json::from_value(package["words"][0]["definition"].clone()).unwrap();
        let identity = definition.identity().unwrap();
        let lock = crate::MacroLock::new(
            identity.qualified_name(),
            identity.version(),
            format!("sha256:{}", identity.full_digest_hex()),
        )
        .unwrap();
        let doc =
            NormalizedDdlDocument::new("｛わかば｝", ResolvedInstructionLanguage::Ja, vec![lock])
                .unwrap();
        let guard = ParseMemoGuard::new();
        assert!(matches!(
            qualified_macro_match(&doc, 0),
            Some(QualifiedMacroMatch::Unlocked { .. })
        ));
        let changed = doc.with_definition_names(&[definition]);
        let cached = qualified_macro_match(&changed, 0);
        drop(guard);
        let mut uncached = changed.clone();
        uncached.normalized_lock_names.0.take();
        assert!(uncached.normalized_lock_names.0.get().is_none());
        let fresh = qualified_macro_match(&uncached, 0);
        assert!(matches!(fresh, Some(QualifiedMacroMatch::ExactLock { .. })));
        assert_eq!(cached, fresh);
    }
    #[test]
    fn bracketed_names_resolve_v1_locks_and_keep_invalid_pairs_unchanged() {
        use super::*;
        let lock = crate::MacroLock::new(
            "Nature.YoungLeaves",
            "1.0.0",
            format!("sha256:{}", "a".repeat(64)),
        )
        .unwrap()
        .with_aliases(["Nature.若葉".to_owned()])
        .unwrap();
        for source in ["｛若葉｝", "{ Ｙｏｕｎｇ  Leaves ｝", "｛young leaves}"] {
            let doc = NormalizedDdlDocument::new(
                source,
                ResolvedInstructionLanguage::Ja,
                vec![lock.clone()],
            )
            .unwrap();
            assert!(
                matches!(qualified_macro_match(&doc,0),Some(QualifiedMacroMatch::ExactLock { end_byte, .. }) if end_byte==source.len()),
                "{source}"
            );
        }
        for source in [
            "{}",
            "{   }",
            "{unknown",
            "{a.b}",
            "{a{b}",
            "{\"normalized_ddl\":\"value\"}",
        ] {
            assert!(bracketed_plugin_at(source, 0).is_none(), "{source}");
        }
        let other = crate::MacroLock::new(
            "Garden.YoungLeaves",
            "1.0.0",
            format!("sha256:{}", "b".repeat(64)),
        )
        .unwrap()
        .with_aliases(["Garden.若葉".to_owned()])
        .unwrap();
        let doc = NormalizedDdlDocument::new(
            "｛若葉｝",
            ResolvedInstructionLanguage::Ja,
            vec![lock, other],
        )
        .unwrap();
        assert!(matches!(
            qualified_macro_match(&doc, 0),
            Some(QualifiedMacroMatch::AmbiguousLocks { .. })
        ));
    }
    use super::*;
    use crate::SAIJIKI_ASSET_ID;

    /// The left-candidate scan as it was before I-705: from the start of the source at
    /// every question.
    fn has_japanese_recognized_left_candidate_by_scan(
        edition: SaijikiEdition,
        source: &str,
        start_byte: usize,
    ) -> bool {
        source[..start_byte]
            .char_indices()
            .any(|(candidate_start, _)| {
                candidates_at(edition,
                    source,
                    candidate_start,
                    ResolvedInstructionLanguage::Ja,
                    false,
                )
                .iter()
                .any(|candidate| candidate.end_byte == start_byte)
                    // A numeric range is one recognized lexeme, so the particle
                    // after it (`…の範囲に`, `…）に`) is recognized too.
                    || crate::numeric_range::numeric_range_at(
                        source,
                        candidate_start,
                        ResolvedInstructionLanguage::Ja,
                    )
                    .is_some_and(|range| range.span.end_byte == start_byte)
            })
    }

    #[test]
    fn a_left_candidate_found_once_per_source_answers_as_the_scan_from_the_start_did() {
        let sources = [
            "背景を黒で埋める。右端（横0.9〜1、縦0〜1）に灰色のペンの実線の弧を3本並べる。",
            "中心に赤い小さな円を八個置き、その周りに青い線と緑の線を順に引く。",
            "地: 灰色の紙（細かい粒）。青い横長の四角を下端寄りに一つ置く。面: 濃い青。緑の細い線を右上から下へ十本垂らす。",
            "以下は、入力の文を整えた結果です。\n\n**背景を灰色で埋める。**\n1. **池の縁**\n   - **薄墨の円を中央に置く。**（水面）",
        ];
        for edition in [SaijikiEdition::V1, SaijikiEdition::V2] {
            for source in sources {
                for (start_byte, _) in source.char_indices().chain([(source.len(), ' ')]) {
                    assert_eq!(
                        has_japanese_recognized_left_candidate(edition, source, start_byte),
                        has_japanese_recognized_left_candidate_by_scan(edition, source, start_byte),
                        "{edition:?} {source} at {start_byte}"
                    );
                }
            }
        }
        // Alternating sources and editions does not answer from another source's table.
        let (first, second) = (sources[0], sources[1]);
        let at = first.find('に').unwrap();
        let other = second.find('に').unwrap();
        for _ in 0..2 {
            for (source, start_byte) in [(first, at), (second, other)] {
                for edition in [SaijikiEdition::V2, SaijikiEdition::V1] {
                    assert_eq!(
                        has_japanese_recognized_left_candidate(edition, source, start_byte),
                        has_japanese_recognized_left_candidate_by_scan(edition, source, start_byte)
                    );
                }
            }
        }
    }

    #[test]
    fn same_span_collision_is_conflict() {
        let candidates = vec![
            Candidate {
                end_byte: 6,
                priority: PRIORITY_ASSET,
                identity: "word:iro:白".to_owned(),
                delivery: CandidateDelivery::Token(NeutralTokenKind::SaijikiWord {
                    asset_id: SAIJIKI_ASSET_ID.to_owned(),
                    category_key: "iro".to_owned(),
                    canonical_surface_ja: "白".to_owned(),
                }),
            },
            Candidate {
                end_byte: 6,
                priority: PRIORITY_ASSET,
                identity: "word:synthetic:白".to_owned(),
                delivery: CandidateDelivery::Token(NeutralTokenKind::SaijikiWord {
                    asset_id: SAIJIKI_ASSET_ID.to_owned(),
                    category_key: "synthetic".to_owned(),
                    canonical_surface_ja: "白".to_owned(),
                }),
            },
        ];

        assert_eq!(
            select_candidate(candidates),
            Some(Selection::Conflict { end_byte: 6 })
        );
    }

    #[test]
    fn ja_to_requires_a_recognized_right_operand() {
        let embedded_source = "黒い線にとばらして置く。";
        let embedded = parse_neutral_lexemes(
            &NormalizedDdlDocument::new(
                embedded_source,
                ResolvedInstructionLanguage::Ja,
                Vec::new(),
            )
            .unwrap(),
        );
        assert!(!embedded.tokens.iter().any(|token| {
            matches!(token.kind, NeutralTokenKind::GrammarMarker(MarkerId::JaTo))
        }));
        let unknown = embedded
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.surface.starts_with("とばら"))
            .expect("the unsupported fragment remains one source diagnostic");
        assert!(
            embedded_source[unknown.span.start_byte..unknown.span.end_byte].starts_with("とばら")
        );

        for coordinated_source in ["黒い線と赤い円を置く。", "黒い線と 赤い円を置く。"]
        {
            let coordinated = parse_neutral_lexemes(
                &NormalizedDdlDocument::new(
                    coordinated_source,
                    ResolvedInstructionLanguage::Ja,
                    Vec::new(),
                )
                .unwrap(),
            );
            assert_eq!(
                coordinated
                    .tokens
                    .iter()
                    .filter(|token| {
                        matches!(token.kind, NeutralTokenKind::GrammarMarker(MarkerId::JaTo))
                    })
                    .count(),
                1,
                "{coordinated_source}"
            );
        }
    }
}
