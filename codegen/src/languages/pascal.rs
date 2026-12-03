//! Pascal's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Pascal's tables, from `tests/engine/grammars/pascal.json`.
pub(crate) const PASCAL: RuleTables = RuleTables {
    language: "pascal",
    grammar: "pascal",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[
        ("RootAt0", "Keywords"),
        ("RootAt1", "Prototype"),
        ("RootAt2", "Function"),
        ("RootAt3", "Variable"),
        ("RootAt4", "Operator"),
        ("RootAt5", "Control"),
        ("RootAt6", "Directive"),
        ("RootAt7", "Types"),
        ("RootAt8", "Number"),
        ("RootAt9", "Hex"),
        ("RootAt10", "Constant"),
        ("RootAt11", "Assert"),
        ("RootAt12", "LineComment"),
        ("RootAt13", "ParenComment"),
        ("RootAt14", "BraceComment"),
        ("RootAt15", "String"),
        ("RootAt16", "CharCode"),
    ],
    split: Split::None,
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
