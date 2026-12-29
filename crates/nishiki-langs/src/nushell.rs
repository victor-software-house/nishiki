//! Nushell, with the scopes of the `nushell` grammar that Shiki bundles.
//! The grammar comes from `nushell/vscode-nushell-lang`.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

use engine::Nushell;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Line},
    limits::Finished,
    rules,
    scratch::Scratches,
};

/// Nushell's buffers in the highlighter's scratch.
/// The first Nushell line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.nushell.get_or_insert_with(Box::default)
}

/// The state at the start of a Nushell document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Nushell>(arena, base)
}

/// The state at the start of the Nushell lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Nushell>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Nushell>(cx, line, state, buffers)
}

#[cfg(test)]
mod tests;
