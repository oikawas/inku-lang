//! Per-clause lists that every marker of the clause shares.
//!
//! The attachment and relation/reference evidence give each marker the atoms before and after
//! it. Held as one list per marker, a sentence of `m` markers over `n` atoms held `m * n`
//! entries, gigabytes for a 100,000-byte sentence. The atoms before a marker are a prefix of
//! the clause's atoms and the atoms after it a suffix, so each marker holds a window onto one
//! list the whole clause shares. The windows read as the same slices the per-marker lists were.

use std::fmt;
use std::ops::{Deref, Range};
use std::sync::Arc;

use crate::{ClauseAtom, ClauseSegment, SourceSpan};

/// A window onto a list shared by every marker of one clause; it reads as a slice.
#[derive(Clone)]
pub struct SharedRun<T> {
    all: Arc<[T]>,
    range: Range<usize>,
}

impl<T> SharedRun<T> {
    /// The window `range` of `all`.
    ///
    /// # Panics
    ///
    /// Panics when `range` is not inside `all`.
    pub fn new(all: Arc<[T]>, range: Range<usize>) -> Self {
        assert!(range.start <= range.end && range.end <= all.len());
        Self { all, range }
    }
}

impl<T> From<Vec<T>> for SharedRun<T> {
    fn from(values: Vec<T>) -> Self {
        let all: Arc<[T]> = values.into();
        let range = 0..all.len();
        Self { all, range }
    }
}

impl<T> Deref for SharedRun<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.all[self.range.clone()]
    }
}

impl<T: fmt::Debug> fmt::Debug for SharedRun<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

impl<T: PartialEq> PartialEq for SharedRun<T> {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl<T: Eq> Eq for SharedRun<T> {}

impl<T: PartialEq> PartialEq<Vec<T>> for SharedRun<T> {
    fn eq(&self, other: &Vec<T>) -> bool {
        **self == **other
    }
}

impl<'a, T> IntoIterator for &'a SharedRun<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// The atoms of one clause before and after a span, as windows onto per-clause shared lists.
pub(crate) struct ClauseAtomRuns<'a> {
    clause: &'a ClauseSegment,
    spans: Arc<[SourceSpan]>,
    indices: Arc<[usize]>,
    /// Whether the atoms lie in source order without overlap, so the atoms before a span are a
    /// prefix and those after it a suffix. Atoms the parser emits do; if some stream did not, the
    /// lists are built by filtering as they always were.
    ordered: bool,
}

impl<'a> ClauseAtomRuns<'a> {
    pub(crate) fn new(clause: &'a ClauseSegment) -> Self {
        let spans: Arc<[SourceSpan]> = clause.atoms.iter().map(ClauseAtom::span).collect();
        let indices: Arc<[usize]> = (0..clause.atoms.len()).collect();
        let ordered = spans.iter().all(|span| span.start_byte <= span.end_byte)
            && spans
                .windows(2)
                .all(|pair| pair[0].end_byte <= pair[1].start_byte);
        Self {
            clause,
            spans,
            indices,
            ordered,
        }
    }

    /// The atoms that end at or before the start of `span`, as a prefix of the clause's atoms.
    fn before(&self, span: SourceSpan) -> Option<Range<usize>> {
        self.ordered.then(|| {
            0..self
                .spans
                .partition_point(|atom| atom.end_byte <= span.start_byte)
        })
    }

    /// The atoms that start at or after the end of `span`, as a suffix of the clause's atoms.
    fn after(&self, span: SourceSpan) -> Option<Range<usize>> {
        self.ordered.then(|| {
            self.spans
                .partition_point(|atom| atom.start_byte < span.end_byte)
                ..self.spans.len()
        })
    }

    /// The index of the first atom whose span is exactly `span`.
    pub(crate) fn position_of_span(&self, span: SourceSpan) -> Option<usize> {
        if self.ordered {
            let first = self
                .spans
                .partition_point(|atom| atom.start_byte < span.start_byte);
            self.spans[first..]
                .iter()
                .take_while(|atom| atom.start_byte == span.start_byte)
                .position(|atom| *atom == span)
                .map(|offset| first + offset)
        } else {
            self.spans.iter().position(|atom| *atom == span)
        }
    }

    fn before_by_filter(&self, span: SourceSpan) -> impl Iterator<Item = usize> + '_ {
        self.clause
            .atoms
            .iter()
            .enumerate()
            .filter(move |(_, atom)| atom.span().end_byte <= span.start_byte)
            .map(|(index, _)| index)
    }

    fn after_by_filter(&self, span: SourceSpan) -> impl Iterator<Item = usize> + '_ {
        self.clause
            .atoms
            .iter()
            .enumerate()
            .filter(move |(_, atom)| span.end_byte <= atom.span().start_byte)
            .map(|(index, _)| index)
    }

    /// The spans of the atoms before `span`.
    pub(crate) fn spans_before(&self, span: SourceSpan) -> SharedRun<SourceSpan> {
        match self.before(span) {
            Some(range) => SharedRun::new(Arc::clone(&self.spans), range),
            None => self
                .before_by_filter(span)
                .map(|index| self.spans[index])
                .collect::<Vec<_>>()
                .into(),
        }
    }

    /// The spans of the atoms after `span`.
    pub(crate) fn spans_after(&self, span: SourceSpan) -> SharedRun<SourceSpan> {
        match self.after(span) {
            Some(range) => SharedRun::new(Arc::clone(&self.spans), range),
            None => self
                .after_by_filter(span)
                .map(|index| self.spans[index])
                .collect::<Vec<_>>()
                .into(),
        }
    }

    /// The indices of the atoms before `span`.
    pub(crate) fn indices_before(&self, span: SourceSpan) -> SharedRun<usize> {
        match self.before(span) {
            Some(range) => SharedRun::new(Arc::clone(&self.indices), range),
            None => self.before_by_filter(span).collect::<Vec<_>>().into(),
        }
    }

    /// The indices of the atoms after `span`.
    pub(crate) fn indices_after(&self, span: SourceSpan) -> SharedRun<usize> {
        match self.after(span) {
            Some(range) => SharedRun::new(Arc::clone(&self.indices), range),
            None => self.after_by_filter(span).collect::<Vec<_>>().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clause(spans: &[(usize, usize)]) -> ClauseSegment {
        ClauseSegment {
            span: SourceSpan {
                start_byte: 0,
                end_byte: spans.last().map_or(0, |span| span.1),
            },
            atoms: spans
                .iter()
                .map(|&(start_byte, end_byte)| ClauseAtom::FunctionWord {
                    surface: String::new(),
                    span: SourceSpan {
                        start_byte,
                        end_byte,
                    },
                    geometry_keyword: None,
                    exact_decimal: None,
                })
                .collect(),
        }
    }

    #[test]
    fn windows_equal_the_filtered_lists_in_source_order() {
        let clause = clause(&[(0, 2), (2, 4), (4, 6), (6, 8)]);
        let runs = ClauseAtomRuns::new(&clause);
        assert!(runs.ordered);
        let marker = SourceSpan {
            start_byte: 4,
            end_byte: 6,
        };
        assert_eq!(&*runs.indices_before(marker), &[0, 1]);
        assert_eq!(&*runs.indices_after(marker), &[3]);
        assert_eq!(runs.spans_before(marker).len(), 2);
        assert_eq!(runs.spans_after(marker).len(), 1);
    }

    #[test]
    fn atoms_out_of_order_are_filtered_as_before() {
        let clause = clause(&[(4, 6), (0, 2), (6, 8)]);
        let runs = ClauseAtomRuns::new(&clause);
        assert!(!runs.ordered);
        let marker = SourceSpan {
            start_byte: 2,
            end_byte: 4,
        };
        assert_eq!(&*runs.indices_before(marker), &[1]);
        assert_eq!(&*runs.indices_after(marker), &[0, 2]);
    }
}
