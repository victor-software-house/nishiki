//! Objective-C's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Objective-C's tables, from `tests/engine/grammars/objective-c.json`.
///
/// Mirrors `oracle/objective-c-grammar.ts` (`oracle/rule-generator.ts`):
/// prefixes entries of `c_lang`'s repository with `C` and appends the `Base`
/// slot pattern when rules include `$base`.
pub(crate) const OBJECTIVE_C: RuleTables = RuleTables {
    language: "objective_c",
    grammar: "objective-c",
    key_spellings: &[],
    capture_lists: CaptureLists::OwnerNamed,
    pattern_names: &[],
    split: Split::None,
    split_ids: SplitIds::Positions,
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
    empty_rules: EmptyRules::DropsLost,
    repo_prefixes: &[("CLang", "C")],
    base_slots: true,
};
