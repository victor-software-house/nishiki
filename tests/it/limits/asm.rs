//! Hostile lines for x86 assembly under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex, steps_spent};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "%", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("", ";", 12_000, "")]
#[case("", "mov ", 3_000, "")]
#[case("", "0x", 6_000, "")]
#[case("mov rax, ", "[rbx+", 2_000, "")]
#[case("db ", "0, ", 4_000, "")]
#[case("label", "_a", 4_000, ":")]
#[case("%macro ", "%% ", 3_000, "")]
#[case("", " ", 12_000, ";")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
#[case("", "a.", 6_000, "")]
#[case("", "__?", 4_000, "")]
#[case("", "..@a", 3_000, "")]
#[case("", "$a$", 4_000, "")]
#[case("", "0b1.", 3_000, "")]
#[case("", "1_", 6_000, "")]
#[case("%define X ", "%strlen(", 1_500, "")]
#[case("%define X ", " ", 12_000, "\\")]
#[case("", " ", 12_000, "#")]
#[case("", " # ", 4_000, "")]
#[case("", "/*", 6_000, "")]
#[case("", "\u{fb01}ld ", 2_000, "")]
fn hostile_asm_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Asm);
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

/// The steps a line's last units may miss, since no unit follows them.
/// It is a fixed term per line.
const LINE_END_SLACK: u32 = 64;

/// The number of the grammar's `__` word lists, such as the one that contains
/// `__?FILE?__`, which read on past each `?` that ends a run of `\w`.
const MARKED_LISTS: u32 = 14;

/// The longest word of those lists, `___?NASM_PATCHLEVEL?__`.
const LONGEST_MARKED_WORD: u32 = 22;

/// The steps a line's last places miss in those lists.
/// Each list reads at most its longest word past a place.
/// A place within that many bytes of the line's end reads less than the rest.
/// That shortfall is a fixed term per line.
const NEAR_END_SHORTFALL: u32 = MARKED_LISTS * LONGEST_MARKED_WORD * LONGEST_MARKED_WORD;

/// Hostile lines whose cost should grow with their length and no faster:
/// a head, a unit repeated, and a tail.
/// A matcher that searched the rest of the line again from each place fails
/// here.
#[rstest]
#[case("", "x", "")]
#[case("", "a.", "")]
#[case("", "__?", "")]
#[case("", "..@a", "")]
#[case("", "$a$", "")]
#[case("", "0b1.", "")]
#[case("", "1_", "")]
#[case("", "mov ", "")]
#[case("%define X ", "%strlen(", "")]
#[case("", " # ", "")]
#[case("", "\u{fb01}ld ", "")]
fn hostile_asm_lines_spend_work_linear_in_their_length(
    #[case] head: &str,
    #[case] unit: &str,
    #[case] tail: &str,
) {
    let slack = if unit == "__?" { NEAR_END_SHORTFALL } else { LINE_END_SLACK };
    let short = steps_spent(Language::Asm, &hostile(head, unit, tail, 1_000));
    let long = steps_spent(Language::Asm, &hostile(head, unit, tail, 2_000));
    assert!(
        long <= 2 * short + slack,
        "{unit:?} spent {short} steps at 1,000 and {long} at 2,000"
    );
}
