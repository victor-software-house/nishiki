//! Sans-IO HTML and ANSI syntax highlight renderers for
//! [nishiki](https://github.com/victor-software-house/nishiki).
//!
//! `nishiki-render` builds on [`nishiki_core`]'s interned
//! [`Stack`](nishiki_core::Stack) handles and resolved
//! [`Style`](nishiki_core::Style) values to cache pre-formatted markup and
//! escape sequences in flat buffers and coalesce adjacent tokens that share one
//! style.
//!
//! The crate performs no IO, denies unsafe code, depends only on `nishiki-core`
//! and `memchr`, and compiles cleanly for `wasm32-unknown-unknown`.

#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: nishiki_alloc_count::CountingAllocator = nishiki_alloc_count::CountingAllocator;

#[cfg(feature = "ansi")]
mod ansi;
mod cache;
mod coalesce;
mod escape;
#[cfg(feature = "html")]
mod html;
mod ranges;
#[cfg(all(test, any(feature = "html", feature = "ansi")))]
mod test_syntax;

#[cfg(any(feature = "html", feature = "ansi"))]
use std::{fmt, mem};

#[cfg(feature = "ansi")]
#[cfg_attr(docsrs, doc(cfg(feature = "ansi")))]
pub use ansi::{
    AnsiBackground, AnsiOptions, AnsiOptionsBuilder, AnsiRenderer, ColorDepth, LineEndReset,
    ProvisionalStyle, SYNC_END, SYNC_START, SyncFrame, write_sync_frame_into,
};
pub use cache::{DualStyleKey, StackCache, StyleKey};
pub(crate) use coalesce::for_each_run_with_payload;
pub use coalesce::{CoalescedRuns, Run, coalesce_runs, for_each_run};
pub use escape::{escape_html_attr_into, escape_html_text_into};
#[cfg(feature = "html")]
#[cfg_attr(docsrs, doc(cfg(feature = "html")))]
pub use html::{
    HtmlHooks, HtmlOptions, HtmlOptionsBuilder, HtmlRenderer, HtmlStyleMode, HtmlWrapper,
    LineNumbers, LineWrapper, NoHooks, TokenBackgrounds,
};
#[cfg(any(feature = "html", feature = "ansi"))]
use memchr::memchr;
#[cfg(any(feature = "html", feature = "ansi"))]
use nishiki_core::{Document, Freshness, Highlighter, State, Syntax, Token};
pub use ranges::{StylePalette, Utf16Run, coalesce_utf16_runs};

/// Splits `text` into `(first_line_without_eol, remainder)` without allocating.
#[cfg(any(feature = "html", feature = "ansi"))]
pub(crate) fn split_next_line(text: &str) -> (&str, &str) {
    let Some(nl) = memchr(b'\n', text.as_bytes()) else {
        return (text, "");
    };
    let line = text.get(..nl).unwrap_or(text);
    let line = line.strip_suffix('\r').unwrap_or(line);
    let rest = text.get(nl + 1..).unwrap_or("");
    (line, rest)
}

/// Lexes `text` line by line into `renderer`'s token scratch buffer without
/// allocating on warm passes, invoking `write_line` for each line and emitting
/// separating newlines.
#[cfg(any(feature = "html", feature = "ansi"))]
#[inline]
pub(crate) fn for_each_text_line<R, S: Syntax>(
    renderer: &mut R,
    text: &str,
    highlighter: &mut Highlighter<S>,
    out: &mut String,
    tokens_of: impl Fn(&mut R) -> &mut Vec<Token>,
    mut write_line: impl FnMut(&mut R, usize, &str, &[Token], &mut Highlighter<S>, &mut String),
) {
    let mut state = State::default();
    let mut line_index = 0_usize;
    let mut rest = text;
    let trailing_nl = text.ends_with('\n');
    let mut tokens = Vec::new();
    mem::swap(&mut tokens, tokens_of(renderer));
    while !rest.is_empty() {
        let (line, next) = split_next_line(rest);
        tokens.clear();
        let _ = highlighter.line(line, &mut state, &mut tokens);
        write_line(renderer, line_index, line, &tokens, highlighter, out);
        if !next.is_empty() || trailing_nl {
            out.push('\n');
        }
        line_index += 1;
        rest = next;
    }
    mem::swap(&mut tokens, tokens_of(renderer));
}

/// Walks every line of `document`, invoking `write_line` and inserting `\n`
/// between lines.
#[cfg(any(feature = "html", feature = "ansi"))]
#[inline]
pub(crate) fn for_each_document_line<R, S: Syntax, F>(
    renderer: &mut R,
    document: &Document<S>,
    out: &mut String,
    mut write_line: F,
) where
    F: FnMut(&mut R, usize, &str, &[Token], Freshness, &Highlighter<S>, &mut String),
{
    let highlighter = document.highlighter();
    let count = document.line_count();
    for index in 0..count {
        if let Some(line) = document.line(index) {
            write_line(
                renderer,
                index,
                line.text(),
                line.tokens(),
                line.freshness(),
                highlighter,
                out,
            );
            if index + 1 < count {
                out.push('\n');
            }
        }
    }
}

/// Renders into `renderer`'s reusable scratch `String`, then flushes to
/// `writer` with zero allocations on warm calls.
#[cfg(any(feature = "html", feature = "ansi"))]
#[inline]
pub(crate) fn render_via_scratch<R, W: fmt::Write>(
    renderer: &mut R,
    writer: &mut W,
    scratch_of: impl Fn(&mut R) -> &mut String,
    render: impl FnOnce(&mut R, &mut String),
) -> fmt::Result {
    let mut scratch = String::new();
    mem::swap(&mut scratch, scratch_of(renderer));
    scratch.clear();
    render(renderer, &mut scratch);
    let result = writer.write_str(&scratch);
    mem::swap(&mut scratch, scratch_of(renderer));
    result
}

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]
struct ReadmeDoctests;

const fn assert_send_sync<T: Send + Sync>() {}

const _: () = {
    assert_send_sync::<StyleKey>();
    assert_send_sync::<DualStyleKey>();
    assert_send_sync::<StackCache<StyleKey>>();
    assert_send_sync::<StackCache<DualStyleKey>>();
    assert_send_sync::<Run<'static, StyleKey>>();
    #[cfg(feature = "html")]
    {
        assert_send_sync::<HtmlWrapper>();
        assert_send_sync::<HtmlStyleMode>();
        assert_send_sync::<HtmlOptions>();
        assert_send_sync::<HtmlOptionsBuilder>();
        assert_send_sync::<HtmlRenderer>();
        assert_send_sync::<NoHooks>();
    }
    #[cfg(feature = "ansi")]
    {
        assert_send_sync::<AnsiBackground>();
        assert_send_sync::<ColorDepth>();
        assert_send_sync::<AnsiOptions>();
        assert_send_sync::<AnsiOptionsBuilder>();
        assert_send_sync::<AnsiRenderer>();
    }
};
