//! Java's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Java's tables, from `tests/engine/grammars/java.json`.
pub(crate) const JAVA: RuleTables = RuleTables {
    language: "java",
    grammar: "java",
    key_spellings: &[("charecter", "character")],
    capture_lists: CaptureLists::ByHand,
    pattern_names: &[],
    split: Split::DropsGroup,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinRule,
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
