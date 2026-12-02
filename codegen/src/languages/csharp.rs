//! C#'s tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// C#'s tables, from `tests/engine/grammars/csharp.json`.
///
/// Expands nested `(?:…)?` word alternations in `$n`-referenced groups,
/// unwraps optional `(?:\b(...)\b\s[+*])?` groups with a `(?!)` fallback,
/// shares one end or while pattern across split begins, and names nested
/// capture lists from their included keys.
pub(crate) const CSHARP: RuleTables = RuleTables {
    language: "csharp",
    grammar: "csharp",
    key_spellings: &[],
    capture_lists: CaptureLists::IncludeNamed,
    pattern_names: &[],
    split: Split::KeepsGroup,
    split_ids: SplitIds::Words,
    capture_names: CaptureNames::SplitsExpandedWords,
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
