//! Per-language [`EmitSpec`] registry for Rust-generated `scope.rs` and
//! `grammar.rs` files.

use indoc::indoc;
use nishiki::unstable::codegen::starts::BackrefStart;
use nishiki::unstable::codegen::tables::RuleTables;

use crate::emit::{
    EmbedSpec, Embeds, EmitSpec, EnumLint, GatedPatterns, HandMatch, HandNested, NestedCaptures,
    RuleOrder, ScopeFormat, ScopeNaming,
};
use crate::languages::bat::BAT;
use crate::languages::coffee::COFFEE;
use crate::languages::common_lisp::COMMON_LISP;
use crate::languages::dart::DART;
use crate::languages::elixir::ELIXIR;
use crate::languages::gdscript::GDSCRIPT;
use crate::languages::go::GO;
use crate::languages::java::JAVA;
use crate::languages::jinja::JINJA;
use crate::languages::less::LESS;
use crate::languages::lua::LUA;
use crate::languages::powershell::POWERSHELL;
use crate::languages::proto::PROTO;
use crate::languages::python::PYTHON;
use crate::languages::r::R;
use crate::languages::ruby::RUBY;
use crate::languages::sass::SASS;
use crate::languages::scala::SCALA;
use crate::languages::vb::VB;

/// Generator header recorded in every Rust-emitted `scope.rs` and `grammar.rs`.
pub(super) const GENERATOR: &str = "codegen/src/catalog.rs";

/// Attribute guarding `Pattern::ALL` when the matcher probe uses JSON.
pub(super) const JSON_PROBE_CFG: &str = r#"#[cfg(all(test, feature = "json"))]"#;

/// Attribute guarding Svelte-injected CoffeeScript patterns and scopes.
const COFFEE_SVELTE_CFG: &str = r#"#[cfg(any(feature = "lang-svelte", feature = "_textmate"))]"#;

/// Attribute guarding CoffeeScript's `Pattern::ALL` probe array.
const COFFEE_ALL_CFG: &str = indoc!(
    r#"
        #[cfg(all(
            test,
            feature = "json",
            any(feature = "lang-svelte", feature = "_textmate")
        ))]
    "#
);

/// Hand-written nested capture kinds for Java.
const JAVA_NESTED: &[HandNested] = &[
    HandNested {
        variant: "TypeChain",
        doc: "A name, dots and the names after them: types and their packages.",
        matches: HandMatch::MatchExact("[A-Z_a-z]\\w*"),
    },
    HandNested {
        variant: "Modifiers",
        doc: "The storage modifiers.",
        matches: HandMatch::Include("#storage-modifiers"),
    },
    HandNested {
        variant: "Generics",
        doc: "A generic's angle brackets and the names between them.",
        matches: HandMatch::Include("#generics"),
    },
];

/// Hand-written nested capture kinds for Scala.
const SCALA_NESTED: &[HandNested] = &[
    HandNested {
        variant: "Operators",
        doc: "A run of two or more operator characters.",
        matches: HandMatch::MatchExact("(\\|\\||&&)"),
    },
    HandNested {
        variant: "Operator",
        doc: "One operator character: logical, arithmetic, comparison or other.",
        matches: HandMatch::MatchExact("(!)"),
    },
    HandNested {
        variant: "UsingName",
        doc: "The name after a `//> using` directive: names and dots.",
        matches: HandMatch::MatchPrefix("[A-Z\\p{Lt}\\p{Lu}]"),
    },
];

/// Embedded languages handled by Elixir (`~H` / `~L` HTML sigils).
const ELIXIR_EMBEDS: &[EmbedSpec] = &[EmbedSpec {
    scope: "text.html.basic",
    engine: "Html",
    feature: "lang-html",
    require_sibling: None,
}];

/// Embedded languages handled by Lua (`ffi.cdef`).
const LUA_EMBEDS: &[EmbedSpec] = &[EmbedSpec {
    scope: "source.c",
    engine: "C",
    feature: "lang-c",
    require_sibling: None,
}];

/// Embedded languages handled by Ruby heredocs.
const RUBY_EMBEDS: &[EmbedSpec] = &[
    EmbedSpec {
        scope: "source.sql",
        engine: "Sql",
        feature: "lang-sql",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.graphql",
        engine: "GraphQl",
        feature: "lang-graphql",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.css",
        engine: "Css",
        feature: "lang-css",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.shell",
        engine: "Shell",
        feature: "lang-shell",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.c",
        engine: "C",
        feature: "lang-c",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.js",
        engine: "JavaScript",
        feature: "lang-javascript",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.cpp",
        engine: "Cpp",
        feature: "lang-cpp",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.lua",
        engine: "Lua",
        feature: "lang-lua",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "text.html.basic",
        engine: "Html",
        feature: "lang-html",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "text.xml",
        engine: "Xml",
        feature: "lang-xml",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "text.haml",
        engine: "Haml",
        feature: "lang-haml",
        require_sibling: Some("#interpolated_ruby"),
    },
    EmbedSpec {
        scope: "source.yaml",
        engine: "Yaml",
        feature: "lang-yaml",
        require_sibling: Some("#interpolated_ruby"),
    },
];

/// Base [`EmitSpec`] defaults shared across standard rule-engine languages.
pub(super) const BASE_EMIT: EmitSpec = EmitSpec {
    language: "",
    grammar: "",
    engine: "",
    table: "",
    suffix: "",
    root_scope: "Source",
    scope_naming: ScopeNaming::Plain,
    scope_format: ScopeFormat::Fixed,
    rule_order: RuleOrder::RootLast,
    rule_lint: EnumLint::None,
    scope_lint: EnumLint::None,
    carried_state: false,
    end_halt: None,
    while_rules: false,
    pattern_all: None,
    one_blank: false,
    nested: NestedCaptures::Omitted,
    embeds: Embeds::None,
    gated_patterns: None,
    included_pattern_fn: None,
    backref_start: BackrefStart::Quote,
    generator: GENERATOR,
};

/// One migrated language whose `scope.rs` and `grammar.rs` codegen writes.
#[derive(Clone, Copy)]
pub(super) struct Shipped {
    /// Table-flattening description.
    pub(super) tables: RuleTables,
    /// File-emission metadata.
    pub(super) emit: EmitSpec,
}

/// Languages whose `scope.rs` and `grammar.rs` codegen writes directly.
pub(super) const SHIPPED: &[Shipped] = &[
    Shipped {
        tables: BAT,
        emit: EmitSpec {
            language: "bat",
            grammar: "bat",
            engine: "Bat",
            table: "BAT",
            suffix: "batchfile",
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: COFFEE,
        emit: EmitSpec {
            language: "coffee",
            grammar: "coffee",
            engine: "Coffee",
            table: "COFFEE",
            suffix: "coffee",
            pattern_all: Some(COFFEE_ALL_CFG),
            one_blank: true,
            nested: NestedCaptures::RuleAlias,
            gated_patterns: Some(GatedPatterns {
                cfg_attr: COFFEE_SVELTE_CFG,
                const_name: "SVELTE",
                const_doc: "Svelte's `$` prefixes injected into embedded CoffeeScript.",
                ids: &["SvelteVariable", "SvelteProps"],
            }),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: COMMON_LISP,
        emit: EmitSpec {
            language: "common_lisp",
            grammar: "common-lisp",
            engine: "CommonLisp",
            table: "COMMON_LISP",
            suffix: "commonlisp",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::RuleAlias,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: DART,
        emit: EmitSpec {
            language: "dart",
            grammar: "dart",
            engine: "Dart",
            table: "DART",
            suffix: "dart",
            rule_order: RuleOrder::RootFirst,
            nested: NestedCaptures::RuleAlias,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: ELIXIR,
        emit: EmitSpec {
            language: "elixir",
            grammar: "elixir",
            engine: "Elixir",
            table: "ELIXIR",
            suffix: "elixir",
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            one_blank: true,
            embeds: Embeds::Direct {
                entries: ELIXIR_EMBEDS,
                after_own: false,
            },
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: GDSCRIPT,
        emit: EmitSpec {
            language: "gdscript",
            grammar: "gdscript",
            engine: "Gdscript",
            table: "GDSCRIPT",
            suffix: "gdscript",
            scope_naming: ScopeNaming::BareOnClash,
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: GO,
        emit: EmitSpec {
            language: "go",
            grammar: "go",
            engine: "Go",
            table: "GO",
            suffix: "go",
            nested: NestedCaptures::RuleAlias,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: JAVA,
        emit: EmitSpec {
            language: "java",
            grammar: "java",
            engine: "Java",
            table: "JAVA",
            suffix: "java",
            nested: NestedCaptures::Hand {
                variants: JAVA_NESTED,
                collect_child_scopes: false,
            },
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: JINJA,
        emit: EmitSpec {
            language: "jinja",
            grammar: "jinja",
            engine: "Jinja",
            table: "JINJA",
            suffix: "jinja",
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: LESS,
        emit: EmitSpec {
            language: "less",
            grammar: "less",
            engine: "Less",
            table: "LESS",
            suffix: "less",
            root_scope: "SourceCss",
            rule_lint: EnumLint::ExpectEnumVariantNames,
            nested: NestedCaptures::Rule,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: LUA,
        emit: EmitSpec {
            language: "lua",
            grammar: "lua",
            engine: "Lua",
            table: "LUA",
            suffix: "lua",
            carried_state: true,
            pattern_all: Some("#[cfg(test)]"),
            embeds: Embeds::Direct {
                entries: LUA_EMBEDS,
                after_own: false,
            },
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: POWERSHELL,
        emit: EmitSpec {
            language: "powershell",
            grammar: "powershell",
            engine: "PowerShell",
            table: "POWERSHELL",
            suffix: "powershell",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            nested: NestedCaptures::Empty,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: PROTO,
        emit: EmitSpec {
            language: "proto",
            grammar: "proto",
            engine: "Proto",
            table: "PROTO",
            suffix: "proto",
            carried_state: true,
            pattern_all: Some("#[cfg(test)]"),
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: PYTHON,
        emit: EmitSpec {
            language: "python",
            grammar: "python",
            engine: "Python",
            table: "PYTHON",
            suffix: "python",
            scope_naming: ScopeNaming::ReplaceSuffix("regexp", "Re"),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: R,
        emit: EmitSpec {
            language: "r",
            grammar: "r",
            engine: "R",
            table: "R",
            suffix: "r",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Rule,
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: RUBY,
        emit: EmitSpec {
            language: "ruby",
            grammar: "ruby",
            engine: "Ruby",
            table: "RUBY",
            suffix: "ruby",
            carried_state: true,
            while_rules: true,
            nested: NestedCaptures::RuleAlias,
            embeds: Embeds::Direct {
                entries: RUBY_EMBEDS,
                after_own: false,
            },
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: SASS,
        emit: EmitSpec {
            language: "sass",
            grammar: "sass",
            engine: "Sass",
            table: "SASS",
            suffix: "sass",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            one_blank: true,
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: SCALA,
        emit: EmitSpec {
            language: "scala",
            grammar: "scala",
            engine: "Scala",
            table: "SCALA",
            suffix: "scala",
            one_blank: true,
            nested: NestedCaptures::Hand {
                variants: SCALA_NESTED,
                collect_child_scopes: true,
            },
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: VB,
        emit: EmitSpec {
            language: "vb",
            grammar: "vb",
            engine: "Vb",
            table: "VB",
            suffix: "asp",
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
];
