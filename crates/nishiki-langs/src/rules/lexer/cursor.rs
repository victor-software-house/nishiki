//! Line cursor, byte and character readers, halt checks, work accounting, and
//! capture or span recording for matchers.

use super::Lexer;
#[cfg(test)]
use super::Probe;
#[cfg(feature = "_rule-tables")]
use crate::classes::is_space;
#[cfg(feature = "_rule-tables")]
use crate::language::{Halt, RootStart};
#[cfg(any(
    feature = "lang-cpp",
    feature = "lang-csharp",
    feature = "lang-latex",
    feature = "lang-matlab",
    feature = "lang-objective-c",
    feature = "lang-objective-cpp",
    feature = "lang-perl"
))]
use crate::limits::Limit;
#[cfg(any(feature = "lang-cpp", feature = "lang-csharp"))]
use crate::limits::Limits;
#[cfg(any(feature = "lang-asm", feature = "lang-c"))]
use crate::scope::Scopes;
use crate::{
    language::{Halts, StopReason, Stopped},
    rules::{DynName, Grammar, Span},
    utf8,
};

/// Hard stack-safety ceiling for recursive call sites when a caller sets
/// `Limits::max_type_depth` to `None`.
#[cfg(any(
    feature = "lang-cpp",
    feature = "lang-csharp",
    feature = "lang-latex",
    feature = "lang-matlab",
    feature = "lang-objective-c",
    feature = "lang-objective-cpp",
    feature = "lang-perl"
))]
const HARD_RECURSION_DEPTH: usize = 256;

/// Hard stack-safety ceiling for recursive matcher loops when a caller sets
/// `Limits::max_loop_iterations` to `None`.
#[cfg(feature = "lang-cpp")]
const HARD_LOOP_ITERATIONS: usize = 512;

/// What [`Lexer::pass_char`] passes at a wide space.
#[cfg(feature = "_rule-tables")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WideSpaces {
    /// That one character, for a grammar that looks behind at a wide space.
    Each,
    /// The run of that character.
    Run,
    /// The run of spaces, tabs and wide spaces.
    MixedRun,
}

impl<'a, G: Grammar> Lexer<'a, G> {
    // Bytes.

    /// Whether a character stands at `i`: the text, or its line feed.
    #[cfg(any(
        test,
        feature = "lang-astro",
        feature = "lang-blade",
        feature = "lang-coffee",
        feature = "lang-csharp",
        feature = "lang-dart",
        feature = "lang-gdscript",
        feature = "lang-go",
        feature = "lang-hack",
        feature = "lang-haskell",
        feature = "lang-cue",
        feature = "lang-jinja",
        feature = "lang-json5",
        feature = "lang-lua",
        feature = "lang-make",
        feature = "lang-matlab",
        feature = "lang-nix",
        feature = "lang-nushell",
        feature = "lang-perl",
        feature = "lang-php",
        feature = "lang-powershell",
        feature = "lang-r",
        feature = "lang-ruby",
        feature = "lang-tex",
        feature = "lang-vb",
        feature = "lang-zig",
        feature = "_php-family"
    ))]
    pub(crate) fn avail(&self, i: usize) -> bool {
        i < self.s.len() || (i == self.s.len() && self.nl)
    }

    /// The byte at `i`, with the line feed at the end of a line, or 0 where no
    /// character stands.
    pub(crate) fn at(&self, i: usize) -> u8 {
        match self.s.get(i) {
            Some(&b) => b,
            None if i == self.s.len() && self.nl => b'\n',
            None => 0,
        }
    }

    /// The byte before `i`, or `None` at the start.
    pub(crate) fn prev(&self, i: usize) -> Option<u8> {
        if i == 0 { None } else { Some(self.at(i - 1)) }
    }

    /// The end of the text, where the line feed stands.
    pub(crate) fn lim(&self) -> usize {
        self.s.len()
    }

    /// The line's configured limits.
    #[cfg(any(feature = "lang-cpp", feature = "lang-csharp"))]
    #[inline]
    pub(crate) fn limits(&self) -> &'a Limits {
        self.parts.limits
    }

    /// Records a limit reached inside a matcher that only borrows `&self`.
    #[cfg(any(
        feature = "lang-cpp",
        feature = "lang-csharp",
        feature = "lang-latex",
        feature = "lang-matlab",
        feature = "lang-objective-c",
        feature = "lang-objective-cpp",
        feature = "lang-perl"
    ))]
    #[cold]
    #[inline(never)]
    pub(crate) fn record_limit(&self, limit: Limit) {
        let mut hits = self.limit_hits.get();
        hits.record(limit);
        self.limit_hits.set(hits);
    }

    /// Whether `depth` reached [`Limits::max_type_depth`], recording
    /// [`Limit::TypeDepth`] when it did.
    #[cfg(feature = "lang-csharp")]
    #[inline]
    pub(crate) fn type_depth_reached(&self, depth: usize) -> bool {
        if self
            .parts
            .limits
            .max_type_depth
            .is_some_and(|max| depth >= max)
        {
            self.record_limit(Limit::TypeDepth);
            true
        } else {
            false
        }
    }

    /// Whether `segments` reached [`Limits::max_qualified_segments`],
    /// recording [`Limit::QualifiedSegments`] when it did.
    #[cfg(any(feature = "lang-cpp", feature = "lang-csharp"))]
    #[inline]
    pub(crate) fn qualified_segments_reached(&self, segments: usize) -> bool {
        if self
            .parts
            .limits
            .max_qualified_segments
            .is_some_and(|max| segments >= max)
        {
            self.record_limit(Limit::QualifiedSegments);
            true
        } else {
            false
        }
    }

    /// Whether `depth` reached [`Limits::max_type_depth`] (or the hard
    /// stack-safety ceiling when disabled) for recursive capture lexing.
    #[cfg(any(
        feature = "lang-cpp",
        feature = "lang-csharp",
        feature = "lang-latex",
        feature = "lang-matlab",
        feature = "lang-objective-c",
        feature = "lang-objective-cpp",
        feature = "lang-perl"
    ))]
    #[inline]
    pub(crate) fn nested_capture_reached(&self, depth: usize) -> bool {
        let cap = self
            .parts
            .limits
            .max_type_depth
            .unwrap_or(HARD_RECURSION_DEPTH);
        if depth >= cap {
            self.record_limit(if self.parts.limits.max_type_depth.is_some() {
                Limit::TypeDepth
            } else {
                Limit::Depth
            });
            true
        } else {
            false
        }
    }

    /// Whether `depth` reached [`Limits::max_type_depth`], `max_call` while
    /// `max_type_depth` is enabled, or the hard stack-safety ceiling when
    /// disabled.
    #[cfg(feature = "lang-cpp")]
    #[inline]
    pub(crate) fn call_depth_reached_with(&self, depth: usize, max_call: usize) -> bool {
        let cap = self
            .parts
            .limits
            .max_type_depth
            .map_or(HARD_RECURSION_DEPTH, |max| max.min(max_call));
        if depth >= cap {
            if self
                .parts
                .limits
                .max_type_depth
                .is_some_and(|max| depth >= max)
            {
                self.record_limit(Limit::TypeDepth);
            } else if self.parts.limits.max_type_depth.is_none() {
                self.record_limit(Limit::Depth);
            }
            true
        } else {
            false
        }
    }

    /// Whether `iterations` reached [`Limits::max_loop_iterations`] (or the
    /// hard stack-safety ceiling when disabled).
    #[cfg(feature = "lang-cpp")]
    #[inline]
    pub(crate) fn loop_iterations_reached(&self, iterations: usize) -> bool {
        let cap = self
            .parts
            .limits
            .max_loop_iterations
            .unwrap_or(HARD_LOOP_ITERATIONS);
        if iterations >= cap {
            if self.parts.limits.max_loop_iterations.is_some() {
                self.record_limit(Limit::LoopIterations);
            }
            true
        } else {
            false
        }
    }

    /// The line's halts while only the root rule is open, and `None` otherwise.
    /// A scan opens and closes no rules.
    /// A scan calls it once.
    pub(crate) fn root_halts(&self) -> Option<&'a Halts<'a>> {
        self.halt.filter(|_| self.frames.len() == 1)
    }

    /// The deep halt of the line's halts below the root, with whether it
    /// loses a tie with the patterns ([`Halt::deep_loses_ties`]).
    ///
    /// There is one where the grammar takes one ([`Grammar::DEPTH_HALTS`])
    /// and no open rule shuts it out.
    #[cfg(feature = "_rule-tables")]
    pub(crate) fn deep_halt(&self) -> Option<(&'a dyn Halt, bool)> {
        let &(end, _) = self.halt?;
        end.deep()
            .filter(|_| G::deep_halts_open(self))
            .map(|deep| (deep, end.deep_loses_ties()))
    }

    /// The root patterns of the document that embeds the line, which compete
    /// at a `$base` slot at any depth ([`Halt::root`]).
    #[cfg(feature = "_rule-tables")]
    pub(crate) fn base_root(&self) -> Option<&'a dyn RootStart> {
        self.halt.and_then(|&(end, _)| end.root())
    }

    /// Records that the scan stopped at the halt at `p`, where the line ends.
    pub(crate) fn halt_here(&mut self, p: usize) {
        self.halted = Some(p);
    }

    /// Where and why the line stopped for the grammar that embeds this one.
    ///
    /// The `reason` rests on one invariant: only [`Lexer::match_rule`] takes
    /// the halts.
    /// It takes them where an empty match at the root of a halting line pops
    /// the rule that embeds the grammar.
    /// A halt, the end of the line and every other path leave them set.
    /// Less's tests `an_embedded_line_halts_at_the_hosts_end` and
    /// `an_embedded_line_pops_the_host_at_a_root_close` check both reasons.
    pub(super) fn stopped(&self) -> Option<Stopped> {
        let reason = match self.halt {
            Some(_) => StopReason::Halt,
            None => StopReason::PopHost,
        };
        self.halted.map(|at| Stopped { at, reason })
    }

    /// Whether `\G` matches at `p`.
    #[cfg(any(
        test,
        feature = "lang-astro",
        feature = "lang-blade",
        feature = "lang-c",
        feature = "lang-common-lisp",
        feature = "lang-cpp",
        feature = "lang-csharp",
        feature = "lang-gdscript",
        feature = "lang-hack",
        feature = "lang-haml",
        feature = "lang-haskell",
        feature = "lang-latex",
        feature = "lang-lua",
        feature = "lang-make",
        feature = "lang-matlab",
        feature = "lang-mermaid",
        feature = "lang-objective-c",
        feature = "lang-pascal",
        feature = "lang-perl",
        feature = "lang-php",
        feature = "lang-powershell",
        feature = "lang-ruby",
        feature = "lang-shaderlab",
        feature = "lang-ssh-config",
        feature = "lang-svelte",
        feature = "lang-swift",
        feature = "lang-systemd",
        feature = "lang-tex",
        feature = "lang-vb"
    ))]
    pub(crate) fn at_g(&self, p: usize) -> bool {
        self.g && p == self.pos
    }

    /// The regex `$` at `i`: before the line feed or at the end of the text.
    #[cfg(any(feature = "_rule-tables", feature = "lang-make"))]
    pub(crate) fn at_eol(&self, i: usize) -> bool {
        i == self.s.len() || (self.nl && i == self.s.len() + 1)
    }

    /// Whether the text at `i` starts with `text`, which must not be empty.
    ///
    /// The first byte decides almost always.
    /// So it is tested before the call that compares the rest, and an empty
    /// `text` would never match.
    ///
    /// A needle that can be empty goes through `Chars::lit`, where it matches
    /// as an empty literal does in a regular expression.
    /// Matchers call this one with words from lists, in their hot loops, where
    /// one more test costs (Make +1.9% instructions, 2026-11-03).
    ///
    /// Out of line, it cost a call per place.
    #[expect(
        clippy::inline_always,
        reason = "C's two scan instances kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(crate) fn starts(&self, i: usize, text: &[u8]) -> bool {
        debug_assert!(!text.is_empty(), "an empty needle goes through Chars::lit");
        text.first().is_some_and(|b| self.s.get(i) == Some(b))
            && self.s.get(i..).is_some_and(|rest| rest.starts_with(text))
    }

    /// The end of the run from `i` whose bytes `class` accepts.
    #[cfg(any(test, feature = "_rule-tables"))]
    pub(crate) fn skip(&self, mut i: usize, class: impl Fn(u8) -> bool) -> usize {
        let from = i;
        while let Some(&b) = self.s.get(i)
            && class(b)
        {
            i += 1;
        }
        self.spend(i - from);
        i
    }

    /// Counts `steps` of work against the line's budget.
    pub(crate) fn spend(&self, steps: usize) {
        self.steps.spend(steps);
    }

    /// Whether the line has spent its work budget.
    pub(crate) fn over_budget(&self) -> bool {
        self.steps.exhausted()
    }

    /// Where the scan of a [`BlankRuns::Skip`] grammar goes on after no
    /// pattern matched at `i`.
    ///
    /// It is the end of the character at `i`, except at a wide space, a `\s`
    /// character above ASCII.
    /// There it is the end of a run, as the scan passes a run of spaces and
    /// tabs:
    ///
    /// - a run of that one character;
    /// - for [`WideSpaces::MixedRun`], a run of spaces, tabs and wide spaces
    ///   ([`Tabled::MIXED_BLANK_RUNS`](crate::rules::Tabled::MIXED_BLANK_RUNS)).
    ///
    /// A run of wide spaces then costs work in step with its length.
    ///
    /// For [`WideSpaces::Each`], it is the end of the character at `i` at a
    /// wide space too. The scan of a grammar that looks behind at a wide space
    /// passes it, so the scan tries each wide space of a run
    /// ([`WideSpaceLookbehind`](crate::rules::WideSpaceLookbehind)).
    ///
    /// [`BlankRuns::Skip`]: crate::rules::BlankRuns::Skip
    #[cfg(feature = "_rule-tables")]
    #[inline]
    pub(crate) fn pass_char(&self, i: usize, spaces: WideSpaces) -> usize {
        if spaces == WideSpaces::Each {
            return self.char_end(i);
        }
        match self.s.get(i) {
            Some(&b) if b < 0x80 => i + 1,
            Some(&b) if starts_wide_space(b) => self.pass_wide_space(i, spaces),
            _ => self.char_end(i),
        }
    }

    /// [`Lexer::pass_char`] at a byte that may start a wide space.
    ///
    /// Kept out of line: the scan's loop contains its call only.
    #[cfg(feature = "_rule-tables")]
    #[cold]
    #[inline(never)]
    fn pass_wide_space(&self, i: usize, spaces: WideSpaces) -> usize {
        let end = self.char_end(i);
        if !self.is_wide_space(i) {
            return end;
        }
        let mut run_end = end;
        if spaces == WideSpaces::MixedRun {
            loop {
                run_end = match self.s.get(run_end) {
                    Some(b' ' | b'\t') => run_end + 1,
                    Some(_) if self.is_wide_space(run_end) => self.char_end(run_end),
                    _ => break,
                };
            }
        } else if let Some(space) = self.s.get(i..end) {
            while self.s.get(run_end..run_end + space.len()) == Some(space) {
                run_end += space.len();
            }
        }
        self.spend(run_end - i);
        run_end
    }

    /// Whether the character at `i` is a wide space.
    #[cfg(feature = "_rule-tables")]
    fn is_wide_space(&self, i: usize) -> bool {
        self.s.get(i).is_some_and(|&b| starts_wide_space(b))
            && self.char_at(i).is_some_and(|(c, _)| is_space(c))
    }

    /// The end of the character at `i`, which is a whole UTF-8 sequence.
    pub(crate) fn char_end(&self, i: usize) -> usize {
        let len = match self.s.get(i) {
            Some(0xf0..) => 4,
            Some(0xe0..) => 3,
            Some(0xc0..) => 2,
            _ => 1,
        };
        (i + len).min(self.s.len())
    }

    /// The character at `i` and its end; the line feed at the end of a line.
    pub(crate) fn char_at(&self, i: usize) -> Option<(char, usize)> {
        let b = *self.s.get(i)?;
        if b < 0x80 {
            return Some((char::from(b), i + 1));
        }
        utf8::multibyte_at(self.s, i, b).map(|(c, width)| (c, i + width))
    }

    /// The character that ends at `i`.
    pub(crate) fn char_before(&self, i: usize) -> Option<char> {
        let mut start = i.checked_sub(1)?;
        while start > 0 && self.s.get(start).is_some_and(|b| b & 0xc0 == 0x80) {
            start -= 1;
        }
        self.char_at(start).map(|(c, _)| c)
    }

    // Captures.

    /// Records capture group `group` of the match being tried.
    #[cfg(any(test, feature = "_rule-tables"))]
    pub(crate) fn capture(&mut self, group: usize, start: usize, end: usize) {
        if let Some(slot) = self.captures.get_mut(group) {
            *slot = Some((start, end));
            self.dirty = true;
        }
    }

    /// The span of capture group `group` of the last match, for a test that
    /// compares the matchers with another regex engine.
    #[cfg(test)]
    pub(crate) fn capture_span(&self, group: usize) -> Option<(usize, usize)> {
        self.captures.get(group).copied().flatten()
    }

    /// The bytes `start..end` of the line, empty where they lie outside it.
    pub(crate) fn text(&self, start: usize, end: usize) -> &'a [u8] {
        let s = self.s;
        s.get(start..end).unwrap_or(&[])
    }

    /// The text of capture group `group` of the last match, cut at the end of
    /// the line, and empty where the group starts past it.
    pub(crate) fn capture_text(&self, group: usize) -> &'a [u8] {
        self.captures
            .get(group)
            .copied()
            .flatten()
            .map_or(&[], |(start, end)| self.text(start, end.min(self.s.len())))
    }

    // Spans.

    /// Names `start..end` with `scopes`.
    #[cfg(any(feature = "lang-asm", feature = "lang-c"))]
    pub(crate) fn span(&mut self, start: usize, end: usize, scopes: Scopes<G::Scope>) {
        self.spans.push(Span {
            start,
            end,
            scopes,
            single: None,
            dynamic: None,
            retok: None,
        });
        self.dirty = true;
    }

    /// Lexes `start..end` again with the patterns of `rule`, under the
    /// match's stack and `scopes`.
    #[cfg(feature = "lang-c")]
    pub(crate) fn span_retok(
        &mut self,
        start: usize,
        end: usize,
        scopes: Scopes<G::Scope>,
        rule: G::Rule,
    ) {
        self.spans.push(Span {
            start,
            end,
            scopes,
            single: None,
            dynamic: None,
            retok: Some(rule),
        });
        self.dirty = true;
    }

    /// Names `start..end` with one scope that ends in `dynamic`.
    pub(crate) fn span_dyn(&mut self, start: usize, end: usize, dynamic: DynName) {
        self.spans.push(Span {
            start,
            end,
            scopes: G::NO_SCOPES,
            single: None,
            dynamic: Some(dynamic),
            retok: None,
        });
        self.dirty = true;
    }

    /// Names `start..end` with `scope`, a scope the matcher chose, and lexes
    /// it again with `retok` when it names a rule.
    #[cfg(any(
        feature = "lang-css",
        feature = "lang-graphql",
        feature = "lang-make",
        feature = "lang-sql"
    ))]
    pub(crate) fn span_one(
        &mut self,
        start: usize,
        end: usize,
        scope: Option<G::Scope>,
        retok: Option<G::Rule>,
    ) {
        self.spans.push(Span {
            start,
            end,
            scopes: G::NO_SCOPES,
            single: scope,
            dynamic: None,
            retok,
        });
        self.dirty = true;
    }

    /// Runs `matcher` at `p`, where `\G` matches when `g` is set, and gives
    /// where its match ends and its capture groups: for the tests that
    /// compare matchers with Oniguruma.
    #[cfg(test)]
    pub(crate) fn probe_matcher(
        &mut self,
        p: usize,
        matcher: impl FnOnce(&mut Self, usize) -> Option<usize>,
    ) -> Option<Probe> {
        let g = self.g;
        self.open();
        self.captures.fill(None);
        self.pos = p;
        self.g = g;
        let end = matcher(self, p)?;
        Some((end, self.captures.clone()))
    }

    /// Drops the spans of a match that failed after naming some.
    pub(crate) fn clear_spans(&mut self) {
        self.spans.truncate(self.span_base);
    }
}

/// Whether `byte` can start a `\s` character above ASCII.
/// Each such character starts with `0xc2`, `0xe1`, `0xe2` or `0xe3`.
#[cfg(feature = "_rule-tables")]
pub(super) fn starts_wide_space(byte: u8) -> bool {
    matches!(byte, 0xc2 | 0xe1..=0xe3)
}
