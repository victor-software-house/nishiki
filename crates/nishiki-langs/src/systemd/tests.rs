//! Unit tests for the Systemd lexer.

use indoc::indoc;

use super::tables::{CAPABILITIES, KNOWN_SECTIONS};
use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Systemd, text))
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("systemd"), Some(Language::Systemd));
}

#[test]
fn sorted_tables_are_strictly_ascending() {
    assert!(
        CAPABILITIES.windows(2).all(|w| w[0] < w[1]),
        "CAPABILITIES must stay sorted for binary_search"
    );
    assert!(
        KNOWN_SECTIONS.windows(2).all(|w| w[0] < w[1]),
        "KNOWN_SECTIONS must stay sorted for binary_search"
    );
}

#[test]
fn lexes_sections_directives_and_values() {
    let lines = lex_lines(indoc! {r"
        # comment
        [Service]
        Type=notify-reload
        ExecStart=-@/usr/bin/app --port 8080 %i $ARGS
        TimeoutStartSec=1h30min
        MemoryMax=infinity
        Nice=١٢
        [X-Custom]
    "});
    assert_eq!(
        leaf_in(lines.first().expect("comment"), "# comment"),
        "comment.line.number-sign"
    );
    assert_eq!(
        leaf_in(lines.get(1).expect("section"), "[Service]"),
        "entity.name.section"
    );
    let type_line = lines.get(2).expect("type line");
    assert_eq!(leaf_in(type_line, "Type"), "entity.name.tag");
    assert_eq!(leaf_in(type_line, "="), "keyword.operator.assignment");
    assert_eq!(leaf_in(type_line, "notify-reload"), "constant.language");

    let exec_line = lines.get(3).expect("exec line");
    assert_eq!(leaf_in(exec_line, "-@"), "keyword.operator.prefix.systemd");
    assert_eq!(leaf_in(exec_line, "8080"), "constant.numeric");
    assert_eq!(leaf_in(exec_line, "%i"), "constant.other.placeholder");
    assert_eq!(
        leaf_in(exec_line, "$"),
        "punctuation.definition.variable.systemd"
    );
    assert_eq!(leaf_in(exec_line, "ARGS"), "variable.other");

    assert_eq!(
        leaf_in(lines.get(4).expect("timeout"), "1h30min"),
        "constant.numeric"
    );
    assert_eq!(
        leaf_in(lines.get(5).expect("memory"), "infinity"),
        "constant.numeric"
    );
    assert_eq!(
        leaf_in(lines.get(6).expect("unicode digits"), "١٢"),
        "constant.numeric"
    );
    assert_eq!(
        leaf_in(lines.get(7).expect("unknown section"), "[X-Custom]"),
        "entity.name.unknown-section"
    );
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        systemd::{engine::Systemd, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with Systemd's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Systemd, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
