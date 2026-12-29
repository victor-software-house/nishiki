//! Unit tests for the CUE lexer.

use indoc::indoc;

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Cue, text))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(line).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("cue"), Some(Language::Cue));
}

#[test]
fn lexes_package_and_imports() {
    let lines = lex_lines(indoc! {r#"
        package schema
        import (
            "strings"
            alias "example.com/foo:bar"
        )
    "#});
    let first = lines.first().expect("package line");
    assert_eq!(leaf_in(first, "package"), "keyword.other.package");
    assert_eq!(leaf_in(first, "schema"), "entity.name.namespace");
    let alias_line = lines.get(3).expect("alias import line");
    assert_eq!(leaf_in(alias_line, "alias"), "entity.name.namespace");
    assert_eq!(
        leaf_in(alias_line, "example.com/foo"),
        "string.quoted.double-import"
    );
    assert_eq!(leaf_in(alias_line, "bar"), "entity.name");
}

#[test]
fn lexes_definitions_types_interpolation_and_annotations() {
    let lines = lex_lines(indoc! {r#"
        #Config: {
            name: string & !=""
            port: uint16 | *8080
            msg: "hello \(name)"
            bytes: #'raw \x41'#
            @protobuf(1, name=config)
        }
    "#});
    let name_line = lines.get(1).expect("name line");
    assert_eq!(leaf_in(name_line, "string"), "support.type");
    let port_line = lines.get(2).expect("port line");
    assert_eq!(leaf_in(port_line, "uint16"), "support.type");
    assert_eq!(
        leaf_in(port_line, "8080"),
        "constant.numeric.integer.decimal"
    );
    let msg_line = lines.get(3).expect("msg line");
    assert_eq!(
        leaf_in(msg_line, "\\("),
        "punctuation.section.interpolation.begin"
    );
    let attr_line = lines.get(5).expect("annotation line");
    assert_eq!(leaf_in(attr_line, "protobuf"), "variable.annotation");
}

#[test]
fn lexes_numbers_and_si_units() {
    let row = lex("a: 1.5Gi | 0xFF_00 | 0b1010 | 0o755 | 3.14e-2");
    assert_eq!(leaf_in(&row, "1.5Gi"), "constant.numeric.integer.other");
    assert_eq!(
        leaf_in(&row, "0xFF_00"),
        "constant.numeric.integer.hexadecimal"
    );
    assert_eq!(leaf_in(&row, "0b1010"), "constant.numeric.integer.binary");
    assert_eq!(leaf_in(&row, "0o755"), "constant.numeric.integer.octal");
    assert_eq!(leaf_in(&row, "3.14e-2"), "constant.numeric.float.decimal");
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        cue::{engine::Cue, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with CUE's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Cue, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
