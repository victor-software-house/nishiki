//! Dart, with the scopes of the `dart` grammar that Shiki bundles.
//! The grammar comes from the Dart project's dart-syntax-highlight.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.
//! The rules left open at the end of a line are frames of the highlighter's
//! interned state.
//! Comments, strings and interpolations are such rules.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod nested;
mod scope;

use engine::Dart;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::arena::Arena;
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
use crate::rules;
use crate::scratch::Scratch as CrateScratch;

/// Dart's buffers in the highlighter's scratch.
/// The first Dart line allocates them.
fn buffers(scratch: &mut CrateScratch) -> &mut Scratch {
    scratch.dart.get_or_insert_with(Box::default)
}

/// The state at the start of a Dart document whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<Dart>(arena, base)
}

/// The state at the start of the Dart lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<Dart>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<Dart>(cx, line, state, buffers)
}

/// Lexes `line` like [`lex`], for Dart that another language embeds, up to
/// where `end` or `after` halts it (see [`rules::lex_until`]).
#[inline]
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    rules::lex_until::<Dart>(cx, line, state, buffers, end, after)
}

#[cfg(test)]
mod tests;
