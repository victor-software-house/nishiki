//! Makefile, with the scopes of the `make` grammar that Shiki bundles.
//!
//! The lexer runs the grammar's begin/end rules with hand-written matchers over
//! bytes, in the `engine` module.
//! The rules left open at the end of a line are frames of the highlighter's
//! interned state.
//! Such rules are a definition, a conditional, a recipe or a target continued
//! by a backslash, and an unclosed variable reference.
//!
//! It reproduces Shiki's output, quirks included:
//! - `$` at the end of a recipe line is not a variable;
//! - a `:` anywhere in a line that is not an assignment makes it a target;
//! - the `endef` of a definition has the scope of an `override`.
//!
//! An empty line leaves the state as it is, because Shiki does not tokenize
//! empty lines.

mod engine;
mod matchers;
mod rules;
mod scope;
mod state;

use engine::Make;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::arena::Arena;
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
use crate::rules as rule_engine;

/// The state at the start of a Makefile whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rule_engine::start::<Make>(arena, base)
}

/// The state at the start of the Makefile lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rule_engine::start_embedded::<Make>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rule_engine::lex::<Make>(cx, line, state, |scratch| {
        scratch.make.get_or_insert_with(Box::default)
    })
}

/// Lexes `line` like [`lex`], for Makefile that another language embeds, up to
/// where `end` or `after` halts it (see [`rule_engine::lex_until`]).
#[inline]
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    rule_engine::lex_until::<Make>(
        cx,
        line,
        state,
        |scratch| scratch.make.get_or_insert_with(Box::default),
        end,
        after,
    )
}

#[cfg(test)]
mod tests;
