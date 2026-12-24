//! Hand-off integration tests between `nishiki_textmate::Grammar` and compiled
//! [`Language`](crate::Language) lexers.

#[cfg(any(
    feature = "lang-diff",
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-make",
    feature = "lang-less"
))]
use indoc::indoc;
#[cfg(feature = "lang-diff")]
use nishiki_textmate::__internal::Reason;

#[cfg(any(
    feature = "lang-diff",
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-make",
    feature = "lang-less"
))]
use super::{Grammar, Grammars};
#[cfg(any(
    feature = "lang-diff",
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-make",
    feature = "lang-less"
))]
use crate::Highlighter;
#[cfg(any(
    feature = "lang-diff",
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-make",
    feature = "lang-less"
))]
#[cfg(feature = "lang-diff")]
use crate::Language;
#[cfg(any(
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-make",
    feature = "lang-less"
))]
use crate::State;

/// Each token of `line`: its text and its scopes, innermost first.
#[cfg(any(
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-less"
))]
fn tokens(highlighter: &mut Highlighter<Grammar>, line: &str) -> Vec<(String, Vec<String>)> {
    document_tokens(highlighter, &[line]).swap_remove(0)
}

/// The tokens of each of `lines`, lexed in order from the document's start,
/// as [`tokens`] gives them.
#[cfg(any(
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-make",
    feature = "lang-less"
))]
fn document_tokens(
    highlighter: &mut Highlighter<Grammar>,
    lines: &[&str],
) -> Vec<Vec<(String, Vec<String>)>> {
    let mut state = State::default();
    lines
        .iter()
        .map(|line| {
            let mut out = Vec::new();
            let _ = highlighter.line(line, &mut state, &mut out);
            let mut start = 0;
            out.iter()
                .map(|token| {
                    let text = line[start..token.end()].to_owned();
                    start = token.end();
                    let scopes = highlighter
                        .scopes(token.stack())
                        .map(str::to_owned)
                        .collect();
                    (text, scopes)
                })
                .collect()
        })
        .collect()
}

#[cfg(any(
    feature = "lang-css",
    feature = "lang-javascript",
    feature = "lang-coffee",
    feature = "lang-make",
    feature = "lang-less"
))]
fn highlighter(grammar: Grammar) -> Highlighter<Grammar> {
    Highlighter::for_grammar(grammar, &Grammars::new()).unwrap()
}

/// A grammar whose region handed to Diff has an end pattern.
/// Diff's lexer cannot stop for it, so the linker refuses the grammar once
/// the caller names Diff with [`Grammars::hand_off`].
#[cfg(feature = "lang-diff")]
const FAILING: &str = indoc! {r#"
    {
        "scopeName": "source.failing",
        "patterns": [{ "begin": "<", "end": ">", "patterns": [{ "include": "source.diff" }] }]
    }
"#};

#[cfg(feature = "lang-diff")]
#[test]
fn a_link_the_engine_refuses_fails() {
    let mut set = Grammars::new();
    set.hand_off(Language::Diff);
    let failed = Highlighter::for_grammar(Grammar::from_json(FAILING).unwrap(), &set);
    assert!(matches!(failed.unwrap_err().detail(), Reason::Link(_)));
}

/// A region handed to CSS, whose end `\G>` matches only where the begin
/// ended, as in Shiki.
#[cfg(feature = "lang-css")]
#[test]
fn an_end_at_the_anchor_matches_only_there() {
    let grammar = Grammar::from_json(indoc! {r#"
        {
          "scopeName": "source.anchored",
          "patterns": [
            {
              "begin": "<s",
              "end": "\\G>",
              "name": "meta.s",
              "patterns": [{ "include": "source.css" }]
            }
          ]
        }
    "#})
    .unwrap();
    let mut highlighter = highlighter(grammar);
    let closed = tokens(&mut highlighter, "<s>b");
    assert_eq!(
        closed.last(),
        Some(&("b".to_owned(), vec!["source.anchored".to_owned()]))
    );
    let open = tokens(&mut highlighter, "<sa { color: red; }>");
    let in_region = |scopes: &[String]| scopes.iter().any(|scope| scope == "meta.s");
    assert!(open.iter().all(|(_, scopes)| in_region(scopes)));
    assert!(open.iter().any(|(_, scopes)| {
        scopes
            .iter()
            .any(|scope| scope == "support.type.property-name.css")
    }));
}

/// The innermost scope of the first `$` in `line`, lexed by a loaded grammar
/// named `source.svelte` that hands its `<script>` to `script`.
#[cfg(any(feature = "lang-javascript", feature = "lang-coffee"))]
fn svelte_dollar(script: &str, line: &str) -> Option<String> {
    let json = indoc! {r#"
        {
          "scopeName": "source.svelte",
          "patterns": [{
            "begin": "<script>", "end": "</script>", "contentName": "SCRIPT",
            "patterns": [{ "include": "SCRIPT" }]
          }],
          "injections": {
            "L:(source.ts, source.js, source.coffee)": {
              "patterns": [{
                "match": "\\$(?=[_[:alpha:]])",
                "name": "punctuation.definition.variable.svelte"
              }]
            }
          }
        }
    "#}
    .replace("SCRIPT", script);
    let mut highlighter = highlighter(Grammar::from_json(&json).unwrap());
    tokens(&mut highlighter, line)
        .into_iter()
        .find(|(text, _)| text == "$")
        .and_then(|(_, scopes)| scopes.into_iter().next())
}

/// JavaScript that a loaded Svelte grammar hands off takes Svelte's `$`
/// prefixes, with or without nishiki's own Svelte lexer.
#[cfg(feature = "lang-javascript")]
#[test]
fn javascript_in_a_loaded_svelte_grammar_takes_the_dollar_prefixes() {
    assert_eq!(
        svelte_dollar("source.js", "<script>let a = $count;</script>").as_deref(),
        Some("punctuation.definition.variable.svelte")
    );
}

/// CoffeeScript that a loaded Svelte grammar hands off takes Svelte's `$`
/// prefixes too, as Svelte's selector names `source.coffee`.
#[cfg(feature = "lang-coffee")]
#[test]
fn coffeescript_in_a_loaded_svelte_grammar_takes_the_dollar_prefixes() {
    assert_eq!(
        svelte_dollar("source.coffee", "<script>a = $count</script>").as_deref(),
        Some("punctuation.definition.variable.svelte")
    );
}

/// Make in a region whose begin took the line feed, with Shiki's scopes.
#[cfg(feature = "lang-make")]
#[test]
fn make_reads_the_anchor_of_a_begin_that_took_the_line_feed() {
    let lines = ["<<", "\tFOO = bar", "ifdef X", "\tBAR = baz", "endif"];
    let lexed = |begin: &str| {
        let json = indoc! {r#"
            {
              "scopeName": "source.wrap",
              "patterns": [
                {
                  "begin": "BEGIN",
                  "name": "meta.wrap",
                  "patterns": [{ "include": "source.makefile" }]
                }
              ]
            }
        "#}
        .replace("BEGIN", begin);
        document_tokens(&mut highlighter(Grammar::from_json(&json).unwrap()), &lines)
    };
    let innermost = |rows: &[Vec<(String, Vec<String>)>], line: usize, word: &str| {
        rows[line]
            .iter()
            .find(|(text, _)| text.contains(word))
            .and_then(|(_, scopes)| scopes.first().cloned())
    };
    let took_line_feed = lexed(r"^<<$\\n?");
    assert_eq!(
        innermost(&took_line_feed, 1, "FOO").as_deref(),
        Some("variable.other.makefile")
    );
    assert_eq!(
        innermost(&took_line_feed, 3, "BAR").as_deref(),
        Some("meta.scope.recipe.makefile")
    );
    let stopped_before = lexed("^<<");
    assert_eq!(
        innermost(&stopped_before, 1, "FOO").as_deref(),
        Some("meta.scope.recipe.makefile")
    );
}

/// Less pops the rule that embeds it at a `)` at its root.
#[cfg(feature = "lang-less")]
#[test]
fn less_pops_the_rule_that_embeds_it() {
    let grammar = Grammar::from_json(indoc! {r#"
        {
          "scopeName": "source.styled",
          "patterns": [
            {
              "begin": "<",
              "end": ">",
              "name": "meta.wrap",
              "patterns": [{ "include": "source.css.less" }]
            }
          ]
        }
    "#})
    .unwrap();
    let scopes = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    assert_eq!(
        tokens(&mut highlighter(grammar), "<) a> b"),
        vec![
            ("<".to_owned(), scopes(&["meta.wrap", "source.styled"])),
            (") a> b".to_owned(), scopes(&["source.styled"])),
        ]
    );
}

/// When the grammar's root embeds Less, a pop leaves the root open.
#[cfg(feature = "lang-less")]
#[test]
fn less_popping_at_the_root_keeps_the_root() {
    let grammar = Grammar::from_json(indoc! {r#"
        {
          "scopeName": "source.styled",
          "patterns": [{ "include": "source.css.less" }]
        }
    "#})
    .unwrap();
    let mut highlighter = highlighter(grammar);
    let mut state = State::default();
    let mut out = Vec::new();
    let _ = highlighter.line(") a", &mut state, &mut out);
    let popped: Vec<(usize, Vec<String>)> = out
        .iter()
        .map(|token| {
            let scopes = highlighter
                .scopes(token.stack())
                .map(str::to_owned)
                .collect();
            (token.end(), scopes)
        })
        .collect();
    assert_eq!(popped, vec![(3, vec!["source.styled".to_owned()])]);
    out.clear();
    let _ = highlighter.line("a { b: c; }", &mut state, &mut out);
    assert!(out.iter().any(|token| {
        highlighter
            .scopes(token.stack())
            .any(|scope| scope == "meta.selector.less")
    }));
}
