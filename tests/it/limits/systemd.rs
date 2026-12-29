//! Hostile lines for Systemd under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", " ", 12_000, "[Unit]")]
#[case("", " ", 12_000, "x")]
#[case("[", "a", 12_000, "")]
#[case("Key=", "a", 12_000, "")]
#[case("Key=", "1s", 6_000, "")]
#[case("Environment=", "A=1 ", 4_000, "")]
#[case("ExecStart=", r#""\n" "#, 4_000, "")]
#[case("ExecStart=", "$VAR ", 4_000, "")]
#[case("CapabilityBoundingSet=", "CAP_NET_RAW ", 2_000, "")]
fn hostile_systemd_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Systemd);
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
