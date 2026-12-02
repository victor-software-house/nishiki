//! PHP's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// PHP's tables, from `tests/engine/grammars/php.json`.
///
/// Mirrors `oracle/php-grammar.ts` (`oracle/php-family-grammar.ts`): matches
/// rule identity by content, splits embedded heredocs/nowdocs by label words,
/// and gives lone inline entries the entry's id.
pub(crate) const PHP: RuleTables = RuleTables {
    language: "php",
    grammar: "php",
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
        ("text.xml", External::Embeds),
        ("source.sql", External::Embeds),
        ("source.js", External::Embeds),
        ("source.json", External::Embeds),
        ("source.css", External::Embeds),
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
