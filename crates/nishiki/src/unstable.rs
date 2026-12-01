//! The rule engine's API, for a caller that runs a grammar of their own.
//!
//! This module is exempt from semver.
//! Any release can change it, a patch included.
//!
//! It compiles only with `--cfg nishiki_unstable`.
//!
//! ```
//! use nishiki::unstable::{CarriedState, Grammar};
//!
//! fn root_state<G: Grammar>() -> CarriedState {
//!     G::rule_carried_state(G::ROOT)
//! }
//!
//! assert!(size_of::<CarriedState>() <= 2);
//! ```

#![cfg_attr(
    docsrs,
    doc(auto_cfg(hide(
        feature,
        values("_embedding", "_language", "_rule-engine", "_rule-tables", "_textmate")
    )))
)]

pub use nishiki_core::__internal::arena::Arena;
pub use nishiki_core::__internal::classes::{is_space, is_word};
pub use nishiki_core::__internal::scope::{Keyed, Scope, Scopes};
#[cfg(feature = "_embedding")]
pub use nishiki_langs::unstable::Deferrals;
pub use nishiki_langs::unstable::{
    Act, BlankRuns, Captures, CarriedState, Grammar, Lexer, NameCase, RuleSyntax, ScopeName,
};

#[cfg(feature = "_textmate")]
pub mod codegen;
#[cfg(feature = "textmate")]
pub mod grammar;
#[cfg(feature = "_textmate")]
pub mod regex;
