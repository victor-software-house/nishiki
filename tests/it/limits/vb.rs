//! Hostile lines for Visual Basic under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};

use super::lex;

#[test]
fn hostile_vb_lines_finish_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::Vb);
    for line in [
        r#"""#.repeat(12_000),
        "'".repeat(12_000),
        "(".repeat(12_000),
        "<".repeat(12_000),
        "#".repeat(12_000),
        "&H".repeat(6_000),
        "Sub ".repeat(3_000),
        format!("Dim a = {}", "f(".repeat(4_000)),
        format!("If a Then {}", "If b Then ".repeat(1_000)),
        format!(r#""{}""#, r#""""#.repeat(4_000)),
        format!("{}'", " ".repeat(12_000)),
        format!("{}x", "\u{a0}".repeat(4_000)),
        "x".repeat(12_000),
        format!("{}\u{e9}", "a".repeat(12_000)),
        format!("x = {}\u{e9}", "a".repeat(12_000)),
        "Else If ".repeat(1_500),
        "Else If\t".repeat(1_500),
        "\u{212a}".repeat(4_000),
        "\u{df}".repeat(4_000),
        format!("x = (({}", " (".repeat(6_000)),
        format!("Dim {}", "x, ".repeat(4_000)),
        format!("Sub f({}", "a, ".repeat(4_000)),
        "1.5\u{e9}".repeat(3_000),
        format!("{}e", "1".repeat(12_000)),
        "$a".repeat(6_000),
        "= a ".repeat(3_000),
    ] {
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
}
