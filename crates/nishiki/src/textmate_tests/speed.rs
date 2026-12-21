//! The engine's speed, and the work its lines cost.

use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_langs::__internal::TABLES;
use nishiki_textmate::__internal::table::Grammar;
use nishiki_textmate::__internal::tokenizer;
use nishiki_textmate::__internal::tokenizer::{Scratch, Text};

use super::{Scanners, fixtures, parse, table};
use crate::{Limits, LineReport};

/// Times the engine on the fixtures of one language, in MiB/s.
/// It reports three figures:
///
/// - the best of five passes, each with a fresh scratch: a document of its own,
///   whose lazy automata start empty;
/// - the best of five passes that reuse one scratch;
/// - the slowest line's best time in the fresh passes.
///
/// The first pass is not timed.
/// It builds the scanners, which a program builds once.
/// Run with `cargo test --release --lib engine_speed -- --ignored --nocapture`.
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "a measurement that prints its table"
)]
fn speed(grammar: &'static Grammar, language: &str, limits: &Limits, scanners: Scanners) {
    use std::time::Instant;
    for path in fixtures(language) {
        let lines = parse(&path);
        let bytes: usize = lines.iter().map(|l| l.text.len() + 1).sum();
        let mut worst = vec![f64::MAX; lines.len()];
        let pass = |scratch: &mut Scratch, worst: Option<&mut Vec<f64>>| {
            let mut arena = Arena::new(limits.nodes, &TABLES);
            scratch.no_scanner = scanners == Scanners::Off;
            let mut state = tokenizer::start(&mut arena, grammar, ROOT);
            let mut out = Vec::new();
            let mut worst = worst;
            let begin = Instant::now();
            for (number, line) in lines.iter().enumerate() {
                out.clear();
                let mut report = LineReport::default();
                let t = Instant::now();
                state = tokenizer::line(
                    scratch,
                    &mut arena,
                    limits,
                    Text {
                        grammar,
                        bytes: line.text.as_bytes(),
                        start: 0,
                        anchored: false,
                        anchored_at_root: false,
                    },
                    state,
                    &mut out,
                    &mut report,
                );
                if let Some(worst) = worst.as_deref_mut() {
                    worst[number] = worst[number].min(t.elapsed().as_secs_f64());
                }
            }
            begin.elapsed().as_secs_f64()
        };
        let first = pass(&mut Scratch::default(), None);
        eprintln!("  first pass (builds the scanners) {:.1} ms", first * 1e3);
        let cold = (0..5)
            .map(|_| pass(&mut Scratch::default(), Some(&mut worst)))
            .fold(f64::MAX, f64::min);
        let mut scratch = Scratch::default();
        let warm = (0..5)
            .map(|_| pass(&mut scratch, None))
            .fold(f64::MAX, f64::min);
        let mut sorted = worst;
        sorted.sort_by(f64::total_cmp);
        let p99 = sorted[sorted.len() * 99 / 100];
        let max = sorted[sorted.len() - 1];
        let mib = |seconds: f64| bytes as f64 / seconds / 1_048_576.0;
        eprintln!(
            "{language:12} {:32} cold {:7.2}  warm {:7.2} MiB/s  p99 {:7.1} us  max {:7.1} us",
            path.file_stem().and_then(|s| s.to_str()).unwrap_or(""),
            mib(cold),
            mib(warm),
            p99 * 1e6,
            max * 1e6,
        );
    }
}

#[test]
#[ignore = "a measurement, run in release mode"]
fn engine_speed() {
    let limits = Limits::default();
    for scanners in [Scanners::Off, Scanners::On] {
        eprintln!(
            "scanners {}",
            if scanners == Scanners::Off { "off" } else { "on" }
        );
        speed(table("rust"), "rust", &limits, scanners);
        speed(table("shellscript"), "shellscript", &limits, scanners);
        speed(table("typescript"), "typescript", &limits, scanners);
        speed(table("markdown"), "markdown", &limits, scanners);
        speed(table("python"), "python", &limits, scanners);
        speed(table("yaml"), "yaml", &limits, scanners);
    }
}

/// The most work any oracle line costs the machine, as a share of the
/// default budget.
/// That budget is 64 steps a byte plus 4,096, at 32 machine steps each.
#[test]
#[ignore = "a measurement"]
#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "a measurement that prints its table"
)]
fn work_per_line() {
    let grammars: [(&str, &'static Grammar); 6] = [
        ("rust", table("rust")),
        ("shellscript", table("shellscript")),
        ("typescript", table("typescript")),
        ("markdown", table("markdown")),
        ("python", table("python")),
        ("yaml", table("yaml")),
    ];
    for (language, grammar) in grammars {
        let mut worst = 0.0_f64;
        let mut worst_line = String::new();
        for path in fixtures(language) {
            let lines = parse(&path);
            let mut arena = Arena::new(None, &TABLES);
            let mut scratch = Scratch::default();
            let mut state = tokenizer::start(&mut arena, grammar, ROOT);
            for line in &lines {
                let mut out = Vec::new();
                let mut report = LineReport::default();
                state = tokenizer::line(
                    &mut scratch,
                    &mut arena,
                    &Limits::unlimited(),
                    Text {
                        grammar,
                        bytes: line.text.as_bytes(),
                        start: 0,
                        anchored: false,
                        anchored_at_root: false,
                    },
                    state,
                    &mut out,
                    &mut report,
                );
                let budget = (64 * line.text.len() + 4096) * 32;
                let ratio = scratch.spent as f64 / budget as f64;
                if ratio > worst {
                    worst = ratio;
                    worst_line = format!("{} steps: {:?}", scratch.spent, line.text);
                }
            }
        }
        eprintln!(
            "{language:12} worst line {worst:5.2} of the default budget  {}",
            worst_line.chars().take(90).collect::<String>()
        );
    }
}
