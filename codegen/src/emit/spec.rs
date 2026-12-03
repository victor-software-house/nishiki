//! Configuration types for [`super`]: [`EmitSpec`] and its enums.

use std::collections::HashMap;

use nishiki::unstable::codegen::starts::BackrefStart;

/// How scope names without the language's trailing `.{suffix}` are named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScopeNaming {
    /// Drop `.{suffix}` when present; leave other names unchanged.
    Plain,
    /// Strip a trailing `,` first, then drop `.{suffix}` when present (for
    /// PostCSS's comma-suffixed scope name).
    TrimComma,
    /// Drop `.{suffix}` when present; append `"Bare"` to names without it.
    BareSuffix,
    /// Drop any `.`-separated segment equal to `suffix`; append `"Bare"` when
    /// no segment equals `suffix` (for scopes like `comment.block.pascal.one`).
    DropSegment,
    /// Drop `.{suffix}` when present; append `"Bare"` only when a bare scope
    /// collides with a `.{suffix}` scope.
    BareOnClash,
    /// Drop `.{suffix}` when present; otherwise drop `.{alt}` and append
    /// `replacement` (such as `.regexp` → `Re` in Python).
    ReplaceSuffix(&'static str, &'static str),
}

/// Position of `Rule::Root` inside `enum Rule` and `Rule::ALL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuleOrder {
    /// Emit `Rule::Root` last, matching
    /// [`nishiki::unstable::codegen::tables::Tables::rules`].
    RootLast,
    /// Emit `Rule::Root` first.
    RootFirst,
}

/// Predicate matching a [`nishiki::unstable::codegen::tables::HandCapture`] to
/// a variant of a hand-written `Nested` enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HandMatch {
    /// Match `first_include == Some(target)`.
    Include(&'static str),
    /// Match `first_match == Some(target)`.
    MatchExact(&'static str),
    /// Match `first_match` starting with `prefix`.
    MatchPrefix(&'static str),
}

/// One variant of a hand-written `Nested` enum emitted for
/// [`nishiki::unstable::codegen::tables::CaptureLists::ByHand`] grammars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HandNested {
    /// Variant identifier, such as `"Operators"`.
    pub(crate) variant: &'static str,
    /// Single-line doc comment text placed above the variant.
    pub(crate) doc: &'static str,
    /// Predicate mapping a [`nishiki::unstable::codegen::tables::HandCapture`]
    /// to this variant.
    pub(crate) matches: HandMatch,
}

/// How `grammar.rs` represents nested capture rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NestedCaptures {
    /// Emit no `Nested` declaration and keep every `nested` slice empty.
    Omitted,
    /// Emit an uninhabited `pub(crate) enum Nested {}` with empty `nested`
    /// slices.
    Empty,
    /// Emit `nested: &[(group, Rule::...)]` without a `Nested` type alias.
    Rule,
    /// Emit `pub(crate) type Nested = Rule;` and `nested: &[(group,
    /// Rule::...)]`.
    RuleAlias,
    /// Emit a named `pub(crate) enum Nested` whose variants map from
    /// [`nishiki::unstable::codegen::tables::HandCapture`] entries.
    Hand {
        /// Variants of `enum Nested`, in declaration order.
        variants: &'static [HandNested],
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
        /// Included `Nested` enum name imported in the header, such as
        /// `"CssNested"`.
        included_enum: &'static str,
        /// Predicates mapping included
        /// [`nishiki::unstable::codegen::tables::HandCapture`] entries to
        /// variants of `included_enum`.
        included_variants: &'static [HandNested],
    },
}

/// Maps embedding rules to a language-specific `Rule::end_halt` return value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EmitEndHalt {
    /// Return enum or path of `Rule::end_halt`, such as `"End"`.
    pub(crate) returns: &'static str,
    /// Fallback expression for rules that embed nothing, such as
    /// `"End::Never"`.
    pub(crate) otherwise: &'static str,
    /// `(rule_id, expr)` overrides checked first for embedding rules.
    pub(crate) by_rule: &'static [(&'static str, &'static str)],
    /// `(end_regex_parts, expr)` matches for embedding rules with non-empty
    /// `patterns`.
    pub(crate) by_end_regex_nonempty: &'static [(&'static [&'static str], &'static str)],
    /// `(end_regex_parts, expr)` matches for embedding rules.
    pub(crate) by_end_regex: &'static [(&'static [&'static str], &'static str)],
}

/// Scope representation emitted in `scope.rs` and `grammar.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScopeFormat {
    /// Keyed `S` scope table; every scope name is fixed.
    Fixed,
    /// Unkeyed `S` scope table plus `enum Sc { S(S), Group(...) }` for `$n`
    /// dynamic capture scopes.
    Dynamic,
}

/// Lint attribute placed on a generated enum (`Rule` or `S`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EnumLint {
    /// Emit no extra lint attribute.
    None,
    /// Expect `clippy::enum_variant_names` on the generated enum.
    ExpectEnumVariantNames,
}

/// Maps an included external grammar scope to an `embedded!(Engine, feature)`
/// carried state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EmbedSpec {
    /// External grammar scope name, such as `"source.c"`.
    pub(crate) scope: &'static str,
    /// Target `Language` variant name passed to `embedded!`, such as `"C"`.
    pub(crate) engine: &'static str,
    /// Cargo feature string passed to `embedded!`, such as `"lang-c"`.
    pub(crate) feature: &'static str,
    /// Optional sibling include required in the same rule's `patterns` list
    /// (such as `"#interpolated_ruby"` for Ruby heredocs).
    pub(crate) require_sibling: Option<&'static str>,
}

/// How external grammar embeds are resolved and emitted on `Rule`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Embeds {
    /// No external grammar embeds.
    None,
    /// Resolve direct [`nishiki::unstable::codegen::tables::Rule::embed`]
    /// entries.
    Direct {
        /// External grammar scopes mapped to `embedded!(...)`.
        entries: &'static [EmbedSpec],
        /// Emit `Rule::embeds_after_own`.
        after_own: bool,
    },
    /// Resolve direct embeds first, then
    /// [`nishiki::unstable::codegen::tables::Rule::transitive_embed`] entries
    /// (such as ShaderLab's `#hlsl-embedded`).
    Transitive {
        /// External grammar scopes mapped to `embedded!(...)`.
        entries: &'static [EmbedSpec],
        /// Emit `Rule::embeds_after_own`.
        after_own: bool,
    },
}

impl Embeds {
    /// Whether any external grammar embeds are configured.
    #[must_use]
    pub(crate) const fn is_empty(self) -> bool {
        match self {
            Embeds::None => true,
            Embeds::Direct { entries, .. } | Embeds::Transitive { entries, .. } => {
                entries.is_empty()
            }
        }
    }

    /// Whether `Rule::embeds_after_own` should be emitted.
    #[must_use]
    pub(crate) const fn emits_after_own(self) -> bool {
        match self {
            Embeds::None => false,
            Embeds::Direct { after_own, .. } | Embeds::Transitive { after_own, .. } => after_own,
        }
    }
}

/// Feature-gated injected patterns (such as Svelte's `$` prefixes in
/// CoffeeScript).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GatedPatterns {
    /// `#[cfg(...)]` attribute guarding the variants, match arms, constant,
    /// and exclusive scope entries.
    pub(crate) cfg_attr: &'static str,
    /// Name of the associated `Pattern` array constant, such as `"SVELTE"`.
    pub(crate) const_name: &'static str,
    /// Doc comment text for the constant.
    pub(crate) const_doc: &'static str,
    /// Pattern ids guarded by `cfg_attr`, in order.
    pub(crate) ids: &'static [&'static str],
}

/// Language-specific settings for emitting `scope.rs` and `grammar.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EmitSpec {
    /// Language module name, such as `"proto"`.
    pub(crate) language: &'static str,
    /// Grammar file name without `.json`, such as `"proto"`.
    pub(crate) grammar: &'static str,
    /// Engine type name in `super::engine`, such as `"Proto"`.
    pub(crate) engine: &'static str,
    /// Constant prefix in `scope_table!`, `tag::`, and `blank_runs::`, such as
    /// `"PROTO"`.
    pub(crate) table: &'static str,
    /// Trailing scope segment dropped from identifiers, such as `"proto"`.
    pub(crate) suffix: &'static str,
    /// Identifier assigned to the grammar's root scope, typically `"Source"`.
    pub(crate) root_scope: &'static str,
    /// Naming convention for scopes lacking the `.{suffix}` segment.
    pub(crate) scope_naming: ScopeNaming,
    /// Fixed `S` vs dynamic `Sc` scope representation.
    pub(crate) scope_format: ScopeFormat,
    /// Position of `Rule::Root` in `enum Rule` and `Rule::ALL`.
    pub(crate) rule_order: RuleOrder,
    /// Extra lint attribute placed on `enum Rule`.
    pub(crate) rule_lint: EnumLint,
    /// Extra lint attribute placed inside `scope_table!`.
    pub(crate) scope_lint: EnumLint,
    /// Emit `Rule::carried_state`.
    pub(crate) carried_state: bool,
    /// Emit `Rule::end_halt` when present.
    pub(crate) end_halt: Option<EmitEndHalt>,
    /// Emit `Rule::HAS_WHILE` and `Rule::while_pattern`, treating `Act::While`
    /// rules as `end: None` in `RuleDefinition`.
    pub(crate) while_rules: bool,
    /// Attribute placed on `Pattern::ALL`, or `None` to omit `Pattern::ALL`.
    pub(crate) pattern_all: Option<&'static str>,
    /// Emit `Pattern::takes_one_blank`.
    pub(crate) one_blank: bool,
    /// Nested capture representation emitted in `grammar.rs`.
    pub(crate) nested: NestedCaptures,
    /// External grammar embeds mapped to `embedded!(...)` in `carried_state`.
    pub(crate) embeds: Embeds,
    /// Feature-gated injected patterns, when present.
    pub(crate) gated_patterns: Option<GatedPatterns>,
    /// Emit `Pattern::<fn_name>(self) -> Option<<return_enum>>` mapping
    /// included patterns, such as `("css", "CssPattern")` for SCSS.
    pub(crate) included_pattern_fn: Option<(&'static str, &'static str)>,
    /// How backreferences start for
    /// [`nishiki::unstable::codegen::starts::start`].
    pub(crate) backref_start: BackrefStart,
    /// Writer path recorded in the `@generated` header.
    pub(crate) generator: &'static str,
}

/// Optional extra inputs and overrides for [`super::grammar_file_with`].
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct GrammarExtras<'a> {
    /// Additional scope names to register alongside those referenced by
    /// `tables`.
    pub(crate) extra_scopes: &'a [String],
    /// Extra lines emitted after the standard imports and type aliases.
    pub(crate) extra_header: &'a str,
    /// Extra items emitted after `Pattern::definition` and before
    /// `Pattern::start`.
    pub(crate) extra_after_patterns: &'a str,
    /// Optional per-pattern regex overrides used only for `Pattern::start`.
    pub(crate) start_regex_overrides: Option<&'a HashMap<String, String>>,
    /// Optional explicit `(return_type, rule_id -> expr)` table for
    /// `Rule::end_halt`.
    pub(crate) end_halt_overrides: Option<(&'a str, &'a HashMap<String, String>)>,
}
