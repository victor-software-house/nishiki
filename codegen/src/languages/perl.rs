//! Perl's tables.

use nishiki::unstable::codegen::tables::{
    CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, Identity, LonePattern, Reentry,
    RuleTables, Split, SplitIds,
};

/// Perl's tables, from `tests/engine/grammars/perl.json`.
///
/// Splits `(<<(~)?)` heredoc begins into indented and plain forms, embeds
/// HTML, XML, SQL, JavaScript and CSS heredocs, and drops PostScript heredocs
/// whose only patterns include `source.postscript`.
pub(crate) const PERL: RuleTables = RuleTables {
    language: "perl",
    grammar: "perl",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[],
    split: Split::KeepsGroup,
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
        ("source.css", External::Embeds),
        ("source.postscript", External::Missing),
    ],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: None,
    heredoc_forms: HeredocForms::IndentedTilde,
    included_grammars: &[],
    empty_rules: EmptyRules::Error,
    repo_prefixes: &[],
    base_slots: false,
};
