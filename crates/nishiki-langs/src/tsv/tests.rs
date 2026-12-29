//! Unit tests for the TSV lexer.

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Tsv, text))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(line).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("tsv"), Some(Language::Tsv));
}

#[test]
fn lexes_rainbow_columns_and_wraps() {
    let row = lex("c1\tc2\tc3\tc4\tc5\tc6\tc7\tc8\tc9\tc10\tc11\tc12");
    assert_eq!(leaf_in(&row, "c1\t"), "rainbow1");
    assert_eq!(leaf_in(&row, "c2\t"), "keyword.rainbow2");
    assert_eq!(leaf_in(&row, "c3\t"), "entity.name.function.rainbow3");
    assert_eq!(leaf_in(&row, "c4\t"), "comment.rainbow4");
    assert_eq!(leaf_in(&row, "c5\t"), "string.rainbow5");
    assert_eq!(leaf_in(&row, "c6\t"), "variable.parameter.rainbow6");
    assert_eq!(leaf_in(&row, "c7\t"), "constant.numeric.rainbow7");
    assert_eq!(leaf_in(&row, "c8\t"), "entity.name.type.rainbow8");
    assert_eq!(leaf_in(&row, "c9\t"), "markup.bold.rainbow9");
    assert_eq!(leaf_in(&row, "c10\t"), "invalid.rainbow10");
    assert_eq!(leaf_in(&row, "c11\t"), "rainbow1");
    assert_eq!(leaf_in(&row, "c12"), "keyword.rainbow2");
}

#[test]
fn lexes_empty_fields_and_unicode() {
    let row = lex("\t日本語\t🌈");
    assert_eq!(leaf_in(&row, "\t"), "rainbow1");
    assert_eq!(leaf_in(&row, "日本語\t"), "keyword.rainbow2");
    assert_eq!(leaf_in(&row, "🌈"), "entity.name.function.rainbow3");
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        test_support::probe::{answer_cases, lexer},
        tsv::{engine::Tsv, grammar::Pattern},
    };

    /// Answers the cases of `oracle/onig.ts` with TSV's matcher.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Tsv, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
