//! Tests for local injections, indented heredocs, and dropped self-referential
//! begins.

use indoc::indoc;
use nishiki::unstable::codegen::tables::{
    Act, CaptureLists, CaptureNames, External, HeredocForms, Identity, LocalInjection, RuleTables,
};

use super::{PLAIN, expected, ids, rule_ids, tables, tried};

/// Under `CaptureLists::NamedRules`, reusing a top-level `#shared` capture
/// include both inside and outside an unrelated entry repository hits the
/// cache.
#[test]
fn named_capture_rule_hits_cache_across_unrelated_entry_repositories() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#scoped"}, {"match": "out",
        "captures": {"0": {"patterns": [{"include": "#shared"}]}}}],
        "repository": {
        "scoped": {"patterns": [{"match": "in",
        "captures": {"0": {"patterns": [{"include": "#shared"}]}}}],
        "repository": {"other": {"match": "x"}}},
        "shared": {"match": "s"}}}
        "##
    );
    let named = RuleTables {
        capture_lists: CaptureLists::NamedRules,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &named),
        Ok(expected(&[
            ("Shared", Act::Match),
            ("ScopedAt0", Act::Match),
            ("RootAt1", Act::Match),
        ]))
    );
}

/// A local injection copies reachable rules under the target scope with the
/// suffix, prepends the injected patterns, and drops rules only reachable from
/// the uncopied target rule.
#[test]
fn local_injection_copies_reachable_rules_and_prunes_dead_originals() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#for"}, {"include": "#shared"}],
        "injections": {"L:meta.repeat.demo": {"patterns": [{"include": "#param"}]}},
        "repository": {
        "param": {"match": "%%[a-z]"},
        "for": {"name": "meta.repeat.demo", "begin": "for", "end": "\\n",
        "patterns": [{"include": "#only_in_for"}, {"include": "#shared"}]},
        "only_in_for": {"begin": "in", "end": "do", "patterns": []},
        "shared": {"begin": "\"", "end": "\"", "patterns": []}}}
        "##
    );
    let injected = RuleTables {
        local_injection: Some(LocalInjection {
            selector: "L:meta.repeat.demo",
            target_scope: "meta.repeat.demo",
            suffix: "InFor",
        }),
        ..PLAIN
    };
    let pat_ids = ids(json, &injected);
    assert_eq!(
        pat_ids,
        Ok(expected(&[
            ("For", Act::Begin),
            ("Shared", Act::Begin),
            ("SharedEnd", Act::End),
            ("Param", Act::Match),
            ("OnlyInForInFor", Act::Begin),
            ("SharedInFor", Act::Begin),
            ("ForEndInFor", Act::End),
            ("SharedEndInFor", Act::End),
            ("OnlyInForEndInFor", Act::End),
        ]))
    );
    assert_eq!(
        tried(json, &injected, "For"),
        Ok(Some(vec![
            "Param".to_owned(),
            "OnlyInForInFor".to_owned(),
            "SharedInFor".to_owned(),
        ]))
    );
    assert_eq!(
        tried(json, &injected, "SharedInFor"),
        Ok(Some(vec!["Param".to_owned()]))
    );
    assert_eq!(tried(json, &injected, "Shared"), Ok(Some(Vec::new())));
    assert_eq!(tried(json, &injected, "OnlyInFor"), Ok(None));
}

/// Pruning after a local injection keeps capture-list rules (`end: None`) and
/// the patterns they reference.
#[test]
fn local_injection_keeps_capture_list_rules() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#for"}],
        "injections": {"L:meta.repeat.demo": {"patterns": [{"include": "#param"}]}},
        "repository": {
        "param": {"match": "%%[a-z]"},
        "inner": {"match": "x"},
        "for": {"name": "meta.repeat.demo", "begin": "(for)", "end": "\\n",
        "beginCaptures": {"1": {"patterns": [{"include": "#inner"}]}},
        "patterns": []}}}
        "##
    );
    let injected = RuleTables {
        local_injection: Some(LocalInjection {
            selector: "L:meta.repeat.demo",
            target_scope: "meta.repeat.demo",
            suffix: "InFor",
        }),
        ..PLAIN
    };
    assert_eq!(
        rule_ids(json, &injected),
        Ok(vec![
            "Nested0".to_owned(),
            "For".to_owned(),
            "Root".to_owned(),
        ])
    );
    assert_eq!(
        tried(json, &injected, "Nested0"),
        Ok(Some(vec!["Inner".to_owned()]))
    );
}

/// Pruning after a local injection drops capture-list rules used only by
/// patterns inside pruned original begin rules.
#[test]
fn local_injection_prunes_capture_rules_of_dead_originals() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#for"}],
        "injections": {"L:meta.repeat.demo": {"patterns": [{"include": "#param"}]}},
        "repository": {
        "param": {"match": "%%[a-z]"},
        "inner": {"match": "x"},
        "for": {"name": "meta.repeat.demo", "begin": "for", "end": "\\n",
        "patterns": [{"include": "#only_in_for"}]},
        "only_in_for": {"begin": "(in)", "end": "do",
        "beginCaptures": {"1": {"patterns": [{"include": "#inner"}]}},
        "patterns": []}}}
        "##
    );
    let injected = RuleTables {
        local_injection: Some(LocalInjection {
            selector: "L:meta.repeat.demo",
            target_scope: "meta.repeat.demo",
            suffix: "InFor",
        }),
        ..PLAIN
    };
    // `OnlyInFor` is pruned, while its live copy `OnlyInForInFor` inherits
    // `Nested0`, so `Nested0` survives without keeping `OnlyInFor`.
    assert_eq!(
        rule_ids(json, &injected),
        Ok(vec![
            "For".to_owned(),
            "Nested0".to_owned(),
            "Root".to_owned(),
            "OnlyInForInFor".to_owned(),
        ])
    );
    assert_eq!(tried(json, &injected, "OnlyInFor"), Ok(None));
}

/// Under `HeredocForms::IndentedTilde`, a `(<<(~)?)` begin splits into
/// `<id>Indented` and `<id>`, substituting `\5` and static uppercase labels,
/// and handles self-referential `beginCaptures` without looping.
#[test]
fn indented_tilde_heredoc_splits_and_handles_self_referential_begin_captures() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [{
        "begin": "((((<<(~)?) *')(HTML)(')))(.*)\\n?",
        "end": "^((?!\\5)\\s+)?((\\6))$",
        "beginCaptures": {"8": {"patterns": [{"include": "$self"}]}},
        "patterns": [{"begin": "^", "end": "\\n",
        "patterns": [{"include": "text.html.basic"}]}]
        }]}
        "#
    );
    let perl_like = RuleTables {
        identity: Identity::Content,
        externals: &[("text.html.basic", External::Embeds)],
        heredoc_forms: HeredocForms::IndentedTilde,
        ..PLAIN
    };
    let tables = tables(json, &perl_like).expect("heredoc splits cleanly");
    let got: Vec<(&str, &str)> = tables
        .patterns
        .iter()
        .map(|p| (p.id.as_str(), p.regex.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("RootAt0", r"((((<<()) *')(HTML)(')))(.*)\n?"),
            ("RootAt0End", r"^((?!)\s+)?((HTML))$"),
            ("RootAt0At0", "^"),
            ("RootAt0At0End", r"\n"),
            ("RootAt0Indented", r"((((<<(~)) *')(HTML)(')))(.*)\n?"),
            ("RootAt0IndentedEnd", r"^((?!~)\s+)?((HTML))$"),
        ]
    );
}

/// A begin whose only child begin was dropped due to `External::Missing` is
/// dropped as well.
#[test]
fn nested_missing_begin_drops_enclosing_begin() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [
        {"begin": "outer", "end": "end", "patterns": [
        {"begin": "^", "end": "\\n",
        "patterns": [{"include": "source.postscript"}]}]},
        {"match": "ok"}]}
        "#
    );
    let missing = RuleTables {
        identity: Identity::Content,
        externals: &[("source.postscript", External::Missing)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &missing),
        Ok(expected(&[("RootAt1", Act::Match)]))
    );
}

/// When a begin with a self-referential `beginCaptures` rule is dropped due to
/// `External::Missing`, the surviving capture rule does not retain a dangling
/// pattern index to the dropped begin.
#[test]
fn dropped_self_referential_begin_leaves_no_dangling_index() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo",
        "patterns": [
        {"begin": "(outer)", "end": "end",
        "beginCaptures": {"1": {"patterns": [{"include": "$self"}]}},
        "patterns": [{"begin": "^", "end": "\\n",
        "patterns": [{"include": "source.postscript"}]}]},
        {"match": "ok"}]}
        "#
    );
    let missing = RuleTables {
        identity: Identity::Content,
        externals: &[("source.postscript", External::Missing)],
        ..PLAIN
    };
    let got = tables(json, &missing).expect("dropped begin leaves valid tables");
    assert_eq!(got.patterns.len(), 1);
    assert_eq!(got.patterns[0].id, "RootAt1");
    for rule in &got.rules {
        for &pat in &rule.patterns {
            assert!(
                pat < got.patterns.len(),
                "rule {} has out-of-bounds pattern index {pat}",
                rule.id
            );
        }
    }
    let nested = got
        .rules
        .iter()
        .find(|rule| rule.id == "Nested0")
        .expect("capture rule survived");
    assert_eq!(nested.patterns, vec![0]);
}

/// Optional-group split variants renumber retained captures and nested rules
/// onto each rewritten regex.
/// Group 0 stays intact, while omitted alternatives and the dynamic `$n` group
/// drop.
#[test]
fn optional_group_split_remaps_shifted_capture_groups() {
    let json = serde_json::json!({
        "scopeName": "source.demo",
        "patterns": [{
            "match": "(a)(?:(b)|(c)(d))?(e)",
            "captures": {
                "0": {"name": "whole.demo"},
                "1": {"name": "head.demo"},
                "2": {"name": "alt1.demo"},
                "3": {"name": "unit.$3.demo"},
                "4": {"name": "alt2.demo"},
                "5": {"name": "tail.demo", "patterns": [{"match": "z"}]}
            }
        }]
    });
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsOptionalGroup,
        ..PLAIN
    };
    let got = tables(&json.to_string(), &splits).map(|built| {
        built
            .patterns
            .into_iter()
            .filter(|pattern| pattern.id.starts_with("RootAt"))
            .map(|pattern| {
                let nested = pattern.nested.iter().map(|&(group, _)| group).collect();
                (pattern.regex, pattern.captures, nested)
            })
            .collect::<Vec<_>>()
    });
    let s = |name: &str| vec![name.to_owned()];
    assert_eq!(
        got,
        Ok(vec![
            (
                "(a)(?:(b))(e)".to_owned(),
                vec![
                    (0, s("whole.demo")),
                    (1, s("head.demo")),
                    (2, s("alt1.demo")),
                    (3, s("tail.demo")),
                ],
                vec![3],
            ),
            (
                "(a)(?:(c)(d))(e)".to_owned(),
                vec![
                    (0, s("whole.demo")),
                    (1, s("head.demo")),
                    (3, s("alt2.demo")),
                    (4, s("tail.demo")),
                ],
                vec![4],
            ),
            (
                "(a)(e)".to_owned(),
                vec![
                    (0, s("whole.demo")),
                    (1, s("head.demo")),
                    (2, s("tail.demo")),
                ],
                vec![2],
            ),
        ])
    );
}

/// Optional-group splitting refuses a regex containing a numbered
/// backreference (`\1`..`\9`), because dropping alternatives shifts groups.
#[test]
fn optional_group_split_refuses_numbered_backreferences() {
    let json = serde_json::json!({
        "scopeName": "source.demo",
        "patterns": [{
            "match": "(a)(?:(b)|(c))?\\1",
            "captures": {"3": {"name": "unit.$3.demo"}}
        }]
    });
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsOptionalGroup,
        ..PLAIN
    };
    let err = tables(&json.to_string(), &splits).unwrap_err();
    assert!(matches!(err, super::Failure::Generate(_)), "{err:?}");
}
