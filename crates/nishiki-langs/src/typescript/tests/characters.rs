//! The characters the grammar takes for blanks, letters and digits.

use indoc::indoc;
use rstest::rstest;

use super::{lex, scope_of, stack_of};

/// `\s` reads the Unicode `White_Space` characters, so a keyword followed by
/// one is still a keyword and a literal after one still starts.
#[rstest]
#[case("\u{a0}")]
#[case("\u{85}")]
#[case("\u{1680}")]
#[case("\u{2003}")]
#[case("\u{202f}")]
#[case("\u{3000}")]
fn unicode_spaces_are_blanks_as_in_the_grammars_whitespace_class(#[case] space: &str) {
    let text = format!("type{space}A = {{a: string}}");
    assert_eq!(scope_of(&text, "type"), "storage.type.type.ts", "{space:?}");
    let text = format!("x ={space}[1];");
    assert!(
        stack_of(&text, "[")
            .iter()
            .any(|s| s == "meta.array.literal.ts"),
        "{space:?}"
    );
}

/// U+FEFF and U+200B are not `White_Space`.
#[test]
fn a_byte_order_mark_is_no_blank() {
    assert_ne!(
        scope_of("type\u{feff}A = {a: string}", "type"),
        "storage.type.type.ts"
    );
}

#[test]
fn letters_and_word_characters_are_onigurumas() {
    // U+0363 is alphabetic in Rust's Unicode but not in Shiki's `[[:alpha:]]`,
    // so the name stops before it.
    assert_eq!(
        scope_of("let a\u{363}b = 1;", "a"),
        "variable.other.readwrite.ts"
    );
    // U+0300 is `\w` for Shiki, so `this` before it has no `\b` after it.
    assert_ne!(
        scope_of("x = this\u{300};", "this"),
        "variable.language.this.ts"
    );
}

#[test]
fn a_unicode_blank_is_a_blank_wherever_the_grammar_reads_s() {
    // `(?=\S)` does not end the arrow body at a no-break space, so the
    // declaration goes on to the next line.
    let (lines, _) = lex(indoc! {"
        let x = () =>\u{a0}
          1"});
    let one = &lines[1].last().expect("a token for 1").1;
    assert!(one.iter().any(|s| s == "meta.var.expr.ts"), "{one:?}");
    // `@internal` needs `\s` after it.
    let stack = stack_of("// @internal\u{a0}x", "internal");
    assert!(
        stack
            .iter()
            .any(|s| s == "storage.type.internaldeclaration.ts"),
        "{stack:?}"
    );
}

#[test]
fn a_keyword_rule_tests_word_boundaries_as_its_grammar_spells_them() {
    // `\b(interface)` does not hold after a mark, which `\w` reads.
    assert_ne!(
        scope_of("\u{300}interface I {}", "interface"),
        "storage.type.interface.ts"
    );
    // `(export)` has no `\b` before it.
    assert_eq!(
        scope_of("\u{300}export default 1;", "export"),
        "keyword.control.export.ts"
    );
    // `@internal\b` does not hold before a mark.
    let (lines, _) = lex("/** @internal\u{363} x */");
    assert!(
        !lines[0]
            .iter()
            .any(|(_, stack)| stack.iter().any(|s| s.starts_with("storage.type"))),
        "{lines:?}"
    );
}

#[test]
fn lookaheads_match_the_grammars_sets() {
    // `\s+(?=["$'_`[:alpha:]])`: the `[` opens the class `[:alpha:]`.
    assert_eq!(
        scope_of("namespace [a] = b;", "namespace"),
        "variable.other.readwrite.ts"
    );
    // `(?<=^)\s*(<)(?=NAME\s*>)`: no blank after `<`.
    assert_eq!(scope_of("< a>", "<"), "keyword.operator.relational.ts");
    // `\s*(:)(?=\s*TYPE+\s*=>)`: a type of at least one item.
    let (lines, _) = lex(":=> x");
    assert!(
        !lines[0]
            .iter()
            .any(|(_, stack)| stack.iter().any(|s| s == "meta.return.type.arrow.ts")),
        "{lines:?}"
    );
}

/// `(\d+)\s*(?=…:)`: Shiki's `\d` takes the Arabic-Indic digits.
#[test]
fn an_object_key_of_digits_reads_every_unicode_digit() {
    let text = indoc! {"
        const o = {
          ٤٢: 1,
        };
    "};
    assert_eq!(
        stack_of(text, "٤٢"),
        [
            "source.ts",
            "meta.var.expr.ts",
            "meta.objectliteral.ts",
            "meta.object.member.ts",
            "meta.object-literal.key.ts",
            "constant.numeric.decimal.ts",
        ]
    );
    assert_eq!(
        stack_of(text, ":"),
        [
            "source.ts",
            "meta.var.expr.ts",
            "meta.objectliteral.ts",
            "meta.object.member.ts",
            "meta.object-literal.key.ts",
            "punctuation.separator.key-value.ts",
        ]
    );
}
