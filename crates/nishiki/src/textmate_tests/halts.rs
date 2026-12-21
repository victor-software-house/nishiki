//! The halts an embedding language passes the engine.

use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_core::__internal::context::{Context, Halt, Line};
use nishiki_core::__internal::limits::Steps;
use nishiki_langs::__internal::TABLES;
use nishiki_textmate::__internal::tokenizer::{self, Embedded, Scratch, Text, TextMateScratch};

use super::table;
use crate::{Limit, Limits, LineReport, Work};

/// Whether `s` contains `%>` at `p`, as ERB's end would.
fn at_erb_close(s: &[u8], p: usize) -> bool {
    s.get(p..).is_some_and(|rest| rest.starts_with(b"%>"))
}

/// Whether `s` contains a backtick at `p`, which no Rust pattern matches.
fn at_backtick(s: &[u8], p: usize) -> bool {
    s.get(p) == Some(&b'`')
}

/// Whether `s` contains `=` at `p`, which a Rust pattern matches.
fn at_equals(s: &[u8], p: usize) -> bool {
    s.get(p) == Some(&b'=')
}

/// A halt that never holds.
fn never(_: &[u8], _: usize) -> bool {
    false
}

/// Each line of `lines`, lexed in turn by the Rust test grammar as an
/// embedded language.
///
/// The language halts where `end` or `after` returns true.
/// The result contains where it halted, and the ends of its tokens.
fn halting(
    lines: &[&str],
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> Vec<(Option<usize>, Vec<usize>)> {
    let grammar = table("rust");
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = Scratch::default();
    let mut state = tokenizer::start_embedded(&mut arena, grammar, ROOT);
    lines
        .iter()
        .map(|line| {
            let mut out = Vec::new();
            let mut report = LineReport::default();
            let (next, halted) = tokenizer::line_until(
                &mut scratch,
                &mut arena,
                &Limits::unlimited(),
                Text {
                    grammar,
                    bytes: line.as_bytes(),
                    start: 0,
                    anchored: false,
                    anchored_at_root: false,
                },
                state,
                &mut out,
                &mut report,
                Embedded { end, after },
            );
            state = next;
            (halted, out.iter().map(|token| token.end()).collect())
        })
        .collect()
}

/// One line, lexed as [`halting`] lexes each.
fn halting_one(
    line: &str,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Option<usize>, Vec<usize>) {
    halting(&[line], end, after)
        .into_iter()
        .next()
        .unwrap_or_default()
}

#[test]
fn an_end_halt_takes_the_line_back_at_the_root() {
    let (halted, ends) = halting_one("let x = 1 %> rest", &at_erb_close, None);
    assert_eq!(halted, Some(10));
    assert_eq!(ends.last(), Some(&10), "{ends:?}");
}

/// The end is tried before the root's patterns.
/// Rust's `%` operator, which matches at the same place, loses to it.
/// The name that starts earlier keeps its token.
#[test]
fn an_end_halt_beats_a_match_at_its_place_but_not_an_earlier_one() {
    let (halted, ends) = halting_one("x%>", &at_erb_close, None);
    assert_eq!(halted, Some(1));
    assert_eq!(ends, [1]);
}

#[test]
fn an_end_halt_waits_while_a_rule_is_open() {
    let line = r#"let s = "a %> b"; %>"#;
    let (halted, _) = halting_one(line, &at_erb_close, None);
    assert_eq!(halted, line.rfind("%>"));
}

#[test]
fn a_halt_holds_at_the_lines_start() {
    let (halted, ends) = halting_one("%> x", &at_erb_close, None);
    assert_eq!(halted, Some(0));
    assert!(ends.is_empty(), "{ends:?}");
}

#[test]
fn an_after_halt_holds_only_where_no_pattern_matches() {
    let line = "let a = 1 ` b";
    let (halted, _) = halting_one(line, &never, Some(&at_backtick));
    assert_eq!(halted, line.find('`'));
    let (halted, _) = halting_one("a = b", &never, Some(&at_equals));
    assert_eq!(halted, None);
}

/// A comment left open on one line keeps the root closed on the next.
/// The state after a halt is the root's, so the next line starts there.
#[test]
fn the_state_carries_across_lines() {
    let lines = ["/* open %>", "still %> */ x %>", "let y = 2;"];
    let halts: Vec<Option<usize>> = halting(&lines, &at_erb_close, None)
        .into_iter()
        .map(|(halted, _)| halted)
        .collect();
    assert_eq!(halts, [None, lines[1].rfind("%>"), None]);
}

/// `line`, lexed by the Rust test grammar as a language that a host
/// line under `host` embeds and lends its work to.
/// It returns three values:
///
/// 1. what the host has spent once it takes the engine's count back;
/// 2. what the engine spent, in steps of the work limit;
/// 3. whether the line ran out of work.
fn counted(line: &str, host: &Limits) -> (u64, u64, bool) {
    let grammar = table("rust");
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = TextMateScratch::default();
    let state = tokenizer::start_embedded(&mut arena, grammar, ROOT);
    let steps = Steps::new(host, line.len());
    let lent = steps.lend(host);
    let mut out = Vec::new();
    let mut report = LineReport::default();
    scratch.core.start_line();
    let mut cx = Context::new(&mut scratch, &mut arena, &lent, &mut out, &mut report);
    let text = Line::new(line, 0);
    let (finished, _) = tokenizer::lex_until(&mut cx, grammar, text, state, &never, None);
    steps.take_back(finished);
    (
        steps.into_spent(),
        scratch.engine.work_spent(),
        report.reached(Limit::Work),
    )
}

#[test]
fn the_host_line_counts_what_the_engine_spent() {
    let (host, engine, ran_out) = counted("let x = a + b * c;", &Limits::default());
    assert!(engine > 0, "the engine spent nothing");
    assert_eq!(host, engine);
    assert!(!ran_out);
}

/// With two steps left on the host line, the engine stops within them,
/// where the same line under the default limits spends more.
#[test]
fn the_engine_spends_only_what_the_host_line_has_left() {
    let line = "let a = b + c * d - e / f; let g = h % i; let j = k && l || m;";
    let tight = Limits::builder().work(Some(Work::new(0, 2))).build();
    let (_, free, _) = counted(line, &Limits::default());
    assert!(free > 2, "the line spends {free} steps");
    let (host, engine, ran_out) = counted(line, &tight);
    assert!(ran_out);
    assert!(engine <= 2, "the engine spent {engine} steps");
    assert_eq!(host, engine);
}
