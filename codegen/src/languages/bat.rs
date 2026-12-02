//! Batchfile's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LocalInjection, LonePattern,
    Reentry, RuleTables, Split, SplitIds,
};

/// Batchfile's tables, from `tests/engine/grammars/bat.json`.
///
/// Copies every rule reachable from the `for` block
/// (`meta.block.repeat.batchfile`) with `#repeatParameter` prepended and the
/// `InFor` suffix appended.
pub(crate) const BAT: RuleTables = RuleTables {
    language: "bat",
    grammar: "bat",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[],
    split: Split::KeepsGroup,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinRule,
    externals: &[],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: Some(LocalInjection {
        selector: "L:meta.block.repeat.batchfile",
        target_scope: "meta.block.repeat.batchfile",
        suffix: "InFor",
    }),
    heredoc_forms: HeredocForms::Plain,
    included_grammars: &[],
    empty_rules: EmptyRules::Error,
    repo_prefixes: &[],
    base_slots: false,
};
