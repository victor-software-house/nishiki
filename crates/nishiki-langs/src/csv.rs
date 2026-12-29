//! CSV, with the scopes of the `csv` grammar that Shiki bundles.
//! The grammar comes from `mechatroner/vscode_rainbow_csv`.
//!
//! The lexer runs the grammar's rules with hand-written matchers over bytes, in
//! the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

use engine::Csv;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Line},
    limits::Finished,
    rules,
    scratch::Scratches,
};

/// CSV's buffers in the highlighter's scratch.
/// The first CSV line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.csv.get_or_insert_with(Box::default)
}

/// The state at the start of a CSV document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Csv>(arena, base)
}

/// The state at the start of the CSV lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Csv>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Csv>(cx, line, state, buffers)
}

#[cfg(test)]
mod tests;
