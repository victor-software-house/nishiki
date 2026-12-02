//! Assembly's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, LonePattern,
    MergedWords, Reentry, RuleTables, Split, SplitIds,
};

/// Assembly's tables, from `tests/engine/grammars/asm.json`.
///
/// The grammar includes two repository keys it never defines.
/// vscode-textmate skips such an include, and drops a rule that lists
/// nothing else, so a quote starts no string.
///
/// The registers and mnemonics, `Root`'s first two entries, merge into the
/// match `Word`.
pub(crate) const ASM: RuleTables = RuleTables {
    language: "asm",
    grammar: "asm",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[],
    split: Split::KeepsGroup,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinWalk,
    externals: &[
        ("#string_escaped_char", External::Missing),
        ("#string_placeholder", External::Missing),
    ],
    injected: None,
    added_rules: &[],
    merged_words: Some(MergedWords {
        id: "Word",
        entries: 2,
    }),
    local_injection: None,
    heredoc_forms: HeredocForms::Plain,
    included_grammars: &[],
    empty_rules: EmptyRules::Error,
    repo_prefixes: &[],
    base_slots: false,
};
