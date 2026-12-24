use indoc::indoc;

use crate::Language;
use crate::test_support::leaves::{LeafRow, leaf_in, merge_by_leaf};
use crate::test_support::rows;

fn lex(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Latex, text))
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("latex"), Some(Language::Latex));
}

#[test]
fn a_section_names_its_title() {
    let rows = lex(r"\section{Intro}");
    assert_eq!(
        leaf_in(&rows[0], "section"),
        "support.function.section.latex"
    );
    assert_eq!(leaf_in(&rows[0], "Intro"), "entity.name.section.latex");
}

#[test]
fn verb_text_runs_to_its_delimiter() {
    let rows = lex(r"\verb|a{b| c");
    assert_eq!(leaf_in(&rows[0], "a{b"), "markup.raw.verb.latex");
}

/// The TeX rules the grammar includes answer what LaTeX's own do not.
#[test]
fn tex_math_reads_inside_latex() {
    let rows = lex(r"$\alpha$");
    assert_eq!(leaf_in(&rows[0], "alpha"), "constant.character.math.tex");
}

#[test]
fn a_minted_environment_hands_its_body_to_the_language() {
    let rows = lex(indoc! {r"
        \begin{minted}{python}
        def f(): pass
        \end{minted}
        x
    "});
    assert!(
        leaf_in(&rows[1], "def").ends_with(".python"),
        "{:?}",
        rows[1]
    );
    assert!(
        !leaf_in(&rows[3], "x").ends_with(".python"),
        "{:?}",
        rows[3]
    );
}

#[test]
fn a_pycode_environment_ends_at_its_end() {
    let rows = lex(indoc! {r"
        \begin{pycode}
        import os
        \end{pycode}
    "});
    assert!(
        leaf_in(&rows[1], "import").ends_with(".python"),
        "{:?}",
        rows[1]
    );
    assert!(
        !leaf_in(&rows[2], "end").ends_with(".python"),
        "{:?}",
        rows[2]
    );
}

/// Shiki loads no gnuplot grammar with LaTeX, so the code stays plain.
#[test]
fn gnuplot_code_is_plain() {
    let rows = lex(indoc! {r"
        \begin{gnuplot}
        plot sin(x)
        \end{gnuplot}
    "});
    assert_eq!(
        leaf_in(&rows[1], "plot sin(x)"),
        "text.tex.latex",
        "{:?}",
        rows[1]
    );
}

#[cfg(feature = "lang-java")]
#[test]
fn a_java_braced_argument_runs_past_a_brace_in_a_string() {
    let rows = lex(r#"\cacheMeCode[java]{String s = "}"; int x = 1;} after"#);
    assert_eq!(leaf_in(&rows[0], "}"), "string.quoted.double.java");
    assert_eq!(leaf_in(&rows[0], "int"), "storage.type.primitive.java");
    assert_eq!(leaf_in(&rows[0], "1"), "constant.numeric.decimal.java");
    assert_eq!(leaf_in(&rows[0], " after"), "text.tex.latex");
}

#[cfg(feature = "lang-rust")]
#[test]
fn a_rust_braced_argument_runs_past_braces_in_strings_and_comments() {
    let rows = lex(r#"\cacheMeCode[rust]{let s = "}"; let x = 1;} after"#);
    assert_eq!(leaf_in(&rows[0], "}"), "string.quoted.double.rust");
    assert_eq!(leaf_in(&rows[0], "1"), "constant.numeric.decimal.rust");
    assert_eq!(leaf_in(&rows[0], " after"), "text.tex.latex");

    let raw = lex(r##"\cacheMeCode[rust]{r#"}"#} after"##);
    assert_eq!(leaf_in(&raw[0], "}"), "string.quoted.double.rust");
    assert_eq!(leaf_in(&raw[0], " after"), "text.tex.latex");

    let block = lex(r"\cacheMeCode[rust]{/* } */ let x = 1;} after");
    assert_eq!(leaf_in(&block[0], "1"), "constant.numeric.decimal.rust");
    assert_eq!(leaf_in(&block[0], " after"), "text.tex.latex");
}

#[cfg(feature = "lang-haskell")]
#[test]
fn a_haskell_braced_argument_runs_past_a_brace_in_a_string() {
    let rows = lex(r#"\cacheMeCode[haskell]{s = "}" + 1} after"#);
    assert_eq!(leaf_in(&rows[0], "}"), "string.quoted.double.haskell");
    assert_eq!(
        leaf_in(&rows[0], "1"),
        "constant.numeric.integral.decimal.haskell"
    );
    assert_eq!(leaf_in(&rows[0], " after"), "text.tex.latex");
}

#[cfg(feature = "lang-julia")]
#[test]
fn a_julia_braced_argument_runs_past_a_brace_in_a_string() {
    let rows = lex(r#"\cacheMeCode[julia]{s = "}"; x = 1} after"#);
    assert_eq!(leaf_in(&rows[0], "}"), "string.quoted.double.julia");
    assert_eq!(leaf_in(&rows[0], "1"), "constant.numeric.julia");
    assert_eq!(leaf_in(&rows[0], " after"), "text.tex.latex");
}

#[cfg(feature = "lang-scala")]
#[test]
fn a_scala_code_environment_halts_at_its_end() {
    let rows = lex(indoc! {r#"
        \begin{scalacode}
        val s = "\end{scalacode}"
        \end{scalacode}
        after
    "#});
    assert_eq!(leaf_in(&rows[1], "val"), "keyword.declaration.stable.scala");
    assert_eq!(leaf_in(&rows[3], "after"), "text.tex.latex");
}

#[cfg(feature = "json")]
mod probe {
    use crate::latex::engine::Latex;
    use crate::latex::grammar::Rx;
    use crate::test_support::probe::{answer_cases, lexer};

    /// Answers the cases of `oracle/onig.ts` with LaTeX's own matchers (see
    /// [`answer_cases`]).
    /// TeX's probe answers the expressions of the TeX rules LaTeX includes.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Rx::ALL, |arena, rx, case| {
            lexer::<Latex, _>(arena, case, |lexer| {
                lexer.probe_matcher(case.p, lexer.g, |lexer, p| lexer.matcher(rx, p))
            })
        });
    }
}
