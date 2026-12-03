//! Grammars a caller loads without the grammars they include, against Shiki.
//!
//! Each loads through the public API from `tests/engine/grammars/`, with no
//! language named for hand-offs.
//! An include of another language's whole grammar then goes to that
//! language's lexer, when its feature is on.
//! The output must match the fixtures, which Shiki wrote with every grammar
//! loaded.

use std::fs;

use indoc::indoc;

use super::{Embedding, compare, fixtures, parse, unknown_fences};
use crate::{
    Document, Grammar, Grammars, Highlighter, Limit, Limits, RuleScope, State, StyledTokens, Theme,
    ThemeRule, ThemeSource, Until,
};

/// Checks the fixtures of `language` against a highlighter for the grammar
/// whose root scope is `root`.
///
/// The set contains only the grammars `names` lists, from
/// `tests/engine/grammars/<name>.json`.
/// A block of a language that neither the set nor a hand lexer covers is
/// left out, as [`unknown_fences`] finds it.
fn matches_shiki(names: &[&str], root: &str, language: &str) {
    let dir = crate::workspace_root().join("tests/engine/grammars");
    let grammars: Grammars = names
        .iter()
        .map(|name| {
            let json = fs::read_to_string(dir.join(format!("{name}.json"))).unwrap();
            Grammar::from_json(&json).unwrap()
        })
        .collect();
    let root = grammars.get(root).unwrap();
    let mut failures = Vec::new();
    for path in fixtures(language) {
        let lines = parse(&path);
        let mut highlighter =
            Highlighter::for_grammar_with_limits(root, &grammars, Limits::unlimited()).unwrap();
        let skip = unknown_fences(highlighter.lexer().table, &lines, Embedding::Lexers);
        let found = compare(&mut highlighter, &lines, &skip);
        if found.missed > 0 {
            failures.push(format!(
                "{}: {} of {} bytes differ{}",
                path.display(),
                found.missed,
                found.checked,
                found.message
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join(&"\n".repeat(2)));
}

/// Markdown's fences embed most languages, so the test needs them all.
/// Its `php` fence includes both HTML and PHP, and PHP's lexer takes it.
#[cfg(feature = "all")]
#[test]
fn markdown_alone_matches_shiki() {
    matches_shiki(&["markdown"], "text.html.markdown", "markdown");
}

/// HTML hands `<script>` to JavaScript and `<style>` to CSS.
#[cfg(all(feature = "lang-javascript", feature = "lang-css"))]
#[test]
fn html_alone_matches_shiki() {
    matches_shiki(&["html"], "text.html.basic", "html");
}

/// Vue's template includes both html-derivative and HTML, and
/// html-derivative's lexer takes it.
/// Vue also includes rules from inside other grammars, which no lexer serves:
///
/// - HTML's `text.html.basic#attribute`;
/// - TypeScript's `source.ts#expression`, in its directives;
/// - CSS's and JSON's rules, in its style variables and its custom blocks.
///
/// So their grammars stay in the set.
/// TOML's lexer cannot halt, so its grammar stays in the set too, for the
/// `lang="toml"` blocks.
/// Without TypeScript's, the linker drops the directive rules, as
/// vscode-textmate does for a missing grammar.
#[cfg(feature = "all")]
#[test]
fn vue_with_its_included_grammars_matches_shiki() {
    let names = [
        "vue",
        "html",
        "typescript",
        "css",
        "json",
        "toml",
        "vue-directives",
        "vue-interpolations",
        "markdown-vue",
        "vue-sfc-style-variable-injection",
    ];
    matches_shiki(&names, "text.html.vue", "vue");
}

/// GraphQL's `${…}` includes JavaScript, TypeScript, JSX and TSX as
/// alternatives, and the first, JavaScript, takes it.
#[cfg(all(
    feature = "lang-typescript",
    feature = "lang-jsx",
    feature = "lang-tsx"
))]
#[test]
fn graphql_alone_matches_shiki() {
    matches_shiki(&["graphql"], "source.graphql", "graphql");
}

#[test]
fn max_end_patterns_supports_default_override_and_disable() {
    let json = indoc! {r#"
        {
            "scopeName": "source.endlimit",
            "patterns": [{
                "name": "string.quoted.block",
                "begin": "\\[(=*)\\[",
                "end": "\\]\\1\\]"
            }]
        }
    "#};
    let grammar = Grammar::from_json(json).unwrap();
    let grammars = Grammars::new();
    let line = "[=[a]=] [==[b]==] [===[c]===]";

    let mut default_hl =
        Highlighter::for_grammar_with_limits(grammar, &grammars, Limits::new()).unwrap();
    let mut tokens = Vec::new();
    let report = default_hl.line(line, &mut State::default(), &mut tokens);
    assert!(report.is_complete());

    let lower = Limits::builder().max_end_patterns(Some(1)).build();
    let mut lower_hl = Highlighter::for_grammar_with_limits(grammar, &grammars, lower).unwrap();
    tokens.clear();
    let report = lower_hl.line(line, &mut State::default(), &mut tokens);
    assert!(report.reached(Limit::EndPatterns));

    let disabled = Limits::builder().max_end_patterns(None).build();
    let mut open_hl = Highlighter::for_grammar_with_limits(grammar, &grammars, disabled).unwrap();
    tokens.clear();
    let report = open_hl.line(line, &mut State::default(), &mut tokens);
    assert!(report.is_complete());
}

#[test]
fn max_regex_instructions_supports_default_override_and_disable() {
    let small_json = indoc! {r#"
        {
            "scopeName": "source.instsmall",
            "patterns": [{ "name": "keyword.a", "match": "a{1,20}" }]
        }
    "#};
    let huge_json = indoc! {r#"
        {
            "scopeName": "source.insthuge",
            "patterns": [{ "name": "keyword.huge", "match": "a{1,45000}" }]
        }
    "#};
    let small = Grammar::from_json(small_json).unwrap();
    let huge = Grammar::from_json(huge_json).unwrap();
    let grammars = Grammars::new();

    let mut default_small =
        Highlighter::for_grammar_with_limits(small, &grammars, Limits::new()).unwrap();
    let mut tokens = Vec::new();
    let report = default_small.line("aaaaa", &mut State::default(), &mut tokens);
    assert!(report.is_complete());

    let lower = Limits::builder().max_regex_instructions(Some(5)).build();
    let mut lower_small = Highlighter::for_grammar_with_limits(small, &grammars, lower).unwrap();
    tokens.clear();
    let report = lower_small.line("aaaaa", &mut State::default(), &mut tokens);
    assert!(report.reached(Limit::RegexInstructions));

    let mut default_huge =
        Highlighter::for_grammar_with_limits(huge, &grammars, Limits::new()).unwrap();
    tokens.clear();
    let report = default_huge.line("a", &mut State::default(), &mut tokens);
    assert!(report.reached(Limit::RegexInstructions));

    let disabled = Limits::builder()
        .max_regex_instructions(None)
        .work(None)
        .build();
    let mut open_huge = Highlighter::for_grammar_with_limits(huge, &grammars, disabled).unwrap();
    tokens.clear();
    let report = open_huge.line("a", &mut State::default(), &mut tokens);
    assert!(report.is_complete());
    assert!(
        open_huge
            .scopes(tokens[0].stack())
            .any(|scope| scope == "keyword.huge")
    );
}

#[test]
fn max_regex_calls_supports_default_override_and_disable() {
    let json = indoc! {r#"
        {
            "scopeName": "source.calllimit",
            "patterns": [{
                "name": "meta.parens",
                "match": "(?<p>\\((?:[^()]|\\g<p>)*\\))"
            }]
        }
    "#};
    let grammar = Grammar::from_json(json).unwrap();
    let grammars = Grammars::new();
    let shallow = format!("{}x{}", "(".repeat(5), ")".repeat(5));
    let deep = format!("{}x{}", "(".repeat(280), ")".repeat(280));

    let mut default_hl =
        Highlighter::for_grammar_with_limits(grammar, &grammars, Limits::new()).unwrap();
    let mut tokens = Vec::new();
    let report = default_hl.line(&shallow, &mut State::default(), &mut tokens);
    assert!(report.is_complete());
    assert!(
        default_hl
            .scopes(tokens[0].stack())
            .any(|scope| scope == "meta.parens")
    );

    let lower = Limits::builder().max_regex_calls(Some(2)).build();
    let mut lower_hl = Highlighter::for_grammar_with_limits(grammar, &grammars, lower).unwrap();
    tokens.clear();
    let report = lower_hl.line(&shallow, &mut State::default(), &mut tokens);
    assert!(report.reached(Limit::RegexCalls));

    let disabled = Limits::builder().max_regex_calls(None).work(None).build();
    let mut open_hl = Highlighter::for_grammar_with_limits(grammar, &grammars, disabled).unwrap();
    tokens.clear();
    let report = open_hl.line(&deep, &mut State::default(), &mut tokens);
    assert!(report.is_complete());
    assert!(
        open_hl
            .scopes(tokens[0].stack())
            .any(|scope| scope == "meta.parens")
    );
}

#[test]
fn document_streams_and_edits_a_loaded_textmate_grammar() {
    let json = indoc! {r#"
        {
            "scopeName": "source.streamdemo",
            "patterns": [
                { "name": "keyword.demo", "match": "\\b(let|fn|return)\\b" },
                {
                    "name": "comment.block.demo",
                    "begin": "/\\*",
                    "end": "\\*/"
                },
                { "name": "string.quoted.demo", "match": "\"[^\"]*\"" }
            ]
        }
    "#};
    let grammar = Grammar::from_json(json).unwrap();
    let grammars = Grammars::new();
    let theme = Theme::new(ThemeSource::new().with_rules(vec![
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("keyword.demo".into()))
            .with_foreground("#ff7b72"),
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("comment.block.demo".into()))
            .with_foreground("#8b949e"),
    ]));
    let highlighter = Highlighter::for_grammar(grammar, &grammars).unwrap();
    let mut doc = Document::for_syntax(highlighter, theme.clone());

    let initial = indoc! {r#"
        let msg = "héllo";
        /* open
        comment */
        fn run() { return msg; }
    "#}
    .trim_end();
    for chunk in initial.as_bytes().chunks(3) {
        doc.push(chunk);
        doc.lex(Until::End);
    }
    doc.finish();
    doc.lex(Until::End);
    assert_ne!(doc.take_style_deltas().len(), 0);

    // Exercise RangeInclusive, RangeFrom, RangeTo, and RangeFull edits.
    doc.replace(0..=2, "fn").unwrap();
    doc.replace(..2, "let").unwrap();
    let tail_start = doc.text().find("return").unwrap();
    doc.replace(tail_start.., r#"return "ok"; }"#).unwrap();
    doc.lex(Until::End);

    let mut ref_hl = Highlighter::for_grammar(grammar, &grammars).unwrap();
    let mut state = State::default();
    let mut tokens = Vec::new();
    for (idx, line_text) in doc.text().split('\n').enumerate() {
        tokens.clear();
        let _ = ref_hl.line(line_text, &mut state, &mut tokens);
        let expected: Vec<(usize, Vec<String>)> = tokens
            .iter()
            .map(|tok| {
                let scopes = ref_hl.scopes(tok.stack()).map(ToOwned::to_owned).collect();
                (tok.end(), scopes)
            })
            .collect();
        let line = doc.line(idx).unwrap();
        let actual: Vec<(usize, Vec<String>)> = line
            .tokens()
            .iter()
            .map(|tok| {
                let scopes = doc
                    .highlighter()
                    .scopes(tok.stack())
                    .map(ToOwned::to_owned)
                    .collect();
                (tok.end(), scopes)
            })
            .collect();
        assert_eq!(actual, expected, "line {idx}: {line_text:?}");
        let styled: StyledTokens<'_> = line.styled();
        assert_eq!(styled.len(), line.tokens().len());
        let forward: Vec<_> = styled.clone().collect();
        let mut backward: Vec<_> = styled.rev().collect();
        backward.reverse();
        assert_eq!(forward, backward);
    }

    doc.replace(.., r#"let z = "done";"#).unwrap();
    doc.lex(Until::End);
    assert_eq!(doc.line_count(), 1);
    assert_eq!(doc.text(), r#"let z = "done";"#);
}
