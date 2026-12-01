//! Rust, with the scopes of the Rust grammar that Shiki bundles.
//!
//! The lexer is a hand-written state machine over bytes.
//! Its contexts (strings, comments, calls, generics and so on) are frames of
//! the highlighter's interned state.
//!
//! It reproduces Shiki's output, quirks included:
//! - `||` is two `|` operators;
//! - `a!=b` reads `a!` as a macro;
//! - a camel-case name such as `fooBar` gets no scope.
//!
//! Every non-ASCII byte counts as a word character.

mod code;
mod lexer;
mod numbers;
mod operators;
mod scope;
mod state;
mod text;

pub(crate) use scope::NAMES;
use scope::S;
use state::Rule;

use crate::Token;
use crate::arena::{Arena, ROOT};
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::{Finished, Limits, LineReport};

/// The state at the start of a Rust document whose scopes sit on the stack
/// `base`: one context with `source.rust` on top of it.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, S::Source.scope()).unwrap_or(base);
    arena.push(ROOT, Rule::Top.code(), 0, stack).unwrap_or(ROOT)
}

/// The state at the start of the Rust lines of a fenced code block.
/// The block's text sits on the stack `base` with no `source.rust` of its
/// own, as in Shiki's embedding.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    arena.push(ROOT, Rule::Top.code(), 0, base).unwrap_or(ROOT)
}

/// Lexes one line from `state`, appending its tokens, and returns the state
/// after it, with the steps it spent.
pub(crate) fn line(
    arena: &mut Arena,
    limits: &Limits,
    work_remaining: Option<u64>,
    line: &[u8],
    state: u32,
    out: &mut Vec<Token>,
    report: &mut LineReport,
) -> Finished {
    let mut lexer = lexer::Lexer::new(arena, limits, work_remaining, line, out, state, report);
    lexer.run();
    lexer.finish_line()
}

#[cfg(test)]
mod tests;

/// Lexes `line` from `state` and returns the state after it.
///
/// It follows the crate's one lexer contract
/// ([`Language::lex`](crate::Language)).
/// Token ends count from the start of the whole line.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    cx.lex_from_start(line, |cx, rest| {
        self::line(
            cx.arena,
            cx.limits,
            cx.work_remaining,
            rest.as_bytes(),
            state,
            cx.out,
            cx.report,
        )
    })
}

/// Lexes `line` like [`lex`], for Rust that another language embeds, up to
/// where `end` or `after` halts it at [`Rule::Top`].
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    let mut halted = None;
    let next = cx.lex_from_start(line, |cx, rest| {
        if rest.is_empty() {
            return Finished::unspent(state);
        }
        let mut lexer = lexer::Lexer::new(
            cx.arena,
            cx.limits,
            cx.work_remaining,
            rest.as_bytes(),
            cx.out,
            state,
            cx.report,
        );
        halted = lexer
            .run_until(line.text.as_bytes(), line.start, end, after)
            .map(|p| line.start + p);
        lexer.finish_line()
    });
    (next, halted.map(Stopped::halt))
}
