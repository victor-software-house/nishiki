//! Unit tests for the JSON5 lexer.

use indoc::indoc;

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Json5, text))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(line).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("json5"), Some(Language::Json5));
}

#[test]
fn lexes_comments_and_keys() {
    let lines = lex_lines(indoc! {r#"
        // line comment
        /** doc comment */
        /* block comment */
        {
            unquoted_key: 'single',
            "double-key": "value\n\u0041\z",
        }
    "#});
    let line0 = lines.first().expect("line comment");
    assert_eq!(leaf_in(line0, "// line comment"), "comment.single.json5");
    let line1 = lines.get(1).expect("doc comment");
    assert_eq!(
        leaf_in(line1, " doc comment "),
        "comment.block.documentation.json5"
    );
    let line2 = lines.get(2).expect("block comment");
    assert_eq!(leaf_in(line2, " block comment "), "comment.block.json5");
    let line4 = lines.get(4).expect("unquoted key");
    assert_eq!(leaf_in(line4, "unquoted_key"), "string.key.json5");
    let line5 = lines.get(5).expect("double key");
    assert_eq!(
        leaf_in(line5, r"\n\u0041"),
        "constant.character.escape.json5"
    );
    assert_eq!(
        leaf_in(line5, r"\z"),
        "invalid.illegal.unrecognized-string-escape.json5"
    );
}

#[test]
fn lexes_constants_and_numbers() {
    let row = lex("[true, false, null, Infinity, -Infinity, -NaN, 0xdecaf, +42, .5, 1.5e-3]");
    assert_eq!(leaf_in(&row, "true"), "constant.language.json5");
    assert_eq!(leaf_in(&row, "false"), "constant.language.json5");
    assert_eq!(leaf_in(&row, "null"), "constant.language.json5");
    assert_eq!(leaf_in(&row, "Infinity"), "constant.language.json5");
    assert_eq!(leaf_in(&row, "-Infinity"), "constant.language.json5");
    assert_eq!(leaf_in(&row, "-NaN"), "constant.language.json5");
    assert_eq!(leaf_in(&row, "0xdecaf"), "constant.hex.numeric.json5");
    assert_eq!(leaf_in(&row, "+42"), "constant.dec.numeric.json5");
    assert_eq!(leaf_in(&row, ".5"), "constant.dec.numeric.json5");
    assert_eq!(leaf_in(&row, "1.5e-3"), "constant.dec.numeric.json5");
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        json5::{engine::Json5, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with JSON5's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Json5, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
