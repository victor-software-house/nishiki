//! Hostile lines for Common Lisp under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex, steps_spent};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "|", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", ")", 12_000, "")]
#[case("", "#|", 6_000, "")]
#[case("", ";", 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "`", 12_000, "")]
#[case("", ",@", 6_000, "")]
#[case("", "#'", 6_000, "")]
#[case("", "#\\", 6_000, "")]
#[case("(defun f (", "&optional ", 1_000, "")]
#[case(r#"(format t ""#, "~a~%", 3_000, r#"")"#)]
#[case("", ":", 12_000, "x")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
#[case(r#"""#, "~", 12_000, "")]
#[case(r#"""#, "~'", 6_000, "")]
#[case(r#"""#, "~(", 6_000, "")]
#[case(r#"""#, "~(~'~", 3_000, r#"""#)]
#[case(r#""~"#, "'~", 6_000, r#"""#)]
#[case(r#""~"#, "1,", 6_000, r#"""#)]
#[case(r#""~/"#, "a", 12_000, r#"""#)]
#[case(r#"""#, "~/a", 4_000, r#"""#)]
#[case("", ",a", 6_000, "")]
#[case("", ",'a", 4_000, "")]
#[case("'", "a:", 6_000, "")]
#[case("'", ":+a", 4_000, "")]
#[case("", "(defun (", 1_500, "")]
#[case("", "(defun ", 2_000, "")]
#[case("", "#1#", 4_000, "")]
#[case("", "+a", 6_000, "")]
fn hostile_common_lisp_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::CommonLisp);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{:?} reached {:?}",
        line.chars().take(4).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

/// The line of `count` units between `head` and `tail`.
fn hostile(head: &str, unit: &str, tail: &str, count: usize) -> String {
    format!("{head}{}{tail}", unit.repeat(count))
}

/// Hostile lines whose cost should grow with their length and no faster:
/// a head, a unit repeated, and a tail.
/// A matcher that searched the rest of the line again from each place fails
/// here.
#[rstest]
#[case(r#"""#, "~", r#"""#)]
#[case(r#"""#, "~'", r#"""#)]
#[case(r#""~"#, "'~", r#"""#)]
#[case(r#"""#, "~(~'~", r#"""#)]
#[case(r#""~"#, "1,", r#"""#)]
#[case(r#"""#, "~/a", r#"""#)]
#[case("", ",a", "")]
#[case("", ",'a", "")]
#[case("'", "a:", "")]
#[case("'", ":+a", "")]
#[case("", "(defun (", "")]
#[case("", "+a", "")]
fn hostile_common_lisp_lines_spend_work_linear_in_their_length(
    #[case] head: &str,
    #[case] unit: &str,
    #[case] tail: &str,
) {
    let short = steps_spent(Language::CommonLisp, &hostile(head, unit, tail, 1_000));
    let long = steps_spent(Language::CommonLisp, &hostile(head, unit, tail, 2_000));
    assert!(
        long <= 2 * short + 64,
        "{unit:?} spent {short} steps at 1,000 and {long} at 2,000"
    );
}

/// Block comments nest, each level a context of its own.
/// Nested close to the default depth, they open and close without reaching
/// a limit, and the line after them is code again.
#[test]
fn deeply_nested_block_comments_close_within_the_depth_limit() {
    let mut highlighter = Highlighter::new(Language::CommonLisp);
    let open = "#|".repeat(4_000);
    let close = "|#".repeat(4_000);
    let (rows, _) = lex(&mut highlighter, &[&open, &close, "(car x)"]);
    for (_, report) in &rows {
        assert!(
            report.is_complete(),
            "{:?}",
            report.limits().collect::<Vec<_>>()
        );
    }
    let code = &rows[2].0;
    let scopes: Vec<String> = highlighter
        .scopes(code[1].stack())
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        scopes,
        ["support.function.accessor.commonlisp", "source.commonlisp"]
    );
}
