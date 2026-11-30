//! Table-driven grammars: `Tabled`, `WideSpaceLookbehind`, [`BlankRuns`], and
//! the static pattern and rule definitions their tables read.

#[cfg(feature = "_rule-tables")]
use super::{Act, Grammar, PlaceSet, Tables};
#[cfg(feature = "_rule-tables")]
use crate::scope::Scopes;

/// A grammar whose rules are generated tables: the patterns of each rule and
/// the bytes each can start at.
#[cfg(feature = "_rule-tables")]
pub(crate) trait Tabled: Grammar {
    /// Whether a pattern is left out inside words only past the scan's first
    /// position.
    ///
    /// A match inside a word could also start at the word's start, which the
    /// scan has not reached when it begins inside the word.
    /// Then the scan counts its first position inside a word as away from
    /// words ([`Place::InWord`](super::tables::Place::InWord)).
    /// It compiles that step out where no pattern needs it.
    const WORDS_AT_START: bool;

    /// Whether every pattern treats a wide space as a space.
    ///
    /// A wide space is a `\s` character above ASCII, such as the no-break
    /// space.
    /// Then a run of spaces, tabs and wide spaces looks to every pattern like a
    /// run of spaces and tabs.
    /// So the scan of a [`BlankRuns::Skip`] grammar passes it in one step
    /// ([`Lexer::pass_char`](super::Lexer::pass_char)).
    /// `codegen/src/blank_runs.rs` decides it per grammar, and writes it to
    /// `src/rules/blank_runs.rs`.
    ///
    /// A halting scan passes only runs of one wide space.
    /// The halt comes from another grammar, which the analysis has not read.
    const MIXED_BLANK_RUNS: bool = false;

    /// The bytes `pattern` can start at.
    fn pattern_start(pattern: Self::Pattern) -> Start;
    /// The tables of `rule`, built on first use.
    fn tables(rule: Self::Rule) -> &'static Tables<Self>;

    /// Whether the grammar's `$base` includes are slots.
    /// There the root patterns of the document that embeds the grammar
    /// compete ([`crate::language::Halt::root`]).
    /// `false` compiles the slot out of the scan.
    const BASE_SLOTS: bool = false;

    /// Whether `pattern` is the slot that stands for a `$base` include.
    fn is_base_slot(_pattern: Self::Pattern) -> bool {
        false
    }

    /// The tables of `rule` with its `$base` includes as slots,
    /// built on first use; `None` for a rule with no `$base`.
    /// A line that another document embeds scans with them.
    fn base_tables(_rule: Self::Rule) -> Option<&'static Tables<Self>> {
        None
    }
}

/// Whether a grammar has a pattern with a lookbehind that can pass after a
/// wide space, and a start that can be one.
///
/// At a run of one repeated wide space, such a pattern can match at a later
/// space of the run and not at its first.
/// Only the later space has a wide space behind it.
///
/// CSS's selector begin is one: `(?<=[^:]\s)` with a start of `[^\x00-\x7F]`.
/// So the scan of a [`BlankRuns::Skip`] grammar tries each wide space of a run
/// when this contains ([`Lexer::pass_char`](super::Lexer::pass_char)).
///
/// `codegen/src/blank_runs.rs` decides it per grammar with
/// `nishiki::unstable::codegen::blank_runs::looks_behind_at_a_wide_space`.
/// It writes one impl per grammar to `src/rules/blank_runs.rs`.
/// [`table_scan`](super::table_scan) bounds its grammar on this trait, so a
/// [`Tabled`] grammar with no impl fails to compile.
#[cfg(feature = "_rule-tables")]
pub(crate) trait WideSpaceLookbehind {
    /// Whether the scan tries each wide space of a run.
    const LOOKS_BEHIND_AT_A_WIDE_SPACE: bool;
}

/// What the scan does with the rest of a space and tab run where no
/// pattern matched at the run's first blank.
#[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub enum BlankRuns {
    /// It skips the rest of the run.
    ///
    /// Sound when no pattern can match at a later blank of a run and not at
    /// its first.
    Skip,
    /// It jumps to the run's last blank and tries there only the patterns
    /// that take exactly one blank
    /// ([`Grammar::takes_one_blank`](super::Grammar::takes_one_blank)).
    ///
    /// Such a pattern, as Sass's `\s-\s`, requires a character that is not a
    /// blank after its blank.
    /// It can match only at the last blank of a run.
    ///
    /// `ToLast` is sound when every pattern that can match at a later blank
    /// does one of two things:
    ///
    /// - it matches at the first blank too;
    /// - it is such a pattern.
    ///
    /// Then no other pattern can match at the last blank where it failed at
    /// the first.
    ///
    /// A lookbehind on the blank before a pattern can break that.
    /// It can let the pattern fail at the first blank and at the last, and
    /// match between them.
    /// A grammar with such a pattern takes [`BlankRuns::Visit`].
    #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
    ToLast,
    /// It tries every blank of the run, one byte at a time.
    ///
    /// Sound for every grammar.
    /// A grammar takes it when a lookbehind on the blank before a pattern
    /// rules out [`BlankRuns::ToLast`], as Objective-C's parameter name does.
    #[cfg(any(nishiki_unstable, feature = "lang-objective-c"))]
    Visit,
}

/// What one pattern does when it matches, and the scopes of its captures.
#[derive(Clone, Copy, Debug)]
#[cfg(feature = "_rule-tables")]
pub(crate) struct PatternDefinition<G: Grammar> {
    pub(crate) act: Act<G>,
    /// The scopes of the match's capture groups, by group number; group 0 is
    /// the whole match.
    pub(crate) captures: &'static [(u8, Scopes<G::Scope>)],
    /// The capture groups whose text the grammar tokenizes with patterns of
    /// their own, by group number.
    pub(crate) nested: &'static [(u8, G::Nested)],
}

/// The scopes and patterns of one rule.
#[derive(Clone, Copy, Debug)]
#[cfg(feature = "_rule-tables")]
pub(crate) struct RuleDefinition<G: Grammar> {
    /// The scopes of its begin and end text and everything between.
    pub(crate) name: Scopes<G::Scope>,
    /// The scopes of what lies between its begin and end text.
    pub(crate) content: Scopes<G::Scope>,
    /// The pattern that closes it, tried before every pattern of the rule.
    ///
    /// A rule whose `L:` injections win a tie with its end lists the end
    /// among its patterns instead, after them, as Svelte's language tags do.
    /// The engine finds an end pattern by its act, not by this field.
    pub(crate) end: Option<G::Pattern>,
    /// The begin capture group that the end pattern repeats, when it does.
    pub(crate) backref: Option<u8>,
    /// The patterns it tries, in order, after `end`.
    pub(crate) patterns: &'static [G::Pattern],
}

/// The bytes a pattern can start at.
#[derive(Clone, Copy, Debug)]
#[cfg(feature = "_rule-tables")]
pub(crate) struct Start {
    /// Bit `b` of word `b / 64` marks that a match can start before byte `b`.
    pub(crate) bytes: [u64; 4],
    /// Where in the line a match can start.
    /// A pattern that opens with `^` matches only at the start of the line.
    /// Any lookbehind that needs a byte keeps a match off the start of the
    /// line. A `\b`, or a lookbehind that fails after a word character, keeps
    /// it out of words: `(?<!\w)` and `(?<=\.)` are such lookbehinds.
    pub(crate) places: PlaceSet,
    /// The pattern can match where no byte follows: past the line feed, or
    /// at the end of a last line without one.
    ///
    /// Such a match is empty, as an anchor such as `$` or `\z`, an optional
    /// atom or a negative lookahead can be.
    /// A lookahead that needs a byte, such as `(?=<<)`, cannot match there.
    /// A backreference counts, since it can repeat an empty capture.
    pub(crate) matches_at_end: bool,
}
