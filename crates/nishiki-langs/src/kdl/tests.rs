//! Unit tests for the KDL lexer.

use indoc::indoc;

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Kdl, text))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(line).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("kdl"), Some(Language::Kdl));
}

#[test]
fn lexes_nodes_attributes_and_literals() {
    let row = lex(r#"server host="localhost" port=8080 tls=#true fallback=#null"#);
    assert_eq!(leaf_in(&row, "server"), "entity.name.tag");
    assert_eq!(leaf_in(&row, "host"), "entity.other.attribute-name.kdl");
    assert_eq!(leaf_in(&row, "="), "punctuation.separator.key-value.kdl");
    assert_eq!(leaf_in(&row, r#""localhost""#), "string.quoted.double.kdl");
    assert_eq!(
        leaf_in(&row, "8080"),
        "constant.numeric.integer.decimal.rust"
    );
    assert_eq!(leaf_in(&row, "#true"), "constant.language.boolean.kdl");
    assert_eq!(leaf_in(&row, "#null"), "constant.language.null.kdl");
}

#[test]
fn lexes_raw_strings_and_nested_comments() {
    let lines = lex_lines(indoc! {r###"
        raw ##"""
            keeps """# open
            """##
        /* outer /** doc */ */
    "###});
    let start_row = lines.first().expect("raw string start");
    assert_eq!(
        leaf_in(start_row, r#"##""""#),
        "string.quoted.other.raw.kdl"
    );
    let body_row = lines.get(1).expect("raw string body");
    assert_eq!(
        leaf_in(body_row, r##"    keeps """# open"##),
        "string.quoted.other.raw.kdl"
    );
    let close_row = lines.get(2).expect("raw string close");
    assert_eq!(
        leaf_in(close_row, r###"    """##"###),
        "string.quoted.other.raw.kdl"
    );
    let comment_line = lines.get(3).expect("nested comment line");
    assert_eq!(leaf_in(comment_line, "/* outer "), "comment.block.kdl");
    assert_eq!(
        leaf_in(comment_line, "/** doc */"),
        "comment.block.documentation.kdl"
    );
}

#[test]
fn lexes_slashdash_and_escapes() {
    let row = lex(r#"node /- skipped "a \n \:t \u{41}""#);
    assert_eq!(leaf_in(&row, "node"), "entity.name.tag");
    assert_eq!(leaf_in(&row, " /- skipped "), "comment.block.slashdash.kdl");
    assert_eq!(leaf_in(&row, r"\n"), "constant.character.escape.kdl");
    assert_eq!(leaf_in(&row, r"\:t"), "constant.character.escape.kdl");
    assert_eq!(leaf_in(&row, r"\u{41}"), "constant.character.escape.kdl");
}

#[test]
fn lexes_long_blank_runs_within_budget() {
    let line = format!(r#"node{}"{}""#, " ".repeat(250), "value");
    let row = lex(&line);
    assert_eq!(leaf_in(&row, "node"), "entity.name.tag");
    assert_eq!(leaf_in(&row, r#""value""#), "string.quoted.double.kdl");
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        kdl::{engine::Kdl, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with KDL's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Kdl, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
