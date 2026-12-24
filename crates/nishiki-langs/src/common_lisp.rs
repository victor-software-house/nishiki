//! Common Lisp, with the scopes of the `common-lisp` grammar that Shiki
//! bundles.
//! The grammar comes from qingpeng9802/vscode-common-lisp.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.
//!
//! The rules left open at the end of a line are frames of the highlighter's
//! interned state.
//! Strings and block comments are such rules, and block comments nest.
//! Shiki's Markdown grammar has no Common Lisp fence.

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;
mod words;

use engine::CommonLisp;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::arena::Arena;
use crate::language::{Context, Line};
use crate::limits::Finished;
use crate::rules;
use crate::scratch::Scratch as CrateScratch;

/// Common Lisp's buffers in the highlighter's scratch.
/// The first Common Lisp line allocates them.
fn buffers(scratch: &mut CrateScratch) -> &mut Scratch {
    scratch.common_lisp.get_or_insert_with(Box::default)
}

/// The state at the start of a Common Lisp document whose scopes sit on the
/// stack `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<CommonLisp>(arena, base)
}

/// The state at the start of the Common Lisp lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<CommonLisp>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex::<CommonLisp>(cx, line, state, buffers)
}

#[cfg(test)]
mod tests;
