//! Unit tests for the Dotenv lexer.

use indoc::indoc;

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Dotenv, text))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(line).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("dotenv"), Some(Language::Dotenv));
    assert_eq!(Language::from_name("env"), Some(Language::Dotenv));
}

#[test]
fn lexes_comments_and_numeric_assignments() {
    let lines = lex_lines(indoc! {"
        # top-level comment
        export PORT = 8080 # inline comment
        TIMEOUT=-3.14_5
    "});
    let comment_line = lines.first().expect("comment line");
    assert_eq!(
        leaf_in(comment_line, "# top-level comment"),
        "comment.line.dotenv"
    );
    let port_line = lines.get(1).expect("port line");
    assert_eq!(leaf_in(port_line, "export "), "keyword.key.export.dotenv");
    assert_eq!(leaf_in(port_line, "PORT "), "variable.key.dotenv");
    assert_eq!(
        leaf_in(port_line, "="),
        "keyword.operator.assignment.dotenv"
    );
    assert_eq!(leaf_in(port_line, "8080"), "constant.numeric.dotenv");
    assert_eq!(
        leaf_in(port_line, "# inline comment"),
        "comment.line.dotenv"
    );
    let timeout_line = lines.get(2).expect("timeout line");
    assert_eq!(leaf_in(timeout_line, "-3.14_5"), "constant.numeric.dotenv");
}

#[test]
fn lexes_strings_escapes_and_interpolation() {
    let row = lex(r#"MSG="hello \n \u0041 ${USER}""#);
    assert_eq!(leaf_in(&row, "MSG"), "variable.key.dotenv");
    assert_eq!(leaf_in(&row, "="), "keyword.operator.assignment.dotenv");
    assert_eq!(leaf_in(&row, r"\n"), "constant.character.escape.dotenv");
    assert_eq!(leaf_in(&row, r"\u0041"), "constant.character.escape.dotenv");
    assert_eq!(leaf_in(&row, "${"), "keyword.interpolation.begin.dotenv");
    assert_eq!(leaf_in(&row, "USER"), "variable.interpolation.dotenv");
    assert_eq!(leaf_in(&row, "}"), "keyword.interpolation.end.dotenv");

    let single = lex("SINGLE='literal ${NOT_INTERP}'");
    assert_eq!(
        leaf_in(&single, "'literal ${NOT_INTERP}'"),
        "string.quoted.single.dotenv"
    );
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        dotenv::{engine::Dotenv, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with Dotenv's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Dotenv, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
