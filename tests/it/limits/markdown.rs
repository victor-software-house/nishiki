//! Hostile lines and fences for the markdown lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, State};
use rstest::rstest;

use super::{hostile_line, lex, steps_spent};

#[rstest]
#[case("", "**", "")]
#[case("", "[", "")]
#[case("", "[](", "")]
#[case("", "`", "")]
#[case("", "``` a ` ", "")]
#[case("", "~~ a ", "")]
#[case("", "<a ", "")]
#[case("", "_ a ", "")]
#[case("", "![a](", "")]
#[case("", "*a ", "")]
#[case("", "> ", "")]
#[case("", "- ", "")]
#[case("", "|a ", "")]
// A title opener at every byte of a definition's destination.
#[case("[a]: ", r#"x""#, "x")]
// A `}` that attributes could follow at every byte of a fence's info.
#[case("```{.rustx", "} ", "`")]
fn hostile_markdown_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Markdown);
    let line = hostile_line(prefix, unit, 20_000, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::TypeDepth)),
        "{unit:?} reached {:?}",
        report.limits().collect::<Vec<_>>()
    );
}

/// The steps a hostile line spends grow with its length and no faster. A
/// look-ahead that rescans the rest of the line from each position, and
/// spends what it reads as it must, fails here.
#[rstest]
#[case("", "**", "", LINE_END_SLACK)]
#[case("", "[", "", LINE_END_SLACK)]
#[case("", "[](", "", LINE_END_SLACK)]
#[case("", "`", "", LINE_END_SLACK)]
#[case("", "``` a ` ", "", LINE_END_SLACK)]
#[case("", "~~ a ", "", LINE_END_SLACK)]
#[case("", "<a ", "", LINE_END_SLACK)]
#[case("", "_ a ", "", LINE_END_SLACK)]
#[case("", "![a](", "", LINE_END_SLACK)]
// The emphasis look-aheads of this unit pass the plain steps.
// The line's last look-aheads fall short of them, by a fixed term per line.
#[case("", "*a ", "", NEAR_END_SHORTFALL)]
#[case("", "> ", "", LINE_END_SLACK)]
#[case("", "- ", "", LINE_END_SLACK)]
#[case("", "|a ", "", LINE_END_SLACK)]
// A title opener at every byte of a definition's destination.
#[case("[a]: ", r#"x""#, "x", LINE_END_SLACK)]
// A `}` that attributes could follow at every byte of a fence's info.
#[case("```{.rustx", "} ", "`", LINE_END_SLACK)]
fn hostile_markdown_lines_spend_work_linear_in_their_length(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] suffix: &str,
    #[case] slack: u32,
) {
    let short = steps_spent(
        Language::Markdown,
        &hostile_line(prefix, unit, 1_000, suffix),
    );
    let long = steps_spent(
        Language::Markdown,
        &hostile_line(prefix, unit, 2_000, suffix),
    );
    assert!(
        long <= 2 * short + slack,
        "{unit:?} spent {short} steps at 1,000 and {long} at 2,000"
    );
}

#[test]
fn markdown_containers_past_the_depth_limit_are_not_opened() {
    let limits = Limits::builder().depth(Some(4)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let (rows, state) = lex(&mut highlighter, &["> > > > > > deep"]);
    let (tokens, report) = &rows[0];
    assert!(report.reached(Limit::Depth));
    let last = tokens[tokens.len() - 1];
    assert_eq!(
        highlighter
            .scopes(last.stack())
            .filter(|name| *name == "markup.quote.markdown")
            .count(),
        4,
        "the document's own context is not counted"
    );
    assert_ne!(state, State::default());
}

/// A line of code spans spends work linear in its length.
/// A code span that scans the rest of the line from each opening fails here.
#[test]
fn a_line_of_code_spans_spends_work_linear_in_its_length() {
    let short = steps_spent(Language::Markdown, &"``` a ` ".repeat(1_000));
    let long = steps_spent(Language::Markdown, &"``` a ` ".repeat(2_000));
    assert!(
        long <= 2 * short + 16,
        "spent {short} steps at 1,000 units and {long} at 2,000"
    );
}

/// A ladder of backtick runs spends work linear in its length.
/// Each run is one backtick longer than the one before.
/// No run has a later run of its length, so each gives back backticks.
/// The steps spent per byte stay flat as the ladder grows.
#[test]
fn a_ladder_of_backtick_runs_spends_work_linear_in_its_length() {
    let ladder = |runs: usize| -> String {
        let mut line = String::new();
        for len in 1..=runs {
            line.push_str("x ");
            line.push_str(&"`".repeat(len));
            line.push(' ');
        }
        line
    };
    let few = ladder(40);
    let many = ladder(80);
    let few_steps = u64::from(steps_spent(Language::Markdown, &few));
    let many_steps = u64::from(steps_spent(Language::Markdown, &many));
    let few_bytes = u64::try_from(few.len()).unwrap_or(u64::MAX);
    let many_bytes = u64::try_from(many.len()).unwrap_or(u64::MAX);
    assert!(
        many_steps * few_bytes <= 2 * few_steps * many_bytes,
        "spent {few_steps} steps on {few_bytes} bytes and {many_steps} on {many_bytes}"
    );
}

/// A line of strikethroughs spends work linear in its length.
/// A strikethrough that scans the rest of the line from each opening fails
/// here.
#[test]
fn a_line_of_strikethroughs_spends_work_linear_in_its_length() {
    let short = steps_spent(Language::Markdown, &"~~ a ".repeat(1_000));
    let long = steps_spent(Language::Markdown, &"~~ a ".repeat(2_000));
    assert!(
        long <= 2 * short + 16,
        "spent {short} steps at 1,000 units and {long} at 2,000"
    );
}

/// The steps an emphasis look-ahead takes before it uses its memo.
/// It is `PLAIN_STEPS` in `src/markdown/stops.rs`.
const LOOK_AHEAD_PLAIN_STEPS: u32 = 128;

/// The steps a line's last units may miss, since no unit follows them.
/// It is a fixed term per line.
/// A line of `![a](` misses 28: its last links and images read less.
const LINE_END_SLACK: u32 = 32;

/// The steps a line's last look-aheads miss.
/// Near the line's end, look-aheads spend fewer plain steps than earlier ones.
/// That shortfall is a fixed term per line, below the plain steps squared.
const NEAR_END_SHORTFALL: u32 = LOOK_AHEAD_PLAIN_STEPS * LOOK_AHEAD_PLAIN_STEPS;

/// A line of italic openers that never close spends work linear in its length.
/// Doubling the line doubles the steps, less the fixed near-end shortfall.
/// An opener that looks ahead to the end of the line from each `*` fails here.
#[test]
fn a_line_of_italic_openers_spends_work_linear_in_its_length() {
    let short = steps_spent(Language::Markdown, &"*a ".repeat(1_000));
    let long = steps_spent(Language::Markdown, &"*a ".repeat(2_000));
    assert!(
        long <= 2 * short + NEAR_END_SHORTFALL,
        "spent {short} steps at 1,000 units and {long} at 2,000"
    );
}
