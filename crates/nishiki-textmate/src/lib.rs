//! Standalone `TextMate` grammar compiler, Oniguruma regex engine, linker, and
//! tokenizer for `nishiki`.
//!
//! Callers load `TextMate` grammars in Shiki/VS Code JSON form with
//! [`Grammar::from_json`] or from precompiled bytes with
//! [`Grammar::from_bytes`], register included grammars and optional
//! [`nishiki_core::HandOff`] delegates in [`Grammars`], and construct a
//! [`nishiki_core::Highlighter`] with
//! [`Highlighter::for_grammar`](nishiki_core::Highlighter::for_grammar).
//!
//! This crate depends only on `nishiki-core`, `memchr`, `regex-automata`,
//! `regex-syntax`, `serde`, and `serde_json` (plus optional code-generation
//! crates behind the `codegen` and `format` features).
//! It carries no compiled language lexers.

#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(test)]
use std::path::{Path, PathBuf};

mod compile;
mod grammar;
mod regex;
mod scanner;
mod selector;
mod table;
mod tokenizer;

pub use grammar::{Grammar, GrammarError, GrammarErrorReason, Grammars};

/// The names that the tokens of `Grammar`'s `ToTokens` write.
///
/// A program that contains such tokens in a `static` compiles them against
/// these names, without the `codegen` feature.
/// They are not part of the API and change in any release.
#[doc(hidden)]
pub mod __private {
    pub use crate::compile::{
        List, Repository, RuleId, Text, UnlinkedCapture, UnlinkedGrammar, UnlinkedRule,
    };
    pub use crate::grammar::{FORMAT_1, static_grammar};
}

/// Unstable parser and grammar model exports, compiled with
/// `--cfg nishiki_unstable`.
#[cfg(nishiki_unstable)]
#[cfg_attr(docsrs, doc(cfg(nishiki_unstable)))]
pub mod unstable {
    /// A grammar's unlinked rules as read from JSON.
    pub mod grammar {
        use crate::Grammar;
        pub use crate::compile::{
            List, Repository, RuleId, Text, UnlinkedCapture, UnlinkedGrammar, UnlinkedRule,
        };

        /// The rules `grammar` was read from, as its JSON contains them.
        #[must_use]
        pub fn unlinked(grammar: Grammar) -> &'static UnlinkedGrammar {
            grammar.unlinked()
        }
    }

    /// The Oniguruma regex parser used by the engine.
    pub mod regex {
        pub use crate::regex::ast::{
            Anchor, Case, Class, Greediness, Member, Node, Polarity, Property,
        };
        pub use crate::regex::parse::{Dialect, Error, ParsedPattern, parse};
    }
}

/// Internal engine surfaces used by sibling `nishiki` crates and workspace
/// fidelity tests.
///
/// Not part of the public API and exempt from semver.
#[doc(hidden)]
pub mod __internal {
    pub mod compile {
        pub use crate::compile::{
            CompileError, List, Repository, RuleId, Text, UnlinkedCapture, UnlinkedGrammar,
            UnlinkedRule, compile,
        };
        pub mod link {
            pub use crate::compile::link::{LinkError, link};
        }
    }
    pub mod regex {
        pub use crate::regex::{Context, Error, Programs, Regex, Scratch, Sketch};
        pub use crate::tokenizer::fill_begin_backref;
        pub mod ast {
            pub use crate::regex::ast::{
                Anchor, Case, Class, Greediness, Member, Node, Polarity, Property,
            };
        }
        pub mod parse {
            pub use crate::regex::parse::{Dialect, Error, ParsedPattern, parse};
        }
    }
    pub mod table {
        pub use crate::table::{
            Capture, Cells, DYNAMIC_NAME, Folding, Grammar, HandOff, Injection, List, Matching,
            NONE, Pattern, Rule,
        };
    }
    pub mod tokenizer {
        pub use crate::tokenizer::{
            Embedded, Halting, Handing, Scratch, Text, TextMateScratch, Whole, lex, lex_handing,
            lex_handing_embedded, lex_linked, lex_until, line, line_handing, line_until, start,
            start_embedded,
        };
    }
    pub use crate::grammar::{GrammarLexer, Reason};
}

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]
struct ReadmeDoctests;

/// `relative` under the repository root, which `.cargo/config.toml` sets in
/// `NISHIKI_WORKSPACE_ROOT`.
/// Without it, the root is two levels above the package, where Cargo starts
/// the tests.
#[cfg(test)]
pub(crate) fn workspace_path(relative: &str) -> PathBuf {
    Path::new(option_env!("NISHIKI_WORKSPACE_ROOT").unwrap_or("../..")).join(relative)
}
