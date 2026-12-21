//! Patterns included from another grammar or injected by one.

use indoc::indoc;
use nishiki::Grammar;
use nishiki::unstable::codegen::GenerateError;
use nishiki::unstable::codegen::flatten::flatten;
use nishiki::unstable::codegen::tables::{
    Act, CaptureLists, External, Injection, RuleTables, Tables,
};
use nishiki::unstable::grammar::unlinked;

use super::{Failure, PLAIN, expected, ids, rule_ids, tried};

/// An include of another grammar that the language lists as adding nothing
/// adds nothing, and the patterns after it keep their places.
#[test]
fn an_external_that_adds_nothing_keeps_the_places_after_it() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"include": "source.gone"}, {"match": "a"}]}
        "#
    );
    let gone = RuleTables {
        externals: &[("source.gone", External::AddsNothing)],
        ..PLAIN
    };
    assert_eq!(ids(json, &gone), Ok(expected(&[("RootAt1", Act::Match)])));
}

/// An include of another grammar that the language replaces with a begin
/// gives a begin with the include's inline id, its end and an empty rule.
#[test]
fn an_external_begin_takes_the_include_id() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#block"}],
        "repository": {"block": {"begin": "b", "end": "e",
        "patterns": [{"match": "m"}, {"include": "source.c"}]}}}
        "##
    );
    let made = RuleTables {
        externals: &[(
            "source.c",
            External::Begin {
                begin: "\\G",
                end: "x",
            },
        )],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &made),
        Ok(expected(&[
            ("Block", Act::Begin),
            ("BlockEnd", Act::End),
            ("BlockAt0", Act::Match),
            ("BlockAt1", Act::Begin),
            ("BlockAt1End", Act::End),
        ]))
    );
    assert_eq!(tried(json, &made, "BlockAt1"), Ok(Some(Vec::new())));
}

/// A language that reads a match from another grammar's repository.
const READS_RUBY: RuleTables = RuleTables {
    externals: &[(
        "source.ruby#escaped_char",
        External::Pattern {
            grammar: "ruby",
            key: "escaped_char",
        },
    )],
    ..PLAIN
};

/// The tables of the grammar `json`, read as [`READS_RUBY`] shows, with
/// `ruby` as the grammar `ruby`.
fn with_ruby(json: &str, ruby: &str) -> Result<Tables, Failure> {
    let load = |json| {
        Grammar::from_json(json)
            .map(unlinked)
            .map_err(|error| Failure::Grammar(error.to_string()))
    };
    flatten(load(json)?, &[("ruby", load(ruby)?)], &READS_RUBY).map_err(Failure::Generate)
}

/// A match of another grammar takes that grammar's name and its key in
/// Pascal case, and its place the first time the walk reaches it.
#[test]
fn an_external_pattern_takes_the_grammar_and_key_once() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"include": "source.ruby#escaped_char"}, {"match": "a"},
        {"include": "source.ruby#escaped_char"}]}
        "#
    );
    let ruby = indoc!(
        r#"
        {"scopeName": "source.ruby", "patterns": [],
        "repository": {"escaped_char": {"match": "\\\\."}}}
        "#
    );
    let tables = with_ruby(json, ruby);
    let patterns = tables.map(|tables| {
        tables
            .patterns
            .into_iter()
            .map(|pattern| (pattern.id, pattern.regex))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        patterns,
        Ok(vec![
            ("RubyEscapedChar".to_owned(), "\\\\.".to_owned()),
            ("RootAt1".to_owned(), "a".to_owned()),
        ])
    );
}

/// An external pattern whose entry is not a plain match is an error.
#[test]
fn an_external_pattern_that_is_no_match_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"include": "source.ruby#escaped_char"}]}
        "#
    );
    let ruby = indoc!(
        r#"
        {"scopeName": "source.ruby", "patterns": [],
        "repository": {"escaped_char": {"begin": "b", "end": "e"}}}
        "#
    );
    assert_eq!(
        with_ruby(json, ruby).map(|tables| tables.patterns.len()),
        Err(Failure::Generate(GenerateError::ExternalPattern {
            include: "source.ruby#escaped_char".to_owned()
        }))
    );
}

/// A list entry whose own patterns are one dropped include is left out, and
/// the entries after it take its place.
#[test]
fn an_entry_of_one_dropped_include_takes_no_place() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "/", "end": "/", "patterns": [{"include": "source.js.regexp"}]},
        {"match": "a"}]}
        "#
    );
    let drops = RuleTables {
        externals: &[("source.js.regexp", External::DropsItsEntry)],
        ..PLAIN
    };
    assert_eq!(ids(json, &drops), Ok(expected(&[("RootAt0", Act::Match)])));
}

/// Under named capture rules, a capture list of one repository include takes
/// the key's id, a list of one capture-rule include takes that rule's id,
/// and any other list takes `Nested` and a number.
#[test]
fn named_capture_rules_take_the_key_or_the_external_id() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"match": "(a)(b)(c)",
        "captures": {"1": {"patterns": [{"include": "#function_names"}]},
        "2": {"patterns": [{"include": "source.js"}]},
        "3": {"patterns": [{"match": "c"}]}}}],
        "repository": {"function_names": {"patterns": [{"match": "f"}]}}}
        "##
    );
    let named = RuleTables {
        capture_lists: CaptureLists::NamedRules,
        externals: &[("source.js", External::CaptureRule { id: "Javascript" })],
        ..PLAIN
    };
    assert_eq!(
        rule_ids(json, &named),
        Ok(vec![
            "FunctionNames".to_owned(),
            "Javascript".to_owned(),
            "Nested2".to_owned(),
            "Root".to_owned(),
        ])
    );
    assert_eq!(tried(json, &named, "Javascript"), Ok(Some(Vec::new())));
}

/// A language that takes the matches Svelte injects into it.
const INJECTED: RuleTables = RuleTables {
    injected: Some(Injection {
        grammar: "svelte",
        selector: "L:source.demo",
        ids: &["SvelteVariable", "SvelteProps"],
    }),
    ..PLAIN
};

/// The tables of the grammar `json`, read as [`INJECTED`] shows, with
/// `svelte` as the grammar `svelte`.
fn with_svelte(json: &str, svelte: &str) -> Result<Tables, Failure> {
    let load = |json| {
        Grammar::from_json(json)
            .map(unlinked)
            .map_err(|error| Failure::Grammar(error.to_string()))
    };
    flatten(load(json)?, &[("svelte", load(svelte)?)], &INJECTED).map_err(Failure::Generate)
}

/// Injected matches follow every other pattern, and no rule lists them.
#[test]
fn injected_matches_follow_every_pattern_and_no_rule_lists_them() {
    let json = r#"{"scopeName": "source.demo", "patterns": [{"match": "a"}]}"#;
    let svelte = indoc!(
        r#"
        {"scopeName": "source.svelte", "patterns": [],
        "injections": {"L:source.demo": {"patterns": [{"match": "v"}, {"match": "p"}]}}}
        "#
    );
    let tables = with_svelte(json, svelte);
    assert_eq!(
        tables.as_ref().map(|tables| tables
            .patterns
            .iter()
            .map(|pattern| pattern.id.as_str())
            .collect::<Vec<_>>()),
        Ok(vec!["RootAt0", "SvelteVariable", "SvelteProps"])
    );
    assert_eq!(
        tables.map(|tables| tables
            .rules
            .into_iter()
            .map(|rule| rule.patterns)
            .collect::<Vec<_>>()),
        Ok(vec![vec![0]])
    );
}

/// An injection with another number of patterns than ids is an error.
#[test]
fn an_injection_of_another_length_is_an_error() {
    let json = r#"{"scopeName": "source.demo", "patterns": []}"#;
    let svelte = indoc!(
        r#"
        {"scopeName": "source.svelte", "patterns": [],
        "injections": {"L:source.demo": {"patterns": [{"match": "v"}]}}}
        "#
    );
    assert_eq!(
        with_svelte(json, svelte).map(|tables| tables.patterns.len()),
        Err(Failure::Generate(GenerateError::Injection {
            selector: "L:source.demo".to_owned()
        }))
    );
}
