//! Rules whose end repeats a group of their begin.

use indoc::indoc;
use nishiki::unstable::codegen::GenerateError;
use nishiki::unstable::codegen::tables::{Act, External, RuleTables};

use super::{Failure, PLAIN, expected, ids, tried};

/// A rule that embeds a grammar and whose end repeats a group of its begin
/// lists one made-up begin, its body, which ends where the rule would.
#[test]
fn an_embedding_rule_with_a_backreference_lists_its_body() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "^(\\s*):ruby", "end": "^(?!\\1\\s+)",
        "patterns": [{"include": "source.ruby"}]}]}
        "#
    );
    let embeds = RuleTables {
        externals: &[("source.ruby", External::Embeds)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &embeds),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End),
            ("RootAt0Body", Act::Begin),
            ("RootAt0BodyEnd", Act::End),
        ]))
    );
    assert_eq!(
        tried(json, &embeds, "RootAt0"),
        Ok(Some(vec!["RootAt0Body".to_owned()]))
    );
    assert_eq!(tried(json, &embeds, "RootAt0Body"), Ok(Some(Vec::new())));
}

/// A rule that embeds a grammar in a body cannot list patterns of its own.
#[test]
fn an_embedding_body_beside_patterns_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "(a)", "end": "\\1",
        "patterns": [{"match": "m"}, {"include": "source.ruby"}]}]}
        "#
    );
    let embeds = RuleTables {
        externals: &[("source.ruby", External::Embeds)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &embeds),
        Err(Failure::Generate(GenerateError::EmbedsBesidePatterns {
            id: "RootAt0".to_owned()
        }))
    );
}

/// A backslash before a backslash and a digit still repeats a group, as in
/// vscode-textmate, so an embedding rule whose end contains `\\1` lists a
/// body.
#[test]
fn a_backslash_before_a_backreference_still_repeats_its_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "a", "end": "\\\\1", "patterns": [{"include": "source.ruby"}]}]}
        "#
    );
    let embeds = RuleTables {
        externals: &[("source.ruby", External::Embeds)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &embeds),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End),
            ("RootAt0Body", Act::Begin),
            ("RootAt0BodyEnd", Act::End)
        ]))
    );
}

/// A group number runs over every digit, so `\1` and `\10` are two groups,
/// and an embedding rule whose end contains both lists no body.
#[test]
fn a_two_digit_backreference_is_its_own_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "a", "end": "\\1\\10", "patterns": [{"include": "source.ruby"}]}]}
        "#
    );
    let embeds = RuleTables {
        externals: &[("source.ruby", External::Embeds)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &embeds),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End)
        ]))
    );
}

/// A named backreference, `\k<name>`, repeats a group of the end itself.
/// An end that contains it beside `\1` repeats one group of the begin, and an
/// embedding rule lists a body.
#[test]
fn a_named_backreference_repeats_no_begin_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "(a)", "end": "(?<q>e)\\k<q>\\1",
        "patterns": [{"include": "source.ruby"}]}]}
        "#
    );
    let embeds = RuleTables {
        externals: &[("source.ruby", External::Embeds)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &embeds),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End),
            ("RootAt0Body", Act::Begin),
            ("RootAt0BodyEnd", Act::End)
        ]))
    );
}

/// `\01` and `\1` both repeat group 1, as vscode-textmate reads them, so an
/// embedding rule whose end contains both lists a body.
#[test]
fn a_leading_zero_names_the_same_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "(a)", "end": "\\1\\01", "patterns": [{"include": "source.ruby"}]}]}
        "#
    );
    let embeds = RuleTables {
        externals: &[("source.ruby", External::Embeds)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &embeds),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End),
            ("RootAt0Body", Act::Begin),
            ("RootAt0BodyEnd", Act::End)
        ]))
    );
}

/// A group number too large for `usize` names no group a begin has, so an
/// embedding rule whose end contains only it lists no body.
#[test]
fn an_overflowing_group_number_repeats_no_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "(a)", "end": "\\99999999999999999999999",
        "patterns": [{"include": "source.ruby"}]}]}
        "#
    );
    let embeds = RuleTables {
        externals: &[("source.ruby", External::Embeds)],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &embeds),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("RootAt0End", Act::End)
        ]))
    );
}
