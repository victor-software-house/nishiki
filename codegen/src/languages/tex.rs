//! TeX's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// TeX's tables, from `tests/engine/grammars/tex.json`.
///
/// Mirrors `oracle/tex-grammar.ts` (`oracle/rule-generator.ts`): embeds R in
/// `\Sexpr{...}`, uses owner-named capture rules, keeps `$n` unsplit, and
/// drops rules whose patterns all resolve to nothing.
pub(crate) const TEX: RuleTables = RuleTables {
    language: "tex",
    grammar: "tex",
    key_spellings: &[],
    capture_lists: CaptureLists::OwnerNamed,
    pattern_names: &[],
    split: Split::None,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinWalk,
    externals: &[("source.r", External::Embeds)],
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
