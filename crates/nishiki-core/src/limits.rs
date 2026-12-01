//! Bounds on the work and memory one line may cost, and the report of which
//! bounds a line reached.

mod builder;

use std::cell::Cell;
use std::iter::FusedIterator;
use std::time::Duration;

pub use builder::LimitsBuilder;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// The limits a highlighter applies to every line.
///
/// Each field is `None` for no limit.
/// Build from [`Limits::builder`], [`Limits::new`], [`Limits::unlimited`], or
/// [`Limits::for_budget`]:
///
/// ```
/// use nishiki_core::Limits;
///
/// let limits = Limits::builder().depth(Some(1_000)).build();
/// assert_eq!(limits.depth, Some(1_000));
/// ```
///
/// Limits count bytes and lexer steps, never time.
/// The same input and limits therefore give the same tokens on every machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Limits {
    /// Longest line lexed, in bytes.
    /// A longer line is one token under the current scope stack.
    /// The state passes over it unchanged, as Shiki does past
    /// `tokenizeMaxLineLength`.
    pub line_bytes: Option<usize>,
    /// Lexer steps per line.
    /// When a line runs out, the rest of it is one token under the current
    /// scope stack.
    /// The next line starts from the state at that point, as Shiki does at its
    /// time limit.
    pub work: Option<Work>,
    /// Most contexts open at once inside a language's root context.
    /// The root context is not counted, and with `Some(0)` nothing opens.
    /// Deeper contexts are not opened, and the constructs inside them add no
    /// scope.
    ///
    /// Shiki has no such limit.
    /// Some of its grammars leave a rule open for good, such as Ruby's rule
    /// for a call whose `)` a here document takes.
    /// A long file can then hold hundreds of contexts open.
    pub depth: Option<usize>,
    /// Most scope stacks, and most states, a highlighter interns.
    /// A token whose stack would be new gets its context's stack instead.
    pub nodes: Option<usize>,
    /// Most dynamic back-referenced `end` and `while` patterns a `TextMate`
    /// highlighter interns (up to the 15-bit storage ceiling of 32,767).
    pub max_end_patterns: Option<usize>,
    /// Most bytecode instructions a `TextMate` regular expression may compile
    /// to before matching stops.
    pub max_regex_instructions: Option<usize>,
    /// Deepest subroutine call nesting (`\g<name>`) a `TextMate` regular
    /// expression may enter during one match.
    pub max_regex_calls: Option<usize>,
    /// Deepest nested type, bracket, parenthesis, or retokenized-capture
    /// recursion a lexer follows before stopping.
    pub max_type_depth: Option<usize>,
    /// Most qualified-name, type-part, attribute-end, or comment-run segments
    /// a matcher inspects before stopping.
    pub max_qualified_segments: Option<usize>,
    /// Most matcher loop or zero-advance stall iterations a lexer follows
    /// before stopping.
    pub max_loop_iterations: Option<usize>,
}

/// The step budget of one line: `per_byte` steps for each of its bytes, plus
/// `base`.
///
/// A step is one turn of a lexer's main loop or one byte a lookahead reads.
/// A linear lexer spends a few steps per byte.
/// Any superlinear path runs into the limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Work {
    /// Steps allowed per byte of the line.
    pub per_byte: u32,
    /// Steps allowed on top, whatever the line's length.
    pub base: u32,
}

impl Work {
    /// Creates a step budget of `per_byte` steps per byte plus `base`.
    #[inline]
    #[must_use]
    pub const fn new(per_byte: u32, base: u32) -> Self {
        Self { per_byte, base }
    }

    /// The steps allowed for a line of `len` bytes.
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub fn steps(self, len: usize) -> u64 {
        let len = u64::try_from(len).unwrap_or(u64::MAX);
        len.saturating_mul(u64::from(self.per_byte))
            .saturating_add(u64::from(self.base))
    }
}

/// The steps one line spends against its [`Limits::work`]: the turns of a
/// lexer's main loop and the bytes its lookaheads read.
///
/// `Steps` has no `Drop` impl (`CODING_STANDARDS.md` 2.6).
/// The count is a `Cell`, so a scan that only reads the line can still spend.
#[derive(Debug)]
#[must_use = "a lexer returns its count through `Steps::finish`"]
pub struct Steps {
    spent: Cell<u64>,
    /// The line's allowance.
    /// It is `u64::MAX` for no limit.
    limit: u64,
}

impl Steps {
    /// Nothing spent yet on a text of `len` bytes under `limits`.
    #[inline]
    pub fn new(limits: &Limits, len: usize) -> Self {
        Steps {
            spent: Cell::new(0),
            limit: limits.work.map_or(u64::MAX, |work| work.steps(len)),
        }
    }

    /// Counts `steps` more.
    #[inline]
    pub fn spend(&self, steps: usize) {
        let steps = u64::try_from(steps).unwrap_or(u64::MAX);
        self.spent.set(self.spent.get().saturating_add(steps));
    }

    /// Counts one turn of a lexer's main loop, and says whether the line
    /// has now spent more than it may.
    #[inline]
    pub fn step(&self) -> bool {
        let spent = self.spent.get().saturating_add(1);
        self.spent.set(spent);
        spent > self.limit
    }

    /// Whether the line has spent more than it may.
    #[inline]
    #[must_use]
    pub fn exhausted(&self) -> bool {
        self.spent.get() > self.limit
    }

    /// The [`Work`] allowance an embedded lexer runs under: whatever steps
    /// this line still has left, or `None` when `work` is `None`.
    #[inline]
    #[must_use]
    pub fn lent_work(&self, work: Option<Work>) -> Option<Work> {
        work.map(|_| {
            let left = self.limit.saturating_sub(self.spent.get());
            Work {
                per_byte: 0,
                base: u32::try_from(left).unwrap_or(u32::MAX),
            }
        })
    }

    /// A fresh counter capped to the steps this line still has left under
    /// `limits`, without copying [`Limits`].
    #[inline]
    pub fn fork(&self, limits: &Limits) -> Self {
        Steps {
            spent: Cell::new(0),
            limit: if limits.work.is_some() {
                self.limit.saturating_sub(self.spent.get())
            } else {
                u64::MAX
            },
        }
    }

    /// The limits a lexer this one embeds runs under: `limits` with the
    /// work this line has left, or no work limit when this one has none.
    #[cold]
    #[must_use]
    pub fn lend(&self, limits: &Limits) -> Limits {
        let left = self.limit.saturating_sub(self.spent.get());
        Limits {
            work: limits.work.map(|_| Work {
                per_byte: 0,
                base: u32::try_from(left).unwrap_or(u32::MAX),
            }),
            ..*limits
        }
    }

    /// Counts what an embedded lexer spent, from the [`Finished`] it
    /// returned, and gives back its state.
    #[inline]
    pub fn take_back(&self, finished: Finished) -> u32 {
        self.add(finished.spent);
        finished.state
    }

    /// Counts `spent` steps that an embedded lexer spent testing the line.
    #[inline]
    pub fn add(&self, spent: u64) {
        self.spent.set(self.spent.get().saturating_add(spent));
    }

    /// Ends the lexer's count: `state`, the state after the line, with what
    /// the lexer spent.
    #[inline]
    pub fn finish(self, state: u32) -> Finished {
        Finished {
            state,
            spent: self.spent.get(),
        }
    }

    /// What the lexer spent, for a lexer that only tests the line and
    /// returns no state.
    #[inline]
    #[must_use]
    pub fn into_spent(self) -> u64 {
        self.spent.get()
    }
}

/// The state after a line and the steps the lexer spent on it.
///
/// The two words come back in registers, and the top-level path stores
/// nothing.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Finished {
    state: u32,
    spent: u64,
}

impl Finished {
    /// A line on which the lexer spent nothing.
    #[inline]
    pub const fn unspent(state: u32) -> Self {
        Finished { state, spent: 0 }
    }

    /// The state after the line.
    #[inline]
    #[must_use]
    pub const fn state(self) -> u32 {
        self.state
    }
}

/// Resources a caller grants a highlighter, from which
/// [`Limits::for_budget`] derives the limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Budget {
    /// Memory for interned scope stacks and states, in bytes.
    pub memory: Option<usize>,
    /// Time one line may take.
    pub line_time: Option<Duration>,
    /// The lexer steps this machine runs per second.
    /// It turns `line_time` into steps.
    /// Measure it once on the target machine and keep the number.
    /// Later runs then give the same output.
    pub steps_per_second: u64,
}

impl Budget {
    /// An estimate of the steps per second of one core of a 2026 laptop,
    /// used when the caller has not measured its own.
    pub const REFERENCE_STEPS_PER_SECOND: u64 = 200_000_000;

    /// Creates a budget with no resource overrides and
    /// [`Budget::REFERENCE_STEPS_PER_SECOND`].
    #[must_use]
    pub const fn new() -> Self {
        Budget {
            memory: None,
            line_time: None,
            steps_per_second: Self::REFERENCE_STEPS_PER_SECOND,
        }
    }

    /// Sets [`Budget::memory`].
    #[must_use]
    pub const fn with_memory(mut self, memory: Option<usize>) -> Self {
        self.memory = memory;
        self
    }

    /// Sets [`Budget::line_time`].
    #[must_use]
    pub const fn with_line_time(mut self, line_time: Option<Duration>) -> Self {
        self.line_time = line_time;
        self
    }

    /// Sets [`Budget::steps_per_second`].
    #[must_use]
    pub const fn with_steps_per_second(mut self, steps_per_second: u64) -> Self {
        self.steps_per_second = steps_per_second;
        self
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self::new()
    }
}

/// Bytes one interned node costs: the node and its hash map entry.
/// It is an estimate for [`Limits::for_budget`], rounded up.
const NODE_BYTES: usize = 64;

impl Limits {
    /// Default limits that no line of nishiki's oracle fixtures comes near.
    ///
    /// They allow 1 MiB lines, 64 steps per byte plus 4,096, 4,096 open
    /// contexts and a million nodes.
    #[must_use]
    pub const fn new() -> Self {
        Limits {
            line_bytes: Some(1 << 20),
            work: Some(Work {
                per_byte: 64,
                base: 4_096,
            }),
            depth: Some(4_096),
            nodes: Some(1 << 20),
            max_end_patterns: Some(32_767),
            max_regex_instructions: Some(40_000),
            max_regex_calls: Some(256),
            max_type_depth: Some(64),
            max_qualified_segments: Some(64),
            max_loop_iterations: Some(64),
        }
    }

    /// Starts a [`LimitsBuilder`] initialized from [`Limits::new`].
    #[must_use]
    pub const fn builder() -> LimitsBuilder {
        LimitsBuilder::new()
    }

    /// Starts a [`LimitsBuilder`] initialized from `self`.
    #[must_use]
    pub const fn to_builder(self) -> LimitsBuilder {
        LimitsBuilder { limits: self }
    }

    /// Whether [`Limits::depth`] keeps one more context from opening where
    /// `open` contexts are open above the language's root.
    /// Every lexer checks here, so a pinned depth means the same in every
    /// language.
    #[doc(hidden)]
    #[inline]
    #[must_use]
    pub fn depth_reached(&self, open: usize) -> bool {
        self.depth.is_some_and(|max| open >= max)
    }

    /// No limit at all.
    #[must_use]
    pub const fn unlimited() -> Self {
        Limits {
            line_bytes: None,
            work: None,
            depth: None,
            nodes: None,
            max_end_patterns: None,
            max_regex_instructions: None,
            max_regex_calls: None,
            max_type_depth: None,
            max_qualified_segments: None,
            max_loop_iterations: None,
        }
    }

    /// Limits from the resources in `budget`.
    /// Any resource the budget leaves out gets [`Limits::default`].
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use nishiki_core::{Budget, Limits};
    ///
    /// let budget = Budget::new()
    ///     .with_line_time(Some(Duration::from_millis(4)))
    ///     .with_steps_per_second(100_000_000);
    /// let limits = Limits::for_budget(budget);
    /// assert_eq!(limits.work.map(|work| work.base), Some(400_000));
    /// ```
    #[must_use]
    pub fn for_budget(budget: Budget) -> Self {
        let mut limits = Limits::default();
        if let Some(memory) = budget.memory {
            limits.nodes = Some(memory / NODE_BYTES);
        }
        if let Some(time) = budget.line_time {
            let steps = time
                .as_nanos()
                .saturating_mul(u128::from(budget.steps_per_second))
                / 1_000_000_000;
            let base = u32::try_from(steps).unwrap_or(u32::MAX);
            limits.work = Some(Work { per_byte: 0, base });
        }
        limits
    }
}

impl Default for Limits {
    /// Calls [`Limits::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// One limit of [`Limits`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Limit {
    /// [`Limits::line_bytes`].
    LineBytes,
    /// [`Limits::work`].
    Work,
    /// [`Limits::depth`].
    Depth,
    /// [`Limits::nodes`].
    Nodes,
    /// [`Limits::max_end_patterns`].
    EndPatterns,
    /// [`Limits::max_regex_instructions`].
    RegexInstructions,
    /// [`Limits::max_regex_calls`].
    RegexCalls,
    /// [`Limits::max_type_depth`].
    TypeDepth,
    /// [`Limits::max_qualified_segments`].
    QualifiedSegments,
    /// [`Limits::max_loop_iterations`].
    LoopIterations,
}

impl Limit {
    const ALL: [Limit; 10] = [
        Limit::LineBytes,
        Limit::Work,
        Limit::Depth,
        Limit::Nodes,
        Limit::EndPatterns,
        Limit::RegexInstructions,
        Limit::RegexCalls,
        Limit::TypeDepth,
        Limit::QualifiedSegments,
        Limit::LoopIterations,
    ];

    #[inline]
    const fn bit(self) -> u16 {
        match self {
            Limit::LineBytes => 1 << 0,
            Limit::Work => 1 << 1,
            Limit::Depth => 1 << 2,
            Limit::Nodes => 1 << 3,
            Limit::EndPatterns => 1 << 4,
            Limit::RegexInstructions => 1 << 5,
            Limit::RegexCalls => 1 << 6,
            Limit::TypeDepth => 1 << 7,
            Limit::QualifiedSegments => 1 << 8,
            Limit::LoopIterations => 1 << 9,
        }
    }
}

/// The limits one line reached.
/// It is empty for a line lexed in full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[must_use]
pub struct LineReport(u16);

impl LineReport {
    /// Whether the line was lexed in full, reaching no limit.
    #[inline]
    #[must_use]
    pub fn is_complete(self) -> bool {
        self.0 == 0
    }

    /// Whether the line reached `limit`.
    #[inline]
    #[must_use]
    pub fn reached(self, limit: Limit) -> bool {
        self.0 & limit.bit() != 0
    }

    /// Every limit the line reached.
    #[inline]
    #[must_use]
    pub fn limits(self) -> ReachedLimits {
        ReachedLimits(self.0)
    }

    #[doc(hidden)]
    #[inline]
    pub fn record(&mut self, limit: Limit) {
        self.0 |= limit.bit();
    }

    #[doc(hidden)]
    #[inline]
    pub fn merge(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// Iterator over the [`Limit`] variants recorded in a [`LineReport`], returned
/// by [`LineReport::limits`].
#[derive(Clone, Debug)]
pub struct ReachedLimits(u16);

impl Iterator for ReachedLimits {
    type Item = Limit;

    #[inline]
    fn next(&mut self) -> Option<Limit> {
        if self.0 == 0 {
            return None;
        }
        let index = usize::try_from(self.0.trailing_zeros()).ok()?;
        self.0 &= self.0 - 1;
        Limit::ALL.get(index).copied()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.len();
        (len, Some(len))
    }
}

impl DoubleEndedIterator for ReachedLimits {
    #[inline]
    fn next_back(&mut self) -> Option<Limit> {
        let index = usize::try_from(self.0.checked_ilog2()?).ok()?;
        self.0 &= !(1_u16 << index);
        Limit::ALL.get(index).copied()
    }
}

impl ExactSizeIterator for ReachedLimits {
    #[inline]
    fn len(&self) -> usize {
        usize::try_from(self.0.count_ones()).unwrap_or(0)
    }
}

impl FusedIterator for ReachedLimits {}

#[cfg(test)]
mod tests;
