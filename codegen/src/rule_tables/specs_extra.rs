//! Additional [`EmitSpec`] entries split from [`super::specs`] to keep each
//! spec table under the file-size ceiling.

use nishiki::unstable::codegen::emit::{
    EmbedSpec, EmitEndHalt, EmitSpec, HandMatch, HandNestedVariant, NestedKind, RuleLint,
    RuleOrder, ScopeNaming,
};
use nishiki::unstable::codegen::starts::BackrefStart;

use super::specs::{BASE_EMIT, JSON_PROBE_CFG, Shipped};
use crate::languages;

/// Hand-written nested capture kinds shared by CSS and CSS-included SCSS
/// patterns.
const CSS_NESTED: &[HandNestedVariant] = &[
    HandNestedVariant {
        variant: "Escapes",
        doc: "The escapes of a name.",
        match_kind: HandMatch::Include("#escapes"),
    },
    HandNestedVariant {
        variant: "CommentBlock",
        doc: "A block comment.",
        match_kind: HandMatch::Include("#comment-block"),
    },
];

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
    ret_type: "End",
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
    embeds_after_own: true,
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
    ret_type: "End",
    otherwise: "End::Never",
    by_rule: &[],
    by_end_regex_nonempty: &[(&[r"\n"], "End::Interpolated")],
    by_end_regex: &[
        (&[r"\n"], "End::LineFeed"),
        (&[r"^(?:(=end)\s+(html)|(?==cut))"], "End::PodHtml"),
    ],
    embeds_after_own: false,
};

/// Additional shipped rule-engine languages: CSS, HAML, Perl, PostCSS, and
/// SCSS.
pub(super) const SHIPPED_EXTRA: &[Shipped] = &[
    Shipped {
        tables: languages::css::CSS,
        emit: EmitSpec {
            language: "css",
            grammar: "css",
            engine: "Css",
            table: "CSS",
            suffix: "css",
            rule_lint: RuleLint::ExpectEnumVariantNames,
            scope_lint: RuleLint::ExpectEnumVariantNames,
            nested: NestedKind::HandEnum {
                variants: CSS_NESTED,
                collect_child_scopes: false,
            },
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: languages::haml::HAML,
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
            nested: NestedKind::EmptyEnum,
            embeds: HAML_EMBEDS,
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: languages::perl::PERL,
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
            nested: NestedKind::Rule,
            embeds: PERL_EMBEDS,
            backref_start: BackrefStart::Any,
            ..BASE_EMIT
        },
    },
    Shipped {
        tables: languages::postcss::POSTCSS,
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
        tables: languages::scss::SCSS,
        emit: EmitSpec {
            language: "scss",
            grammar: "scss",
            engine: "Scss",
            table: "SCSS",
            suffix: "scss",
            scope_naming: ScopeNaming::ReplaceSuffix("css", "Css"),
            nested: NestedKind::RuleOrIncluded {
                doc: "What tokenizes a capture group: a local rule or a CSS nested pattern.",
                rule_variant: "Rule",
                included_variant: "Css",
                included_type: "CssNested",
                included_variants: CSS_NESTED,
            },
            included_pattern_fn: Some(("css", "CssPattern")),
            ..BASE_EMIT
        },
    },
];
