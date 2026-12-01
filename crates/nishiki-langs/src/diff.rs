//! Diff, with the scopes of the `diff` grammar that Shiki bundles.
//!
//! The grammar has no state: every rule is one regular expression over a line,
//! and all but one start with `^`.
//! A line is therefore lexed on its own, by hand-written matchers for each
//! rule, in `rules`.
//! The state after any line is the state before it.
//!
//! It reproduces Shiki's output, quirks included:
//! - `--- a` is a from-file header wherever it is;
//! - a lone `---` is a separator;
//! - a ` - x ====` at the end of any line is a to-file header.
//!
//! `\d` and `\s` for non-ASCII characters come from the table the JSON lexer
//! shares.
//!
//! An empty line leaves the state as it is, because Shiki does not tokenize
//! empty lines.

mod rules;
mod scope;

use nishiki_core::Stack;
pub(crate) use scope::NAMES;
use scope::S;

use crate::arena::{Arena, ROOT};
use crate::language::{Context, Line};
use crate::limits::{Finished, Limit, LineReport, Steps};
use crate::{Token, tag};

/// The high byte that marks a frame as one of the diff lexer's.
const TAG: u16 = tag::DIFF;

/// The state at the start of a diff document whose scopes sit on the stack
/// `base`: one context with `source.diff` on top.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, S::Source.scope()).unwrap_or(base);
    arena.push(ROOT, TAG, 0, stack).unwrap_or(ROOT)
}

/// The state at the start of a diff fence of a Markdown document whose
/// scopes sit on the stack `base`.
/// The stack has no `source.diff` of its own, as in Shiki's embedding.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    arena.push(ROOT, TAG, 0, base).unwrap_or(ROOT)
}

/// Lexes `line` from `state` under the crate's one lexer contract
/// ([`Language::lex`](crate::Language)).
/// It appends tokens whose ends count from the start of the whole line.
/// It returns the state after the line, which is `state`.
///
/// Lexing starts at `line.start`, where a Markdown fence's text begins after
/// the indentation of the containers around it.
/// The bytes before it stay in the line, because `^` matches only at 0.
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    let (bytes, start) = (line.text.as_bytes(), line.start);
    if bytes.len() <= start {
        return Finished::unspent(state);
    }
    let base = cx.arena.frame(state).stack;
    let steps = Steps::from_remaining(cx.limits, cx.work_remaining, bytes.len() - start);
    let mut text = rules::Line::new(bytes, &steps);
    let mut pos = start;
    let mut emit = Emit {
        arena: cx.arena,
        out: cx.out,
        report: cx.report,
        base,
        pos,
    };
    let mut hit = if start == 0 { text.at_start() } else { None };
    while pos < bytes.len() {
        if steps.exhausted() {
            emit.report.record(Limit::Work);
            break;
        }
        let Some(found) = hit.take().or_else(|| text.header_to_inline(pos)) else {
            break;
        };
        emit.hit(&found);
        debug_assert!(
            found.end > pos,
            "the diff lexer made no progress at byte {pos}"
        );
        pos = found.end;
    }
    emit.tok(bytes.len(), &[]);
    steps.finish(state)
}

/// Appends tokens from a position to a line's end.
struct Emit<'a> {
    arena: &'a mut Arena,
    out: &'a mut Vec<Token>,
    report: &'a mut LineReport,
    /// The scope stack of text no rule matched.
    base: u32,
    /// The end of the last token.
    pos: usize,
}

impl Emit<'_> {
    /// Emits the bytes up to `to` with the base stack and `leaf` on top.
    fn tok(&mut self, to: usize, leaf: &[S]) {
        if to <= self.pos {
            return;
        }
        let stack = self.arena.path(
            self.base,
            leaf.iter().map(|scope| scope.scope()),
            self.report,
        );
        self.out.push(Token::from_parts(to, Stack::from_raw(stack)));
        self.pos = to;
    }

    /// Emits a match: the text before it, then its bytes under its scope.
    /// Each capture group's bytes go under that scope and the group's own.
    fn hit(&mut self, hit: &rules::Hit) {
        self.tok(hit.start, &[]);
        for capture in hit.captures.iter().flatten() {
            self.tok(capture.from, &[hit.scope]);
            self.tok(capture.to, &[hit.scope, capture.scope]);
        }
        self.tok(hit.end, &[hit.scope]);
    }
}

#[cfg(test)]
mod tests;
