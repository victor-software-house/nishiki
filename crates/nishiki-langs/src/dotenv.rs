//! Dotenv, with the scopes of the `dotenv` grammar that Shiki bundles.
//! The grammar comes from `dotenv-org/dotenv-vscode`.
//!
//! The lexer runs the grammar's rules with hand-written matchers over bytes, in
//! the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

use engine::Dotenv;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Line},
    limits::Finished,
    rules,
    scratch::Scratches,
};

/// Dotenv's buffers in the highlighter's scratch.
/// The first Dotenv line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.dotenv.get_or_insert_with(Box::default)
}

/// The state at the start of a Dotenv document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Dotenv>(arena, base)
}

/// The state at the start of the Dotenv lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Dotenv>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Dotenv>(cx, line, state, buffers)
}

#[cfg(test)]
mod tests;
