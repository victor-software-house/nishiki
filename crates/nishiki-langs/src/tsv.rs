//! TSV, with the scopes of the `tsv` grammar that Shiki bundles.
//! The grammar comes from `mechatroner/vscode_rainbow_csv`.
//!
//! The lexer runs the grammar's rule with a hand-written matcher over bytes, in
//! the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where the pattern matches.
//!
//! Each line is split into up to ten tab-delimited columns per rainbow group
//! match, cycling through the ten rainbow column scopes.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

pub(crate) use engine::Scratch;
use engine::Tsv;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Line},
    limits::Finished,
    rules,
    scratch::Scratches,
};

/// TSV's buffers in the highlighter's scratch.
/// The first TSV line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.tsv.get_or_insert_with(Box::default)
}

/// The state at the start of a TSV document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Tsv>(arena, base)
}

/// The state at the start of the TSV lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Tsv>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Tsv>(cx, line, state, buffers)
}

#[cfg(test)]
mod tests;
