//! The per-line lexer: cursor, token emission and the context stack.

mod directives;
mod flow;
mod scalars;

use std::cell::Cell;

use scalars::CollectionStyle;

use super::scope::S;
use super::state::Rule;
use crate::emit::Emitter;
use crate::language::{Context, Halt};
use crate::limits::{Finished, Limit, Steps};
use crate::space;

/// Lexes one line.
/// `pos` is the end of the last token.
/// The bytes between it and the cursor are plain text of the current context.
pub(crate) struct Lexer<'a> {
    s: &'a [u8],
    /// The tokens, the contexts and the end of the last token.
    pub(super) em: Emitter<'a>,
    /// The work this line has spent and may spend.
    pub(super) steps: Steps,
    /// How many spaces start the line, and how many spaces and tabs.
    lead_spaces: usize,
    lead_blanks: usize,
    /// Where the last tab is.
    /// It decides whether a comment is taken.
    last_tab: Option<usize>,
    /// Whether `^` matches at the start of `s`.
    text_start: TextStart,
    /// Where the language that embeds YAML takes the line back (see
    /// [`Lexer::halts_at`]).
    pub(super) halts: Option<Halts<'a>>,
    /// Where in `s` the line went back to the embedding language.
    halted: Option<usize>,
    /// The last key lookahead of the line ([`Lexer::key_ahead`]).
    last_ahead: Cell<Option<Ahead>>,
}

/// A key lookahead: where it started and stopped, whether it ran in a flow
/// collection, and whether it found a key.
#[derive(Clone, Copy)]
struct Ahead {
    from: usize,
    to: usize,
    style: CollectionStyle,
    found: bool,
}

/// The halts of a language that embeds YAML.
/// They read the whole line.
/// `s` starts at byte `start` of `line`.
#[derive(Clone, Copy)]
pub(crate) struct Halts<'a> {
    pub(crate) line: &'a [u8],
    pub(crate) start: usize,
    pub(crate) end: &'a dyn Halt,
    pub(crate) after: Option<&'a dyn Halt>,
}

/// Where the text a YAML lexer reads starts in its line.
/// It decides whether `^` matches at the text's first byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextStart {
    /// At the start of the line, where `^` matches.
    Line,
    /// After a Markdown container's prefix, where `^` does not match.
    /// The container hands the rest of its line to a fence's YAML.
    MidLine,
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

fn is_flow_indicator(b: u8) -> bool {
    matches!(b, b',' | b'[' | b']' | b'{' | b'}')
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(
        cx: &'a mut Context<'_>,
        s: &'a [u8],
        text_start: TextStart,
        state: u32,
    ) -> Self {
        let steps = Steps::new(cx.limits, s.len());
        let lead_spaces = s.iter().take_while(|&&b| b == b' ').count();
        let lead_blanks = s.iter().take_while(|&&b| is_blank(b)).count();
        Lexer {
            s,
            em: Emitter::new(cx, state, 0),
            steps,
            lead_spaces,
            lead_blanks,
            last_tab: memchr::memrchr(b'\t', s),
            text_start,
            halts: None,
            halted: None,
            last_ahead: Cell::new(None),
        }
    }

    /// The state after the line, with its count given back to the lender.
    pub(crate) fn finish_line(self) -> Finished {
        self.steps.finish(self.em.state)
    }

    /// Where in `s` the line went back to the embedding language, if it did.
    pub(crate) fn halted(&self) -> Option<usize> {
        self.halted
    }

    #[expect(
        clippy::inline_always,
        reason = "`lex_until` kept it out of line at one codegen unit; YAML rose 3% (1.0315)"
    )]
    #[inline(always)]
    pub(crate) fn run(&mut self) {
        let len = self.s.len();
        let mut p = match self.top() {
            Rule::Block => self.block_line(),
            Rule::Double => self.double_body(0),
            Rule::Single => self.single_body(0),
            Rule::Top
            | Rule::FlowSequence
            | Rule::FlowMapping
            | Rule::Pair
            | Rule::Complex
            | Rule::Explicit => 0,
        };
        while p < len {
            self.steps.spend(1);
            if self.steps.exhausted() {
                self.em.report.record(Limit::Work);
                break;
            }
            if self.halts.is_some() && self.halts_at(p) {
                self.gap(p);
                self.halted = Some(p);
                return;
            }
            let from = p;
            p = match self.top() {
                Rule::Top | Rule::Complex => self.block_step(p),
                Rule::FlowSequence | Rule::FlowMapping | Rule::Pair | Rule::Explicit => {
                    self.flow_step(p)
                }
                Rule::Double => self.double_body(p),
                Rule::Single => self.single_body(p),
                Rule::Block => self.block_line(),
            };
            debug_assert!(p > from, "the YAML lexer made no progress at byte {from}");
        }
        self.gap(len);
    }

    // Bytes.

    /// The byte at `i`, or 0 past the end.
    fn at(&self, i: usize) -> u8 {
        self.s.get(i).copied().unwrap_or(0)
    }

    /// Whether `i` is the end of the line or a blank: what a `-`, `?` or `:`
    /// indicator needs after it.
    #[inline]
    fn blank_or_end(&self, i: usize) -> bool {
        i >= self.s.len() || self.blank_at(i) > 0
    }

    /// The length of the blank at `i`, or 0.
    /// A blank is a space, a tab, or a Unicode space.
    /// Shiki's `\s` reads a Unicode space as a blank.
    #[inline]
    fn blank_at(&self, i: usize) -> usize {
        match self.s.get(i) {
            Some(&b) if b < 0xc2 => usize::from(b == b' ' || b == b'\t'),
            Some(_) => space::len(self.s.get(i..).unwrap_or_default()),
            None => 0,
        }
    }

    /// `skip_blanks` over spaces and tabs only, for the places where the
    /// grammar spells the blank `[ \t]` and not `\s`.
    fn skip_ascii_blanks(&self, mut p: usize) -> usize {
        let from = p;
        while self.s.get(p).is_some_and(|&b| is_blank(b)) {
            p += 1;
        }
        self.steps.spend(p - from);
        p
    }

    fn skip_blanks(&self, mut p: usize) -> usize {
        let from = p;
        loop {
            let n = self.blank_at(p);
            if n == 0 {
                break;
            }
            p += n;
        }
        self.steps.spend(p - from);
        p
    }

    /// `skip_ascii_blanks` without counting work.
    fn skip_ascii_blanks_unspent(&self, mut p: usize) -> usize {
        while self.s.get(p).is_some_and(|&b| is_blank(b)) {
            p += 1;
        }
        p
    }

    /// `skip_blanks` without counting work: the scan has counted the bytes.
    fn skip_blanks_unspent(&self, mut p: usize) -> usize {
        loop {
            let n = self.blank_at(p);
            if n == 0 {
                return p;
            }
            p += n;
        }
    }

    /// The end of the run of non-blank bytes that starts at `from`.
    fn word_end(&self, from: usize) -> usize {
        let mut i = from;
        while i < self.s.len() && self.blank_at(i) == 0 {
            i += 1;
        }
        self.steps.spend(i - from);
        i
    }

    // Emission.

    /// Emits plain text of the current context up to `to`.
    fn gap(&mut self, to: usize) {
        self.tok(to, &[]);
    }

    /// Emits the bytes up to `to` with the current context plus `leaf`.
    fn tok(&mut self, to: usize, leaf: &[S]) {
        self.em.tok(to, leaf.iter().map(|scope| scope.scope()));
    }

    /// Emits the gap before `p`, then the bytes up to `end` with `leaf`.
    fn token(&mut self, p: usize, end: usize, leaf: &[S]) -> usize {
        self.gap(p);
        self.tok(end, leaf);
        end
    }

    // Contexts.

    fn top(&self) -> Rule {
        Rule::from_code(self.em.frame.rule)
    }

    /// Opens a context with `carried`.
    /// It returns false when a limit keeps the context closed.
    fn push(&mut self, rule: Rule, carried: u32) -> bool {
        let scopes = rule.scopes().iter().map(|scope| scope.scope());
        self.em.push(rule.code(), carried, scopes)
    }

    fn in_flow(&self) -> bool {
        matches!(
            self.top(),
            Rule::FlowSequence | Rule::FlowMapping | Rule::Pair | Rule::Explicit
        )
    }

    // Comments.

    /// `#` at `p` to the end of the line.
    /// A comment on a line of its own is indented by a scope of its own.
    fn comment(&mut self, p: usize) -> usize {
        let len = self.s.len();
        if self.text_start == TextStart::Line && p > 0 && self.em.pos == 0 && p <= self.lead_blanks
        {
            self.tok(p, &[S::CommentLeading]);
        }
        self.gap(p);
        self.tok(p + 1, &[S::Comment, S::PunctComment]);
        self.tok(len, &[S::Comment]);
        len
    }

    /// Whether a `#` at `p` starts a comment.
    /// The grammar does not take a comment whose text contains a tab.
    fn comment_at(&self, p: usize) -> bool {
        self.at(p) == b'#'
            && if p == 0 {
                self.text_start == TextStart::Line
            } else {
                self.s.get(p - 1).is_some_and(|&b| is_blank(b))
            }
            && self.last_tab.is_none_or(|tab| tab < p)
    }

    // Block context.

    /// Whether the line goes back to the embedding language at `p`, where a
    /// step begins.
    /// It can only while the top context alone is open.
    /// It goes back where `end` holds, or where `after` applies and the step at
    /// `p` is no YAML token.
    ///
    /// A comment after blanks is the exception to `end`.
    /// The grammar's comment rule begins at the blanks, before `p`.
    /// It therefore wins there.
    #[cold]
    fn halts_at(&self, p: usize) -> bool {
        let Some(halts) = self.halts else {
            return false;
        };
        if self.top() != Rule::Top {
            return false;
        }
        let at = halts.start + p;
        if halts.end.holds(halts.line, at) {
            return !(p > 0 && self.comment_at(p));
        }
        halts.after.is_some_and(|after| after.holds(halts.line, at)) && self.bare_at(p)
    }

    /// Whether the block step at `p` emits text with no scope of its own: a
    /// byte no rule of the grammar takes there.
    fn bare_at(&self, p: usize) -> bool {
        match self.at(p) {
            b'#' => !self.comment_at(p),
            b'%' => !(p == 0 && self.text_start == TextStart::Line),
            b',' | b']' | b'}' | b'@' | b'`' => true,
            _ => false,
        }
    }

    /// One step of the block context at `p`.
    ///
    /// In an explicit key, a `:` after the key's text is a mistake.
    /// A `:` that starts the line is the value indicator.
    ///
    /// At one codegen unit, `run` is inlined into both its callers.
    /// Out of line, YAML rose 5% (1.0542).
    #[expect(
        clippy::inline_always,
        reason = "with `run` inlined twice, rustc kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    fn block_step(&mut self, p: usize) -> usize {
        let b = self.at(p);
        if self.blank_at(p) > 0 {
            return self.skip_blanks(p);
        }
        if p == 0 && self.text_start == TextStart::Line && self.top() == Rule::Top {
            if let Some(end) = self.document_marker() {
                return end;
            }
            if b == b'%' {
                return self.directive();
            }
        }
        match b {
            b'#' if self.comment_at(p) => self.comment(p),
            b'-' if self.blank_or_end(p + 1) => self.token(p, p + 1, &[S::PunctSeqItem]),
            b'?' => self.complex_key(p),
            b':' if self.top() == Rule::Complex => {
                let leaf = if self.text_start == TextStart::Line && p <= self.lead_spaces {
                    S::PunctKeyValue
                } else {
                    S::InvalidNewline
                };
                let end = self.token(p, p + 1, &[leaf]);
                self.em.pop();
                end
            }
            b':' if self.blank_or_end(p + 1) => self.token(p, p + 1, &[S::PunctKeyValue]),
            b'&' => self.anchor(p),
            b'!' => self.tag(p),
            b'*' => self.alias(p),
            b'"' | b'\'' => self.quoted(p),
            b'[' | b'{' => self.open_flow(p),
            b'|' | b'>' => self.block_header(p),
            b'#' | b',' | b']' | b'}' | b'@' | b'`' | b'%' => self.token(p, p + 1, &[]),
            _ => self.plain(p),
        }
    }

    /// `---` or `...` at the start of the line, and the node after it.
    fn document_marker(&mut self) -> Option<usize> {
        let leaf = match self.s.get(..3)? {
            b"---" => S::DocBegin,
            b"..." => S::DocEnd,
            _ => return None,
        };
        Some(self.token(0, 3, &[leaf]))
    }

    /// `? ` in a block mapping: the explicit key.
    fn complex_key(&mut self, p: usize) -> usize {
        self.gap(p);
        if self.top() != Rule::Complex && !self.push(Rule::Complex, 0) {
            return self.token(p, p + 1, &[]);
        }
        self.tok(p + 1, &[]);
        p + 1
    }
}
