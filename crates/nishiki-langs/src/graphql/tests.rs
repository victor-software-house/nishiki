use nishiki_core::{Limits, Work};
use rstest::rstest;

use crate::test_support::leaves::{LeafRow as Row, lex_line as lex_in};
use crate::{Highlighter, Language, State};

fn lex(line: &str) -> Row {
    lex_in(
        &mut Highlighter::new(Language::GraphQl),
        &mut State::default(),
        line,
    )
}

/// A row from `(text, innermost scope)` pairs.
fn row(parts: &[(&str, &str)]) -> Row {
    parts
        .iter()
        .map(|&(text, scope)| (text.to_owned(), scope.to_owned()))
        .collect()
}

const SELECTION: &str = "meta.selectionset.graphql";
const ARGUMENTS: &str = "meta.arguments.graphql";
const ENUM_BODY: &str = "meta.type.object.graphql";

#[test]
fn an_empty_line_has_no_tokens() {
    assert_eq!(lex(""), Row::new());
}

#[test]
fn a_string_after_white_space_is_a_string_and_otherwise_a_comment() {
    assert_eq!(
        lex(r#"query { a(b: "x", c:"y") }"#),
        row(&[
            ("query", "keyword.operation.graphql"),
            (" ", SELECTION),
            ("{", "punctuation.operation.graphql"),
            (" ", SELECTION),
            ("a", "variable.graphql"),
            ("(", "meta.brace.round.directive.graphql"),
            ("b", "variable.parameter.graphql"),
            (":", "punctuation.colon.graphql"),
            (" ", ARGUMENTS),
            (r#"""#, "punctuation.definition.string.begin.graphql"),
            ("x", "string.quoted.double.graphql"),
            (r#"""#, "punctuation.definition.string.end.graphql"),
            (",", "punctuation.comma.graphql"),
            (" ", ARGUMENTS),
            ("c", "variable.parameter.graphql"),
            (":", "punctuation.colon.graphql"),
            (r#"""#, "punctuation.whitespace.comment.leading.graphql"),
            (r#"y""#, "comment.line.graphql.js"),
            (")", "meta.brace.round.directive.graphql"),
            (" ", SELECTION),
            ("}", "punctuation.operation.graphql"),
        ])
    );
}

#[test]
fn an_enum_value_keeps_the_white_space_before_it() {
    let mut highlighter = Highlighter::new(Language::GraphQl);
    let mut state = State::default();
    let enum_value = "constant.character.enum.graphql";
    assert_eq!(
        lex_in(&mut highlighter, &mut state, "enum E { A"),
        row(&[
            ("enum", "keyword.enum.graphql"),
            (" ", "meta.enum.graphql"),
            ("E", "support.type.enum.graphql"),
            (" ", ENUM_BODY),
            ("{", "punctuation.operation.graphql"),
            (" A", enum_value),
        ])
    );
    assert_eq!(
        lex_in(&mut highlighter, &mut state, " B }"),
        row(&[
            (" B", enum_value),
            (" ", ENUM_BODY),
            ("}", "punctuation.operation.graphql"),
        ])
    );
}

#[test]
fn a_match_that_does_not_advance_closes_the_rule_it_sits_in() {
    assert_eq!(
        lex("type A x"),
        row(&[
            ("type", "keyword.type.graphql"),
            (" ", "meta.type.interface.graphql"),
            ("A", "support.type.graphql"),
            (" ", "meta.type.interface.graphql"),
            ("x", "source.graphql"),
        ])
    );
}

#[test]
fn a_string_with_no_closing_quote_runs_on_to_the_next_line() {
    let mut highlighter = Highlighter::new(Language::GraphQl);
    let mut state = State::default();
    lex_in(&mut highlighter, &mut state, r#"{ a(b: "x"#);
    assert_eq!(
        lex_in(&mut highlighter, &mut state, "y # z"),
        row(&[("y # z", "string.quoted.double.graphql")])
    );
}

#[test]
fn an_interpolation_is_javascript_up_to_its_closing_brace() {
    assert_eq!(
        lex("{ ${a.b(1)} c }"),
        row(&[
            ("{", "punctuation.operation.graphql"),
            (" ", "native.interpolation"),
            ("${", "keyword.other.substitution.begin"),
            ("a", "variable.other.object.js"),
            (".", "punctuation.accessor.js"),
            ("b", "entity.name.function.js"),
            ("(", "meta.brace.round.js"),
            ("1", "constant.numeric.decimal.js"),
            (")", "meta.brace.round.js"),
            ("}", "keyword.other.substitution.end"),
            (" ", SELECTION),
            ("c", "variable.graphql"),
            (" ", SELECTION),
            ("}", "punctuation.operation.graphql"),
        ])
    );
}

/// The second and the last line of an interpolation over three lines.
fn interpolation_over_three_lines() -> (Row, Row) {
    let mut highlighter = Highlighter::new(Language::GraphQl);
    let mut state = State::default();
    lex_in(&mut highlighter, &mut state, "{ ${ f(");
    let middle = lex_in(&mut highlighter, &mut state, "  1) + {");
    let last = lex_in(&mut highlighter, &mut state, "  a: 2 }.a } c }");
    (middle, last)
}

#[test]
fn an_interpolation_goes_on_across_lines() {
    let (middle, _) = interpolation_over_three_lines();
    assert!(
        middle.iter().all(|(_, scope)| scope != SELECTION),
        "{middle:?}"
    );
}

#[rstest]
#[case("}", "keyword.other.substitution.end")]
#[case("c", "variable.graphql")]
fn an_interpolation_ends_at_its_closing_brace_on_a_later_line(
    #[case] token: &str,
    #[case] scope: &str,
) {
    let (_, last) = interpolation_over_three_lines();
    let expected = (token.to_owned(), scope.to_owned());
    assert!(last.contains(&expected), "missing {expected:?} in {last:?}");
}

#[test]
fn a_depth_limit_keeps_a_rule_closed() {
    let limits = Limits::builder().depth(Some(2)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::GraphQl, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let report = highlighter.line("{ a { b { c } } }", &mut state, &mut tokens);
    assert!(report.reached(nishiki_core::Limit::Depth));
    assert_eq!(tokens.last().map(|token| token.end()), Some(17));
}

#[test]
fn a_spent_work_budget_ends_the_line() {
    let limits = Limits::builder().work(Some(Work::new(0, 8))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::GraphQl, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let line = "{ a ".repeat(50);
    let report = highlighter.line(&line, &mut state, &mut tokens);
    assert!(report.reached(nishiki_core::Limit::Work));
    assert_eq!(tokens.last().map(|token| token.end()), Some(line.len()));
}
