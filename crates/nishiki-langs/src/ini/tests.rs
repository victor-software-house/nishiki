#[cfg(feature = "lang-markdown")]
use indoc::indoc;
use nishiki_core::{Limits, Work};

use crate::test_support::leaves::{LeafRow, leaf_row, merge_by_leaf};
use crate::test_support::rows;
use crate::{Highlighter, Language, State};

/// Lexes `lines` in order from one start state.
fn lex_lines(lines: &[&str]) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Ini, &lines.join("\n")))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(&[line]).remove(0)
}

const SOURCE: &str = "source.ini";
const KEY: &str = "keyword.other.definition.ini";
const EQUALS: &str = "punctuation.separator.key-value.ini";
const SECTION: &str = "entity.name.section.group-title.ini";
const ENTITY: &str = "punctuation.definition.entity.ini";
const HASH: &str = "comment.line.number-sign.ini";
const SEMICOLON: &str = "comment.line.semicolon.ini";
const MARK: &str = "punctuation.definition.comment.ini";
const LEADING: &str = "punctuation.whitespace.comment.leading.ini";
const SINGLE: &str = "string.quoted.single.ini";
const DOUBLE: &str = "string.quoted.double.ini";
const BEGIN: &str = "punctuation.definition.string.begin.ini";
const END: &str = "punctuation.definition.string.end.ini";
const ESCAPE: &str = "constant.character.escape.ini";

#[test]
fn an_empty_line_has_no_tokens() {
    assert_eq!(lex(""), LeafRow::new());
}

#[test]
fn a_key_and_its_equals_sign_are_found_anywhere() {
    assert_eq!(
        lex("name = value"),
        leaf_row(&[
            ("name", KEY),
            (" ", SOURCE),
            ("=", EQUALS),
            (" value", SOURCE),
        ])
    );
    assert_eq!(
        lex("a=b=c"),
        leaf_row(&[
            ("a", KEY),
            ("=", EQUALS),
            ("b", KEY),
            ("=", EQUALS),
            ("c", SOURCE),
        ])
    );
}

#[test]
fn a_key_needs_a_word_character_last_and_a_boundary_first() {
    assert_eq!(lex("a-=1"), leaf_row(&[("a-=1", SOURCE)]));
    assert_eq!(
        lex("-x=1"),
        leaf_row(&[("-", SOURCE), ("x", KEY), ("=", EQUALS), ("1", SOURCE)])
    );
    assert_eq!(lex("\u{e9}a=1"), leaf_row(&[("\u{e9}a=1", SOURCE)]));
    assert_eq!(
        lex("\u{e9}-x=1"),
        leaf_row(&[
            ("\u{e9}", SOURCE),
            ("-x", KEY),
            ("=", EQUALS),
            ("1", SOURCE)
        ])
    );
}

#[test]
fn a_section_is_read_only_at_the_start_of_a_line() {
    assert_eq!(
        lex("[core] ; x"),
        leaf_row(&[
            ("[", ENTITY),
            ("core", SECTION),
            ("]", ENTITY),
            (" ", SOURCE),
            (";", MARK),
            (" x", SEMICOLON),
        ])
    );
    assert_eq!(lex(" [core]"), leaf_row(&[(" [core]", SOURCE)]));
    assert_eq!(lex("[core"), leaf_row(&[("[core", SOURCE)]));
}

#[test]
fn a_comment_starts_at_its_mark_anywhere_and_keeps_leading_blanks() {
    assert_eq!(
        lex("\t# note"),
        leaf_row(&[("\t", LEADING), ("#", MARK), (" note", HASH)])
    );
    assert_eq!(
        lex("a = b # c"),
        leaf_row(&[
            ("a", KEY),
            (" ", SOURCE),
            ("=", EQUALS),
            (" b ", SOURCE),
            ("#", MARK),
            (" c", HASH),
        ])
    );
    assert_eq!(
        lex("x ; a # b"),
        leaf_row(&[("x ", SOURCE), (";", MARK), (" a # b", SEMICOLON)])
    );
}

#[test]
fn a_string_runs_across_lines_and_hides_comments_and_keys() {
    let rows = lex_lines(&[r#"a = "x"#, "# b = c \\\" \" d"]);
    assert_eq!(
        rows[0],
        leaf_row(&[
            ("a", KEY),
            (" ", SOURCE),
            ("=", EQUALS),
            (" ", SOURCE),
            (r#"""#, BEGIN),
            ("x", DOUBLE),
        ])
    );
    assert_eq!(
        rows[1],
        leaf_row(&[
            ("# b = c \\", DOUBLE),
            (r#"""#, END),
            (" ", SOURCE),
            (r#"""#, BEGIN),
            (" d", DOUBLE),
        ])
    );
}

#[test]
fn only_a_single_quoted_string_has_escapes() {
    assert_eq!(
        lex("'a\\'b' \"c\\\" d"),
        leaf_row(&[
            ("'", BEGIN),
            ("a", SINGLE),
            ("\\'", ESCAPE),
            ("b", SINGLE),
            ("'", END),
            (" ", SOURCE),
            (r#"""#, BEGIN),
            ("c\\", DOUBLE),
            (r#"""#, END),
            (" d", SOURCE),
        ])
    );
}

#[test]
#[cfg(feature = "lang-markdown")]
fn a_fence_inside_a_quote_loses_its_line_start_anchors() {
    let rows = merge_by_leaf(rows::lex(
        Language::Markdown,
        indoc! {"
            > ```ini
            >   [a]"},
    ));
    assert_eq!(
        rows[1],
        leaf_row(&[
            (">", "punctuation.definition.quote.begin.markdown"),
            (" ", "markup.quote.markdown"),
            ("  [a]", "meta.embedded.block.ini"),
        ])
    );
}

#[test]
fn a_depth_limit_keeps_a_string_closed() {
    let limits = Limits::builder().depth(Some(0)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Ini, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let report = highlighter.line(r#"a = "b"#, &mut state, &mut tokens);
    assert!(report.reached(nishiki_core::Limit::Depth));
    assert_eq!(tokens.last().map(|token| token.end()), Some(6));
}

#[test]
fn a_spent_work_budget_ends_the_line() {
    let limits = Limits::builder().work(Some(Work::new(0, 4))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Ini, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let line = "a=b ".repeat(50);
    let report = highlighter.line(&line, &mut state, &mut tokens);
    assert!(report.reached(nishiki_core::Limit::Work));
    assert_eq!(tokens.last().map(|token| token.end()), Some(line.len()));
}
