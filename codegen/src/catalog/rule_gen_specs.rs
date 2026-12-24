//! Per-language [`RuleGenSpec`] registry for the five `rule-generator`
//! languages: TeX, LaTeX, MATLAB, Objective-C, and Objective-C++.

use nishiki::unstable::codegen::starts::BackrefStart;
use nishiki::unstable::codegen::tables::RuleTables;

use super::specs::GENERATOR;
use crate::emit::{EmbedSpec, EndHalts, RuleGenSpec, SharedRxSpec};
use crate::languages::latex::LATEX;
use crate::languages::matlab::MATLAB;
use crate::languages::objective_c::OBJECTIVE_C;
use crate::languages::objective_cpp::OBJECTIVE_CPP;
use crate::languages::tex::TEX;

/// Embedded language for TeX (`\Sexpr{...}` in math -> R).
const TEX_EMBEDS: &[EmbedSpec] = &[EmbedSpec {
    scope: "source.r",
    engine: "R",
    feature: "lang-r",
    require_sibling: None,
}];

/// `Rule::end_halt` mapping for TeX.
const TEX_END_HALTS: EndHalts = EndHalts {
    by: &[(&["(?=})"], "super::engine::closes_brace")],
    otherwise: "super::engine::never",
};

/// Embedded languages handled by LaTeX code environments.
const LATEX_EMBEDS: &[EmbedSpec] = &[
    EmbedSpec {
        scope: "source.css",
        engine: "Css",
        feature: "lang-css",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.haskell",
        engine: "Haskell",
        feature: "lang-haskell",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.java",
        engine: "Java",
        feature: "lang-java",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.js",
        engine: "JavaScript",
        feature: "lang-javascript",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.julia",
        engine: "Julia",
        feature: "lang-julia",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.lua",
        engine: "Lua",
        feature: "lang-lua",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.python",
        engine: "Python",
        feature: "lang-python",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.r",
        engine: "R",
        feature: "lang-r",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.ruby",
        engine: "Ruby",
        feature: "lang-ruby",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.rust",
        engine: "Rust",
        feature: "lang-rust",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.scala",
        engine: "Scala",
        feature: "lang-scala",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.shell",
        engine: "Shell",
        feature: "lang-shell",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.ts",
        engine: "TypeScript",
        feature: "lang-typescript",
        require_sibling: None,
    },
    EmbedSpec {
        scope: "source.yaml",
        engine: "Yaml",
        feature: "lang-yaml",
        require_sibling: None,
    },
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
];

/// `Rule::end_halt` mapping for LaTeX.
const LATEX_END_HALTS: EndHalts = EndHalts {
    by: &[
        (
            &[r"^\s*(?=\\end\{(?:minted|lstlisting|pyglist)})"],
            "super::engine::closes_listing",
        ),
        (
            &[
                r"^\s*(?=\\end\{(?:RobExt)?",
                r"(?:CacheMeCode|PlaceholderPathFromCode\*?|",
                r"PlaceholderFromCode\*?|SetPlaceholderCode\*?)})",
            ],
            "super::engine::closes_cache",
        ),
        (
            &[r"^\s*(?=\\end\{hscode\*?})"],
            "super::engine::closes_hscode",
        ),
        (
            &[r"^\s*(?=\\end\{java(?:code|verbatim|block|concode|console|converbatim)\*?})"],
            "super::engine::closes_java",
        ),
        (
            &[r"^\s*(?=\\end\{jl(?:code|verbatim|block|concode|console|converbatim)\*?})"],
            "super::engine::closes_jl",
        ),
        (
            &[r"^\s*(?=\\end\{julia(?:code|verbatim|block|concode|console|converbatim)\*?})"],
            "super::engine::closes_julia",
        ),
        (
            &[r"^\s*(?=\\end\{lua(?:code|draw)\*?})"],
            "super::engine::closes_lua",
        ),
        (
            &[r"^\s*(?=\\end\{py(?:code|verbatim|block|concode|console|converbatim)\*?})"],
            "super::engine::closes_py",
        ),
        (
            &[r"^\s*(?=\\end\{pylab(?:code|verbatim|block|concode|console|converbatim)\*?})"],
            "super::engine::closes_pylab",
        ),
        (
            &[
                r"^\s*(?=\\end\{(?:sageblock|sagesilent|sageverbatim|",
                r"sageexample|sagecommandline|pythonq??|pythonrepl)\*?})",
            ],
            "super::engine::closes_sage",
        ),
        (
            &[r"^\s*(?=\\end\{scalacode\*?})"],
            "super::engine::closes_scalacode",
        ),
        (
            &[r"^\s*(?=\\end\{sympy(?:code|verbatim|block|concode|console|converbatim)\*?})"],
            "super::engine::closes_sympy",
        ),
        (&["}"], "super::engine::closes_brace"),
        (&["(?=})"], "super::engine::closes_brace"),
    ],
    otherwise: "super::engine::never",
};

/// One `rule_gen`-family language written by Rust codegen.
#[derive(Clone, Copy)]
pub(super) struct RuleGenShipped {
    /// Table-flattening description.
    pub(super) tables: RuleTables,
    /// `rule_gen` emission settings.
    pub(super) emit: RuleGenSpec,
}

/// The five `rule-generator` languages migrated to Rust codegen.
pub(super) const RULE_GEN_SHIPPED: &[RuleGenShipped] = &[
    RuleGenShipped {
        tables: TEX,
        emit: RuleGenSpec {
            language: "tex",
            grammar: "tex",
            engine: "Tex",
            table: "TEX",
            suffix: "tex",
            literal_scopes: &[],
            embeds: TEX_EMBEDS,
            end_halts: Some(TEX_END_HALTS),
            raw_delimiter: None,
            shared_rx: None,
            one_blank: false,
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
    RuleGenShipped {
        tables: LATEX,
        emit: RuleGenSpec {
            language: "latex",
            grammar: "latex",
            engine: "Latex",
            table: "LATEX",
            suffix: "latex",
            literal_scopes: &[],
            embeds: LATEX_EMBEDS,
            end_halts: Some(LATEX_END_HALTS),
            raw_delimiter: None,
            shared_rx: Some(SharedRxSpec {
                path: "crate::tex::grammar::Rx",
                language: "tex",
            }),
            one_blank: false,
            backref_start: BackrefStart::Any,
            generator: GENERATOR,
        },
    },
    RuleGenShipped {
        tables: MATLAB,
        emit: RuleGenSpec {
            language: "matlab",
            grammar: "matlab",
            engine: "Matlab",
            table: "MATLAB",
            suffix: "matlab",
            literal_scopes: &[],
            embeds: &[],
            end_halts: None,
            raw_delimiter: None,
            shared_rx: None,
            one_blank: true,
            backref_start: BackrefStart::Quote,
            generator: GENERATOR,
        },
    },
    RuleGenShipped {
        tables: OBJECTIVE_C,
        emit: RuleGenSpec {
            language: "objective_c",
            grammar: "objective-c",
            engine: "ObjectiveC",
            table: "OBJECTIVE_C",
            suffix: "objc",
            literal_scopes: &[],
            embeds: &[],
            end_halts: None,
            raw_delimiter: None,
            shared_rx: None,
            one_blank: false,
            backref_start: BackrefStart::Quote,
            generator: GENERATOR,
        },
    },
    RuleGenShipped {
        tables: OBJECTIVE_CPP,
        emit: RuleGenSpec {
            language: "objective_cpp",
            grammar: "objective-cpp",
            engine: "ObjectiveCpp",
            table: "OBJECTIVE_CPP",
            suffix: "objcpp",
            literal_scopes: &["keyword.control.namespace.$2.objcpp"],
            embeds: &[],
            end_halts: None,
            raw_delimiter: Some((r#"\)\2(\3)""#, 4)),
            shared_rx: Some(SharedRxSpec {
                path: "crate::objective_c::Rx",
                language: "objective_c",
            }),
            one_blank: false,
            backref_start: BackrefStart::Quote,
            generator: GENERATOR,
        },
    },
];
