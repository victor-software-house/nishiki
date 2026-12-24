//! The compiler and the linker on small grammars and hand-off targets.

use indoc::indoc;

use super::link::{LinkError, link};
use super::{CompileError, UnlinkedGrammar, compile};
use crate::table::{Grammar, Matching, NONE};

/// The grammar of `json`, which must compile.
fn grammar(json: &str) -> UnlinkedGrammar {
    compile(json).unwrap()
}

/// The patterns of the rules in `rule`'s list.
fn list_patterns(grammar: &Grammar, rule: usize) -> Vec<&'static str> {
    let list = grammar.rules[rule].list;
    grammar.lists[list]
        .rules
        .iter()
        .map(|&id| grammar.patterns[grammar.rules[id].begin].source)
        .collect()
}

#[test]
fn a_repeated_key_keeps_its_first_place_and_its_last_value() {
    use super::json::{Json, Number};
    let parsed = Json::parse(r#"{"a": 1, "b": 2, "a": 3}"#).unwrap();
    assert_eq!(
        parsed,
        Json::Object(vec![
            ("a".to_owned(), Json::Number(Number::Unsigned(3))),
            ("b".to_owned(), Json::Number(Number::Unsigned(2))),
        ])
    );
}

#[test]
fn a_grammar_without_a_scope_does_not_compile() {
    let error = compile(r#"{"patterns": []}"#).unwrap_err();
    assert!(matches!(error, CompileError::NoScope), "{error:?}");
}

#[test]
fn text_that_ends_inside_its_json_does_not_compile() {
    let error = compile("[").unwrap_err();
    assert!(
        matches!(&error, CompileError::Json(source) if source.is_eof()),
        "{error:?}"
    );
}

#[test]
fn includes_inside_a_grammar_are_followed() {
    let root = grammar(indoc! {r##"
        {
          "scopeName": "source.a",
          "patterns": [{"include": "#word"}, {"include": "$self"}, {"match": "b"}],
          "repository": {
            "word": {"patterns": [{"match": "a", "name": "keyword.a"}, {"include": "#word"}]}
          }
        }
    "##});
    let tables = link(&root, &[], None, &[]).unwrap();
    assert_eq!(list_patterns(tables, tables.root), ["a", "b"]);
}

#[test]
fn a_rule_with_only_an_include_holds_it() {
    let root = grammar(indoc! {r##"
        {
          "scopeName": "source.a",
          "patterns": [{"include": "#alias"}],
          "repository": {
            "alias": {"include": "#word"},
            "word": {"match": "a"}
          }
        }
    "##});
    let tables = link(&root, &[], None, &[]).unwrap();
    assert_eq!(list_patterns(tables, tables.root), ["a"]);
}

#[test]
fn nested_repositories_shadow_outer_ones() {
    let root = grammar(indoc! {r##"
        {
          "scopeName": "source.a",
          "patterns": [
            {"include": "#word"},
            {"patterns": [{"include": "#word"}], "repository": {"word": {"match": "inner"}}}
          ],
          "repository": {"word": {"match": "outer"}}
        }
    "##});
    let tables = link(&root, &[], None, &[]).unwrap();
    assert_eq!(list_patterns(tables, tables.root), ["outer", "inner"]);
}

#[test]
fn grammars_that_include_each_other_link_in_either_order() {
    let a = grammar(indoc! {r#"
        {"scopeName": "source.a", "patterns": [{"match": "a"}, {"include": "source.b"}]}
    "#});
    let b = grammar(indoc! {r#"
        {
          "scopeName": "source.b",
          "patterns": [{"match": "b"}, {"include": "source.a"}, {"include": "$base"}]
        }
    "#});
    let root_first = link(&a, &[&a, &b], None, &[]).unwrap();
    assert_eq!(list_patterns(root_first, root_first.root), ["a", "b"]);
    let root_last = link(&a, &[&b, &a], None, &[]).unwrap();
    assert_eq!(list_patterns(root_last, root_last.root), ["a", "b"]);
}

#[test]
fn an_include_of_a_missing_grammar_drops_its_rule() {
    let root = grammar(indoc! {r#"
        {
          "scopeName": "source.a",
          "patterns": [
            {"begin": "x", "end": "y", "patterns": [{"include": "source.missing"}]},
            {"begin": "p", "end": "q", "patterns": [{"include": "source.missing"}, {"match": "r"}]}
          ]
        }
    "#});
    let tables = link(&root, &[], None, &[]).unwrap();
    assert_eq!(list_patterns(tables, tables.root), ["p"]);
}

#[test]
fn captures_take_the_order_of_their_numbers() {
    let root = grammar(indoc! {r#"
        {
          "scopeName": "source.a",
          "patterns": [
            {
              "match": "(a)(b)",
              "captures": {
                "2": {"name": "two"},
                "1": {"name": "one", "patterns": [{"match": "a"}]},
                "x": {"name": "no"}
              }
            }
          ]
        }
    "#});
    let tables = link(&root, &[], None, &[]).unwrap();
    let rule = &tables.rules[tables.lists[tables.rules[tables.root].list].rules[0]];
    let indices: Vec<usize> = rule.captures.iter().map(|c| c.index).collect();
    assert_eq!(indices, [1, 2]);
    assert_ne!(rule.captures[0].retokenize, NONE);
    assert_eq!(rule.captures[1].retokenize, NONE);
    assert_eq!(
        tables.rules[rule.captures[0].retokenize].matching,
        Matching::Container
    );
}

#[test]
fn injections_keep_the_order_of_the_text() {
    let root = grammar(indoc! {r#"
        {
          "scopeName": "source.a",
          "patterns": [],
          "injections": {"R:z": {"match": "z"}, "L:a": {"match": "a"}}
        }
    "#});
    let tables = link(&root, &[], None, &[]).unwrap();
    let selectors: Vec<&str> = tables.injections.iter().map(|i| i.selector).collect();
    assert_eq!(selectors, ["R:z", "L:a"]);
}

#[test]
fn a_grammar_injects_itself_where_it_names_the_root() {
    let root = grammar(r#"{"scopeName": "source.a", "patterns": []}"#);
    let injected = grammar(indoc! {r#"
        {
          "scopeName": "source.i",
          "injectionSelector": "L:source.a",
          "injectTo": ["source.a"],
          "patterns": [{"match": "i"}]
        }
    "#});
    let tables = link(&root, &[&injected], None, &[]).unwrap();
    assert_eq!(tables.injections.len(), 1);
}

/// A repository of `entries` rules, each including the next, and a root
/// that includes the first.
fn chain(entries: usize) -> String {
    chain_with_root(entries, r##"{"include": "#r0"}"##)
}

/// The chain of [`chain`], with a root that includes every entry from the
/// far end.
/// Each entry then compiles after the one it includes, so the link never
/// nests deep while it compiles.
fn chain_from_far_end(entries: usize) -> String {
    let includes: Vec<String> = (0..entries)
        .rev()
        .map(|i| format!(r##"{{"include": "#r{i}"}}"##))
        .collect();
    chain_with_root(entries, &includes.join(", "))
}

/// A repository of `entries` rules, each including the next, and a root
/// whose patterns are `root`.
fn chain_with_root(entries: usize, root: &str) -> String {
    let repository: Vec<String> = (0..entries)
        .map(|i| {
            format!(
                r##""r{i}": {{"patterns": [{{"include": "#r{}"}}, {{"match": "m{i}"}}]}}"##,
                i + 1
            )
        })
        .collect();
    format!(
        r#"{{"scopeName": "source.a", "patterns": [{root}], "repository": {{{}}}}}"#,
        repository.join(", ")
    )
}

#[test]
fn a_chain_of_includes_past_the_depth_bound_is_refused() {
    let root = grammar(&chain(100_000));
    assert_eq!(link(&root, &[], None, &[]).unwrap_err(), LinkError::TooDeep);
}

#[test]
fn a_chain_of_includes_within_the_depth_bound_links() {
    let root = grammar(&chain(200));
    let tables = link(&root, &[], None, &[]).unwrap();
    assert_eq!(list_patterns(tables, tables.root).len(), 200);
}

#[test]
fn a_long_chain_compiled_from_its_far_end_is_refused() {
    let root = grammar(&chain_from_far_end(100_000));
    assert_eq!(
        link(&root, &[], None, &[]).unwrap_err(),
        LinkError::TooLarge
    );
}

#[test]
fn a_short_chain_compiled_from_its_far_end_links() {
    let root = grammar(&chain_from_far_end(1_000));
    let tables = link(&root, &[], None, &[]).unwrap();
    assert_eq!(list_patterns(tables, tables.root).len(), 1_000);
}

mod hand_offs {
    use std::ptr;

    use indoc::indoc;
    use nishiki_core::__internal::arena::Arena;
    use nishiki_core::__internal::context::Stopped;
    use nishiki_core::__internal::hand_off::HandOffCall;
    use nishiki_core::__internal::limits::Finished;
    use nishiki_core::{HandOffTarget, SyntaxIdentity};
    use rstest::rstest;

    use super::{LinkError, grammar, list_patterns};
    use crate::compile::link::link;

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

    const fn target(
        id: &'static str,
        scope: &'static str,
        reads_scopes: &'static [&'static str],
    ) -> HandOffTarget {
        HandOffTarget {
            identity: SyntaxIdentity {
                id,
                grammar_scope: scope,
                halts: true,
                pops_host: false,
                reads_scopes,
            },
            scope_tables: &[],
            start_embedded: dummy_start,
            lex_handed: dummy_lex,
        }
    }

    const CSS: HandOffTarget = target("css", "source.css", &[]);
    const HTML: HandOffTarget = target("html", "text.html.basic", &[]);
    const PHP: HandOffTarget = target("php", "source.php", &["text.html.basic"]);
    const RUST: HandOffTarget = HandOffTarget {
        identity: SyntaxIdentity {
            id: "rust",
            grammar_scope: "source.rust",
            halts: false,
            pops_host: false,
            reads_scopes: &[],
        },
        ..CSS
    };
    const DEFAULTS: &[HandOffTarget] = &[CSS, HTML, PHP, RUST];
    const ONLY_CSS: &[HandOffTarget] = &[CSS];

    /// A grammar whose `style` region includes CSS whole, and one CSS rule.
    fn styled() -> super::UnlinkedGrammar {
        grammar(indoc! {r#"
            {
              "scopeName": "source.a",
              "patterns": [
                {
                  "begin": "<style>",
                  "end": "</style>",
                  "patterns": [{"match": "!"}, {"include": "source.css"}, {"match": "\\?"}]
                },
                {"include": "source.css#escapes"}
              ]
            }
        "#})
    }

    fn css() -> super::UnlinkedGrammar {
        grammar(indoc! {r#"
            {
              "scopeName": "source.css",
              "patterns": [{"match": "css"}],
              "repository": {"escapes": {"match": "\\\\."}}
            }
        "#})
    }

    #[test]
    fn a_hand_lexed_grammar_missing_from_the_set_is_handed_off() {
        let tables = link(&styled(), &[], None, DEFAULTS).unwrap();
        assert_eq!(tables.hand_offs.len(), 1);
        assert_eq!(tables.hand_offs[0].target, CSS);
        assert_eq!(list_patterns(tables, tables.root), ["<style>"]);
        let style = tables.lists[tables.rules[tables.root].list].rules[0];
        assert_eq!(list_patterns(tables, style), ["!", "\\?"]);
        let hand_off = tables.hand_off(tables.rules[style].list).unwrap();
        assert_eq!(tables.lists[hand_off.before].rules.len(), 1);
        assert_eq!(tables.lists[hand_off.after].rules.len(), 1);
    }

    #[test]
    fn a_grammar_in_the_set_wins_over_its_hand_lexer() {
        let css = css();
        let tables = link(&styled(), &[&css], None, DEFAULTS).unwrap();
        assert!(tables.hand_offs.is_empty());
        assert_eq!(list_patterns(tables, tables.root), ["<style>", "\\\\."]);
    }

    #[test]
    fn a_listed_hand_lexer_wins_and_its_grammar_serves_fragments() {
        let css = css();
        let tables = link(&styled(), &[&css], Some(&[CSS]), DEFAULTS).unwrap();
        assert_eq!(tables.hand_offs.len(), 1);
        assert_eq!(list_patterns(tables, tables.root), ["<style>", "\\\\."]);
    }

    #[test]
    fn the_first_of_several_hand_offs_in_one_list_takes_the_region() {
        let root = grammar(indoc! {r#"
            {
              "scopeName": "source.a",
              "patterns": [{ "include": "source.css" }, { "include": "text.html.basic" }]
            }
        "#});
        let tables = link(&root, &[], Some(&[CSS, HTML]), DEFAULTS).unwrap();
        let targets: Vec<HandOffTarget> = tables.hand_offs.iter().map(|h| h.target).collect();
        assert_eq!(targets, [CSS]);
    }

    #[test]
    fn the_language_that_reads_the_others_takes_the_region() {
        let root = grammar(indoc! {r#"
            {
              "scopeName": "source.a",
              "patterns": [{ "include": "text.html.basic" }, { "include": "source.php" }]
            }
        "#});
        let tables = link(&root, &[], None, DEFAULTS).unwrap();
        let targets: Vec<HandOffTarget> = tables.hand_offs.iter().map(|h| h.target).collect();
        assert_eq!(targets, [PHP]);
    }

    #[rstest]
    #[case::by_default(None)]
    #[case::by_name(Some(ONLY_CSS))]
    fn a_halt_with_last_match_end_hands_off(#[case] handed: Option<&[HandOffTarget]>) {
        let root = grammar(indoc! {r#"
            {
              "scopeName": "source.a",
              "patterns": [
                { "begin": "<", "end": "\\G>", "patterns": [{ "include": "source.css" }] }
              ]
            }
        "#});
        let tables = link(&root, &[], handed, DEFAULTS).unwrap();
        let targets: Vec<HandOffTarget> = tables.hand_offs.iter().map(|h| h.target).collect();
        assert_eq!(targets, [CSS]);
    }

    fn ended_rust() -> super::UnlinkedGrammar {
        grammar(indoc! {r#"
            {
              "scopeName": "source.a",
              "patterns": [
                { "begin": "<", "end": ">", "patterns": [{ "include": "source.rust" }] }
              ]
            }
        "#})
    }

    #[test]
    fn a_lexer_that_cannot_halt_takes_no_region_with_an_end() {
        let tables = link(&ended_rust(), &[], None, DEFAULTS).unwrap();
        assert!(tables.hand_offs.is_empty());
    }

    #[test]
    fn a_named_lexer_that_cannot_halt_refuses_a_region_with_an_end() {
        assert_eq!(
            link(&ended_rust(), &[], Some(&[RUST]), DEFAULTS).err(),
            Some(LinkError::NoHalt("rust"))
        );
    }

    #[test]
    fn empty_scope_table_target_before_static_target_uses_the_static_tables() {
        const TABLE_A: &[&[&str]] = &[&["source.a"]];
        let mut with_tables = HTML;
        with_tables.scope_tables = TABLE_A;
        let root = grammar(indoc! {r#"
            {
              "scopeName": "source.mix",
              "patterns": [
                { "begin": "<a>", "end": "</a>", "patterns": [{ "include": "source.css" }] },
                { "begin": "<b>", "end": "</b>", "patterns": [{ "include": "text.html.basic" }] }
              ]
            }
        "#});
        let tables = link(&root, &[], Some(&[CSS, with_tables]), &[]).unwrap();
        assert!(ptr::eq(tables.scope_tables, TABLE_A));
    }

    #[test]
    fn distinct_non_empty_scope_tables_are_refused() {
        const TABLE_A: &[&[&str]] = &[&["source.a"]];
        const TABLE_B: &[&[&str]] = &[&["source.b"]];
        let mut first = CSS;
        first.scope_tables = TABLE_A;
        let mut second = HTML;
        second.scope_tables = TABLE_B;
        let root = grammar(indoc! {r#"
            {
              "scopeName": "source.mix",
              "patterns": [
                { "begin": "<a>", "end": "</a>", "patterns": [{ "include": "source.css" }] },
                { "begin": "<b>", "end": "</b>", "patterns": [{ "include": "text.html.basic" }] }
              ]
            }
        "#});
        assert_eq!(
            link(&root, &[], Some(&[first, second]), &[]).err(),
            Some(LinkError::MixedScopeTables)
        );
    }

    #[test]
    fn equal_scope_table_contents_at_distinct_addresses_link() {
        let table_a: &'static [&'static [&'static str]] =
            Box::leak(vec![&["source.a"][..]].into_boxed_slice());
        let table_b: &'static [&'static [&'static str]] =
            Box::leak(vec![&["source.a"][..]].into_boxed_slice());
        assert!(!ptr::eq(table_a, table_b));
        let mut first = CSS;
        first.scope_tables = table_a;
        let mut second = HTML;
        second.scope_tables = table_b;
        let root = grammar(indoc! {r#"
            {
              "scopeName": "source.mix",
              "patterns": [
                { "begin": "<a>", "end": "</a>", "patterns": [{ "include": "source.css" }] },
                { "begin": "<b>", "end": "</b>", "patterns": [{ "include": "text.html.basic" }] }
              ]
            }
        "#});
        let tables = link(&root, &[], Some(&[first, second]), &[]).unwrap();
        assert_eq!(tables.scope_tables, table_a);
    }

    #[test]
    fn all_empty_scope_tables_keep_the_empty_slice() {
        const EMPTY: &[&[&str]] = &[];
        let root = grammar(indoc! {r#"
            {
              "scopeName": "source.mix",
              "patterns": [
                { "begin": "<a>", "end": "</a>", "patterns": [{ "include": "source.css" }] },
                { "begin": "<b>", "end": "</b>", "patterns": [{ "include": "text.html.basic" }] }
              ]
            }
        "#});
        let tables = link(&root, &[], Some(&[CSS, HTML]), &[]).unwrap();
        assert_eq!(tables.scope_tables, EMPTY);
    }
}
