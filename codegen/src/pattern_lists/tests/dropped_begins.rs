//! Begins dropped with their end and rule.

use indoc::indoc;
use nishiki::unstable::codegen::GenerateError;
use nishiki::unstable::codegen::tables::{Act, CaptureLists, External, Identity, RuleTables};

use super::{Failure, PLAIN, expected, ids, rule_ids};

/// A begin whose own list contains only a missing grammar is dropped, with its
/// end and rule, and stays dropped when reached again.
#[test]
fn a_begin_with_only_a_missing_grammar_is_dropped() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [
        {"include": "#plain"}, {"match": "a"}, {"include": "#plain"}],
        "repository": {"plain": {"begin": "b", "end": "e",
        "patterns": [{"include": "text.plain"}]}}}
        "##
    );
    let missing = RuleTables {
        externals: &[("text.plain", External::Missing)],
        identity: Identity::Content,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &missing),
        Ok(expected(&[("RootAt1", Act::Match)]))
    );
    assert_eq!(rule_ids(json, &missing), Ok(vec!["Root".to_owned()]));
}

/// A begin to drop whose end captures add rules is an error, as the walk
/// drops only the begin, its end and its rule.
#[test]
fn a_dropped_begin_with_end_capture_rules_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "b", "end": "(e)", "endCaptures": {"1": {"patterns": [{"match": "e"}]}},
        "patterns": [{"include": "text.plain"}]}]}
        "#
    );
    let missing = RuleTables {
        externals: &[("text.plain", External::Missing)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &missing),
        Err(Failure::Generate(GenerateError::DroppedBeginCaptures {
            id: "RootAt0".to_owned()
        }))
    );
}

/// Dropping an outer begin after a nested dropped begin with begin-capture
/// lists clears those nested capture rules from `capture_lists` and `contents`.
#[test]
fn dropping_a_begin_clears_nested_dropped_begin_capture_lists() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "outer", "end": "end", "patterns": [
        {"begin": "inner", "end": "end",
        "beginCaptures": {"0": {"patterns": [{"match": "cap"}]}},
        "patterns": [{"include": "source.missing"}]},
        {"include": "source.missing"}]},
        {"match": "later", "captures": {"0": {"patterns": [{"match": "cap"}]}}}]}
        "#
    );
    let rules = RuleTables {
        capture_lists: CaptureLists::Rules,
        externals: &[("source.missing", External::Missing)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &rules),
        Ok(expected(&[
            ("Nested0At0", Act::Match),
            ("RootAt1", Act::Match),
        ]))
    );
}
