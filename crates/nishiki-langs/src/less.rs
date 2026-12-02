//! Less, with the scopes of the `less` grammar that Shiki bundles, which
//! comes from VS Code.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers
//! over bytes (see the `engine` module).
//! The tables in `grammar` are generated from the grammar, and its
//! `matchers` decide where each pattern matches.
//!
//! Rules left open at the end of a line are frames of the highlighter's
//! interned state.
//! Rule lists, at-rules, function calls, comments and strings are such rules.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;
#[rustfmt::skip]
mod words;

use engine::Less;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::arena::Arena;
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
use crate::rules;

/// The state at the start of a Less document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Less>(arena, base)
}

/// The state at the start of the Less lines of a fenced code block.
#[cfg(any(feature = "_start-embedded", feature = "lang-html"))]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Less>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Less>(cx, line, state, |scratch| {
        scratch.less.get_or_insert_with(Box::default)
    })
}

/// Lexes `line` like [`lex`], for Less that another language embeds, up to
/// where `end` or `after` halts it (see [`rules::lex_until`]).
#[inline]
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    rules::lex_until::<Less>(
        cx,
        line,
        state,
        |scratch| scratch.less.get_or_insert_with(Box::default),
        end,
        after,
    )
}

#[cfg(test)]
mod tests;
