//! Objective-C++'s tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Objective-C++'s tables, from `tests/engine/grammars/objective-cpp.json`.
///
/// Mirrors `oracle/objective-cpp-grammar.ts` (`oracle/rule-generator.ts`):
/// prefixes entries of `c_lang`, `cpp_lang`, and `cpp_lang_newish` repositories
/// with `C`, `Cpp`, and `New`.
pub(crate) const OBJECTIVE_CPP: RuleTables = RuleTables {
    language: "objective_cpp",
    grammar: "objective-cpp",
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
    repo_prefixes: &[("CLang", "C"), ("CppLang", "Cpp"), ("CppLangNewish", "New")],
    base_slots: false,
};
