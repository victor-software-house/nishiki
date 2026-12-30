//! Additional [`EmitSpec`] entries split from [`super::specs`] to keep each
//! spec table under the file-size ceiling.

use nishiki::unstable::codegen::starts::BackrefStart;

use super::specs::{BASE_EMIT, JSON_PROBE_CFG, Shipped};
use crate::{
    emit::{
        EmbedSpec, Embeds, EmitEndHalt, EmitSpec, EnumLint, HandMatch, HandNested, NestedCaptures,
        RuleOrder, ScopeFormat, ScopeNaming, template::NestedEnumTemplate,
    },
    languages::{
        cmake::CMAKE, css::CSS, csv::CSV, cue::CUE, dotenv::DOTENV, git_rebase::GIT_REBASE,
        haml::HAML, haskell::HASKELL,
        hlsl::HLSL, json5::JSON5, kdl::KDL, kotlin::KOTLIN, log::LOG, mermaid::MERMAID, nix::NIX,
        nushell::NUSHELL, pascal::PASCAL, perl::PERL, postcss::POSTCSS, scss::SCSS,
        shaderlab::SHADERLAB, ssh_config::SSH_CONFIG, swift::SWIFT, systemd::SYSTEMD, tsv::TSV,
        zig::ZIG,
    },
};

/// Hand-written nested capture kinds shared by CSS and CSS-included SCSS
/// patterns.
const CSS_NESTED: &[HandNested] = &[
    HandNested {
        variant: "Escapes",
        doc: "The escapes of a name.",
        matches: HandMatch::Include("#escapes"),
    },
    HandNested {
        variant: "CommentBlock",
        doc: "A block comment.",
        matches: HandMatch::Include("#comment-block"),
    },
];

/// Hand-written nested capture kinds for Kotlin.
const KOTLIN_NESTED: &[HandNested] = &[HandNested {
    variant: "TypeParameter",
    doc: "A name and the `in` and `out` words the grammar names as type parameters.",
    matches: HandMatch::Include("#type-parameter"),
}];

/// Embedded languages handled by HAML filters and inline Ruby.
const HAML_EMBEDS: &[EmbedSpec] = &[
    EmbedSpec {
        scope: "source.ruby",
        engine: "Ruby",
        feature: "lang-ruby",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.js",
        engine: "JavaScript",
        feature: "lang-javascript",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.css",
        engine: "Css",
        feature: "lang-css",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.sass",
        engine: "Sass",
        feature: "lang-sass",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.coffee",
        engine: "CoffeeScript",
        feature: "lang-coffee",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "text.html.markdown",
        engine: "Markdown",
        feature: "lang-markdown",
        require_sibling: None,
    },
];

/// `Rule::end_halt` mapping for HAML.
const HAML_END_HALTS: EmitEndHalt = EmitEndHalt {
    returns: "End",
    otherwise: "End::Never",
    by_rule: &[
        ("Rubyline", "End::RubyLine"),
        ("TagAt3", "End::Attributes"),
        ("TagAt5", "End::Object"),
        ("InterpolatedRubyAt1", "End::Interpolation"),
        ("NestCurlyAndSelf", "End::Curly"),
    ],
    by_end_regex_nonempty: &[],
    by_end_regex: &[
        (&[r"(?=^(?!\1\s+|$\n*))"], "End::Filter(Filter::Unindented)"),
        (&[r"(?=^(?=\1\s+|$\n*))"], "End::Filter(Filter::Indented)"),
        (
            &[r"(?=(?m:(?<=\n)", r"(?!\1\s+|$\n*)))"],
            "End::Filter(Filter::AfterLineFeed)",
        ),
    ],
};

/// Embedded languages handled by Perl heredocs and POD HTML blocks.
const PERL_EMBEDS: &[EmbedSpec] = &[
    EmbedSpec {
        scope: "text.html.basic",
        engine: "Html",
        feature: "lang-html",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "text.xml",
        engine: "Xml",
        feature: "lang-xml",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.sql",
        engine: "Sql",
        feature: "lang-sql",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.js",
        engine: "JavaScript",
        feature: "lang-javascript",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.css",
        engine: "Css",
        feature: "lang-css",
        require_sibling: None,
    },
];

/// `Rule::end_halt` mapping for Perl.
const PERL_END_HALTS: EmitEndHalt = EmitEndHalt {
    returns: "End",
    otherwise: "End::Never",
    by_rule: &[],
    by_end_regex_nonempty: &[(&[r"\n"], "End::Interpolated")],
    by_end_regex: &[
        (&[r"\n"], "End::LineFeed"),
        (&[r"^(?:(=end)\s+(html)|(?==cut))"], "End::PodHtml"),
    ],
};

/// Embedded language handled by ShaderLab `CGPROGRAM` / `HLSLPROGRAM` blocks.
const SHADERLAB_EMBEDS: &[EmbedSpec] = &[EmbedSpec {
    scope: "source.hlsl",
    engine: "Hlsl",
    feature: "lang-hlsl",
    require_sibling: None,
}];

/// Additional shipped rule-engine languages: CSS, HAML, Perl, PostCSS, and
/// SCSS.
pub(super) const SHIPPED_EXTRA: &[Shipped] = &[
    Shipped {
        tables: CSS,
        emit: EmitSpec {
            language: "css",
            grammar: "css",
            engine: "Css",
            table: "CSS",
            suffix: "css",
            rule_lint: EnumLint::ExpectEnumVariantNames,
            scope_lint: EnumLint::ExpectEnumVariantNames,
            nested: NestedCaptures::Hand {
                variants: CSS_NESTED,
                collect_child_scopes: false,
            },
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: HAML,
        emit: EmitSpec {
            language: "haml",
            grammar: "haml",
            engine: "Haml",
            table: "HAML",
            suffix: "haml",
            root_scope: "Text",
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            end_halt: Some(HAML_END_HALTS),
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Empty,
            embeds: Embeds::Direct {
                entries: HAML_EMBEDS,
                after_own: true,
            },
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: PERL,
        emit: EmitSpec {
            language: "perl",
            grammar: "perl",
            engine: "Perl",
            table: "PERL",
            suffix: "perl",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            end_halt: Some(PERL_END_HALTS),
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Rule,
            embeds: Embeds::Direct {
                entries: PERL_EMBEDS,
                after_own: false,
            },
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: POSTCSS,
        emit: EmitSpec {
            language: "postcss",
            grammar: "postcss",
            engine: "PostCss",
            table: "POSTCSS",
            suffix: "postcss",
            scope_naming: ScopeNaming::TrimComma,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            one_blank: true,
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: SCSS,
        emit: EmitSpec {
            language: "scss",
            grammar: "scss",
            engine: "Scss",
            table: "SCSS",
            suffix: "scss",
            scope_naming: ScopeNaming::ReplaceSuffix("css", "Css"),
            nested: NestedCaptures::RuleOrIncluded {
                nested_enum: NestedEnumTemplate {
                    doc: "What tokenizes a capture group: a local rule or a CSS nested pattern.",
                    rule_variant: "Rule",
                    included_variant: "Css",
                    included_enum: "CssNested",
                },
                included_variants: CSS_NESTED,
            },
            included_pattern_fn: Some(("css", "CssPattern")),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: CMAKE,
        emit: EmitSpec {
            language: "cmake",
            grammar: "cmake",
            engine: "CMake",
            table: "CMAKE",
            suffix: "cmake",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            nested: NestedCaptures::Empty,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: HLSL,
        emit: EmitSpec {
            language: "hlsl",
            grammar: "hlsl",
            engine: "Hlsl",
            table: "HLSL",
            suffix: "hlsl",
            scope_naming: ScopeNaming::DropSegment,
            rule_order: RuleOrder::RootFirst,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Empty,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: CSV,
        emit: EmitSpec {
            language: "csv",
            grammar: "csv",
            engine: "Csv",
            table: "CSV",
            suffix: "csv",
            root_scope: "Text",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: CUE,
        emit: EmitSpec {
            language: "cue",
            grammar: "cue",
            engine: "Cue",
            table: "CUE",
            suffix: "cue",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: DOTENV,
        emit: EmitSpec {
            language: "dotenv",
            grammar: "dotenv",
            engine: "Dotenv",
            table: "DOTENV",
            suffix: "dotenv",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::RuleAlias,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: GIT_REBASE,
        emit: EmitSpec {
            language: "git_rebase",
            grammar: "git-rebase",
            engine: "GitRebase",
            table: "GIT_REBASE",
            suffix: "git-rebase",
            root_scope: "Text",
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::RuleAlias,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: JSON5,
        emit: EmitSpec {
            language: "json5",
            grammar: "json5",
            engine: "Json5",
            table: "JSON5",
            suffix: "json5",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: KDL,
        emit: EmitSpec {
            language: "kdl",
            grammar: "kdl",
            engine: "Kdl",
            table: "KDL",
            suffix: "kdl",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: LOG,
        emit: EmitSpec {
            language: "log",
            grammar: "log",
            engine: "Log",
            table: "LOG",
            suffix: "log",
            root_scope: "Text",
            scope_naming: ScopeNaming::TrimComma,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: TSV,
        emit: EmitSpec {
            language: "tsv",
            grammar: "tsv",
            engine: "Tsv",
            table: "TSV",
            suffix: "tsv",
            root_scope: "Text",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: NIX,
        emit: EmitSpec {
            language: "nix",
            grammar: "nix",
            engine: "Nix",
            table: "NIX",
            suffix: "nix",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: NUSHELL,
        emit: EmitSpec {
            language: "nushell",
            grammar: "nushell",
            engine: "Nushell",
            table: "NUSHELL",
            suffix: "nushell",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Rule,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: PASCAL,
        emit: EmitSpec {
            language: "pascal",
            grammar: "pascal",
            engine: "Pascal",
            table: "PASCAL",
            suffix: "pascal",
            scope_naming: ScopeNaming::DropSegment,
            rule_order: RuleOrder::RootFirst,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Empty,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: SHADERLAB,
        emit: EmitSpec {
            language: "shaderlab",
            grammar: "shaderlab",
            engine: "ShaderLab",
            table: "SHADERLAB",
            suffix: "shaderlab",
            scope_naming: ScopeNaming::DropSegment,
            rule_order: RuleOrder::RootFirst,
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::Empty,
            embeds: Embeds::Transitive {
                entries: SHADERLAB_EMBEDS,
                after_own: true,
            },
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: SSH_CONFIG,
        emit: EmitSpec {
            language: "ssh_config",
            grammar: "ssh-config",
            engine: "SshConfig",
            table: "SSH_CONFIG",
            suffix: "ssh-config",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            one_blank: true,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: SYSTEMD,
        emit: EmitSpec {
            language: "systemd",
            grammar: "systemd",
            engine: "Systemd",
            table: "SYSTEMD",
            suffix: "systemd",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: ZIG,
        emit: EmitSpec {
            language: "zig",
            grammar: "zig",
            engine: "Zig",
            table: "ZIG",
            suffix: "zig",
            carried_state: true,
            pattern_all: Some(JSON_PROBE_CFG),
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: HASKELL,
        emit: EmitSpec {
            language: "haskell",
            grammar: "haskell",
            engine: "Haskell",
            table: "HASKELL",
            suffix: "haskell",
            scope_format: ScopeFormat::Dynamic,
            backref_start: BackrefStart::Any,
            rule_order: RuleOrder::RootFirst,
            nested: NestedCaptures::RuleAlias,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: KOTLIN,
        emit: EmitSpec {
            language: "kotlin",
            grammar: "kotlin",
            engine: "Kotlin",
            table: "KOTLIN",
            suffix: "kotlin",
            nested: NestedCaptures::Hand {
                variants: KOTLIN_NESTED,
                collect_child_scopes: false,
            },
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: MERMAID,
        emit: EmitSpec {
            language: "mermaid",
            grammar: "mermaid",
            engine: "Mermaid",
            table: "MERMAID",
            suffix: "mermaid",
            scope_naming: ScopeNaming::BareSuffix,
            rule_order: RuleOrder::RootFirst,
            pattern_all: Some(JSON_PROBE_CFG),
            one_blank: true,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: SWIFT,
        emit: EmitSpec {
            language: "swift",
            grammar: "swift",
            engine: "Swift",
            table: "SWIFT",
            suffix: "swift",
            rule_order: RuleOrder::RootLast,
            pattern_all: Some(JSON_PROBE_CFG),
            nested: NestedCaptures::RuleAlias,
            ..BASE_EMIT
        },
    },
];
