//! Haskell's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Haskell's tables, from `tests/engine/grammars/haskell.json`.
pub(crate) const HASKELL: RuleTables = RuleTables {
    language: "haskell",
    grammar: "haskell",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[],
    split: Split::SharedEnd,
    split_ids: SplitIds::Words,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinWalk,
    externals: &[],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: None,
    heredoc_forms: HeredocForms::Plain,
    included_grammars: &[],
    empty_rules: EmptyRules::Error,
    repo_prefixes: &[],
    base_slots: false,
};
