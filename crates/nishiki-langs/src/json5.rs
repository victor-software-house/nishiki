//! JSON5, with the scopes of the `json5` grammar that Shiki bundles.
//! The grammar comes from `mrmlnc/vscode-json5`.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.
//!
//! The rules left open at the end of a line are frames of the highlighter's
//! interned state.
//! Objects, object values, arrays, strings and block comments are such rules.
//! Vue's `<i18n lang="json5">` embeds JSON5 through [`lex_until`].

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

use engine::Json5;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Halt, Line, Stopped},
    limits::Finished,
    rules,
    scratch::Scratches,
};

/// JSON5's buffers in the highlighter's scratch.
/// The first JSON5 line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.json5.get_or_insert_with(Box::default)
}

/// The state at the start of a JSON5 document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Json5>(arena, base)
}

/// The state at the start of the JSON5 lines of an embedded block.
#[cfg(any(feature = "_start-embedded", feature = "lang-html"))]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Json5>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Json5>(cx, line, state, buffers)
}

/// Lexes `line` like [`lex`], for JSON5 that another language embeds, up to
/// where `end` or `after` halts it (see [`rules::lex_until`]).
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    rules::lex_until::<Json5>(cx, line, state, buffers, end, after)
}

#[cfg(test)]
mod tests;
