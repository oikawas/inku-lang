//! Source-preserving clause stream over the accepted neutral and typed deliveries.

use std::fmt;

use crate::{
    CanonicalRelationIdentity, CanvasRatioDeclaration, CoreModifierTerm, CoreRoleKind,
    CoreRoleTerm, DdlTitleLine, ExactDecimal, GeometryKeyword, NeutralDiagnostic, NeutralToken,
    NeutralTokenKind, NormalizedDdlDocument, RemainingRoleKind, RemainingRoleTerm,
    ResolvedInstructionLanguage, SourceSpan, UnattachedExactNumber, compose_core_roles,
    compose_remaining_roles, parse_neutral_lexemes,
};

/// Stable identity for the clause-stream foundation.
pub const CLAUSE_STREAM_SCHEMA_ID: &str = "inku.clause-stream.v5";

/// A source separator that ends one clause fragment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClauseSeparatorKind {
    LineBreak,
    SentenceEnd,
    /// The sentence end of a canvas ratio declaration. It ends the clause
    /// fragment like a sentence end but takes no sentence number, so the
    /// sentences after a declaration keep their numbers (DDL 26).
    DeclarationEnd,
}

/// One exact source separator, including both bytes of a CRLF line ending.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClauseSeparator {
    pub kind: ClauseSeparatorKind,
    pub span: SourceSpan,
}

/// One delivery retained at its exact source location.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClauseAtom {
    CoreRole(CoreRoleTerm),
    CoreModifier(CoreModifierTerm),
    RemainingRole(RemainingRoleTerm),
    UnattachedExactNumber(UnattachedExactNumber),
    GrammarMarker {
        marker_id: crate::MarkerId,
        span: SourceSpan,
    },
    FunctionWord {
        surface: String,
        span: SourceSpan,
        geometry_keyword: Option<GeometryKeyword>,
        exact_decimal: Option<ExactDecimal>,
    },
    SaijikiRelation {
        asset_id: String,
        relation_type: String,
        canonical_identity: CanonicalRelationIdentity,
        surface: String,
        span: SourceSpan,
    },
    UnresolvedDiagnostic(NeutralDiagnostic),
}

impl ClauseAtom {
    /// Return this atom's half-open UTF-8 byte span into the source document.
    pub const fn span(&self) -> SourceSpan {
        match self {
            Self::CoreRole(term) => term.span,
            Self::CoreModifier(term) => term.span,
            Self::RemainingRole(term) => term.span,
            Self::UnattachedExactNumber(number) => number.span,
            Self::GrammarMarker { span, .. }
            | Self::FunctionWord { span, .. }
            | Self::SaijikiRelation { span, .. } => *span,
            Self::UnresolvedDiagnostic(diagnostic) => diagnostic.span,
        }
    }

    const fn contributes_to_delivery_conservation(&self) -> bool {
        !matches!(self, Self::UnresolvedDiagnostic(diagnostic) if !diagnostic.recognized)
    }
}

/// One non-empty semantic clause fragment. Its span excludes source separators.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClauseSegment {
    pub span: SourceSpan,
    pub atoms: Vec<ClauseAtom>,
}

/// Source-ordered clauses and separators derived from one normalized document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClauseStream {
    pub clauses: Vec<ClauseSegment>,
    pub separators: Vec<ClauseSeparator>,
    pub delivery_conservation_count: usize,
    /// The document's canvas ratio declaration: the first whole declaration
    /// sentence. Its fragment holds no clause. A later declaration stays in the
    /// stream and is read like any unread sentence, with its diagnostic.
    pub canvas_ratio_declaration: Option<CanvasRatioDeclaration>,
    /// The document's title lines (DDL 27). The stream is read with each of
    /// them blanked, so they hold no clause and no separator.
    pub title_lines: Vec<DdlTitleLine>,
}

/// Stable source-integrity failures that cannot be silently reordered or dropped.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClauseStreamError {
    InvalidAtomSpan {
        atom_span: SourceSpan,
    },
    OverlappingAtoms {
        earlier_span: SourceSpan,
        later_span: SourceSpan,
    },
    AtomCrossesSeparator {
        atom_span: SourceSpan,
        separator_span: SourceSpan,
    },
    UnsupportedDeferredToken {
        atom_span: SourceSpan,
    },
    AtomOutsideClause {
        atom_span: SourceSpan,
    },
    MultipleClauseMembership {
        atom_span: SourceSpan,
    },
    DeliveryConservationMismatch {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for ClauseStreamError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAtomSpan { atom_span } => write!(
                formatter,
                "invalid atom span {}..{}",
                atom_span.start_byte, atom_span.end_byte
            ),
            Self::OverlappingAtoms {
                earlier_span,
                later_span,
            } => write!(
                formatter,
                "overlapping atom spans {}..{} and {}..{}",
                earlier_span.start_byte,
                earlier_span.end_byte,
                later_span.start_byte,
                later_span.end_byte
            ),
            Self::AtomCrossesSeparator {
                atom_span,
                separator_span,
            } => write!(
                formatter,
                "atom span {}..{} crosses separator {}..{}",
                atom_span.start_byte,
                atom_span.end_byte,
                separator_span.start_byte,
                separator_span.end_byte
            ),
            Self::UnsupportedDeferredToken { atom_span } => write!(
                formatter,
                "unsupported deferred token at {}..{}",
                atom_span.start_byte, atom_span.end_byte
            ),
            Self::AtomOutsideClause { atom_span } => write!(
                formatter,
                "atom span {}..{} is outside every clause",
                atom_span.start_byte, atom_span.end_byte
            ),
            Self::MultipleClauseMembership { atom_span } => write!(
                formatter,
                "atom span {}..{} belongs to multiple clauses",
                atom_span.start_byte, atom_span.end_byte
            ),
            Self::DeliveryConservationMismatch { expected, actual } => write!(
                formatter,
                "delivery conservation mismatch: expected {expected}, actual {actual}"
            ),
        }
    }
}

impl std::error::Error for ClauseStreamError {}

/// Parse and compose one document exactly once into a source-ordered clause stream.
pub fn parse_clause_stream(
    document: &NormalizedDdlDocument,
) -> Result<ClauseStream, ClauseStreamError> {
    // A title line is read as a blank line of the same bytes, so the lexer's
    // look back across line breaks never reaches a title's words (DDL 27).
    let title_lines = crate::ddl_title_lines(document.source());
    let blanked = (!title_lines.is_empty()).then(|| {
        document.with_source(crate::chunk_title::blank_title_lines(
            document.source(),
            &title_lines,
        ))
    });
    let document = blanked.as_ref().unwrap_or(document);
    let composition = compose_remaining_roles(compose_core_roles(parse_neutral_lexemes(document)));
    let mut delivery_conservation_count = composition.delivery_conservation_count;
    let mut atoms = Vec::new();

    atoms.extend(composition.core_roles.into_iter().map(ClauseAtom::CoreRole));
    atoms.extend(
        composition
            .core_modifiers
            .into_iter()
            .map(ClauseAtom::CoreModifier),
    );
    atoms.extend(
        composition
            .remaining_roles
            .into_iter()
            .map(ClauseAtom::RemainingRole),
    );
    atoms.extend(
        composition
            .unattached_exact_numbers
            .into_iter()
            .map(ClauseAtom::UnattachedExactNumber),
    );
    for token in composition.deferred_tokens {
        atoms.push(atom_from_deferred_token(token)?);
    }
    atoms.extend(
        composition
            .diagnostics
            .into_iter()
            .map(ClauseAtom::UnresolvedDiagnostic),
    );

    let source = document.source();
    for atom in &atoms {
        let span = atom.span();
        if span.start_byte >= span.end_byte
            || span.end_byte > source.len()
            || !source.is_char_boundary(span.start_byte)
            || !source.is_char_boundary(span.end_byte)
        {
            return Err(ClauseStreamError::InvalidAtomSpan { atom_span: span });
        }
    }

    // This is deliberately stable: an impossible same-start tie is reported below,
    // never resolved by inventing an atom-class precedence.
    atoms.sort_by_key(|atom| atom.span().start_byte);
    for pair in atoms.windows(2) {
        let earlier_span = pair[0].span();
        let later_span = pair[1].span();
        if earlier_span.end_byte > later_span.start_byte {
            return Err(ClauseStreamError::OverlappingAtoms {
                earlier_span,
                later_span,
            });
        }
    }

    let mut separators = collect_separators(source)
        .into_iter()
        .filter(|separator| {
            let index =
                atoms.partition_point(|atom| atom.span().end_byte <= separator.span.start_byte);
            !atoms
                .get(index)
                .is_some_and(|atom| contains(atom.span(), separator.span))
        })
        .collect::<Vec<_>>();
    let canvas_ratio_declaration =
        take_canvas_ratio_declaration(document, &mut atoms, &mut separators).map(
            |(declaration, removed)| {
                delivery_conservation_count -= removed;
                declaration
            },
        );
    for atom in &atoms {
        let atom_span = atom.span();
        let index =
            separators.partition_point(|separator| separator.span.end_byte <= atom_span.start_byte);
        if let Some(separator) = separators
            .get(index)
            .filter(|separator| spans_overlap(atom_span, separator.span))
        {
            return Err(ClauseStreamError::AtomCrossesSeparator {
                atom_span,
                separator_span: separator.span,
            });
        }
    }

    let actual_delivery_count = atoms
        .iter()
        .filter(|atom| atom.contributes_to_delivery_conservation())
        .count();
    if actual_delivery_count != delivery_conservation_count {
        return Err(ClauseStreamError::DeliveryConservationMismatch {
            expected: delivery_conservation_count,
            actual: actual_delivery_count,
        });
    }

    let fragments = clause_fragments(source.len(), &separators);
    for atom in &atoms {
        let atom_span = atom.span();
        let index = fragments.partition_point(|fragment| fragment.end_byte <= atom_span.start_byte);
        let membership_count = usize::from(
            fragments
                .get(index)
                .is_some_and(|fragment| contains(*fragment, atom_span)),
        ) + usize::from(
            fragments
                .get(index + 1)
                .is_some_and(|fragment| contains(*fragment, atom_span)),
        );
        match membership_count {
            0 => return Err(ClauseStreamError::AtomOutsideClause { atom_span }),
            1 => {}
            _ => return Err(ClauseStreamError::MultipleClauseMembership { atom_span }),
        }
    }

    let mut clauses = fragments
        .iter()
        .copied()
        .map(|span| ClauseSegment {
            span,
            atoms: Vec::new(),
        })
        .collect::<Vec<_>>();
    for atom in atoms {
        let index =
            clauses.partition_point(|clause| clause.span.end_byte <= atom.span().start_byte);
        let clause = clauses
            .get_mut(index)
            .filter(|clause| contains(clause.span, atom.span()))
            .ok_or(ClauseStreamError::AtomOutsideClause {
                atom_span: atom.span(),
            })?;
        clause.atoms.push(atom);
    }
    clauses.retain(|clause| !clause.atoms.is_empty());
    if document.language() == ResolvedInstructionLanguage::Ja {
        delivery_conservation_count += clauses
            .iter_mut()
            .map(|clause| read_line_style_nouns(source, clause))
            .sum::<usize>();
    }

    if document.language() == ResolvedInstructionLanguage::En {
        for clause in &mut clauses {
            preserve_uncounted_plural(document, clause);
        }
    }
    Ok(ClauseStream {
        clauses,
        separators,
        delivery_conservation_count,
        canvas_ratio_declaration,
        title_lines,
    })
}

/// Match only one group, one outer count, and at least two members.
/// The binder supplies word positions before assigning any number to a word.
pub(crate) fn counted_group(
    clause: &ClauseSegment,
    language: ResolvedInstructionLanguage,
    words: impl Iterator<Item = usize>,
) -> Option<(usize, usize, Vec<usize>)> {
    use crate::MarkerId::{EnGroupOf, EnGroupsOf, JaGroup};
    let mut groups = clause.atoms.iter().enumerate().filter_map(|(i, a)| {
        matches!(
            a,
            ClauseAtom::GrammarMarker {
                marker_id: JaGroup | EnGroupOf | EnGroupsOf,
                ..
            }
        )
        .then_some(i)
    });
    let group = groups.next()?;
    if groups.next().is_some() {
        return None;
    }
    let mut number = None;
    let mut heads = Vec::new();
    for (i, atom) in clause.atoms.iter().enumerate() {
        match atom {
            ClauseAtom::UnattachedExactNumber(_) => {
                if number.replace(i).is_some() {
                    return None;
                }
            }
            ClauseAtom::RemainingRole(t) if t.role == RemainingRoleKind::Sequence => return None,
            ClauseAtom::CoreRole(t) if t.role == CoreRoleKind::Primitive => heads.push(i),
            _ => {}
        }
    }
    let number = number?;
    heads.extend(words);
    heads.sort_unstable();
    heads.dedup();
    if heads.len() < 2 {
        return None;
    }
    let outside = match language {
        ResolvedInstructionLanguage::En => number + 1 == group && heads[0] > group,
        ResolvedInstructionLanguage::Ja => {
            number > group && heads.last().is_some_and(|&h| h < group)
        }
    };
    outside.then_some((group, number, heads))
}

/// Outside a counted list, retain the old unknown word "groups" and the
/// separate preposition. Only the latter counts as a recognized delivery.
fn preserve_uncounted_plural(document: &NormalizedDdlDocument, clause: &mut ClauseSegment) {
    use crate::MarkerId::{EnGroupsOf, EnOf};
    if !clause.atoms.iter().any(|a| {
        matches!(
            a,
            ClauseAtom::GrammarMarker {
                marker_id: EnGroupsOf,
                ..
            }
        )
    }) {
        return;
    }
    let words = clause.atoms.iter().enumerate().filter_map(|(i, atom)| {
        let ClauseAtom::UnresolvedDiagnostic(d) = atom else {
            return None;
        };
        let found = crate::parser::qualified_macro_match(document, d.span.start_byte);
        matches!(found, Some(crate::parser::QualifiedMacroMatch::ExactLock { end_byte, .. })
            if end_byte == d.span.end_byte)
        .then_some(i)
    });
    if counted_group(clause, document.language(), words).is_some()
        || has_ordered_group_count(clause)
    {
        return;
    }
    let source = document.source();
    for atom in std::mem::take(&mut clause.atoms) {
        if let ClauseAtom::GrammarMarker {
            marker_id: EnGroupsOf,
            span,
        } = atom
        {
            let word = SourceSpan {
                start_byte: span.start_byte,
                end_byte: span.start_byte + "groups".len(),
            };
            clause
                .atoms
                .push(ClauseAtom::UnresolvedDiagnostic(NeutralDiagnostic {
                    span: word,
                    surface: source[word.start_byte..word.end_byte].into(),
                    kind: crate::NeutralDiagnosticKind::Unknown,
                    recognized: false,
                }));
            clause.atoms.push(ClauseAtom::GrammarMarker {
                marker_id: EnOf,
                span: SourceSpan {
                    start_byte: span.end_byte - 2,
                    ..span
                },
            });
        } else {
            clause.atoms.push(atom);
        }
    }
}

/// `repeating 3 groups of … in order`: the sequence reads the counted marker.
fn has_ordered_group_count(clause: &ClauseSegment) -> bool {
    let marker = |atom: &ClauseAtom, id: crate::MarkerId| matches!(atom, ClauseAtom::GrammarMarker { marker_id, .. } if *marker_id == id);
    clause.atoms.windows(2).enumerate().any(|(number, pair)| {
        matches!(pair[0], ClauseAtom::UnattachedExactNumber(_))
            && marker(&pair[1], crate::MarkerId::EnGroupsOf)
            && clause.atoms[..number]
                .iter()
                .any(|atom| marker(atom, crate::MarkerId::EnRepeating))
            && clause.atoms[number..].iter().any(|atom| {
                matches!(atom, ClauseAtom::RemainingRole(term)
                    if term.role == RemainingRoleKind::Sequence)
            })
    })
}

/// Reads 点線, 破線 and 実線 written as the thing drawn (「点線を引く」) as the
/// line style and its line (「点線の線を引く」), in a sentence that names no shape
/// (DDL 42). The lexeme stays one word; its 線 becomes the shape's atom here.
/// Returns the number of the lines read.
fn read_line_style_nouns(source: &str, clause: &mut ClauseSegment) -> usize {
    const LINE: &str = "線";
    let names_shape = clause.atoms.iter().any(
        |atom| matches!(atom, ClauseAtom::CoreRole(term) if term.role == CoreRoleKind::Primitive),
    );
    if names_shape {
        return 0;
    }
    let atoms = std::mem::take(&mut clause.atoms);
    let count = atoms.len();
    for mut atom in atoms {
        let line = match &mut atom {
            ClauseAtom::RemainingRole(term)
                if term.role == RemainingRoleKind::Continuity
                    && source[term.span.start_byte..term.span.end_byte].ends_with(LINE)
                    && is_noun_before(&source[term.span.end_byte..clause.span.end_byte]) =>
            {
                let end_byte = term.span.end_byte;
                term.span.end_byte -= LINE.len();
                Some(CoreRoleTerm {
                    shape_constraint: None,
                    role: CoreRoleKind::Primitive,
                    asset_id: term.asset_id.clone(),
                    category_key: "katachi".to_owned(),
                    canonical_surface_ja: LINE.to_owned(),
                    span: SourceSpan {
                        start_byte: term.span.end_byte,
                        end_byte,
                    },
                })
            }
            _ => None,
        };
        clause.atoms.push(atom);
        clause.atoms.extend(line.map(ClauseAtom::CoreRole));
    }
    clause.atoms.len() - count
}

/// Whether the Japanese word before `rest`, the rest of its sentence, stands as
/// a noun: at the sentence's end, or before a particle or a count.
fn is_noun_before(rest: &str) -> bool {
    let rest = rest.trim_start();
    rest.is_empty()
        || rest.starts_with(['を', 'が', 'は', 'も', 'と'])
        || rest.starts_with(|character: char| {
            matches!(character, '0'..='9' | '０'..='９')
                || "一二三四五六七八九十".contains(character)
        })
}

/// Finds the first clause fragment that is a whole canvas ratio declaration,
/// removes its atoms and turns its sentence end into a declaration end. Returns
/// the declaration with the number of its removed delivery-conserving atoms.
fn take_canvas_ratio_declaration(
    document: &NormalizedDdlDocument,
    atoms: &mut Vec<ClauseAtom>,
    separators: &mut [ClauseSeparator],
) -> Option<(CanvasRatioDeclaration, usize)> {
    let source = document.source();
    let (fragment, ratio) = clause_fragments(source.len(), separators)
        .into_iter()
        .find_map(|fragment| {
            crate::declared_canvas_ratio(
                &source[fragment.start_byte..fragment.end_byte],
                document.language(),
            )
            .map(|ratio| (fragment, ratio))
        })?;
    let removed = atoms
        .iter()
        .filter(|atom| {
            contains(fragment, atom.span()) && atom.contributes_to_delivery_conservation()
        })
        .count();
    atoms.retain(|atom| !contains(fragment, atom.span()));
    if let Some(separator) = separators.iter_mut().find(|separator| {
        separator.kind == ClauseSeparatorKind::SentenceEnd
            && separator.span.start_byte == fragment.end_byte
    }) {
        separator.kind = ClauseSeparatorKind::DeclarationEnd;
    }
    Some((
        CanvasRatioDeclaration {
            ratio,
            span: fragment,
        },
        removed,
    ))
}

fn atom_from_deferred_token(token: NeutralToken) -> Result<ClauseAtom, ClauseStreamError> {
    let NeutralToken {
        span,
        surface,
        kind,
    } = token;
    match kind {
        NeutralTokenKind::GrammarMarker(marker_id) => {
            Ok(ClauseAtom::GrammarMarker { marker_id, span })
        }
        NeutralTokenKind::FunctionWord => Ok(ClauseAtom::FunctionWord {
            surface,
            span,
            geometry_keyword: None,
            exact_decimal: None,
        }),
        NeutralTokenKind::GeometryKeyword { keyword } => Ok(ClauseAtom::FunctionWord {
            surface,
            span,
            geometry_keyword: Some(keyword),
            exact_decimal: None,
        }),
        NeutralTokenKind::ExactDecimal { value } => Ok(ClauseAtom::FunctionWord {
            surface,
            span,
            geometry_keyword: None,
            exact_decimal: Some(value),
        }),
        NeutralTokenKind::SaijikiRelation {
            asset_id,
            relation_type,
            canonical_identity,
        } => Ok(ClauseAtom::SaijikiRelation {
            asset_id,
            relation_type,
            canonical_identity,
            surface,
            span,
        }),
        NeutralTokenKind::ConstrainedShape { .. }
        | NeutralTokenKind::CoreModifier(_)
        | NeutralTokenKind::SaijikiWord { .. }
        | NeutralTokenKind::ExactNumber { .. } => {
            Err(ClauseStreamError::UnsupportedDeferredToken { atom_span: span })
        }
    }
}

fn collect_separators(source: &str) -> Vec<ClauseSeparator> {
    let mut separators = Vec::new();
    let mut characters = source.char_indices().peekable();
    while let Some((start_byte, character)) = characters.next() {
        if character == '\r'
            && characters
                .peek()
                .is_some_and(|(_, next_character)| *next_character == '\n')
        {
            let (newline_start, newline) = characters.next().expect("peeked CRLF newline");
            separators.push(ClauseSeparator {
                kind: ClauseSeparatorKind::LineBreak,
                span: SourceSpan {
                    start_byte,
                    end_byte: newline_start + newline.len_utf8(),
                },
            });
            continue;
        }
        let kind = match character {
            '\n' => Some(ClauseSeparatorKind::LineBreak),
            '。' | '.' | '！' | '!' | '？' | '?' => Some(ClauseSeparatorKind::SentenceEnd),
            _ => None,
        };
        if let Some(kind) = kind {
            separators.push(ClauseSeparator {
                kind,
                span: SourceSpan {
                    start_byte,
                    end_byte: start_byte + character.len_utf8(),
                },
            });
        }
    }
    separators
}

fn clause_fragments(source_len: usize, separators: &[ClauseSeparator]) -> Vec<SourceSpan> {
    let mut fragments = Vec::new();
    let mut start_byte = 0;
    for separator in separators {
        if start_byte < separator.span.start_byte {
            fragments.push(SourceSpan {
                start_byte,
                end_byte: separator.span.start_byte,
            });
        }
        start_byte = separator.span.end_byte;
    }
    if start_byte < source_len {
        fragments.push(SourceSpan {
            start_byte,
            end_byte: source_len,
        });
    }
    fragments
}

const fn contains(container: SourceSpan, contained: SourceSpan) -> bool {
    container.start_byte <= contained.start_byte && contained.end_byte <= container.end_byte
}

const fn spans_overlap(left: SourceSpan, right: SourceSpan) -> bool {
    left.start_byte < right.end_byte && right.start_byte < left.end_byte
}
