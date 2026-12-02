//! Pre-baked permissive Shiki themes for [nishiki](https://github.com/victor-software-house/nishiki).
//!
//! Each bundled theme is compiled at codegen time into a packed `.rodata` trie
//! table backed by a shared UTF-8 string pool.
//! Accessing a named static such as [`GITHUB_DARK`] or calling [`by_name`]
//! requires zero JSON parsing, zero `serde_json` dependency, and zero heap
//! allocations.
//!
//! ```
//! use nishiki_themes::{TOKYO_NIGHT, by_name};
//!
//! let theme = by_name("tokyo-night").unwrap();
//! assert_eq!(
//!     theme.style(["keyword.control.rust", "source.rust"]),
//!     TOKYO_NIGHT.style(["keyword.control.rust", "source.rust"]),
//! );
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(test)]
#[global_allocator]
static ALLOCATOR: nishiki_alloc_count::CountingAllocator = nishiki_alloc_count::CountingAllocator;

#[cfg(test)]
mod tests;
mod themes;

pub use themes::*;

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]
struct ReadmeDoctests;
