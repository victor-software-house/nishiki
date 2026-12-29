//! For each rule, the patterns that can match at a byte, in the order the
//! grammar tries them.
//!
//! The engine tries only those where a byte stands.

mod scan;
#[cfg(test)]
mod tests;

use std::iter;

#[cfg(test)]
use scan::place_of;
pub(crate) use scan::table_scan;

use super::{BlankRuns, RuleDefinition, Start, Tabled};
use crate::fnv::FnvMap;

/// Where a position lies, for the patterns that need a word boundary or the
/// start of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// Anywhere else.
    Away,
    /// The start of the line.
    LineStart,
    /// Between two ASCII word characters (`is_word_byte`), past the first
    /// position the scan tries.
    ///
    /// A pattern is left out here in two cases:
    ///
    /// - it cannot match inside a word;
    /// - a match inside a word could also start at the word's start, which the
    ///   scan reached first.
    ///
    /// The first position has no such start behind it.
    /// So it counts as [`Place::Away`] in a grammar with a pattern that is
    /// left out here only past that position ([`Tabled::WORDS_AT_START`]).
    ///
    /// Away contains every pattern this place holds.
    /// Only a `^` leaves a pattern out of Away.
    /// `oracle/rule-grammar.ts` fails on a start that lists this place without
    /// Away.
    InWord,
}

impl Place {
    const fn index(self) -> usize {
        match self {
            Self::Away => 0,
            Self::LineStart => 1,
            Self::InWord => 2,
        }
    }
}

/// A set of [`Place`]s: where in the line a match of a pattern can start.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PlaceSet(u8);

impl PlaceSet {
    /// The set of `places`.
    pub(crate) const fn of(mut places: &[Place]) -> Self {
        let mut bits = 0;
        while let [place, rest @ ..] = places {
            bits |= 1 << place.index();
            places = rest;
        }
        Self(bits)
    }

    /// Whether the set contains `place`.
    fn contains(self, place: Place) -> bool {
        (self.0 >> place.index()) & 1 == 1
    }
}

/// Lookup table of ASCII word bytes (`[A-Za-z0-9_]`).
pub(super) const WORD_BYTE: [bool; 256] = {
    const fn is_word(byte: usize) -> bool {
        matches!(byte, 97..=122 | 65..=90 | 48..=57 | 95)
    }

    macro_rules! rows {
        ($($hi:expr),* $(,)?) => {
            [$(
                is_word($hi),
                is_word($hi + 1),
                is_word($hi + 2),
                is_word($hi + 3),
                is_word($hi + 4),
                is_word($hi + 5),
                is_word($hi + 6),
                is_word($hi + 7),
                is_word($hi + 8),
                is_word($hi + 9),
                is_word($hi + 10),
                is_word($hi + 11),
                is_word($hi + 12),
                is_word($hi + 13),
                is_word($hi + 14),
                is_word($hi + 15),
            )*]
        };
    }

    rows!(
        0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240,
    )
};

/// Heap-allocated byte lookup tables and candidate slices for one rule.
pub(super) struct CompiledTables<G: Tabled> {
    /// The patterns that can match where no byte stands, the end pattern
    /// first.
    /// No byte stands after the line feed, or at the end of a last line
    /// without one ([`Start::matches_at_end`]).
    all: Box<[G::Pattern]>,
    /// Compact 1.5 KiB class index for three sets of 256 `(place, byte)` slots
    /// (`Away`, `LineStart`, `InWord`).
    /// Class 0 always refers to the empty candidate slice.
    pub(super) byte_class: [u16; 768],
    /// True for ASCII word bytes whose `Place::InWord` candidate list is empty.
    pub(super) in_word_skip: [bool; 256],
    /// True for ASCII bytes whose `Place::Away` and `Place::InWord` candidate
    /// lists are both empty and that are safe to skip in tight loops.
    pub(super) any_place_skip: [bool; 256],
    /// Distinct candidate lists referenced by `byte_class`; entry 0 is empty.
    distinct: Box<[&'static [G::Pattern]]>,
    /// The patterns tried at the last blank of a run for [`BlankRuns::ToLast`].
    #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
    one_blank_list: &'static [G::Pattern],
}

impl<G: Tabled> CompiledTables<G> {
    /// The class id for `place` and `byte`; 0 marks an empty candidate list.
    #[inline]
    pub(super) fn class(&self, place: Place, byte: u8) -> u16 {
        self.byte_class
            .get(place.index() * 256 + usize::from(byte))
            .copied()
            .unwrap_or(0)
    }

    /// The patterns of non-empty class `class`.
    #[inline]
    pub(super) fn candidates_by_class(&self, class: u16) -> &[G::Pattern] {
        self.distinct
            .get(usize::from(class))
            .copied()
            .unwrap_or(&[])
    }

    /// The patterns that can match where no byte stands, the end pattern
    /// first.
    pub(super) fn all(&self) -> &[G::Pattern] {
        &self.all
    }

    /// The patterns tried at the last blank of a run, the end pattern first
    /// when it is one of them.
    /// Empty for a grammar that does not use [`BlankRuns::ToLast`].
    #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
    pub(super) fn one_blank(&self) -> &[G::Pattern] {
        self.one_blank_list
    }

    /// Whether the rule has patterns to try at the last blank of a run.
    #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
    pub(super) fn tries_final_blank(&self) -> bool {
        !self.one_blank_list.is_empty()
    }
}

/// The candidate patterns of one rule.
///
/// Stores a single pointer so each `static OnceLock<Tables<G>>` stays 16 bytes
/// in the binary's data section.
pub(crate) struct Tables<G: Tabled>(Box<CompiledTables<G>>);

impl<G: Tabled> Tables<G> {
    /// The tables of the rule that `definition` defines.
    ///
    /// Each pattern's start is read once.
    /// Each distinct list of candidates is stored once, in one allocation
    /// that lives as long as the program.
    /// The one-blank list of a [`BlankRuns::ToLast`] grammar is a second such
    /// allocation.
    /// The tables are built into statics that are never dropped, so both are
    /// leaked rather than owned.
    pub(crate) fn build(definition: RuleDefinition<G>) -> Self {
        let all: Vec<G::Pattern> = definition
            .end
            .into_iter()
            .chain(definition.patterns.iter().copied())
            .collect();
        let starts: Vec<Start> = all
            .iter()
            .map(|&pattern| G::pattern_start(pattern))
            .collect();
        let CandidateLists {
            picks,
            spans,
            byte_class,
        } = candidate_lists(&starts);
        let lists: Vec<G::Pattern> = picks
            .iter()
            .filter_map(|&index| all.get(index).copied())
            .collect();
        let lists: &'static [G::Pattern] = Box::leak(lists.into_boxed_slice());
        let distinct: Box<[&'static [G::Pattern]]> = spans
            .into_iter()
            .map(|(start, len)| lists.get(start..start + len).unwrap_or_default())
            .collect();
        #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
        let one_blank_list: &'static [G::Pattern] = if matches!(G::BLANK_RUNS, BlankRuns::ToLast) {
            let one_blank: Vec<G::Pattern> = all
                .iter()
                .copied()
                .filter(|&pattern| G::takes_one_blank(pattern))
                .collect();
            if one_blank.is_empty() { &[] } else { Box::leak(one_blank.into_boxed_slice()) }
        } else {
            &[]
        };
        let (in_word_skip, any_place_skip) = build_skip_tables(&byte_class, G::BLANK_RUNS);
        Self(Box::new(CompiledTables {
            all: all
                .iter()
                .zip(&starts)
                .filter(|(_, start)| start.matches_at_end)
                .map(|(&pattern, _)| pattern)
                .collect(),
            byte_class: *byte_class,
            in_word_skip,
            any_place_skip,
            distinct,
            #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
            one_blank_list,
        }))
    }

    /// Borrows the heap-allocated rule tables.
    #[inline]
    pub(super) fn compiled(&self) -> &CompiledTables<G> {
        &self.0
    }
}

/// Deduplicated candidate lists and 768-slot class index for one rule.
struct CandidateLists {
    picks: Vec<usize>,
    spans: Vec<(usize, usize)>,
    byte_class: Box<[u16; 768]>,
}

/// For patterns with the starts `starts`, the positions of the candidates
/// of every place and byte.
///
/// It returns the flat pattern indices, one `(start, len)` span per distinct
/// candidate class (class 0 is empty), and the 768-slot class index.
/// Empty slots bypass hashing and map straight to class 0.
///
/// Each place and byte gets a bit set of patterns, one bit per position.
/// A pattern sets its bit only at the bytes its start allows.
/// So the work follows the starts, not 768 times the patterns.
///
/// Equal sets share one list, which lists the positions in increasing order.
/// So the lists come out in the order a filter over the patterns gives.
fn candidate_lists(starts: &[Start]) -> CandidateLists {
    let words = starts.len().div_ceil(64).max(1);
    let mut sets = vec![0_u64; 3 * 256 * words];
    for (index, start) in starts.iter().enumerate() {
        let (word, bit) = (index / 64, 1_u64 << (index % 64));
        for place in [Place::Away, Place::LineStart, Place::InWord] {
            if !start.places.contains(place) {
                continue;
            }
            for byte in set_bits(&start.bytes) {
                if let Some(set) = sets.get_mut((place.index() * 256 + byte) * words + word) {
                    *set |= bit;
                }
            }
        }
    }
    let mut picks = Vec::new();
    let mut spans = vec![(0_usize, 0_usize)];
    let mut seen: FnvMap<&[u64], u16> = FnvMap::default();
    let mut byte_class = Box::new([0_u16; 768]);
    for (slot, set) in sets.chunks_exact(words).enumerate() {
        if set.iter().all(|&word| word == 0) {
            continue;
        }
        let id = *seen.entry(set).or_insert_with(|| {
            let first = picks.len();
            picks.extend(set_bits(set));
            let next_id = u16::try_from(spans.len()).unwrap_or(0);
            spans.push((first, picks.len() - first));
            next_id
        });
        if let Some(entry) = byte_class.get_mut(slot) {
            *entry = id;
        }
    }
    CandidateLists {
        picks,
        spans,
        byte_class,
    }
}

/// The positions of the set bits of `words`, bit `i` of word `w` being
/// position `64 * w + i`, in increasing order.
fn set_bits(words: &[u64]) -> impl Iterator<Item = usize> + '_ {
    words.iter().enumerate().flat_map(|(word, &bits)| {
        iter::successors(Some(bits), |&left| Some(left & left.wrapping_sub(1)))
            .take_while(|&left| left != 0)
            .map(move |left| word * 64 + usize::try_from(left.trailing_zeros()).unwrap_or(0))
    })
}

/// Builds the `in_word_skip` and `any_place_skip` lookup tables from
/// `byte_class` and the grammar's `blank_runs` policy.
///
/// In a [`BlankRuns::Skip`] grammar, spaces and tabs enter `any_place_skip`
/// only when both bytes have empty `Place::Away` lists.
/// Otherwise a space could skip ahead into a tab in the same run.
/// That would break the rule that a blank run is decided at its first blank.
fn build_skip_tables(byte_class: &[u16; 768], blank_runs: BlankRuns) -> ([bool; 256], [bool; 256]) {
    let mut in_word_skip = [false; 256];
    let mut any_place_skip = [false; 256];
    let allow_blank_skip = matches!(blank_runs, BlankRuns::Skip)
        && byte_class
            .get(Place::Away.index() * 256 + usize::from(b' '))
            .copied()
            .unwrap_or(1)
            == 0
        && byte_class
            .get(Place::Away.index() * 256 + usize::from(b'\t'))
            .copied()
            .unwrap_or(1)
            == 0;
    for byte in 0..128 {
        let in_word_empty = byte_class
            .get(Place::InWord.index() * 256 + byte)
            .copied()
            .unwrap_or(1)
            == 0;
        let away_empty = byte_class
            .get(Place::Away.index() * 256 + byte)
            .copied()
            .unwrap_or(1)
            == 0;
        if let Some(slot) = in_word_skip.get_mut(byte) {
            *slot = WORD_BYTE.get(byte).copied().unwrap_or(false) && in_word_empty;
        }
        if let Some(slot) = any_place_skip.get_mut(byte) {
            *slot = away_empty && in_word_empty && (allow_blank_skip || !matches!(byte, 32 | 9));
        }
    }
    (in_word_skip, any_place_skip)
}

/// Whether `byte` is an ASCII word character.
#[inline]
pub(super) fn is_word_byte(byte: u8) -> bool {
    WORD_BYTE.get(usize::from(byte)).copied().unwrap_or(false)
}
