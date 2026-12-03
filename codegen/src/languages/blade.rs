//! Blade's PHP tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Blade's copy of PHP tables, from `tests/engine/grammars/blade.json`.
///
/// The JSON is preprocessed in `rule_tables::php_family` to scope `language`
/// as root, rewrite `<<<BLADE` heredocs/nowdocs to embed `text.html.php.blade`,
/// and split `support` around its end-less construct.
pub(crate) const BLADE: RuleTables = RuleTables {
    language: "blade",
    grammar: "blade",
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
        ("text.html.php.blade", External::Embeds),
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
