//! Configuration types for [`super`]: [`EmitSpec`] and its enums.

use super::super::starts::BackrefStart;

/// How scope names without the language's trailing `.{suffix}` are named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeNaming {
    /// Drop `.{suffix}` when present; leave other names unchanged.
    Plain,
    /// Strip a trailing `,` first, then drop `.{suffix}` when present (for
    /// PostCSS's comma-suffixed scope name).
    TrimComma,
    /// Drop `.{suffix}` when present; append `"Bare"` to names without it.
    BareSuffix,
    /// Drop `.{suffix}` when present; append `"Bare"` only when a bare scope
    /// collides with a `.{suffix}` scope.
    BareOnClash,
    /// Drop `.{suffix}` when present; otherwise drop `.{alt}` and append
    /// `replacement` (such as `.regexp` → `Re` in Python).
    ReplaceSuffix(&'static str, &'static str),
}

/// Position of `Rule::Root` inside `enum Rule` and `Rule::ALL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleOrder {
    /// Emit `Rule::Root` last, matching
    /// [`super::super::tables::Tables::rules`].
    RootLast,
    /// Emit `Rule::Root` first.
    RootFirst,
}

/// Predicate matching a [`super::super::tables::HandCapture`] to a variant of
/// a hand-written `Nested` enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandMatch {
    /// Match `first_include == Some(target)`.
    Include(&'static str),
    /// Match `first_match == Some(target)`.
    MatchExact(&'static str),
    /// Match `first_match` starting with `prefix`.
    MatchPrefix(&'static str),
}

/// One variant of a hand-written `Nested` enum emitted for
/// [`super::super::tables::CaptureLists::ByHand`] grammars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandNestedVariant {
    /// Variant identifier, such as `"Operators"`.
    pub variant: &'static str,
    /// Single-line doc comment text placed above the variant.
    pub doc: &'static str,
    /// Predicate mapping a [`super::super::tables::HandCapture`] to this
    /// variant.
    pub match_kind: HandMatch,
}

/// How `grammar.rs` represents nested capture rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NestedKind {
    /// No `Nested` type is emitted and `nested` slices stay empty.
    None,
    /// Emit an uninhabited `pub(crate) enum Nested {}` with empty `nested`
    /// slices.
    EmptyEnum,
    /// Emit `nested: &[(group, Rule::...)]` without a `Nested` type alias.
    Rule,
    /// Emit `pub(crate) type Nested = Rule;` and `nested: &[(group,
    /// Rule::...)]`.
    RuleAlias,
    /// Emit a named `pub(crate) enum Nested` whose variants map from
    /// [`super::super::tables::HandCapture`] entries.
    HandEnum {
        /// Variants of `enum Nested`, in declaration order.
        variants: &'static [HandNestedVariant],
        /// Whether to include direct child pattern scopes of matched captures
        /// in `scope.rs`.
        collect_child_scopes: bool,
    },
    /// Emit `pub(crate) enum Nested` wrapping either a local `Rule` or an
    /// included grammar's `Nested` enum (such as SCSS wrapping `Rule` and
    /// `CssNested`).
    RuleOrIncluded {
        /// Doc comment text placed above `enum Nested`.
        doc: &'static str,
        /// Variant wrapping a local rule, such as `"Rule"`.
        rule_variant: &'static str,
        /// Variant wrapping an included grammar's `Nested`, such as `"Css"`.
        included_variant: &'static str,
        /// Included `Nested` type name imported in the header, such as
        /// `"CssNested"`.
        included_type: &'static str,
        /// Predicates mapping included [`super::super::tables::HandCapture`]
        /// entries to variants of `included_type`.
        included_variants: &'static [HandNestedVariant],
    },
}

/// Maps embedding rules to a language-specific `Rule::end_halt` enum or
/// function return value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmitEndHalt {
    /// Return type name of `Rule::end_halt`, such as `"End"`.
    pub ret_type: &'static str,
    /// Fallback expression for rules that embed nothing, such as
    /// `"End::Never"`.
    pub otherwise: &'static str,
    /// `(rule_id, expr)` overrides checked first for embedding rules.
    pub by_rule: &'static [(&'static str, &'static str)],
    /// `(end_regex_parts, expr)` matches for embedding rules with non-empty
    /// `patterns`.
    pub by_end_regex_nonempty: &'static [(&'static [&'static str], &'static str)],
    /// `(end_regex_parts, expr)` matches for embedding rules.
    pub by_end_regex: &'static [(&'static [&'static str], &'static str)],
    /// Emit `Rule::embeds_after_own`.
    pub embeds_after_own: bool,
}

/// Lint attribute placed on `enum Rule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleLint {
    /// No extra lint attribute on `enum Rule`.
    None,
    /// Expect `clippy::enum_variant_names` on `enum Rule`.
    ExpectEnumVariantNames,
}

/// Maps an included external grammar scope to an `embedded!(Engine, feature)`
/// carried state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmbedSpec {
    /// External grammar scope name, such as `"source.c"`.
    pub scope: &'static str,
    /// Target `Language` variant name passed to `embedded!`, such as `"C"`.
    pub engine: &'static str,
    /// Cargo feature string passed to `embedded!`, such as `"lang-c"`.
    pub feature: &'static str,
    /// Optional sibling include required in the same rule's `patterns` list
    /// (such as `"#interpolated_ruby"` for Ruby heredocs).
    pub require_sibling: Option<&'static str>,
}

/// Feature-gated injected patterns (such as Svelte's `$` prefixes in
/// CoffeeScript).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GatedPatterns {
    /// `#[cfg(...)]` attribute guarding the variants, match arms, constant,
    /// and exclusive scope entries.
    pub cfg_attr: &'static str,
    /// Name of the associated `Pattern` array constant, such as `"SVELTE"`.
    pub const_name: &'static str,
    /// Doc comment text for the constant.
    pub const_doc: &'static str,
    /// Pattern ids guarded by `cfg_attr`, in order.
    pub ids: &'static [&'static str],
}

/// Language-specific settings for emitting `scope.rs` and `grammar.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmitSpec {
    /// Language module name, such as `"proto"`.
    pub language: &'static str,
    /// Grammar file name without `.json`, such as `"proto"`.
    pub grammar: &'static str,
    /// Engine type name in `super::engine`, such as `"Proto"`.
    pub engine: &'static str,
    /// Constant prefix in `scope_table!`, `tag::`, and `blank_runs::`, such as
    /// `"PROTO"`.
    pub table: &'static str,
    /// Trailing scope segment dropped from identifiers, such as `"proto"`.
    pub suffix: &'static str,
    /// Identifier assigned to the grammar's root scope, typically `"Source"`.
    pub root_scope: &'static str,
    /// Naming convention for scopes lacking the `.{suffix}` segment.
    pub scope_naming: ScopeNaming,
    /// Position of `Rule::Root` in `enum Rule` and `Rule::ALL`.
    pub rule_order: RuleOrder,
    /// Extra lint attribute placed on `enum Rule`.
    pub rule_lint: RuleLint,
    /// Extra lint attribute placed inside `scope_table!`.
    pub scope_lint: RuleLint,
    /// Emit `Rule::carried_state`.
    pub carried_state: bool,
    /// Emit `Rule::end_halt` (and optional `Rule::embeds_after_own`) when
    /// present.
    pub end_halt: Option<EmitEndHalt>,
    /// Emit `Rule::HAS_WHILE` and `Rule::while_pattern`, treating `Act::While`
    /// rules as `end: None` in `RuleDefinition`.
    pub while_rules: bool,
    /// Attribute placed on `Pattern::ALL`, or `None` to omit `Pattern::ALL`.
    pub pattern_all: Option<&'static str>,
    /// Emit `Pattern::takes_one_blank`.
    pub one_blank: bool,
    /// Nested capture representation emitted in `grammar.rs`.
    pub nested: NestedKind,
    /// External grammar scopes mapped to `embedded!(...)` in `carried_state`.
    pub embeds: &'static [EmbedSpec],
    /// Feature-gated injected patterns, when present.
    pub gated_patterns: Option<GatedPatterns>,
    /// Emit `Pattern::<fn_name>(self) -> Option<<ty>>` mapping included
    /// patterns, such as `("css", "CssPattern")` for SCSS.
    pub included_pattern_fn: Option<(&'static str, &'static str)>,
    /// How backreferences start for [`super::super::starts::start`].
    pub backref_start: BackrefStart,
    /// Writer path recorded in the `@generated` header.
    pub generator: &'static str,
}
