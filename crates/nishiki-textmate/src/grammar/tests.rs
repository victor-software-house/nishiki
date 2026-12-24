use std::sync::{Arc, PoisonError, mpsc};
use std::time::Duration;
use std::{iter, ptr, thread};

use indoc::indoc;
use nishiki_core::__internal::arena::Arena;
use nishiki_core::__internal::context::Stopped;
use nishiki_core::__internal::hand_off::HandOffCall;
use nishiki_core::__internal::limits::Finished;
use nishiki_core::{HandOffTarget, Highlighter, Stack, State, SyntaxIdentity, Token};
use rstest::rstest;

#[cfg(feature = "format")]
use super::tokens;
use super::{
    Grammar, Grammars, LINKED_TABLES, LinkKey, Reason, bytes, linked_table, static_grammar,
};
use crate::compile::link::LinkError;
use crate::compile::{CompileError, UnlinkedGrammar, UnlinkedRule, compile};

/// A grammar with a keyword from its repository and a string with escapes.
const DEMO: &str = indoc! {r##"
    {
      "scopeName": "source.demo",
      "patterns": [
        { "include": "#keywords" },
        {
          "begin": "\"",
          "end": "\"",
          "name": "string.quoted.double.demo",
          "patterns": [{ "match": "\\\\.", "name": "constant.character.escape.demo" }]
        }
      ],
      "repository": {
        "keywords": { "match": "\\b(let|fn)\\b", "name": "keyword.demo" }
      }
    }
"##};

/// Each token of `line`: its text and its scopes, innermost first.
fn tokens(highlighter: &mut Highlighter<Grammar>, line: &str) -> Vec<(String, Vec<String>)> {
    document_tokens(highlighter, &[line]).swap_remove(0)
}

/// The tokens of each of `lines`, lexed in order from the document's start,
/// as [`tokens`] gives them.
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

fn highlighter(grammar: Grammar) -> Highlighter<Grammar> {
    Highlighter::for_grammar(grammar, &Grammars::new()).unwrap()
}

fn error(bytes: &[u8]) -> Reason {
    Grammar::from_bytes(bytes).unwrap_err().0
}

/// A grammar whose rules are `rules`, the first of them its one pattern.
fn grammar_of(rules: Vec<UnlinkedRule>) -> UnlinkedGrammar {
    UnlinkedGrammar {
        scope: "source.crafted".into(),
        rules: rules.into(),
        patterns: vec![0].into(),
        repository: Vec::new().into(),
        injections: Vec::new().into(),
        injection_selector: None,
        inject_to: Vec::new().into(),
    }
}

fn dummy_start(_: &mut Arena, base: u32) -> u32 {
    base
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "matches HandOffTarget::lex_handed signature"
)]
fn dummy_lex(call: HandOffCall<'_>) -> (Finished, Option<Stopped>) {
    (Finished::unspent(call.state), None)
}

const NO_HALT_TARGET: HandOffTarget = HandOffTarget {
    identity: SyntaxIdentity {
        id: "no-halt-demo",
        grammar_scope: "source.nohalt",
        halts: false,
        pops_host: false,
        reads_scopes: &[],
    },
    scope_tables: &[],
    start_embedded: dummy_start,
    lex_handed: dummy_lex,
};

#[test]
fn loading_one_grammar_twice_gives_one_handle() {
    let first = Grammar::from_json(DEMO).unwrap();
    let copy = DEMO.to_owned();
    let second = Grammar::from_json(&copy).unwrap();
    assert_eq!(first, second);
    assert!(ptr::eq(first.0, second.0));
    assert_eq!(first.scope(), "source.demo");
}

#[test]
fn a_loaded_grammar_highlights_a_line() {
    let mut highlighter = highlighter(Grammar::from_json(DEMO).unwrap());
    let tokens = tokens(&mut highlighter, r#"let s = "a\n";"#);
    assert_eq!(
        tokens[0],
        (
            "let".into(),
            vec!["keyword.demo".into(), "source.demo".into()]
        )
    );
    assert!(tokens.contains(&(
        r"\n".into(),
        vec![
            "constant.character.escape.demo".into(),
            "string.quoted.double.demo".into(),
            "source.demo".into(),
        ]
    )));
}

#[test]
fn a_grammar_from_bytes_equals_the_grammar_from_json() {
    let from_json = Grammar::from_json(DEMO).unwrap();
    let bytes = from_json.to_bytes();
    let from_bytes = Grammar::from_bytes(&bytes).unwrap();
    assert_eq!(from_json.0, from_bytes.0);
    assert_eq!(Grammar::from_bytes(&bytes).unwrap(), from_bytes);
    let line = r#"fn f() { "x\"y" }"#;
    assert_eq!(
        tokens(&mut highlighter(from_json), line),
        tokens(&mut highlighter(from_bytes), line)
    );
}

#[test]
fn one_set_links_once() {
    let grammar = Grammar::from_json(DEMO).unwrap();
    let set: Grammars = iter::once(grammar).collect();
    let first = Highlighter::for_grammar(grammar, &set).unwrap();
    let second = Highlighter::for_grammar(grammar, &set).unwrap();
    assert!(ptr::eq(first.lexer().table, second.lexer().table));
    assert_eq!(first.grammar(), grammar);
}

/// A grammar whose braces hold `source.inner`.
const OUTER: &str = indoc! {r#"
    {
      "scopeName": "source.outer",
      "patterns": [
        { "match": "\\bouter\\b", "name": "keyword.outer" },
        {
          "begin": "\\{",
          "end": "\\}",
          "name": "meta.block.outer",
          "patterns": [{ "include": "source.inner" }]
        }
      ]
    }
"#};

/// A grammar whose parentheses hold `source.outer`.
const INNER: &str = indoc! {r#"
    {
      "scopeName": "source.inner",
      "patterns": [
        { "match": "\\binner\\b", "name": "keyword.inner" },
        {
          "begin": "\\(",
          "end": "\\)",
          "name": "meta.group.inner",
          "patterns": [{ "include": "source.outer" }]
        }
      ]
    }
"#};

/// Task 2.3 of `openspec/changes/archive/2026-11-10-grammar-api`.
///
/// Each root links twice, once per insertion order, into two tables.
/// Both tables lex its line the same.
/// Each keyword gets its own grammar's scope, so each include resolved.
#[rstest]
#[case::outer(OUTER, "outer { inner ( outer { inner } ) }")]
#[case::inner(INNER, "inner ( outer { inner ( outer ) } )")]
fn two_grammars_that_include_each_other_link_in_either_order(
    #[case] root: &str,
    #[case] line: &str,
    #[values("outer", "inner")] word: &str,
) {
    let outer = Grammar::from_json(OUTER).unwrap();
    let inner = Grammar::from_json(INNER).unwrap();
    let in_order: Grammars = [outer, inner].into_iter().collect();
    let reversed: Grammars = [inner, outer].into_iter().collect();
    let root = Grammar::from_json(root).unwrap();
    let mut first = Highlighter::for_grammar(root, &in_order).unwrap();
    let mut second = Highlighter::for_grammar(root, &reversed).unwrap();
    assert!(!ptr::eq(first.lexer().table, second.lexer().table));
    let lexed = tokens(&mut first, line);
    assert_eq!(lexed, tokens(&mut second, line), "{line}");
    let keyword = format!("keyword.{word}");
    let found: Vec<&Vec<String>> = lexed
        .iter()
        .filter(|(text, _)| text == word)
        .map(|(_, scopes)| scopes)
        .collect();
    assert_eq!(found.len(), 2, "{line}: {lexed:?}");
    assert!(
        found.iter().all(|scopes| scopes[0] == keyword),
        "{line}: {lexed:?}"
    );
}

#[test]
fn links_of_one_set_on_many_threads_end_with_one_table() {
    let grammar =
        Grammar::from_json(r#"{ "scopeName": "source.racing", "patterns": [] }"#).unwrap();
    let set = Grammars::new();
    let tables: Vec<_> = thread::scope(|scope| {
        #[expect(
            clippy::needless_collect,
            reason = "spawn all worker threads before joining so they link concurrently"
        )]
        let links: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| linked_table(grammar, &set).unwrap()))
            .collect();
        links.into_iter().map(|link| link.join().unwrap()).collect()
    });
    assert!(tables.iter().all(|&table| ptr::eq(table, tables[0])));
}

/// A link in progress for one key, made by containing that key's lock, must
/// not hold up a link of another key.
#[test]
fn a_link_waits_only_for_links_of_its_own_key() {
    let busy = Grammar::from_json(r#"{ "scopeName": "source.busy", "patterns": [] }"#).unwrap();
    let other = Grammar::from_json(r#"{ "scopeName": "source.other", "patterns": [] }"#).unwrap();
    let key = LinkKey {
        root: busy,
        set: Vec::new(),
        handed: None,
        default_handed: Vec::new(),
    };
    let slot = Arc::clone(
        LINKED_TABLES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(key)
            .or_default(),
    );
    let held = slot.lock().unwrap();
    let (send, receive) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(move || send.send(linked_table(other, &Grammars::new()).is_ok()));
        let linked = receive.recv_timeout(Duration::from_secs(30));
        drop(held);
        assert_eq!(linked, Ok(true));
    });
}

#[test]
fn a_set_keeps_one_grammar_per_scope() {
    let demo = Grammar::from_json(DEMO).unwrap();
    let other =
        Grammar::from_json(&DEMO.replace(r#""keyword.demo""#, r#""storage.demo""#)).unwrap();
    let mut set = Grammars::new();
    assert_eq!(set.insert(demo), None);
    assert_eq!(set.insert(other), Some(demo));
    assert_eq!(set.get("source.demo"), Some(other));
    assert_eq!(set.get("source.other"), None);
}

const FAILING: &str = indoc! {r#"
    {
        "scopeName": "source.failing",
        "patterns": [{ "begin": "<", "end": ">", "patterns": [{ "include": "source.nohalt" }] }]
    }
"#};

#[test]
fn a_link_the_engine_refuses_fails() {
    let mut set = Grammars::new();
    set.hand_off(NO_HALT_TARGET);
    let failed = Highlighter::for_grammar(Grammar::from_json(FAILING).unwrap(), &set);
    assert!(matches!(failed.unwrap_err().0, Reason::Link(_)));
}

#[test]
fn a_failed_link_keeps_no_entry() {
    let grammar =
        Grammar::from_json(&FAILING.replace(r#""source.failing""#, r#""source.failing.entry""#))
            .unwrap();
    let mut set = Grammars::new();
    set.hand_off(NO_HALT_TARGET);
    let failed = linked_table(grammar, &set).unwrap_err();
    assert!(
        matches!(failed.0, Reason::Link(LinkError::NoHalt("no-halt-demo"))),
        "{failed:?}"
    );
    let kept = LINKED_TABLES
        .lock()
        .unwrap()
        .contains_key(&LinkKey::new(grammar, &set));
    assert!(!kept);
}

/// A reversed interval such as `{1,0}` repeats at most once, possessively.
#[test]
fn a_reversed_interval_repeats_at_most_once() {
    let grammar = Grammar::from_json(indoc! {r#"
        {
          "scopeName": "source.wrap",
          "patterns": [
            {
              "begin": "^\\s+{1,0}(//[!/]+)",
              "end": "$",
              "name": "comment.doc.wrap",
              "beginCaptures": { "1": { "name": "punctuation.doc.wrap" } }
            },
            { "begin": "\\s+{1,0}/\\*[!*]+", "end": "\\*/", "name": "comment.block.doc.wrap" }
          ]
        }
    "#})
    .unwrap();
    let mut highlighter = highlighter(grammar);
    let scopes = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    assert_eq!(
        tokens(&mut highlighter, "//! x").first(),
        Some(&(
            "//!".to_owned(),
            scopes(&["punctuation.doc.wrap", "comment.doc.wrap", "source.wrap"])
        ))
    );
    let block = tokens(&mut highlighter, "/** x */");
    assert!(
        block
            .iter()
            .all(|(_, names)| names.first().map(String::as_str) == Some("comment.block.doc.wrap"))
    );
}

#[test]
fn json_without_a_scope_fails() {
    let failed = Grammar::from_json(r#"{ "patterns": [] }"#).unwrap_err();
    assert!(matches!(failed.0, Reason::Compile(_)));
}

#[test]
fn text_that_is_not_json_fails() {
    let failed = Grammar::from_json("not json").unwrap_err();
    assert!(
        matches!(&failed.0, Reason::Compile(CompileError::Json(source)) if source.is_syntax()),
        "{failed:?}"
    );
}

#[test]
fn bytes_of_another_version_fail() {
    let mut bytes = Grammar::from_json(DEMO).unwrap().to_bytes();
    bytes[8] = 2;
    assert!(matches!(
        error(&bytes),
        Reason::Version {
            found: 2,
            expected: 1
        }
    ));
}

#[test]
fn bytes_without_the_magic_fail() {
    assert!(matches!(error(b"not a grammar"), Reason::NotGrammarBytes));
    assert!(matches!(error(b""), Reason::NotGrammarBytes));
}

#[test]
fn every_truncation_fails() {
    let bytes = Grammar::from_json(DEMO).unwrap().to_bytes();
    for end in 0..bytes.len() {
        assert!(bytes::read(&bytes[..end]).is_err(), "cut at {end}");
    }
}

/// The header's length differs from the body's, and the body starts at
/// offset 16.
#[test]
fn bytes_past_the_end_fail() {
    let mut longer = Grammar::from_json(DEMO).unwrap().to_bytes();
    longer.push(0);
    let failed = bytes::read(&longer).unwrap_err();
    assert!(matches!(failed, Reason::Malformed { at: 16 }), "{failed:?}");
}

#[test]
fn a_rule_index_out_of_range_fails() {
    let mut grammar = compile(DEMO).unwrap();
    let count = grammar.rules.len();
    grammar.patterns.to_mut().push(count);
    assert!(matches!(
        bytes::read(&bytes::write(&grammar)),
        Err(Reason::Malformed { at: _ })
    ));
}

/// The top level names the rule twice, and the body that contains it starts at
/// offset 16.
#[test]
fn a_rule_named_twice_fails() {
    let mut grammar = compile(DEMO).unwrap();
    let first = grammar.patterns[0];
    grammar.patterns.to_mut().push(first);
    let failed = bytes::read(&bytes::write(&grammar)).unwrap_err();
    assert!(matches!(failed, Reason::Malformed { at: 16 }), "{failed:?}");
}

#[test]
fn a_repository_out_of_order_fails() {
    let mut grammar = compile(DEMO).unwrap();
    let count = grammar.rules.len();
    grammar.repository.to_mut().push(("a".into(), count));
    grammar.rules.to_mut().push(UnlinkedRule::default());
    assert!(matches!(
        bytes::read(&bytes::write(&grammar)),
        Err(Reason::Malformed { at: _ })
    ));
    grammar
        .repository
        .to_mut()
        .sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
    bytes::read(&bytes::write(&grammar)).unwrap();
}

/// Where the first rule of a grammar from [`grammar_of`] starts: after the
/// header, the scope with its length, and the count of rules.
const CRAFTED_RULES_AT: usize = 16 + 4 + "source.crafted".len() + 4;

/// The bytes of a rule with one pattern and nothing else: twelve flags, three
/// counts and one rule index.
const ONE_PATTERN_RULE: usize = 12 + 3 * 4 + 4;

#[test]
fn a_rule_that_names_itself_fails() {
    let grammar = grammar_of(vec![UnlinkedRule {
        patterns: vec![0].into(),
        ..UnlinkedRule::default()
    }]);
    let failed = bytes::read(&bytes::write(&grammar)).unwrap_err();
    assert!(
        matches!(
            failed,
            Reason::Malformed {
                at: CRAFTED_RULES_AT
            }
        ),
        "{failed:?}"
    );
}

/// The 128th rule sits at the limit, so the error names it for its child.
#[test]
fn rules_nested_past_the_depth_limit_fail() {
    let chain = |levels: usize| {
        grammar_of(
            (0..levels)
                .map(|id| UnlinkedRule {
                    patterns: if id + 1 < levels { vec![id + 1].into() } else { Vec::new().into() },
                    ..UnlinkedRule::default()
                })
                .collect(),
        )
    };
    bytes::read(&bytes::write(&chain(128))).unwrap();
    let failed = bytes::read(&bytes::write(&chain(129))).unwrap_err();
    assert!(
        matches!(failed, Reason::Malformed { at } if at == CRAFTED_RULES_AT + 127 * ONE_PATTERN_RULE),
        "{failed:?}"
    );
}

#[test]
fn a_count_larger_than_the_bytes_fails_before_it_allocates() {
    let mut bytes = Grammar::from_json(DEMO).unwrap().to_bytes();
    let scope_length = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    let rule_count_at = 20 + usize::try_from(scope_length).unwrap();
    bytes[rule_count_at..rule_count_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(error(&bytes), Reason::Malformed { at } if at == rule_count_at));
}

/// Every grammar in `tests/engine/grammars/` writes a Rust file that `syn`
/// reads, so [`Grammar::to_rust`] lays each one out with prettyplease.
#[cfg(feature = "format")]
#[test]
fn every_engine_grammar_writes_rust_that_parses() {
    use std::fs;

    let dir = crate::workspace_path("tests/engine/grammars");
    let mut grammars = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "json")
            || path.file_name().is_some_and(|name| name == "tables.json")
        {
            continue;
        }
        let grammar = Grammar::from_json(&fs::read_to_string(&path).unwrap()).unwrap();
        let file = tokens::static_file(grammar);
        assert!(syn::parse2::<syn::File>(file).is_ok(), "{}", path.display());
        grammars += 1;
    }
    assert_ne!(grammars, 0);
}

/// A model the compiler did not write, handed to `static_grammar` unchecked,
/// links to a rule that matches nothing or fails to link, and never panics.
#[test]
fn an_unchecked_static_grammar_links_without_a_panic() {
    let past_the_end = static_grammar(Box::leak(Box::new(grammar_of(vec![UnlinkedRule {
        patterns: vec![7].into(),
        ..UnlinkedRule::default()
    }]))));
    let mut highlighter = Highlighter::for_grammar(past_the_end, &Grammars::new()).unwrap();
    assert_eq!(
        tokens(&mut highlighter, "let"),
        [("let".to_owned(), vec!["source.crafted".to_owned()])]
    );
    let names_itself = static_grammar(Box::leak(Box::new(grammar_of(vec![UnlinkedRule {
        patterns: vec![0].into(),
        ..UnlinkedRule::default()
    }]))));
    let failed = Highlighter::for_grammar(names_itself, &Grammars::new());
    assert!(matches!(
        failed.unwrap_err().0,
        Reason::Link(LinkError::TooDeep)
    ));
}

/// Two custom hand-off targets with the same identity but different lexers do
/// not collide in the linked-grammar cache.
#[test]
fn distinct_hand_off_callbacks_with_same_identity_do_not_collide() {
    fn start(_: &mut Arena, base: u32) -> u32 {
        base
    }

    fn emit_scope(call: HandOffCall<'_>, name: &str) -> (Finished, Option<Stopped>) {
        let HandOffCall {
            line,
            state,
            arena,
            out,
            scratch: _,
            core: _,
            limits: _,
            report: _,
            first_token: _,
            host_scope: _,
            before: _,
            after: _,
            no_halts: _,
        } = call;
        let stack = arena
            .named_scope(name)
            .and_then(|scope| arena.child(state, scope))
            .unwrap_or(state);
        out.push(Token::from_parts(line.text.len(), Stack::from_raw(stack)));
        (Finished::unspent(state), None)
    }

    fn lex_alpha(call: HandOffCall<'_>) -> (Finished, Option<Stopped>) {
        emit_scope(call, "custom.alpha")
    }

    fn lex_beta(call: HandOffCall<'_>) -> (Finished, Option<Stopped>) {
        emit_scope(call, "custom.beta")
    }

    let identity = SyntaxIdentity {
        id: "custom",
        grammar_scope: "source.custom",
        halts: true,
        pops_host: false,
        reads_scopes: &[],
    };
    let alpha = HandOffTarget {
        identity,
        scope_tables: &[],
        start_embedded: start,
        lex_handed: lex_alpha,
    };
    let beta = HandOffTarget {
        identity,
        scope_tables: &[],
        start_embedded: start,
        lex_handed: lex_beta,
    };
    let root = Grammar::from_json(indoc! {r#"
        {
          "scopeName": "source.host",
          "patterns": [
            { "begin": "^---$", "while": "^", "patterns": [{ "include": "source.custom" }] }
          ]
        }
    "#})
    .unwrap();
    let mut set_alpha = Grammars::new();
    set_alpha.hand_off(alpha);
    let mut set_beta = Grammars::new();
    set_beta.hand_off(beta);
    let mut hi_alpha = Highlighter::for_grammar(root, &set_alpha).unwrap();
    let mut hi_beta = Highlighter::for_grammar(root, &set_beta).unwrap();
    assert_eq!(
        document_tokens(&mut hi_alpha, &["---", "hello"])[1],
        [(
            "hello".to_owned(),
            vec!["custom.alpha".to_owned(), "source.host".to_owned()]
        )]
    );
    assert_eq!(
        document_tokens(&mut hi_beta, &["---", "hello"])[1],
        [(
            "hello".to_owned(),
            vec!["custom.beta".to_owned(), "source.host".to_owned()]
        )]
    );
}
