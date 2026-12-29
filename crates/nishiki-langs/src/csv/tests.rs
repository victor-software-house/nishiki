//! Unit tests for the CSV lexer.

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex(line: &str) -> LeafRow {
    merge_by_leaf(rows::lex(Language::Csv, line)).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("csv"), Some(Language::Csv));
}

#[test]
fn lexes_rainbow_columns_and_wraps_past_ten() {
    let row = lex("c1,c2,c3,c4,c5,c6,c7,c8,c9,c10,c11,c12");
    assert_eq!(leaf_in(&row, "c1,"), "rainbow1");
    assert_eq!(leaf_in(&row, "c2,"), "keyword.rainbow2");
    assert_eq!(leaf_in(&row, "c3,"), "entity.name.function.rainbow3");
    assert_eq!(leaf_in(&row, "c4,"), "comment.rainbow4");
    assert_eq!(leaf_in(&row, "c5,"), "string.rainbow5");
    assert_eq!(leaf_in(&row, "c6,"), "variable.parameter.rainbow6");
    assert_eq!(leaf_in(&row, "c7,"), "constant.numeric.rainbow7");
    assert_eq!(leaf_in(&row, "c8,"), "entity.name.type.rainbow8");
    assert_eq!(leaf_in(&row, "c9,"), "markup.bold.rainbow9");
    assert_eq!(leaf_in(&row, "c10,"), "invalid.rainbow10");
    assert_eq!(leaf_in(&row, "c11,"), "rainbow1");
    assert_eq!(leaf_in(&row, "c12"), "keyword.rainbow2");
}

#[test]
fn lexes_quoted_fields_and_fallbacks() {
    let quoted = lex(r#"  "a,b"  ,"c""d",plain"#);
    assert_eq!(leaf_in(&quoted, r#"  "a,b"  ,"#), "rainbow1");
    assert_eq!(leaf_in(&quoted, r#""c""d","#), "keyword.rainbow2");
    assert_eq!(leaf_in(&quoted, "plain"), "entity.name.function.rainbow3");

    let fallback = lex(r#"  "a,b" x,"unterminated,tail"#);
    assert_eq!(leaf_in(&fallback, r#"  "a,"#), "rainbow1");
    assert_eq!(leaf_in(&fallback, r#"b" x,"#), "keyword.rainbow2");
    assert_eq!(
        leaf_in(&fallback, r#""unterminated,"#),
        "entity.name.function.rainbow3"
    );
    assert_eq!(leaf_in(&fallback, "tail"), "comment.rainbow4");
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        csv::{engine::Csv, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with CSV's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Csv, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| Some(lexer.matcher(pattern, p)))
            })
        });
    }
}
