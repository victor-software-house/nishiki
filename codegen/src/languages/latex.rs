//! LaTeX's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, IncludedGrammar,
    LonePattern, Reentry, RuleTables, Split, SplitIds,
};

/// LaTeX's tables, from `tests/engine/grammars/latex.json` and `tex.json`.
///
/// Mirrors `oracle/latex-grammar.ts` (`oracle/rule-generator.ts`): walks
/// `text.tex` with the `Tex` prefix, drops unloaded embedded languages before
/// walking captures, and embeds supported code environments.
pub(crate) const LATEX: RuleTables = RuleTables {
    language: "latex",
    grammar: "latex",
    key_spellings: &[],
    capture_lists: CaptureLists::OwnerNamed,
    pattern_names: &[],
    split: Split::None,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinWalk,
    externals: &[
        ("source.asy", External::Missing),
        ("source.asymptote", External::Missing),
        ("source.cpp.embedded.latex", External::Missing),
        ("source.dot", External::Missing),
        ("source.gnuplot", External::Missing),
        ("text.tex.markdown_latex_combined", External::Missing),
        ("source.css", External::Embeds),
        ("source.haskell", External::Embeds),
        ("source.java", External::Embeds),
        ("source.js", External::Embeds),
        ("source.julia", External::Embeds),
        ("source.lua", External::Embeds),
        ("source.python", External::Embeds),
        ("source.r", External::Embeds),
        ("source.ruby", External::Embeds),
        ("source.rust", External::Embeds),
        ("source.scala", External::Embeds),
        ("source.shell", External::Embeds),
        ("source.ts", External::Embeds),
        ("source.yaml", External::Embeds),
        ("text.html.basic", External::Embeds),
        ("text.xml", External::Embeds),
    ],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: None,
    heredoc_forms: HeredocForms::Plain,
    included_grammars: &[IncludedGrammar {
        scope: "text.tex",
        grammar: "tex",
        prefix: "Tex",
        capture_lists: None,
        capture_names: None,
    }],
    empty_rules: EmptyRules::DropsLost,
    repo_prefixes: &[],
    base_slots: false,
};
