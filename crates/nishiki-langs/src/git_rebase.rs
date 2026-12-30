//! Git Rebase, with the scopes of the `git-rebase` grammar that Shiki bundles.
//! The grammar comes from `textmate/git.tmbundle`, through VS Code.
//!
//! The lexer runs the grammar's rules with hand-written matchers over bytes, in
//! the `engine` module.
//! The tables in `grammar` are generated from the grammar.
//! Its `matchers` decide where each pattern matches.
//!
//! The shell command after `exec` or `x` is lexed by the Shell lexer, from a
//! fresh start on the line ([`rules::Embeds::lex_nested`]).

pub(crate) mod engine;
mod grammar;
mod matchers;
mod scope;

use engine::GitRebase;
pub(crate) use engine::Scratch;
pub(crate) use scope::NAMES;

use crate::{
    arena::Arena,
    language::{Context, Line},
    limits::Finished,
    rules,
    scratch::Scratches,
    shell,
};

/// Git Rebase's buffers in the highlighter's scratch.
/// The first Git Rebase line allocates them.
fn buffers(scratch: &mut Scratches) -> &mut Scratch {
    scratch.git_rebase.get_or_insert_with(Box::default)
}

/// The state at the start of a Git Rebase document whose scopes sit on the
/// stack `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    rules::start::<GitRebase>(arena, base)
}

/// The state at the start of the Git Rebase lines of a fenced code block.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    rules::start_embedded::<GitRebase>(arena, base)
}

/// Lexes one line under the crate's lexer contract.
/// An `exec` or `x` command hands its body to Shell.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    rules::lex_embedding::<GitRebase>(cx, line, state, buffers)
}

/// No rule of the grammar opens a multi-line embedded block.
/// Its one embedded language is the Shell command in capture 2 of `exec`/`x`,
/// which [`rules::Embeds::lex_nested`] lexes.
impl rules::Embeds for GitRebase {
    type End = rules::FnHalt;

    fn embed_halts(_: &rules::Embedding, _: &Arena) -> (Self::End, Option<rules::FnHalt>) {
        (no_end, None)
    }

    /// Shell lexes capture 2 of `^\s*(exec|x)\s+(.*)$` from its byte offset on
    /// the line, as an embedded body on `meta.commit-command.git-rebase`.
    /// Because `(.*)` stops before the line feed, Shell sees `nl = false`.
    fn lex_nested(
        language: crate::Language,
        cx: &mut Context<'_>,
        line: Line<'_>,
        base: u32,
    ) -> Option<Finished> {
        let state = language.start_embedded(cx.arena, base);
        Some(shell::lex_capture(cx, line, state))
    }
}

/// The end of an embedding rule, which the grammar has none of.
fn no_end(_: &[u8], _: usize) -> bool {
    false
}

#[cfg(test)]
mod tests;
