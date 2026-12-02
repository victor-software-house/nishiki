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
#[cfg(all(test, any(feature = "html", feature = "ansi")))]
mod test_syntax;

#[cfg(feature = "ansi")]
#[cfg_attr(docsrs, doc(cfg(feature = "ansi")))]
pub use ansi::{
    AnsiBackground, AnsiOptions, AnsiOptionsBuilder, AnsiRenderer, ColorDepth, SYNC_END,
    SYNC_START, write_sync_frame_into,
};
pub use cache::{DualStyleKey, StackCache, StyleKey};
pub use coalesce::{CoalescedRuns, Run, coalesce_runs, for_each_run};
pub use escape::{escape_html_attr_into, escape_html_text_into};
#[cfg(feature = "html")]
#[cfg_attr(docsrs, doc(cfg(feature = "html")))]
pub use html::{
    HtmlHooks, HtmlOptions, HtmlOptionsBuilder, HtmlRenderer, HtmlStyleMode, HtmlWrapper, NoHooks,
};
#[cfg(any(feature = "html", feature = "ansi"))]
use memchr::memchr;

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
