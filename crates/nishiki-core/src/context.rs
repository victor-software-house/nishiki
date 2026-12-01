//! Per-line lexing context, line slices, and embedding halt contracts.
//!
//! Every lexer (compiled hand-written lexer, rule-engine grammar, or
//! `TextMate` grammar) reads lines through [`Line`] and writes tokens into
//! [`Context`].

use std::fmt;

use crate::arena::Arena;
use crate::limits::{Finished, Limits, LineReport};
use crate::{Token, utf8};

/// Shared per-highlighter scratch counters that do not depend on any
/// language-specific buffer types.
#[derive(Debug, Default)]
pub struct CoreScratch {
    /// The number of the current line.
    /// An embedding language may lex many texts of one line.
    /// A lexer that caches an answer for every text of one line keys it by
    /// this number.
    line: u64,
    /// Places where an embedding rule's own patterns start on the line.
    /// Filled once per line and reused across lines.
    pub rule_starts: Vec<usize>,
}

impl CoreScratch {
    /// The current line counter advanced by [`CoreScratch::start_line`].
    #[inline]
    #[must_use]
    pub const fn line(&self) -> u64 {
        self.line
    }

    /// Advances the line counter so lexers forget single-line caches.
    #[inline]
    pub fn start_line(&mut self) {
        self.line = self.line.wrapping_add(1);
    }
}

/// Contract for a syntax's scratch storage providing access to shared
/// [`CoreScratch`] counters (`line` number and reusable `rule_starts`).
pub trait HasCoreScratch {
    /// Borrows the shared [`CoreScratch`].
    fn core(&self) -> &CoreScratch;

    /// Mutably borrows the shared [`CoreScratch`].
    fn core_mut(&mut self) -> &mut CoreScratch;
}

impl HasCoreScratch for CoreScratch {
    #[inline]
    fn core(&self) -> &CoreScratch {
        self
    }

    #[inline]
    fn core_mut(&mut self) -> &mut CoreScratch {
        self
    }
}

/// Everything a lexer reads and writes for one line, parameterized by its
/// syntax's scratch storage `B`.
#[derive(Debug)]
pub struct Context<'a, B> {
    /// Language- or engine-specific reusable buffers.
    pub scratch: &'a mut B,
    /// Shared scope stack and state arena.
    pub arena: &'a mut Arena,
    /// Per-line bounds.
    pub limits: &'a Limits,
    /// Output token buffer for this line.
    pub out: &'a mut Vec<Token>,
    /// Limits reached while lexing this line.
    pub report: &'a mut LineReport,
    /// Index in `out` where this line's own tokens start.
    /// A host that embeds another language sets this so a cut-back never
    /// touches earlier lines' tokens.
    pub first_token: usize,
    /// Remaining work steps precomputed for this line or lent by an embedding
    /// host (`u64::MAX` means compute from `limits`).
    pub work_remaining: u64,
}

impl<'a, B> Context<'a, B> {
    /// A context whose line tokens start at the current end of `out`.
    #[inline]
    pub fn new(
        scratch: &'a mut B,
        arena: &'a mut Arena,
        limits: &'a Limits,
        out: &'a mut Vec<Token>,
        report: &'a mut LineReport,
    ) -> Self {
        let first_token = out.len();
        Self {
            scratch,
            arena,
            limits,
            out,
            report,
            first_token,
            work_remaining: u64::MAX,
        }
    }

    /// Sets the start index of the host line's tokens in `out`.
    #[inline]
    #[must_use]
    pub const fn with_first_token(mut self, first_token: usize) -> Self {
        self.first_token = first_token;
        self
    }

    /// Sets the remaining work steps for this line.
    #[inline]
    #[must_use]
    pub const fn with_work_remaining(mut self, work_remaining: u64) -> Self {
        self.work_remaining = work_remaining;
        self
    }

    /// Splits the context into its non-scratch fields ([`Parts`]) and its
    /// scratch buffers, so a lexer can borrow one buffer beside the arena.
    #[inline]
    pub fn parts(&mut self) -> (Parts<'_>, &mut B) {
        let parts = Parts {
            arena: &mut *self.arena,
            limits: self.limits,
            out: &mut *self.out,
            report: &mut *self.report,
            work_remaining: self.work_remaining,
        };
        (parts, &mut *self.scratch)
    }

    /// Runs `lex` on the line's text from its start, shifting emitted token
    /// ends back to whole-line offsets.
    #[expect(
        clippy::inline_always,
        reason = "in Markdown's arm of the dispatch it stayed a call at one codegen unit"
    )]
    #[inline(always)]
    pub fn lex_from_start(
        &mut self,
        line: Line<'_>,
        lex: impl FnOnce(&mut Self, &str) -> Finished,
    ) -> Finished {
        let first = self.out.len();
        let next = lex(
            self,
            line.text.get(line.start..).unwrap_or_else(|| past_end()),
        );
        if line.start > 0 {
            for token in &mut self.out[first..] {
                token.end += line.start;
            }
        }
        next
    }
}

/// The rest of a line whose start lies past its text: nothing.
/// Cold and out of line so [`Context::lex_from_start`] keeps the fast shape.
#[cold]
#[inline(never)]
fn past_end() -> &'static str {
    ""
}

/// A [`Context`] without its scratch, for a lexer that borrows one scratch
/// field beside the arena and output buffer.
#[derive(Debug)]
pub struct Parts<'a> {
    /// Shared scope stack and state arena.
    pub arena: &'a mut Arena,
    /// Per-line bounds.
    pub limits: &'a Limits,
    /// Output token buffer.
    pub out: &'a mut Vec<Token>,
    /// Limits reached on this line.
    pub report: &'a mut LineReport,
    /// Remaining work steps precomputed for this line or lent by an embedding
    /// host (`u64::MAX` means compute from `limits`).
    pub work_remaining: u64,
}

/// Where a line that another language embeds stopped, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stopped {
    /// The byte offset the line stopped at.
    pub at: usize,
    /// Why the line stopped.
    pub reason: StopReason,
}

/// Why a line that another language embeds stopped ([`Stopped`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopReason {
    /// A halt of the embedding language held at this byte.
    #[default]
    Halt,
    /// At its root, the embedded language matched an empty text without
    /// advancing, so vscode-textmate pops the embedding rule and ends the
    /// line.
    PopHost,
}

impl Stopped {
    /// A stop at `at` where a host halt held.
    #[inline]
    #[must_use]
    pub const fn halt(at: usize) -> Self {
        Self {
            at,
            reason: StopReason::Halt,
        }
    }
}

/// Cuts the tokens in `out` back to `at`, for a host that pops the rule that
/// embeds a language ([`StopReason::PopHost`]).
///
/// The line's tokens start at `first` in `out` ([`Context::first_token`]).
#[inline]
pub fn cut_tokens(out: &mut Vec<Token>, first: usize, at: usize) {
    let line = out.get(first..).unwrap_or_default();
    let keep = first + line.partition_point(|token| token.end <= at);
    let start = keep
        .checked_sub(1)
        .filter(|&last| last >= first)
        .map_or(0, |last| out[last].end);
    match out.get_mut(keep) {
        Some(token) if start < at => {
            token.end = at;
            out.truncate(keep + 1);
        }
        Some(_) | None => out.truncate(keep),
    }
}

/// The end of the rule that embeds a language, as a test of the line's bytes
/// at a place.
pub trait Halt {
    /// The first character start in `from..=to` where the halt holds.
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize>;

    /// Whether the halt applies at `p`.
    #[inline]
    fn holds(&self, s: &[u8], p: usize) -> bool {
        self.first(s, p, p) == Some(p)
    }

    /// The halt that applies at any depth of the embedded language, such as
    /// an `L:` injection.
    #[inline]
    fn deep(&self) -> Option<&dyn Halt> {
        None
    }

    /// Whether [`Halt::deep`] loses a tie with embedded patterns.
    #[inline]
    fn deep_loses_ties(&self) -> bool {
        false
    }

    /// The root patterns of the embedding document competing at a `$base`
    /// slot.
    #[inline]
    fn root(&self) -> Option<&dyn RootStart> {
        None
    }

    /// Whether an embedding grammar's `L:` injection requiring `\G` opens at
    /// `p`, where one of the language's rules has begun.
    #[inline]
    fn anchored(&self, s: &[u8], p: usize) -> bool {
        let _ = (s, p);
        false
    }

    /// Emits an [`Halt::anchored`] injection that matched inside a capture
    /// group retokenised up to `s.len()`, returning `true` when it consumed
    /// the rest of the capture.
    #[inline]
    fn emit_anchored_capture(
        &self,
        arena: &mut Arena,
        out: &mut Vec<Token>,
        base: u32,
        s: &[u8],
        p: usize,
    ) -> bool {
        let _ = (arena, out, base, s, p);
        false
    }
}

/// The root patterns of a document that embeds a language with `$base` slots
/// ([`Halt::root`]).
pub trait RootStart {
    /// The first place in `from..` where one of the root patterns matches.
    fn first(&self, s: &[u8], nl: bool, from: usize, anchor: Option<usize>) -> Option<usize>;
}

/// Places in sorted order as a [`Halt`] active at each listed byte offset.
#[derive(Debug)]
pub struct Places<'a>(pub &'a [usize]);

impl Halt for Places<'_> {
    #[inline]
    fn first(&self, _: &[u8], from: usize, to: usize) -> Option<usize> {
        let at = self.0.partition_point(|&start| start < from);
        self.0.get(at).copied().filter(|&start| start <= to)
    }
}

/// The halts of a line that another language embeds: `(end, after)`.
pub type Halts<'a> = (&'a dyn Halt, Option<&'a dyn Halt>);

/// Halts that never hold.
pub const NO_HALTS: Halts<'static> = (&never, None);

/// A halt that never holds.
fn never(_: &[u8], _: usize) -> bool {
    false
}

impl fmt::Debug for dyn Halt + '_ {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Halt")
    }
}

impl<F: Fn(&[u8], usize) -> bool> Halt for F {
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
        let mut p = from;
        while p <= to {
            if self(s, p) {
                return Some(p);
            }
            p += 1;
            while p < to && s.get(p).is_some_and(|&b| b & 0xc0 == 0x80) {
                p += 1;
            }
        }
        None
    }

    #[inline]
    fn holds(&self, s: &[u8], p: usize) -> bool {
        self(s, p)
    }
}

/// The first character start of `s` from `from` where an embedding host takes
/// the line back before `to`, together with how many bytes were scanned.
#[inline]
pub fn halt_before(
    s: &[u8],
    from: usize,
    to: usize,
    lim: usize,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Option<usize>, usize) {
    if from > to {
        return (None, 0);
    }
    let at_end = end.first(s, from, to);
    let at_after = after
        .and_then(|after| after.first(s, from, at_end.unwrap_or(to)))
        .filter(|&p| p < to);
    let halted = match (at_end, at_after) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (one, None) | (None, one) => one,
    };
    let passed = match halted {
        Some(p) => p,
        None if to < lim => to + utf8::char_len(s[to]),
        None => lim,
    };
    (halted, passed - from)
}

/// The line a lexer reads: all of it, and the byte where its own text starts.
#[derive(Clone, Copy, Debug)]
pub struct Line<'a> {
    /// Whole line text without its trailing line break.
    pub text: &'a str,
    /// Byte offset where this lexer's region begins.
    pub start: usize,
    /// Whether `\G` sits at `start` regardless of open contexts.
    pub embedded: bool,
    /// Whether `\G` sits at `start` only while the language's root is open.
    pub anchored_at_root: bool,
}

impl<'a> Line<'a> {
    /// The line `text`, whose lexer's own text starts at `start`, with no `\G`
    /// anchor.
    #[inline]
    #[must_use]
    pub const fn new(text: &'a str, start: usize) -> Self {
        Self {
            text,
            start,
            embedded: false,
            anchored_at_root: false,
        }
    }

    /// Sets whether `\G` sits at `start` regardless of open contexts.
    #[inline]
    #[must_use]
    pub const fn with_anchor(mut self, anchored: bool) -> Self {
        self.embedded = anchored;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{Halt, cut_tokens};
    use crate::{Stack, Token};

    struct Close {
        level: usize,
    }

    impl Halt for Close {
        fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
            (from..=to).find(|&p| {
                s.get(p) == Some(&b']')
                    && s.get(p + 1..p + 1 + self.level)
                        .is_some_and(|run| run.iter().all(|&b| b == b'='))
                    && s.get(p + 1 + self.level) == Some(&b']')
            })
        }
    }

    fn at_lt(s: &[u8], p: usize) -> bool {
        s.get(p) == Some(&b'<')
    }

    fn first_of(halt: &dyn Halt, s: &[u8]) -> Option<usize> {
        halt.first(s, 0, s.len())
    }

    #[test]
    fn a_function_and_a_halt_with_context_pass_as_one_type() {
        let s = b"a[b[1]] < ]=] ]]";
        assert_eq!(first_of(&at_lt, s), Some(8));
        assert_eq!(first_of(&Close { level: 1 }, s), Some(10));
        assert_eq!(first_of(&Close { level: 0 }, s), Some(5));
        assert!(Close { level: 1 }.holds(s, 10));
        assert!(!at_lt.holds(s, 0));
    }

    #[test]
    fn a_cut_reads_the_host_tokens_of_its_line() {
        let token = |end| Token {
            end,
            stack: Stack(0),
        };
        let mut out = vec![token(9), token(3), token(8)];
        cut_tokens(&mut out, 1, 3);
        let ends: Vec<usize> = out.iter().map(|token| token.end).collect();
        assert_eq!(ends, [9, 3]);
    }
}
