//! Hostile lines for Protobuf under the default limits.
//!
//! Protobuf runs on matchers that `codegen/` writes.
//! The default-matchers design, section 2.4, names three kinds of hostile
//! line for them:
//!
//! - a bound line, about 12,000 bytes, drives a long run with no continuation,
//!   and must end under the work limit;
//! - a retry line, as long as the longest oracle fixture line, drives a pattern
//!   that takes a run and fails at each later start, and must end under the
//!   work limit;
//! - a limit line drives work that grows faster than the line, and must end at
//!   the work limit.
//!
//! Each line ends with tokens that cover it.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

/// The limits that `line` reaches inside a message, after `message A {`.
fn limits_in_a_message(line: &str) -> Vec<Limit> {
    let mut highlighter = Highlighter::new(Language::Proto);
    let (rows, _) = lex(&mut highlighter, &["message A {", line]);
    rows[1].1.limits().collect()
}

/// Bound lines: long runs of one pattern's characters, with no continuation.
/// None reaches the work limit.
#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "<", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "/*", 6_000, "")]
#[case("", "a.", 6_000, "")]
#[case("", "= 1;", 3_000, "")]
#[case("message ", "A_", 6_000, "")]
#[case("option (", "a.", 6_000, "")]
#[case("option a", ".a", 6_000, "")]
#[case("option (a", ".a", 6_000, ")")]
#[case("a", "\t", 12_000, " =")]
#[case("map<", "string, map<", 1_000, "")]
#[case("", " ", 12_000, "//")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "\u{3000}", 4_000, "x")]
#[case("", "\u{a0} ", 4_000, "x")]
#[case("", "\u{3000}\t\u{a0}", 3_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_proto_lines_end_under_the_work_limit(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Proto);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        line.chars().take(4).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

/// A retry line: a field whose type runs to the line's end, with no name
/// after it.
/// The field pattern takes the run and fails, and the scanner tries it again
/// at each later start.
///
/// At 101 bytes the line is about as long as the longest Protocol Buffers
/// fixture line, of 102 bytes.
/// The scan skip and the arm drop of `field-pattern-fixes` keep it under the
/// work limit, as the hand matchers did.
#[test]
fn a_failing_field_retried_at_every_start_ends_under_the_work_limit() {
    let line = format!("{} ", "a.".repeat(50));
    let limits = limits_in_a_message(&line);
    assert!(
        limits.iter().all(|&limit| limit == Limit::Depth),
        "reached {limits:?}"
    );
}

/// A bound line of the same field, at 12,001 bytes.
/// After a failure, the scan skip passes every start the failed run proves
/// fails.
/// So the line costs steps linear in its length, and Shiki lexes it uncut
/// too.
#[test]
fn a_long_failing_field_ends_under_the_work_limit() {
    let line = format!("{} ", "a.".repeat(6_000));
    let limits = limits_in_a_message(&line);
    assert!(
        limits.iter().all(|&limit| limit == Limit::Depth),
        "reached {limits:?}"
    );
}

/// A limit line: no-break spaces, each followed by a space, inside a
/// message.
///
/// The scan tries the field pattern once, at the first no-break space.
/// That pattern begins `\s*(optional|repeated|required)?\s*`.
/// For each length the first `\s*` gives back, the second runs over the
/// rest of the run.
///
/// So the one try costs work that grows with the square of the line's
/// length, as a run of spaces alone does.
/// The same line outside a message is a bound line.
#[test]
fn no_break_spaces_between_spaces_end_at_the_work_limit_in_a_message() {
    let line = format!("{}x", "\u{a0} ".repeat(4_000));
    let limits = limits_in_a_message(&line);
    assert!(limits.contains(&Limit::Work), "reached {limits:?}");
}
