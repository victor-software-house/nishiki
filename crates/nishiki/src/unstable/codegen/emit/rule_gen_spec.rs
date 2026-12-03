//! Configuration types for the shared `rule_gen` emitter (`tex`, `latex`,
//! `matlab`, `objective_c`, and `objective_cpp`).

use super::super::starts::BackrefStart;
use super::spec::EmbedSpec;

/// Maps each embedding rule's end regex (written as one or more literal
/// fragments joined in order) to a `rules::FnHalt` function path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndHalts {
    /// `(end_regex_parts, fn_path)` pairs for every embedding rule.
    pub by: &'static [(&'static [&'static str], &'static str)],
    /// Fallback `rules::FnHalt` path for rules that embed nothing.
    pub otherwise: &'static str,
}

/// Shared `Rx` enum from a base grammar (such as `crate::tex::grammar::Rx` in
/// LaTeX or `crate::objective_c::Rx` in Objective-C++).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedRxSpec {
    /// Rust import path aliased as `SharedRx`, such as
    /// `"crate::tex::grammar::Rx"`.
    pub path: &'static str,
    /// Language module name of the shared grammar, such as `"tex"` or
    /// `"objective_c"`.
    pub language: &'static str,
}

/// Settings for emitting a `rule_gen`-family language's `scope.rs` and
/// `grammar.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleGenSpec {
    /// Language module name, such as `"tex"`.
    pub language: &'static str,
    /// Grammar file name without `.json`, such as `"objective-c"`.
    pub grammar: &'static str,
    /// Engine type name in `super::engine`, such as `"Tex"`.
    pub engine: &'static str,
    /// Constant prefix in `scope_table!`, `tag::`, and `blank_runs::`, such as
    /// `"TEX"`.
    pub table: &'static str,
    /// Trailing scope segment dropped from identifiers, such as `"tex"`.
    pub suffix: &'static str,
    /// Scope names containing `$N` kept as literal fixed scopes (not
    /// `Sc::Group`).
    pub literal_scopes: &'static [&'static str],
    /// External grammar scopes mapped to `rules::embedded!(...)`.
    pub embeds: &'static [EmbedSpec],
    /// Optional `Rule::end_halt` mapping for embedding rules.
    pub end_halts: Option<EndHalts>,
    /// Optional `(end_regex, group)` override for raw-string delimiters whose
    /// end repeats two alternative begin groups (Objective-C++).
    pub raw_delimiter: Option<(&'static str, u8)>,
    /// Optional shared `Rx` enum from a base language.
    pub shared_rx: Option<SharedRxSpec>,
    /// Emit `Pattern::takes_one_blank`.
    pub one_blank: bool,
    /// How backreferences start for [`super::super::starts::start`].
    pub backref_start: BackrefStart,
    /// Writer path recorded in the `@generated` header.
    pub generator: &'static str,
}
