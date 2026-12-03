//! Tests for included grammars, ignored empty rules, unsplit `$n`, owner-named
//! and include-named capture lists, and C# expanded-word splitting.

use nishiki::Grammar;
use nishiki::unstable::codegen::GenerateError;
use nishiki::unstable::codegen::flatten::flatten;
use nishiki::unstable::codegen::tables::{
    Act, CaptureLists, CaptureNames, EmptyRules, External, HeredocForms, IncludedGrammar,
    RuleTables, Split, Tables,
};
use nishiki::unstable::grammar::unlinked;

use super::{Failure, PLAIN, expected, ids, rule_ids, tables, tried};
use crate::emit::template::dedent;

fn pat_triples(tables: &Tables) -> Vec<(&str, Act, &str)> {
    tables
        .patterns
        .iter()
        .map(|p| (p.id.as_str(), p.act, p.regex.as_str()))
        .collect()
}

/// Walking an included grammar prefixes its ids, applies its mode overrides,
/// and switches back to the root grammar on `source.demo#key` callbacks.
#[test]
fn included_grammar_prefixes_ids_and_returns_to_root_on_callback() {
    let main = Grammar::from_json(dedent!(
        r#"
            {"scopeName": "source.demo",
            "patterns": [{"include": "source.sub"}],
            "repository": {"shared": {"match": "root"}}}
            "#
    ))
    .expect("valid main grammar");
    let sub = Grammar::from_json(dedent!(
        r##"
            {"scopeName": "source.sub",
            "patterns": [{"include": "#item"}, {"include": "source.demo#shared"}],
            "repository": {"item": {"match": "sub"}}}
            "##
    ))
    .expect("valid sub grammar");
    let lang = RuleTables {
        included_grammars: &[IncludedGrammar {
            scope: "source.sub",
            grammar: "sub",
            prefix: "Sub",
            capture_lists: None,
            capture_names: None,
        }],
        ..PLAIN
    };
    let sub_unlinked = unlinked(sub);
    let got = flatten(unlinked(main), &[("sub", sub_unlinked)], &lang).expect("flatten succeeds");
    let got_ids: Vec<(String, Act)> = got.patterns.into_iter().map(|p| (p.id, p.act)).collect();
    assert_eq!(
        got_ids,
        expected(&[("SubItem", Act::Match), ("Shared", Act::Match)])
    );
}

/// Under `EmptyRules::Ignored`, an empty `{}` rule adds nothing instead of
/// failing with `GenerateError::NoAct`.
#[test]
fn empty_rules_ignored_skips_empty_rule_objects() {
    let json = r#"{"scopeName": "source.demo", "patterns": [{}, {"match": "ok"}]}"#;
    assert_eq!(
        ids(json, &PLAIN),
        Err(Failure::Generate(GenerateError::NoAct {
            id: "RootAt0".to_owned(),
        }))
    );
    let ignored = RuleTables {
        empty_rules: EmptyRules::Ignored,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &ignored),
        Ok(expected(&[("RootAt1", Act::Match)]))
    );
}

/// Under `Split::None`, a pattern whose scope names `$1` stays a single
/// unsplit pattern.
#[test]
fn split_none_keeps_dynamic_scope_pattern_unsplit() {
    let json = dedent!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [{"match": "\\b(if|else)\\b", "name": "keyword.$1.demo"}]}
        "#
    );
    let unsplit = RuleTables {
        split: Split::None,
        ..PLAIN
    };
    let got = tables(json, &unsplit).expect("split none succeeds");
    assert_eq!(got.patterns.len(), 1);
    assert_eq!(got.patterns[0].id, "RootAt0");
    assert_eq!(got.patterns[0].regex, r"\b(if|else)\b");
}

/// Under `CaptureLists::OwnerNamed`, a begin registers its begin, end, and
/// rule before walking its captures, names capture rules `<owner>Capture<n>`,
/// and deduplicates identical flattened capture pattern lists.
#[test]
fn owner_named_capture_lists_register_owner_first_and_deduplicate() {
    let json = dedent!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [
        {"begin": "(a)", "end": "(b)",
        "beginCaptures": {"1": {"patterns": [{"include": "#lit"}]}},
        "endCaptures": {"1": {"patterns": [{"include": "#lit"}]}},
        "patterns": []}],
        "repository": {"lit": {"match": "x"}}}
        "##
    );
    let owner = RuleTables {
        capture_lists: CaptureLists::OwnerNamed,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &owner),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End),
            ("Lit", Act::Match),
        ]))
    );
    assert_eq!(
        rule_ids(json, &owner),
        Ok(vec![
            "RootAt0".to_owned(),
            "RootAt0Capture1".to_owned(),
            "Root".to_owned(),
        ])
    );
    assert_eq!(
        tried(json, &owner, "RootAt0Capture1"),
        Ok(Some(vec!["Lit".to_owned()]))
    );
}

/// Under `CaptureLists::IncludeNamed`, capture rules take `Nested<Part>` names
/// from their items and append the map size on name collision.
#[test]
fn include_named_capture_lists_name_from_items_and_disambiguate() {
    let json = dedent!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [
        {"match": "(a)(b)", "captures": {
        "1": {"patterns": [{"match": "x"}]},
        "2": {"patterns": [{"match": "y"}]}}}]}
        "#
    );
    let inc_named = RuleTables {
        capture_lists: CaptureLists::IncludeNamed,
        ..PLAIN
    };
    assert_eq!(
        rule_ids(json, &inc_named),
        Ok(vec![
            "NestedPattern".to_owned(),
            "NestedPattern1".to_owned(),
            "Root".to_owned(),
        ])
    );
}

/// Under `CaptureNames::SplitsExpandedWords`, `$0` and nested `(?:…)?` word
/// alternations expand into per-word patterns, optional `(?:\b(...)\b\s*)?`
/// prefixes unwrap with a `(?!)` fallback, and split begins share one rule.
#[test]
fn splits_expanded_words_handles_whole_match_optional_and_shared_begin() {
    let json = dedent!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [
        {"match": "async|static", "name": "storage.modifier.$0.demo"},
        {"match": "(?:\\b(in|out)\\b\\s*)?(\\w+)",
        "captures": {"1": {"name": "storage.modifier.$1.demo"}}},
        {"begin": "\\b(re(?:f|adonly))\\b", "end": ";",
        "beginCaptures": {"1": {"name": "keyword.$1.demo"}},
        "patterns": []}]}
        "#
    );
    let csharp_like = RuleTables {
        capture_names: CaptureNames::SplitsExpandedWords,
        ..PLAIN
    };
    let got = tables(json, &csharp_like).expect("expanded words split cleanly");
    assert_eq!(
        pat_triples(&got),
        vec![
            ("RootAt0Async", Act::Match, "async"),
            ("RootAt0Static", Act::Match, "static"),
            ("RootAt1In", Act::Match, r"\b(in)\b\s*(\w+)"),
            ("RootAt1Out", Act::Match, r"\b(out)\b\s*(\w+)"),
            ("RootAt1", Act::Match, r"(?:\b((?!))\b\s*)?(\w+)"),
            ("RootAt2Ref", Act::Begin, r"\b(ref)\b"),
            ("RootAt2Readonly", Act::Begin, r"\b(readonly)\b"),
            ("RootAt2End", Act::End, ";"),
        ]
    );
    assert_eq!(
        rule_ids(json, &csharp_like),
        Ok(vec!["RootAt2".to_owned(), "Root".to_owned()])
    );
}

/// Under `CaptureLists::IncludeNamed`, a colliding `Nested<base><n>` id
/// advances past existing rules in `tables.rules` instead of failing with
/// `IdTaken`.
#[test]
fn include_named_skips_colliding_existing_rule_ids() {
    let json = dedent!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [
        {"include": "#nested-pattern1"},
        {"match": "(a)(b)", "captures": {
        "1": {"patterns": [{"match": "x"}]},
        "2": {"patterns": [{"match": "y"}]}}}],
        "repository": {
        "nested-pattern1": {"begin": "\\[", "end": "]", "patterns": []}}}
        "##
    );
    let inc_named = RuleTables {
        capture_lists: CaptureLists::IncludeNamed,
        ..PLAIN
    };
    assert_eq!(
        rule_ids(json, &inc_named),
        Ok(vec![
            "NestedPattern1".to_owned(),
            "NestedPattern".to_owned(),
            "NestedPattern2".to_owned(),
            "Root".to_owned(),
        ])
    );
}

/// Under `CaptureNames::SplitsExpandedWords`, a split begin whose rule id is
/// already taken by a different rule fails with `IdTaken` instead of reusing
/// that rule.
#[test]
fn expanded_begin_collision_with_other_rule_is_id_taken() {
    let json = dedent!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [
        {"include": "#dup-rule"},
        {"include": "#dup_rule"}],
        "repository": {
        "dup-rule": {"begin": "\\{", "end": ";", "patterns": []},
        "dup_rule": {"begin": "\\b(a|b)\\b", "end": ";",
        "beginCaptures": {"1": {"name": "keyword.$1.demo"}},
        "patterns": []}}}
        "##
    );
    let csharp_like = RuleTables {
        capture_names: CaptureNames::SplitsExpandedWords,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &csharp_like),
        Err(Failure::Generate(GenerateError::IdTaken {
            id: "DupRule".to_owned(),
        }))
    );
}

/// Including `<own-scope>#key` while already walking the root grammar keeps
/// active nested repositories intact.
#[test]
fn own_scope_key_include_preserves_nested_repositories() {
    let json = dedent!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#outer"}],
        "repository": {
        "outer": {
        "patterns": [{"include": "source.demo#inner"}],
        "repository": {"inner": {"match": "scoped"}}},
        "inner": {"match": "top"}}}
        "##
    );
    let got = tables(json, &PLAIN).expect("own scope key resolves");
    assert_eq!(got.patterns.len(), 1);
    assert_eq!(got.patterns[0].regex, "scoped");
}

/// Under `HeredocForms::LabelledEmbed`, an inline embedding begin whose end
/// repeats a begin group expands that group's words into one variant per label.
#[test]
fn labelled_embed_expands_heredoc_labels_and_keeps_single_label_unsuffixed() {
    let json = dedent!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [
        {"begin": "<<<([DS]QL)", "end": "^(\\1)$",
        "patterns": [{"include": "source.sql"}]},
        {"begin": "<<<(HTML)", "end": "^(\\1)$",
        "patterns": [{"include": "text.html.basic"}]}]}
        "#
    );
    let php_like = RuleTables {
        externals: &[
            ("source.sql", External::Embeds),
            ("text.html.basic", External::Embeds),
        ],
        heredoc_forms: HeredocForms::LabelledEmbed,
        ..PLAIN
    };
    let got = tables(json, &php_like).expect("labelled embed expands");
    assert_eq!(
        pat_triples(&got),
        vec![
            ("RootAt0Dql", Act::Begin, "<<<(DQL)"),
            ("RootAt0DqlEnd", Act::End, "^(DQL)$"),
            ("RootAt0Sql", Act::Begin, "<<<(SQL)"),
            ("RootAt0SqlEnd", Act::End, "^(SQL)$"),
            ("RootAt1", Act::Begin, "<<<(HTML)"),
            ("RootAt1End", Act::End, "^(HTML)$"),
        ]
    );
}

/// Under `EmptyRules::DropsLost`, a begin whose patterns all resolve to
/// missing grammars is dropped before walking `beginCaptures`, and following
/// inline siblings keep their list index.
#[test]
fn drops_lost_skips_rule_before_captures_and_preserves_sibling_index() {
    let json = dedent!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [
        {"begin": "(x)", "end": "y",
        "beginCaptures": {"1": {"patterns": [{"include": "#cap"}]}},
        "patterns": [{"include": "source.missing"}]},
        {"match": "ok"}],
        "repository": {"cap": {"match": "never"}}}
        "##
    );
    let drops_lost = RuleTables {
        externals: &[("source.missing", External::Missing)],
        empty_rules: EmptyRules::DropsLost,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &drops_lost),
        Ok(expected(&[("RootAt1", Act::Match)]))
    );
    assert_eq!(rule_ids(json, &drops_lost), Ok(vec!["Root".to_owned()]));
}

/// `repo_prefixes` prefixes ids resolved in a named nested repository while
/// keeping top-level repository entries unprefixed.
#[test]
fn repo_prefixes_prefix_nested_repository_entries_only() {
    let json = dedent!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#c_lang"}],
        "repository": {
        "c_lang": {
        "patterns": [{"include": "#item"}, {"include": "#top"}],
        "repository": {"item": {"match": "c"}}},
        "top": {"match": "t"}}}
        "##
    );
    let objc_like = RuleTables {
        repo_prefixes: &[("CLang", "C")],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &objc_like),
        Ok(expected(&[("CItem", Act::Match), ("Top", Act::Match),]))
    );
}

/// When `base_slots` is enabled and a rule includes `$base`, the synthetic
/// `Base` match pattern is appended after the walk.
#[test]
fn base_slots_appends_base_pattern_when_dollar_base_is_included() {
    let json = dedent!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [{"begin": "\\(", "end": "\\)",
        "patterns": [{"include": "$base"}]}]}
        "#
    );
    let with_base = RuleTables {
        base_slots: true,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &with_base),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End),
            ("Base", Act::Match),
        ]))
    );
}

/// `labelled_embed` skips `(` inside character classes, counts named capture
/// groups, and handles non-ASCII escaped characters without panicking.
#[test]
fn labelled_embed_handles_class_parens_named_groups_and_utf8_escapes() {
    let json = dedent!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [
        {"begin": "[(](?<tag>[DS]QL)", "end": "^(\\1)$",
        "patterns": [{"include": "source.sql"}]},
        {"begin": "<<<(\\é|HTML)", "end": "^(\\1)$",
        "patterns": [{"include": "text.html.basic"}]}]}
        "#
    );
    let php_like = RuleTables {
        externals: &[
            ("source.sql", External::Embeds),
            ("text.html.basic", External::Embeds),
        ],
        heredoc_forms: HeredocForms::LabelledEmbed,
        ..PLAIN
    };
    let got = tables(json, &php_like).expect("labelled embed expands safely");
    assert_eq!(
        pat_triples(&got),
        vec![
            ("RootAt0Dql", Act::Begin, "[(](?<tag>DQL)"),
            ("RootAt0DqlEnd", Act::End, "^(DQL)$"),
            ("RootAt0Sql", Act::Begin, "[(](?<tag>SQL)"),
            ("RootAt0SqlEnd", Act::End, "^(SQL)$"),
            ("RootAt1É", Act::Begin, "<<<(é)"),
            ("RootAt1ÉEnd", Act::End, "^(é)$"),
            ("RootAt1Html", Act::Begin, "<<<(HTML)"),
            ("RootAt1HtmlEnd", Act::End, "^(HTML)$"),
        ]
    );
}
