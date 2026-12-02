//! C++, with the scopes of the `cpp` grammar that Shiki bundles.
//! The grammar comes from the C and C++ extension of VS Code.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each regular expression matches.
//! The rules left open at the end of a line are frames of the highlighter's
//! interned state.

pub(crate) mod engine;
mod few;
mod grammar;
mod keys;
mod limits;
mod matchers;
mod scope;
mod types;

use engine::Cpp;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::arena::Arena;
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
use crate::rules;

/// The state at the start of a C++ document whose scopes sit on the stack
/// `base`: one rule with `source.cpp` on top of it.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Cpp>(arena, base)
}

/// The state at the start of the C++ lines of a fenced code block or a here
/// document.
/// Their text sits on the stack `base` with no `source.cpp` of its own.
/// The language that embeds C++ names it, as Markdown's and Ruby's grammars
/// do in their `contentName`.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Cpp>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Cpp>(cx, line, state, |scratch| {
        scratch.cpp.get_or_insert_with(Box::default)
    })
}

/// Lexes `line` like [`lex`], for C++ that another language embeds, up to
/// where `end` or `after` halts it (see [`rules::lex_until`]).
#[inline]
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    rules::lex_until::<Cpp>(
        cx,
        line,
        state,
        |scratch| scratch.cpp.get_or_insert_with(Box::default),
        end,
        after,
    )
}

#[cfg(test)]
mod tests;
