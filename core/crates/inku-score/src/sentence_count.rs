//! What the instruction limit counts. A row that one sentence makes (an
//! alternation, a listed sequence or a set) counts as one, as the writers of
//! DDL are told: the limit is on the sentences that draw. Every reader of the
//! limit uses this module.
//!
//! A row folds only when all its members are plain shapes; a plugin word
//! keeps counting by the instructions it writes. A member that never appears
//! is counted on its own, so that each instruction of a folded row but those
//! draws at least one mark and the mark limit still bounds the instructions.
//!
//! A saved Score older than [`ScoreEdition::V0_32`] keeps the count it was
//! made with: one for each instruction.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::types::{CycleMembersV1, PlacementMember, Score, ScoreSourceOwner, SymbolicMemberKind};

/// One member of the row a sentence makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowMember {
    /// The instructions the member stores.
    pub instructions: Range<usize>,
    /// Plain shapes only: no plugin word.
    pub plain: bool,
    /// Whether the member appears at least once in the row.
    pub performed: bool,
}

/// Add to `folded` the instructions of one row that the limit does not count:
/// every performed member's but the first one of the row. An instruction that
/// two rows name is folded once.
pub fn fold_row(members: &[RowMember], folded: &mut BTreeSet<usize>) {
    if !members.iter().all(|member| member.plain) {
        return;
    }
    folded.extend(
        members
            .iter()
            .filter(|member| member.performed)
            .flat_map(|member| member.instructions.clone())
            .skip(1),
    );
}

impl Score {
    fn row(&self, members: &[PlacementMember], cycle: Option<&CycleMembersV1>) -> Vec<RowMember> {
        members
            .iter()
            .enumerate()
            .map(|(ordinal, member)| RowMember {
                instructions: member.start..member.end,
                plain: member
                    .symbolic
                    .as_ref()
                    .is_some_and(|symbolic| symbolic.kind != SymbolicMemberKind::Macro)
                    && (member.start..member.end).all(|index| {
                        self.instructions
                            .get(index)
                            .and_then(|instruction| instruction.arrangement.as_ref())
                            .and_then(|arrangement| arrangement.resolved.as_ref())
                            .is_some_and(|resolved| {
                                matches!(resolved.owner, ScoreSourceOwner::SourceInstruction { .. })
                            })
                            && self
                                .object_templates
                                .iter()
                                .all(|template| template.instruction_index != index)
                    }),
                performed: cycle.is_none_or(|cycle| (ordinal as u64) < cycle.occurrence_count),
            })
            .collect()
    }

    fn rows(&self) -> impl Iterator<Item = (&[PlacementMember], Option<&CycleMembersV1>)> {
        self.placement_groups
            .iter()
            .map(|group| (group.members.as_slice(), group.cycle_members.as_ref()))
            .chain(
                self.fill_groups
                    .iter()
                    .map(|group| (group.members.as_slice(), group.cycle_members.as_ref())),
            )
    }

    /// The instructions the limit does not count, whatever the Score's
    /// edition: the count of [`ScoreEdition::V0_32`].
    #[must_use]
    pub fn folded_instructions(&self) -> BTreeSet<usize> {
        let mut folded = BTreeSet::new();
        for (members, cycle) in self.rows() {
            fold_row(&self.row(members, cycle), &mut folded);
        }
        folded
    }

    /// The counted instructions of a Score made from `source` by editing its
    /// instructions (the law and color stages), which does not keep the
    /// groups' spans. A row of `source` still folds when every sentence of it
    /// has as many instructions as before.
    #[must_use]
    pub fn counted_instructions_from(&self, source: &Self) -> usize {
        fn owner(instruction: &crate::types::Instruction) -> Option<&ScoreSourceOwner> {
            Some(&instruction.arrangement.as_ref()?.resolved.as_ref()?.owner)
        }
        let held = |score: &Self, wanted: &ScoreSourceOwner| {
            score
                .instructions
                .iter()
                .filter(|instruction| owner(instruction) == Some(wanted))
                .count()
        };
        let mut folded = BTreeSet::new();
        for (members, cycle) in source.rows() {
            let row = source.row(members, cycle);
            let unchanged = row
                .iter()
                .flat_map(|member| member.instructions.clone())
                .all(|index| {
                    source
                        .instructions
                        .get(index)
                        .and_then(owner)
                        .is_some_and(|wanted| held(self, wanted) == held(source, wanted))
                });
            if unchanged {
                fold_row(&row, &mut folded);
            }
        }
        self.instructions.len().saturating_sub(folded.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_row_counts_its_drawing_instructions_as_one() {
        let member = |range, plain, performed| RowMember {
            instructions: range,
            plain,
            performed,
        };
        let folded = |row: &[RowMember]| {
            let mut folded = BTreeSet::new();
            fold_row(row, &mut folded);
            // A second sentence naming the same instructions takes nothing twice.
            fold_row(row, &mut folded);
            folded.into_iter().collect::<Vec<_>>()
        };
        // Three kinds written two times: the third never performs and is
        // still counted, so more kinds never escape the limit.
        assert_eq!(
            folded(&[
                member(0..1, true, true),
                member(1..2, true, true),
                member(2..3, true, false),
            ]),
            [1]
        );
        // A definition or a word in the row keeps every instruction counted.
        assert!(folded(&[member(0..1, true, true), member(1..6, false, true)]).is_empty());
    }
}
