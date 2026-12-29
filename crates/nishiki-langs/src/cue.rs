//! CUE, with the scopes of the `cue` grammar that Shiki bundles.
//! The grammar comes from `cue-lang/vscode-cue`.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.
//!
//! The rules left open at the end of a line are frames of the highlighter's
//! interned state.
//! Imports, annotations, structs, brackets, parentheses, strings,
//! interpolations and block comments are such rules.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

use engine::Cue;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Line},
    limits::Finished,
    rules,
    scratch::Scratches,
};

/// CUE's buffers in the highlighter's scratch.
/// The first CUE line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.cue.get_or_insert_with(Box::default)
}

/// The state at the start of a CUE document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Cue>(arena, base)
}

/// The state at the start of the CUE lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Cue>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Cue>(cx, line, state, buffers)
}

#[cfg(test)]
mod tests;
