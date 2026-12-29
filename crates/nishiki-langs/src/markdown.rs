//! Markdown, with the scopes of the Markdown grammar that Shiki bundles.
//!
//! The lexer is a hand-written port of the grammar's rules to byte matchers,
//! run by the loop of the `TextMate` engine. Its contexts, the containers left
//! open at the end of a line (quotes, lists, fences, tables, paragraphs), are
//! frames of the highlighter's interned state.
//!
//! A fenced code block in a language nishiki lexes is handed to that lexer
//! line by line, and a `markdown` fence to Markdown's own rules. Its scopes
//! sit inside the fence's embedded scope, such as `meta.embedded.block.rust`.
//! They have no root scope of the language's own, as in Shiki.
//!
//! Any other fence is plain text with `fenced_code.block.language` on its
//! info string. Shiki drops the grammar's rule for a language whose grammar
//! is not loaded, and that is what its output shows.
//!
//! Adding a fence language adds an entry to the table in `fence.rs` and its
//! embedded scope in `rules::content_name`.
//!
//! ```
//! use nishiki_core::State;
//! use nishiki_langs::{Highlighter, Language};
//!
//! let mut highlighter = Highlighter::new(Language::Markdown);
//! let mut state = State::default();
//! let mut tokens = Vec::new();
//! for line in ["```rust", "let x = 1;"] {
//!     tokens.clear();
//!     let report = highlighter.line(line, &mut state, &mut tokens);
//!     assert!(report.is_complete());
//! }
//! let mut scopes: Vec<&str> = highlighter.scopes(tokens[0].stack()).collect();
//! scopes.reverse();
//! assert_eq!(
//!     scopes,
//!     [
//!         "text.html.markdown",
//!         "markup.fenced_code.block.markdown",
//!         "meta.embedded.block.rust",
//!         "keyword.other.rust",
//!         "storage.type.rust",
//!     ]
//! );
//! ```
//!
//! It reproduces Shiki's output, quirks included:
//!
//! 1. A line containing only whitespace is lexed but an empty line is not, so
//!    the state passes over it unchanged.
//! 2. A fence indented by four spaces or more is still a fence. A bare fence
//!    line inside an embedded fence, other than its closing fence, ends the
//!    embedded lines. They start again on the next line.
//! 3. HTML blocks other than comments, front matter, and the tags inside
//!    emphasis are plain text. The grammar hands them to grammars that Shiki
//!    does not load.
//! 4. The `>` of an email autolink has no scope of its own.
//!
//! The highlighter's [`Limits`](nishiki_core::Limits) bound it.
//! Contexts nested deeper than `Limits::depth` are not opened: containers,
//! emphasis and link text.
//! Each step of the lexer's loop, and each byte a look-ahead reads, counts
//! against `Limits::work`.
//! A line that runs out of work ends in one token, from that point.
//!
//! Lines such as `**`, `[` or `![a](` repeated cost work linear in their
//! length, so they stay within the default limit.
//!
//! A label or link destination nested deeper than 32 brackets or parentheses
//! ends there.
//! That bound only limits the matcher's recursion.
//!
//! Where it differs from the grammar's regular expressions otherwise:
//!
//! 1. The regular expressions backtrack in ways that rarely matter, and the
//!    lexer follows the alternatives that do:
//!    - a code span's backticks given back;
//!    - a heading's closing `#` run;
//!    - a table cell's trailing blanks;
//!    - a reference definition's destination and title.
//!
//!    It does not follow every one, such as an escaped `>` that ends an
//!    angle-bracket destination.
//! 2. A fence of more than 255 characters is never closed by a fence of the
//!    same kind. Neither is a fence indented with a tab by more than three
//!    characters.

mod block;
mod captures;
mod fence;
#[cfg(feature = "lang-html-derivative")]
mod html;
mod inline;
mod lexer;
#[cfg(feature = "lang-objective-c")]
mod root;
mod rules;
mod runs;
mod scope;
mod state;
mod stops;
mod text;
mod titles;

use std::mem;

pub(crate) use lexer::Scratch;
use lexer::{Lexer, Start};
pub(crate) use scope::NAMES;
use scope::S;
use state::Container;

#[cfg(all(test, feature = "lang-html", feature = "lang-svelte"))]
use crate::scope::Scope;
use crate::{
    arena::{Arena, ROOT},
    language::{Context, Halt, Line, Stopped},
    limits::Finished,
};

/// The scope that a Markdown document's stack starts with.
/// HTML matches it by name; a test checks that name.
#[cfg(all(test, feature = "lang-html", feature = "lang-svelte"))]
pub(crate) const DOCUMENT: Scope = S::Root.scope();

/// The state at the start of a Markdown document whose scopes sit on the
/// stack `base`: one context with `text.html.markdown` on top of it.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, S::Root.scope()).unwrap_or(base);
    arena
        .push(ROOT, Container::Base.code(), 1, stack)
        .unwrap_or(ROOT)
}

/// The state at the start of a Markdown body whose text sits on the stack
/// `base` with no root scope of its own.
///
/// No Markdown fence embeds Markdown through this: a Markdown fence is lexed
/// by the Markdown lexer's own rules. It completes the contract every
/// language keeps.
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    arena
        .push(ROOT, Container::Base.code(), 1, base)
        .unwrap_or(ROOT)
}

/// Lexes one line from `state`, appending its tokens, and returns the state
/// after it. An empty line appends none and leaves the state as it was, as it
/// does in Shiki.
pub(crate) fn line(cx: &mut Context<'_>, line: &str, state: u32) -> Finished {
    if line.is_empty()
        && (matches!(cx.scratch.markdown.start, Start::Document)
            || cx.arena.frame(state).parent == ROOT)
    {
        return Finished::unspent(state);
    }
    let (parts, scratch) = cx.parts();
    let mut lexer = Lexer::new(parts, scratch, line, state);
    lexer.run();
    lexer.finish()
}

/// Lexes `line` from byte `line.start` like [`line`], for Markdown that
/// another language embeds, as Svelte's `@component` comments do.
/// The line halts where `end` applies at Markdown's root, and the second value
/// is where.
/// `after` never contains: Markdown's patterns match at the start of every
/// line, and nowhere else at the document's level.
///
/// The end can hold in two places:
/// - At the line's start, once the open containers that end there have closed.
///   The halt is tested here, once, and [`line`] reads the answer from the
///   scratch. A second copy of the line's lexer would keep its parts from being
///   inlined into [`line`] (2% more instructions on Markdown documents).
/// - After a block that closed inside the line, such as a raw HTML block at
///   `</style>`. The rest of the line is then at Markdown's root, where `\G`
///   fails, so no block opens there. The rest is one plain token, and the end
///   is tested from its start.
///
/// The character before `line.start` goes to the lexer through the scratch,
/// for the lookbehinds at the start ([`text::LineFacts::before_start`]).
pub(crate) fn lex_until(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    end: &dyn Halt,
    _after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    let text = line.text.as_bytes();
    cx.scratch.markdown.start = Start::Embedded {
        stop: end.holds(text, line.start),
        before: line
            .text
            .get(..line.start)
            .and_then(|before| before.chars().next_back()),
    };
    let first = cx.out.len();
    let finished = cx.lex_from_start(line, |cx, rest| self::line(cx, rest, state));
    cx.scratch.markdown.start = Start::Document;
    if mem::take(&mut cx.scratch.markdown.stopped) {
        return (finished, Some(Stopped::halt(line.start)));
    }
    let halt = halt_after_block(cx, line, end, first, finished.state());
    (finished, halt.map(Stopped::halt))
}

/// Where `end` contains in the rest of a line that a block closed inside, and
/// the rest's token cut there.
/// The rest is now at Markdown's root in the state `state`.
/// Tokens of the line start at `first` in the output.
/// The rest is the line's last token, on the root's stack, after another
/// token of the line.
fn halt_after_block(
    cx: &mut Context<'_>,
    line: Line<'_>,
    end: &dyn Halt,
    first: usize,
    state: u32,
) -> Option<usize> {
    let root = cx.arena.frame(state);
    if Container::from_code(root.rule) != Container::Base || cx.out.len() < first + 2 {
        return None;
    }
    let last = cx.out.len() - 1;
    let rest = cx
        .out
        .get(last)
        .copied()
        .filter(|rest| rest.stack().raw() == root.stack)?;
    let from = cx.out.get(last - 1)?.end();
    let halt = end
        .first(line.text.as_bytes(), from, rest.end())
        .filter(|&halt| halt < rest.end())?;
    if halt > from {
        if let Some(token) = cx.out.get_mut(last) {
            token.set_end(halt);
        }
    } else {
        cx.out.truncate(last);
    }
    Some(halt)
}

/// The tests that name the languages Markdown embeds, so they need them all.
#[cfg(all(test, feature = "all"))]
mod tests;

#[cfg(all(test, not(all(feature = "lang-rust", feature = "lang-yaml"))))]
mod subset_tests;
