//! Hack's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Hack's tables, from `tests/engine/grammars/hack.json`.
///
/// The JSON is preprocessed in `rule_tables::php_family` to drop the leading
/// `text.html.basic` include from `Root`; `Document` is appended after
/// flattening to list HTML before Hack's patterns.
pub(crate) const HACK: RuleTables = RuleTables {
    language: "hack",
    grammar: "hack",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[],
    split: Split::None,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::ListId,
    identity: Identity::Content,
    reentry: Reentry::WithinRule,
    externals: &[
        ("text.html.basic", External::Embeds),
        ("source.sql", External::Embeds),
    ],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: None,
    heredoc_forms: HeredocForms::LabelledEmbed,
    included_grammars: &[],
    empty_rules: EmptyRules::Error,
    repo_prefixes: &[],
    base_slots: false,
};
