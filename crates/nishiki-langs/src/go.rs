//! Go, with the scopes of the `go` grammar that Shiki bundles.
//! The grammar comes from VS Code.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.
//! The rules left open at the end of a line (blocks, comments, raw strings,
//! declarations) are frames of the highlighter's interned state.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod nested;
mod scope;

use engine::Go;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::arena::Arena;
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
use crate::rules;

/// The state at the start of a Go document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Go>(arena, base)
}

/// The state at the start of the Go lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Go>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Go>(cx, line, state, |scratch| {
        scratch.go.get_or_insert_with(Box::default)
    })
}

/// Lexes `line` like [`lex`], for Go that another language embeds, up to where
/// `end` or `after` halts it (see [`rules::lex_until`]).
#[inline]
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    rules::lex_until::<Go>(
        cx,
        line,
        state,
        |scratch| scratch.go.get_or_insert_with(Box::default),
        end,
        after,
    )
}

#[cfg(test)]
mod tests;
