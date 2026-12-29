//! Which fence names name a language.

use indoc::{formatdoc, indoc};
use nishiki_core::{Limit, Limits};
use rstest::rstest;

use super::{lex, stack_of};
use crate::{Highlighter, Language, State};

/// Whether the second line of `text` is embedded code.
fn second_line_is_embedded(text: &str) -> bool {
    lex(text).get(1).is_some_and(|line| {
        line.iter().any(|(_, scopes)| {
            scopes
                .iter()
                .any(|scope| scope.starts_with("meta.embedded.block."))
        })
    })
}

/// Shiki matches the names without regard to case under Oniguruma's folding.
///
/// The Kelvin sign is `k`, the long s is `s`, `ß` is `ss`, and a ligature is
/// the letters it stands for.
#[rstest]
#[case("ma\u{212a}efile")]
#[case("GNUmake\u{fb01}le")]
#[case("\u{17f}h")]
#[case("ru\u{fb05}")]
#[case("di\u{fb00}")]
#[case("{.ru\u{17f}t .x}")]
#[case("le\u{df}")]
#[case("\u{17f}c\u{df}")]
fn a_fence_name_matches_with_oracles_case_folding(#[case] name: &str) {
    let text = formatdoc! {"
        ```{name}
        let x = 1; + 1
        ```"};
    assert!(second_line_is_embedded(&text), "{name:?}");
}

/// A fold stands for all its letters, so `rußt` reads as `russt` and is no
/// name.
#[test]
fn a_fence_name_with_a_fold_of_other_letters_is_no_name() {
    let sharp_s = indoc! {"
        ```ru\u{df}t
        let x = 1;
        ```
    "}
    .trim_end();
    assert!(!second_line_is_embedded(sharp_s));
}

/// A dot in a fence name matches any one character but a line feed, as the
/// grammar's unescaped dot does in Shiki.
/// A word that starts with a dot matches after any first character.
#[rstest]
#[case("css.erb", "meta.embedded.block.css")]
#[case("cssXerb", "meta.embedded.block.css")]
#[case("css\u{e9}erb", "meta.embedded.block.css")]
#[case("css\u{4e00}erb", "meta.embedded.block.css")]
#[case(".textmate_init", "meta.embedded.block.shellscript")]
#[case("xtextmate_init", "meta.embedded.block.shellscript")]
#[case("\u{e9}textmate_init", "meta.embedded.block.shellscript")]
#[case("{textmate_init", "meta.embedded.block.shellscript")]
#[case("Berksfile.lock", "meta.embedded.block.ruby")]
#[case("coffeeXerb", "meta.embedded.block.coffee")]
#[case("BerksfileXlock", "meta.embedded.block.ruby")]
#[case("Berksfile\u{e9}lock", "meta.embedded.block.ruby")]
#[case("berksfile_LOCK", "meta.embedded.block.ruby")]
fn a_dot_in_a_fence_name_matches_any_one_character(#[case] name: &str, #[case] embedded: &str) {
    let text = formatdoc! {"
        ```{name}
        a
        ```"};
    let found = lex(&text)[1]
        .iter()
        .any(|(_, scopes)| scopes.iter().any(|scope| scope == embedded));
    assert!(found, "{name:?} embeds {embedded}");
}

/// Two dots in a row stand for two characters, so `css..erb` is no name.
#[rstest]
#[case("css..erb")]
#[case("cssx")]
#[case("textmate_init")]
fn a_dot_in_a_fence_name_matches_no_fewer_or_more_characters(#[case] name: &str) {
    let text = formatdoc! {"
        ```{name}
        a
        ```"};
    assert!(!second_line_is_embedded(&text), "{name:?}");
}

#[test]
fn a_caret_does_not_match_where_a_list_took_the_start_of_the_line() {
    // The list consumed the indentation, so `^` matches nowhere in the fence.
    // A type annotation, which ends at `^` or `$`, goes on to the next line.
    // A triple-slash directive, which starts with `^`, is a plain comment.
    let text = indoc! {"
        - a:
          ```ts
          const c: A
          export default c
          ```"};
    assert!(
        stack_of(text, "export")
            .iter()
            .any(|scope| scope == "meta.type.annotation.ts")
    );
    let text = indoc! {r#"
        - a:
          ```ts
          /// <reference types="x" />
          ```"#};
    assert!(
        stack_of(text, "//")
            .iter()
            .any(|scope| scope == "comment.line.double-slash.ts")
    );
}

#[test]
fn a_fence_line_that_runs_out_of_nodes_resumes_the_same_on_a_cache_hit_and_miss() {
    let mut hits = 0;
    for nodes in 1..256 {
        let limits = Limits::builder().nodes(Some(nodes)).build();
        let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
        let mut tokens = Vec::new();
        let mut fence = State::default();
        let _ = highlighter.line("```rust", &mut fence, &mut tokens);
        let mut state = fence;
        let report = highlighter.line("/* open", &mut state, &mut tokens);
        if !report.reached(Limit::Nodes) || state != fence {
            continue;
        }
        hits += 1;
        let mut hit = Vec::new();
        let _ = highlighter.line("x", &mut state, &mut hit);
        let _ = highlighter.line("other", &mut State::default(), &mut tokens);
        let mut miss = Vec::new();
        let mut again = fence;
        let _ = highlighter.line("x", &mut again, &mut miss);
        assert_eq!(hit, miss, "node limit {nodes}");
    }
    assert!(hits > 0, "no node limit stops the fence's push alone");
}

/// Whether `text` has a token in italics.
fn has_italics(text: &str) -> bool {
    lex(text)
        .iter()
        .flatten()
        .any(|(_, scopes)| scopes.iter().any(|scope| scope == "markup.italic.markdown"))
}

#[test]
fn italics_close_before_a_character_that_is_no_word_character() {
    assert!(has_italics("_a_ b"));
    assert!(has_italics("_a_. b"));
}

#[rstest]
#[case('\u{93c}')]
#[case('\u{951}')]
#[case('\u{300}')]
#[case('x')]
fn word_characters_are_the_ones_shiki_measures(#[case] mark: char) {
    assert!(!has_italics(&format!("_a_{mark} b")), "{mark:?} is \\w");
}
