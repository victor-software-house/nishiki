//! C++'s tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, IncludedGrammar,
    LonePattern, Reentry, RuleTables, Split, SplitIds,
};

/// C++'s tables, from `tests/engine/grammars/cpp.json` and `cpp-macro.json`.
///
/// Walks `source.cpp.embedded.macro` with the `Macro` prefix, keeps `$n`
/// dynamic scopes unsplit, deduplicates capture rules after flattening under
/// `<owner>Capture<group>`, and ignores empty `{}` rule objects.
pub(crate) const CPP: RuleTables = RuleTables {
    language: "cpp",
    grammar: "cpp",
    key_spellings: &[("initilizer", "initializer")],
    capture_lists: CaptureLists::OwnerNamed,
    pattern_names: &[],
    split: Split::None,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinWalk,
    externals: &[
        ("source.arm", External::AddsNothing),
        ("source.asm", External::AddsNothing),
        ("source.glsl", External::AddsNothing),
        ("source.regexp.python", External::AddsNothing),
        ("source.x86", External::AddsNothing),
        ("source.x86_64", External::AddsNothing),
    ],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: None,
    heredoc_forms: HeredocForms::Plain,
    included_grammars: &[IncludedGrammar {
        scope: "source.cpp.embedded.macro",
        grammar: "cpp-macro",
        prefix: "Macro",
        capture_lists: None,
        capture_names: None,
    }],
    empty_rules: EmptyRules::Ignored,
    repo_prefixes: &[],
    base_slots: false,
};
