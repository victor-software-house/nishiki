//! Bundled permissive long-tail `TextMate` grammars for
//! [nishiki](https://github.com/victor-software-house/nishiki).
//!
//! Each grammar is pre-compiled by `nishiki-textmate` at codegen time and
//! stored in compact LZ-compressed feature-group bundles.
//! Calling [`load`] returns a `(Grammar, Grammars)` pair ready for
//! `Highlighter::for_grammar` with zero runtime JSON parsing.
//!
//! ```
//! use nishiki_core::{Highlighter, State};
//!
//! let (grammar, grammars) = nishiki_grammars::load("clojure").unwrap();
//! let mut hl = Highlighter::for_grammar(grammar, &grammars).unwrap();
//! let mut state = State::default();
//! let mut tokens = Vec::new();
//! let _ = hl.line("(println \"hello\")", &mut state, &mut tokens);
//! assert!(!tokens.is_empty());
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]

mod grammars;
#[cfg(any(
    test,
    feature = "config",
    feature = "data",
    feature = "docs",
    feature = "functional",
    feature = "hardware",
    feature = "misc",
    feature = "scripting",
    feature = "systems",
    feature = "web",
))]
mod lz;
#[cfg(test)]
mod tests;

pub use grammars::{NAMES, by_scope, grammar, load};

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]
struct ReadmeDoctests;
