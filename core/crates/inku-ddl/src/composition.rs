//! Language-independent typed composition over meaning-neutral parser deliveries.

use crate::{
    CoreModifierIdentity, NeutralDiagnostic, NeutralParseResult, NeutralToken, NeutralTokenKind,
    SourceSpan,
};

/// Stable identity for the core-role composition foundation.
pub const CORE_ROLE_COMPOSITION_SCHEMA_ID: &str = "inku.core-role-composition.v4";

/// Stable identity for the remaining-role composition foundation.
pub const REMAINING_ROLE_COMPOSITION_SCHEMA_ID: &str = "inku.remaining-role-composition.v5";

/// One of the exact core drawing roles typed by this foundation slice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreRoleKind {
    Primitive,
    Touch,
    Color,
    Surface,
    Ground,
}

/// One typed Saijiki row at its exact source location.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreRoleTerm {
    pub shape_constraint: Option<crate::ShapeConstraint>,
    pub role: CoreRoleKind,
    pub asset_id: String,
    pub category_key: String,
    pub canonical_surface_ja: String,
    pub span: SourceSpan,
}

/// One typed core modifier at its exact source location.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CoreModifierTerm {
    pub identity: CoreModifierIdentity,
    pub span: SourceSpan,
}

/// Partial typed composition with every untyped delivery retained for a later slice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreRoleComposition {
    pub typed_roles: Vec<CoreRoleTerm>,
    pub core_modifiers: Vec<CoreModifierTerm>,
    pub deferred_tokens: Vec<NeutralToken>,
    pub diagnostics: Vec<NeutralDiagnostic>,
    pub delivery_conservation_count: usize,
}

/// One of the exact remaining Saijiki roles typed by this foundation slice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemainingRoleKind {
    Angle,
    Continuity,
    Fluctuation,
    Place,
    Motion,
    Proportion,
    Sequence,
}

/// One typed remaining Saijiki row at its exact source location.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemainingRoleTerm {
    pub role: RemainingRoleKind,
    pub asset_id: String,
    pub category_key: String,
    pub canonical_surface_ja: String,
    pub span: SourceSpan,
}

/// One exact number retained without inferring a semantic target or unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnattachedExactNumber {
    pub value: u64,
    pub span: SourceSpan,
}

/// Partial typed composition with every still-untyped delivery retained for a later slice.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemainingRoleComposition {
    pub core_roles: Vec<CoreRoleTerm>,
    pub core_modifiers: Vec<CoreModifierTerm>,
    pub remaining_roles: Vec<RemainingRoleTerm>,
    pub unattached_exact_numbers: Vec<UnattachedExactNumber>,
    pub deferred_tokens: Vec<NeutralToken>,
    pub diagnostics: Vec<NeutralDiagnostic>,
    pub delivery_conservation_count: usize,
}

/// Move the exact five core Saijiki categories into typed roles without adding meaning.
pub fn compose_core_roles(neutral: NeutralParseResult) -> CoreRoleComposition {
    let NeutralParseResult {
        tokens,
        diagnostics,
        recognized_delivery_count: _,
    } = neutral;
    let mut typed_roles = Vec::new();
    let mut core_modifiers = Vec::new();
    let mut deferred_tokens = Vec::new();

    for token in tokens {
        if let NeutralTokenKind::ConstrainedShape {
            canonical_surface_ja,
            constraint,
        } = &token.kind
        {
            typed_roles.push(CoreRoleTerm {
                role: CoreRoleKind::Primitive,
                asset_id: format!("word:katachi:{canonical_surface_ja}"),
                category_key: "katachi".to_owned(),
                canonical_surface_ja: canonical_surface_ja.clone(),
                shape_constraint: Some(*constraint),
                span: token.span,
            });
            continue;
        }
        if let NeutralTokenKind::CoreModifier(identity) = &token.kind {
            core_modifiers.push(CoreModifierTerm {
                identity: *identity,
                span: token.span,
            });
            continue;
        }
        let role = match &token.kind {
            NeutralTokenKind::SaijikiWord {
                category_key,
                canonical_surface_ja,
                ..
            } => role_for_word(category_key, canonical_surface_ja),
            NeutralTokenKind::ConstrainedShape { .. }
            | NeutralTokenKind::CoreModifier(_)
            | NeutralTokenKind::GeometryKeyword { .. }
            | NeutralTokenKind::SaijikiRelation { .. }
            | NeutralTokenKind::GrammarMarker(_)
            | NeutralTokenKind::FunctionWord
            | NeutralTokenKind::ExactNumber { .. }
            | NeutralTokenKind::ExactDecimal { .. } => None,
        };

        let Some(role) = role else {
            deferred_tokens.push(token);
            continue;
        };
        let NeutralTokenKind::SaijikiWord {
            asset_id,
            category_key,
            canonical_surface_ja,
        } = token.kind
        else {
            unreachable!("only Saijiki words map to core roles");
        };
        typed_roles.push(CoreRoleTerm {
            shape_constraint: None,
            role,
            asset_id,
            category_key,
            canonical_surface_ja,
            span: token.span,
        });
    }

    let delivery_conservation_count = typed_roles.len()
        + core_modifiers.len()
        + deferred_tokens.len()
        + diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.recognized)
            .count();

    CoreRoleComposition {
        typed_roles,
        core_modifiers,
        deferred_tokens,
        diagnostics,
        delivery_conservation_count,
    }
}

/// Move the exact six remaining Saijiki categories and exact numbers into typed deliveries.
pub fn compose_remaining_roles(core: CoreRoleComposition) -> RemainingRoleComposition {
    let CoreRoleComposition {
        typed_roles: core_roles,
        core_modifiers,
        deferred_tokens,
        diagnostics,
        delivery_conservation_count: input_delivery_conservation_count,
    } = core;
    let mut remaining_roles = Vec::new();
    let mut unattached_exact_numbers = Vec::new();
    let mut still_deferred_tokens = Vec::new();

    for token in deferred_tokens {
        let role = match &token.kind {
            NeutralTokenKind::SaijikiWord {
                category_key,
                canonical_surface_ja,
                ..
            } => remaining_role_for_word(category_key, canonical_surface_ja),
            NeutralTokenKind::ConstrainedShape { .. }
            | NeutralTokenKind::CoreModifier(_)
            | NeutralTokenKind::GeometryKeyword { .. }
            | NeutralTokenKind::SaijikiRelation { .. }
            | NeutralTokenKind::GrammarMarker(_)
            | NeutralTokenKind::FunctionWord
            | NeutralTokenKind::ExactNumber { .. }
            | NeutralTokenKind::ExactDecimal { .. } => None,
        };

        if let Some(role) = role {
            let NeutralTokenKind::SaijikiWord {
                asset_id,
                category_key,
                canonical_surface_ja,
            } = token.kind
            else {
                unreachable!("only Saijiki words map to remaining roles");
            };
            remaining_roles.push(RemainingRoleTerm {
                role,
                asset_id,
                category_key,
                canonical_surface_ja,
                span: token.span,
            });
            continue;
        }

        if let NeutralTokenKind::ExactNumber { value } = &token.kind {
            unattached_exact_numbers.push(UnattachedExactNumber {
                value: *value,
                span: token.span,
            });
            continue;
        }

        still_deferred_tokens.push(token);
    }

    let delivery_conservation_count = core_roles.len()
        + core_modifiers.len()
        + remaining_roles.len()
        + unattached_exact_numbers.len()
        + still_deferred_tokens.len()
        + diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.recognized)
            .count();
    debug_assert_eq!(
        delivery_conservation_count, input_delivery_conservation_count,
        "remaining-role composition must conserve I-562 deliveries"
    );

    RemainingRoleComposition {
        core_roles,
        core_modifiers,
        remaining_roles,
        unattached_exact_numbers,
        deferred_tokens: still_deferred_tokens,
        diagnostics,
        delivery_conservation_count,
    }
}

/// The slots a word is carried by when its category has several (Saijiki v4): the arc forms
/// of かたち modify an arc as the proportions did, and the bleeding of さばき is carried as
/// the bleeding of ゆらぎ was. Every other word takes its category's role.
fn moved_word_role(category_key: &str, canonical_surface_ja: &str) -> Option<RemainingRoleKind> {
    match (
        category_key,
        crate::saijiki::word_facet(category_key, canonical_surface_ja),
    ) {
        ("katachi", Some("arc_form")) => Some(RemainingRoleKind::Proportion),
        ("sabaki", Some("spread")) => Some(RemainingRoleKind::Fluctuation),
        _ => None,
    }
}

fn role_for_word(category_key: &str, canonical_surface_ja: &str) -> Option<CoreRoleKind> {
    if moved_word_role(category_key, canonical_surface_ja).is_some() {
        return None;
    }
    role_for_category(category_key)
}

fn remaining_role_for_word(
    category_key: &str,
    canonical_surface_ja: &str,
) -> Option<RemainingRoleKind> {
    moved_word_role(category_key, canonical_surface_ja)
        .or_else(|| remaining_role_for_category(category_key))
}

fn role_for_category(category_key: &str) -> Option<CoreRoleKind> {
    match category_key {
        "katachi" => Some(CoreRoleKind::Primitive),
        "tezawari" => Some(CoreRoleKind::Touch),
        "iro" => Some(CoreRoleKind::Color),
        // Handling (さばき), fineness (きめ) and underlayer (したじ) words attach
        // to a mark like its surface words do.
        "omote" | "sabaki" | "kime" | "shitaji" => Some(CoreRoleKind::Surface),
        // Process (こうてい) words attach to a mark like its surface words do.
        "kotei" => Some(CoreRoleKind::Surface),
        "ji" => Some(CoreRoleKind::Ground),
        _ => None,
    }
}

fn remaining_role_for_category(category_key: &str) -> Option<RemainingRoleKind> {
    match category_key {
        "katamuki" => Some(RemainingRoleKind::Angle),
        "tsuranari" => Some(RemainingRoleKind::Continuity),
        "yuragi" => Some(RemainingRoleKind::Fluctuation),
        "basho" => Some(RemainingRoleKind::Place),
        "ugoki" => Some(RemainingRoleKind::Motion),
        "wariai" => Some(RemainingRoleKind::Proportion),
        "jun" => Some(RemainingRoleKind::Sequence),
        _ => None,
    }
}
