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

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: nishiki_alloc_count::CountingAllocator = nishiki_alloc_count::CountingAllocator;

mod ansi;
mod cache;
mod coalesce;
mod escape;
mod html;

pub use ansi::{
    AnsiOptions, AnsiOptionsBuilder, AnsiRenderer, ColorDepth, SYNC_END, SYNC_START,
    write_sync_frame_into,
};
pub use cache::{DualStyleKey, StackCache, StyleKey};
pub use coalesce::{CoalescedRuns, Run, coalesce_runs, for_each_run};
pub use escape::{escape_html_attr_into, escape_html_text_into};
pub use html::{
    HtmlHooks, HtmlOptions, HtmlOptionsBuilder, HtmlRenderer, HtmlStyleMode, HtmlWrapper, NoHooks,
};

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

const fn assert_send_sync<T: Send + Sync>() {}

const _: () = {
    assert_send_sync::<StyleKey>();
    assert_send_sync::<DualStyleKey>();
    assert_send_sync::<StackCache<StyleKey>>();
    assert_send_sync::<StackCache<DualStyleKey>>();
    assert_send_sync::<Run<'static, StyleKey>>();
    assert_send_sync::<HtmlWrapper>();
    assert_send_sync::<HtmlStyleMode>();
    assert_send_sync::<HtmlOptions>();
    assert_send_sync::<HtmlOptionsBuilder>();
    assert_send_sync::<HtmlRenderer>();
    assert_send_sync::<NoHooks>();
    assert_send_sync::<ColorDepth>();
    assert_send_sync::<AnsiOptions>();
    assert_send_sync::<AnsiOptionsBuilder>();
    assert_send_sync::<AnsiRenderer>();
};
