//! Log, with the scopes of the `log` grammar that Shiki bundles.
//! The grammar comes from `emilast/vscode-logfile-highlighter`.
//!
//! The lexer runs the grammar's rules with hand-written matchers over bytes, in
//! the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

use engine::Log;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Halt, Line, Stopped},
    limits::Finished,
    rules,
    scratch::Scratches,
};

/// Log's buffers in the highlighter's scratch.
/// The first Log line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.log.get_or_insert_with(Box::default)
}

/// The state at the start of a Log document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Log>(arena, base)
}

/// The state at the start of the Log lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Log>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Log>(cx, line, state, buffers)
}

/// Lexes `line` like [`lex`], for Log that another language embeds, up to
/// where `end` or `after` halts it (see [`rules::lex_until`]).
#[inline]
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    rules::lex_until::<Log>(cx, line, state, buffers, end, after)
}

#[cfg(test)]
mod tests;
