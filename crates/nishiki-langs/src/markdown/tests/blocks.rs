//! Lists, quotes, headings, tables and the limits a hostile line reaches.

use indoc::indoc;
use nishiki_core::{Limit, Limits};
use rstest::rstest;

use super::{lex, scope_of, stack_of};
use crate::{Highlighter, Language, State};

#[test]
fn a_shebang_is_not_special_inside_a_fence() {
    let text = indoc! {"
        ```ts
        #!/usr/bin/env node
        ```
    "};
    let shebang = lex(text)
        .iter()
        .flatten()
        .any(|(_, scopes)| scopes.iter().any(|s| s == "comment.line.shebang.ts"));
    assert!(!shebang, "only the first line of the document can be one");
}

#[test]
fn another_language_is_plain_text_with_its_info_string() {
    let text = indoc! {"
        ```haskell
        # not a heading
        ```
    "};
    assert_eq!(scope_of(text, "haskell"), "fenced_code.block.language");
    assert_eq!(
        stack_of(text, "# not a heading"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
}

#[test]
fn a_longer_fence_is_not_closed_by_a_shorter_one() {
    let text = indoc! {"
        ````
        ```
        still inside
        ````
        outside
    "};
    assert_eq!(
        stack_of(text, "still inside"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
    assert_eq!(scope_of(text, "outside"), "meta.paragraph.markdown");
}

#[test]
fn a_markdown_fence_embeds_markdown() {
    let text = indoc! {"
        ````md
        # inner
        ```rust
        fn f() {}
        ```
        ````
    "};
    assert_eq!(
        stack_of(text, "inner"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.markdown",
            "markup.heading.markdown",
            "heading.1.markdown",
            "entity.name.section.markdown",
        ]
    );
}

#[test]
fn a_list_continues_over_blank_lines_and_indented_lines() {
    let text = indoc! {"
        - a

          b
        c
    "};
    assert_eq!(
        stack_of(text, "b"),
        [
            "text.html.markdown",
            "markup.list.unnumbered.markdown",
            "meta.paragraph.markdown",
        ]
    );
    assert_eq!(
        stack_of(text, "c"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
}

#[test]
fn a_quote_ends_at_a_line_without_the_marker() {
    let text = indoc! {"
        > a
        b
    "};
    assert_eq!(
        stack_of(text, "a"),
        [
            "text.html.markdown",
            "markup.quote.markdown",
            "meta.paragraph.markdown"
        ]
    );
    assert_eq!(
        stack_of(text, "b"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
}

#[test]
fn setext_underline_follows_its_paragraph() {
    let text = indoc! {"
        Title
        =====
    "};
    assert_eq!(scope_of(text, "====="), "markup.heading.setext.1.markdown");
}

#[test]
fn table_cells_hold_inline_markup() {
    let text = "| a | *b* |";
    assert_eq!(scope_of(text, "b"), "markup.italic.markdown");
    assert_eq!(scope_of(text, "|"), "punctuation.definition.table.markdown");
}

#[test]
fn html_comment_spans_lines() {
    let text = indoc! {"
        <!-- a
        *b*
        -->
        *c*
    "};
    assert_eq!(scope_of(text, "*b*"), "comment.block.html");
    assert_eq!(scope_of(text, "c"), "markup.italic.markdown");
}

#[test]
fn unicode_whitespace_is_whitespace() {
    // `**x<NBSP>**` cannot close: `\S` must precede the closing `**`.
    assert_eq!(
        scope_of("**x\u{a0}**", "**x\u{a0}**"),
        "meta.paragraph.markdown"
    );
}

#[test]
fn nesting_stops_at_the_depth_limit() {
    let limits = Limits::builder().depth(Some(8)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let text = format!("{}deep", "> ".repeat(100));
    let report = highlighter.line(&text, &mut state, &mut tokens);
    assert!(report.reached(Limit::Depth));
    assert_eq!(tokens.last().map(|token| token.end()), Some(text.len()));
    let quotes = highlighter
        .scopes(tokens[tokens.len() - 1].stack())
        .filter(|name| *name == "markup.quote.markdown")
        .count();
    assert_eq!(quotes, 8, "the document's own context is not counted");
}

#[rstest]
#[case("**")]
#[case("[")]
#[case("[](")]
#[case("`")]
#[case("``` a ` ")]
#[case("~~ a ")]
#[case("<a ")]
#[case("_ a ")]
#[case("![a](")]
#[case("*a ")]
fn hostile_lines_are_covered(#[case] unit: &str) {
    let line = unit.repeat(20_000);
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let report = highlighter.line(&line, &mut state, &mut tokens);
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Work | Limit::TypeDepth)),
        "{unit:?} reached {:?}",
        report.limits().collect::<Vec<_>>()
    );
    assert_eq!(tokens.last().map(|t| t.end()), Some(line.len()), "{unit:?}");
}

#[test]
fn the_state_resumes_from_any_line() {
    let text = indoc! {"
        - item
          ```rust
          fn a() {
              /* c
          "};
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut states = Vec::new();
    let mut tokens = Vec::new();
    let lines: Vec<&str> = text.split('\n').collect();
    for line in &lines {
        let _ = highlighter.line(line, &mut state, &mut tokens);
        states.push(state);
    }
    // Resume from the state after line 1. The same highlighter, which owns
    // the state, reaches the same state again.
    let mut resumed = states[1];
    let mut second = Vec::new();
    for line in &lines[2..] {
        let _ = highlighter.line(line, &mut resumed, &mut second);
    }
    assert_eq!(resumed, state);
}
