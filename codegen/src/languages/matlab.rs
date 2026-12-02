//! MATLAB's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// MATLAB's tables, from `tests/engine/grammars/matlab.json`.
///
/// Mirrors `oracle/matlab-grammar.ts` (`oracle/rule-generator.ts`): skips the
/// unresolved `#block_keywords` include, uses owner-named capture rules, and
/// keeps `$n` unsplit.
pub(crate) const MATLAB: RuleTables = RuleTables {
    language: "matlab",
    grammar: "matlab",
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
    repo_prefixes: &[],
    base_slots: false,
};
