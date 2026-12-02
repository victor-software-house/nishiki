//! SCSS's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, IncludedGrammar,
    LonePattern, Reentry, RuleTables, Split, SplitIds,
};

/// SCSS's tables, from `tests/engine/grammars/scss.json` and `css.json`.
///
/// Includes `source.css#…` entries with the `Css` prefix (using CSS's own
/// capture-name split and capture-list modes) and drops rules whose patterns
/// include only the unbundled `source.sassdoc` grammar.
pub(crate) const SCSS: RuleTables = RuleTables {
    language: "scss",
    grammar: "scss",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[],
    split: Split::KeepsGroup,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinRule,
    externals: &[("source.sassdoc", External::Missing)],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: None,
    heredoc_forms: HeredocForms::Plain,
    included_grammars: &[IncludedGrammar {
        scope: "source.css",
        grammar: "css",
        prefix: "Css",
        capture_lists: Some(CaptureLists::ByHand),
        capture_names: Some(CaptureNames::SplitsOptionalGroup),
    }],
    empty_rules: EmptyRules::Error,
    repo_prefixes: &[],
    base_slots: false,
};
