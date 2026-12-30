//! Compiled language lexers and shared rule engine for `nishiki`.
//!
//! Each language sits behind its own `lang-*` Cargo feature, with overlapping
//! tiers (`config`, `docs`, `systems`, `web`, and `all`).
//! Turn default features off and enable only the languages you highlight.
//!
//! ```
//! use nishiki_core::{State, Token};
//! use nishiki_langs::{Highlighter, Language};
//!
//! # #[cfg(feature = "lang-rust")]
//! # {
//! let mut highlighter = Highlighter::new(Language::Rust);
//! let mut state = State::default();
//! let mut tokens: Vec<Token> = Vec::new();
//! highlighter.line("fn main() {}", &mut state, &mut tokens);
//! assert!(!tokens.is_empty());
//! # }
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]

/// Counts allocations of library unit tests per thread.
#[cfg(test)]
#[global_allocator]
static ALLOCATOR: nishiki_alloc_count::CountingAllocator = nishiki_alloc_count::CountingAllocator;

#[cfg(all(test, feature = "_hand-lexers"))]
use std::path::Path;

#[cfg(feature = "_classes")]
pub(crate) use nishiki_core::__internal::classes;
pub(crate) use nishiki_core::{
    __internal::{arena, highlighter},
    State, Syntax, Token,
};

#[cfg(feature = "lang-asm")]
mod asm;
#[cfg(feature = "lang-astro")]
mod astro;
#[cfg(feature = "lang-bat")]
mod bat;
#[cfg(feature = "lang-blade")]
mod blade;
#[cfg(feature = "lang-c")]
mod c;
#[cfg(feature = "lang-cmake")]
mod cmake;
#[cfg(feature = "lang-coffee")]
mod coffee;
#[cfg(feature = "lang-common-lisp")]
mod common_lisp;
mod core_shims;
#[cfg(any(
    test,
    feature = "lang-cpp",
    feature = "lang-elixir",
    feature = "lang-gdscript",
    feature = "lang-go",
    feature = "lang-java",
    feature = "lang-jinja",
    feature = "lang-latex",
    feature = "lang-nix",
    feature = "lang-objective-c",
    feature = "lang-postcss",
    feature = "lang-powershell",
    feature = "lang-python",
    feature = "lang-ruby",
    feature = "lang-sass",
    feature = "lang-scala",
    feature = "lang-yaml",
    feature = "lang-zig"
))]
mod word_set;
#[cfg(feature = "_language")]
#[cfg_attr(
    not(test),
    expect(
        clippy::wildcard_imports,
        reason = "re-exports feature-gated core shims defined beside src/lib.rs"
    )
)]
pub(crate) use core_shims::*;
#[cfg(feature = "lang-cpp")]
mod cpp;
#[cfg(feature = "lang-csharp")]
mod csharp;
#[cfg(feature = "lang-css")]
mod css;
#[cfg(feature = "lang-csv")]
mod csv;
#[cfg(feature = "lang-cue")]
mod cue;
#[cfg(feature = "lang-dart")]
mod dart;
#[cfg(feature = "lang-diff")]
mod diff;
#[cfg(feature = "lang-dockerfile")]
mod dockerfile;
#[cfg(test)]
#[cfg(feature = "all")]
mod document_tests;
#[cfg(feature = "lang-dotenv")]
mod dotenv;
#[cfg(feature = "lang-elixir")]
mod elixir;
#[cfg(feature = "lang-erb")]
mod erb;
#[cfg(feature = "lang-gdscript")]
mod gdscript;
#[cfg(feature = "lang-git-commit")]
mod git_commit;
#[cfg(feature = "lang-git-rebase")]
mod git_rebase;
#[cfg(feature = "lang-go")]
mod go;
#[cfg(feature = "lang-graphql")]
mod graphql;
#[cfg(feature = "lang-hack")]
mod hack;
#[cfg(feature = "lang-haml")]
mod haml;
#[cfg(all(feature = "_textmate", feature = "_hand-lexers"))]
mod hand_off;
#[cfg(feature = "lang-haskell")]
mod haskell;
#[cfg(feature = "lang-hcl")]
mod hcl;
#[cfg(feature = "lang-hlsl")]
mod hlsl;
#[cfg(feature = "lang-html")]
mod html;
#[cfg(feature = "lang-html-derivative")]
mod html_derivative;
#[cfg(feature = "_html-words")]
#[rustfmt::skip]
mod html_words;
#[cfg(feature = "lang-ini")]
mod ini;
#[cfg(feature = "lang-java")]
mod java;
#[cfg(feature = "lang-jinja")]
mod jinja;
#[cfg(feature = "lang-json")]
mod json;
#[cfg(feature = "lang-json5")]
mod json5;
#[cfg(feature = "lang-julia")]
mod julia;
#[cfg(feature = "lang-kdl")]
mod kdl;
#[cfg(feature = "lang-kotlin")]
mod kotlin;
mod language;
#[cfg(feature = "lang-latex")]
mod latex;
#[cfg(feature = "lang-less")]
mod less;
mod limits;
#[cfg(feature = "lang-log")]
mod log;
#[cfg(feature = "lang-lua")]
mod lua;
#[cfg(feature = "lang-make")]
mod make;
#[cfg(feature = "lang-markdown")]
mod markdown;
#[cfg(feature = "lang-matlab")]
mod matlab;
#[cfg(feature = "lang-mermaid")]
mod mermaid;
#[cfg(feature = "lang-nix")]
mod nix;
#[cfg(feature = "lang-nushell")]
mod nushell;
#[cfg(feature = "lang-objective-c")]
mod objective_c;
#[cfg(feature = "lang-objective-cpp")]
mod objective_cpp;
#[cfg(feature = "lang-pascal")]
mod pascal;
#[cfg(feature = "lang-perl")]
mod perl;
#[cfg(feature = "lang-php")]
mod php;
#[cfg(feature = "_php-family")]
mod php_family;
#[cfg(feature = "lang-postcss")]
mod postcss;
#[cfg(feature = "lang-powershell")]
mod powershell;
#[cfg(feature = "lang-proto")]
mod proto;
#[cfg(feature = "lang-python")]
mod python;
#[cfg(feature = "lang-r")]
mod r;
#[cfg(test)]
#[cfg(any(feature = "_rule-engine", feature = "lang-shell"))]
mod resume_check;
#[cfg(feature = "lang-ruby")]
mod ruby;
#[cfg(feature = "_rule-engine")]
#[cfg_attr(
    docsrs,
    doc(auto_cfg(hide(feature, values("_embedding", "_rule-engine", "_rule-tables"))))
)]
mod rules;
#[cfg(feature = "lang-rust")]
mod rust;
#[cfg(feature = "lang-sass")]
mod sass;
#[cfg(feature = "lang-scala")]
mod scala;
mod scope;
mod scratch;
#[cfg(feature = "lang-scss")]
mod scss;
#[cfg(feature = "lang-shaderlab")]
mod shaderlab;
#[cfg(feature = "lang-shell")]
mod shell;
#[cfg(feature = "lang-sql")]
mod sql;
#[cfg(feature = "lang-ssh-config")]
mod ssh_config;
#[cfg(feature = "lang-svelte")]
mod svelte;
#[cfg(feature = "lang-swift")]
mod swift;
#[cfg(feature = "lang-systemd")]
mod systemd;
mod tag;
#[cfg(test)]
#[cfg(feature = "_hand-lexers")]
mod test_support;
#[cfg(feature = "lang-tex")]
mod tex;
#[cfg(feature = "lang-toml")]
mod toml;
#[cfg(feature = "lang-tsv")]
mod tsv;
#[cfg(any(
    feature = "lang-typescript",
    feature = "lang-javascript",
    feature = "lang-jsx",
    feature = "lang-tsx"
))]
mod typescript;
#[cfg(feature = "lang-vb")]
mod vb;
#[cfg(feature = "lang-vue")]
mod vue;
#[cfg(feature = "lang-xml")]
mod xml;
#[cfg(feature = "lang-yaml")]
mod yaml;
#[cfg(feature = "lang-zig")]
mod zig;

pub use core_shims::{Document, Highlighter};
pub use language::{Language, ParseLanguageError};

/// Unstable rule-engine API re-exported by `nishiki::unstable`.
///
/// Exempt from semver and compiled only with `--cfg nishiki_unstable`.
#[cfg(all(nishiki_unstable, feature = "_rule-engine"))]
#[cfg_attr(docsrs, doc(cfg(nishiki_unstable)))]
pub mod unstable {
    #[cfg(feature = "_embedding")]
    pub use crate::rules::Deferrals;
    pub use crate::rules::{
        Act, BlankRuns, Captures, CarriedState, Grammar, Lexer, NameCase, RuleSyntax, ScopeName,
    };
}

/// Internal plumbing shared with the `nishiki` facade crate.
#[doc(hidden)]
pub mod __internal {
    #[cfg(feature = "_textmate")]
    use nishiki_core::HandOffTarget;

    #[cfg(feature = "_textmate")]
    use crate::Language;
    pub use crate::scope::TABLES;

    /// Static hand-off descriptors for every enabled compiled language.
    #[cfg(feature = "_textmate")]
    pub const HAND_OFF_TARGETS: &[HandOffTarget] = Language::HAND_OFF_TARGETS;
}

/// Repository root resolved from `NISHIKI_WORKSPACE_ROOT` (set by
/// `.cargo/config.toml`).
#[cfg(all(test, feature = "_hand-lexers"))]
pub(crate) fn workspace_root() -> &'static Path {
    Path::new(option_env!("NISHIKI_WORKSPACE_ROOT").unwrap_or(env!("CARGO_MANIFEST_DIR")))
}

/// The README's example, compiled and run as a doctest.
#[cfg(doctest)]
#[doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md"))]
struct ReadmeDoctests;
