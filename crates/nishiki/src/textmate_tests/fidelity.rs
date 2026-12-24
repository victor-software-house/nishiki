//! The Shiki fidelity check, task 3.1 of
//! `openspec/changes/archive/2026-11-10-grammar-api`.
//!
//! Every language Shiki 4.6.2 bundles runs on its input: Shiki's sample for
//! it, or a stand-in where Shiki has none.
//! A few languages run on extra inputs too, which reach rules their samples
//! miss.
//! Each non-whitespace byte must get the scope stack Shiki gives it.
//! Every line is compared, with no block left out.
//!
//! Each language loads through the public API, as a caller's would:
//! [`Grammar::from_json`] on every grammar Shiki loads for it, then
//! [`Highlighter::for_grammar_with_limits`].
//!
//! `oracle/fidelity.ts` writes the directory that `NISHIKI_FIDELITY` names.
//! The check writes `report.md` there, one row per input.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::Builder;
use std::time::Duration;
use std::{env, fs, panic};

use indoc::formatdoc;
#[cfg(feature = "lang-objective-c")]
use indoc::indoc;
use serde_json::Value;

use super::comparison::{Comparison, compare};
use super::{Sketch, parse};
#[cfg(any(feature = "lang-css", feature = "lang-objective-c"))]
use crate::Language;
#[cfg(feature = "lang-objective-c")]
use crate::State;
use crate::{Grammar, GrammarError, Grammars, Highlighter, Limits};

/// How long one input may take before it counts as stalled.
const STALL: Duration = Duration::from_secs(120);

/// The stack of the thread that lexes an input.
/// A grammar that nests deeply recurses deeply, and an overflow aborts every
/// check.
const STACK: usize = 256 << 20;

/// A highlighter for the grammar whose root scope is `scope`, from the
/// directory `oracle/fidelity.ts` wrote.
///
/// Each of `names` is a grammar Shiki loads for the language, in
/// `grammars/<name>.json`.
/// All of them go into the set the root's includes resolve in.
/// No line limit applies, so a difference is never a limit's.
fn highlighter(
    dir: &Path,
    names: &[String],
    scope: &str,
) -> Result<Highlighter<Grammar>, GrammarError> {
    let mut grammars = Grammars::new();
    for name in names {
        let path = dir.join("grammars").join(format!("{name}.json"));
        grammars.insert(Grammar::from_json(&fs::read_to_string(path).unwrap())?);
    }
    let root = grammars.get(scope).unwrap();
    Highlighter::for_grammar_with_limits(root, &grammars, Limits::unlimited())
}

/// What the check found for one language.
enum Outcome {
    /// The grammar did not load or link, for the reason given.
    NoGrammar(String),
    Panicked(String),
    Stalled,
    Compared(Comparison),
}

/// The patterns the regex compiler refuses, by language.
/// Each is a gap in task 3.2 of
/// `openspec/changes/archive/2026-11-10-grammar-api`, even where the
/// input still matches.
/// The list is empty.
///
/// The list only shrinks.
/// The check fails on a refusal the list lacks, and on an entry no grammar
/// refuses any more.
const KNOWN_REFUSALS: &[(&str, &str)] = &[];

/// The entries of [`KNOWN_REFUSALS`] that no grammar in `seen` refuses.
fn stale_refusals(seen: &[(&str, &str)]) -> Vec<String> {
    KNOWN_REFUSALS
        .iter()
        .filter(|&&known| !seen.contains(&known))
        .map(|(id, pattern)| format!("{id}: {pattern}"))
        .collect()
}

/// Each pattern of the linked `table` the regex compiler refuses, with its
/// reason.
/// [`Grammar::from_json`] does not fail on such a pattern: it never matches.
fn refused(table: &super::Grammar) -> Vec<(&'static str, String)> {
    table
        .patterns
        .iter()
        .filter_map(|pattern| {
            Sketch::for_grammar(pattern.source)
                .err()
                .map(|error| (pattern.source, format!("{error:?}")))
        })
        .collect()
}

/// Loads the language of `entry`, a row of `languages.json`, and compares its
/// input on a thread of its own.
/// A panic then ends only that input's check.
/// A stall leaves the thread running, so the caller stops the run.
fn outcome(dir: &Path, entry: &Value) -> (Outcome, Vec<(&'static str, String)>) {
    let (send, receive) = mpsc::channel();
    let dir = dir.to_owned();
    let names: Vec<String> = entry["grammars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_owned())
        .collect();
    let scope = entry["scope"].as_str().unwrap().to_owned();
    let sample = entry["sample"].as_str().unwrap().to_owned();
    Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let found = panic::catch_unwind(|| {
                let lines = parse(&dir.join("samples").join(format!("{sample}.txt")));
                match highlighter(&dir, &names, &scope) {
                    Ok(mut highlighter) => {
                        let refusals = refused(highlighter.lexer().table);
                        (
                            Outcome::Compared(compare(&mut highlighter, &lines, &[])),
                            refusals,
                        )
                    }
                    Err(error) => (Outcome::NoGrammar(error.to_string()), Vec::new()),
                }
            });
            let _ = send.send(found);
        })
        .unwrap();
    match receive.recv_timeout(STALL) {
        Ok(Ok(found)) => found,
        Ok(Err(panic)) => {
            let text = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
                .unwrap_or_default();
            (Outcome::Panicked(text), Vec::new())
        }
        Err(_) => (Outcome::Stalled, Vec::new()),
    }
}

/// `text` fit for a Markdown table cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// The report's row cells after the input: result, bytes, first
/// difference, Shiki's stack and nishiki's stack.
/// A difference adds its lines to `details`.
fn result(sample: &str, found: &Outcome, details: &mut String) -> String {
    match found {
        Outcome::NoGrammar(reason) => format!("no grammar: {} | | | |", cell(reason)),
        Outcome::Panicked(text) => format!("panic: {} | | | |", cell(text)),
        Outcome::Stalled => format!("stalled past {} s | | | |", STALL.as_secs()),
        Outcome::Compared(comparison) => comparison.first.as_ref().map_or_else(
            || format!("equal | 0 of {} | | |", comparison.checked),
            |first| {
                let _ = writeln!(
                    details,
                    "{sample}: {} of {} bytes differ{}\n",
                    comparison.missed, comparison.checked, comparison.message
                );
                format!(
                    "differs | {} of {} | {}:{} | `{}` | `{}`",
                    comparison.missed,
                    comparison.checked,
                    first.line,
                    first.column,
                    cell(&first.expected),
                    cell(&first.actual)
                )
            },
        ),
    }
}

/// Writes `report.md` in `dir`: `summary`, then the table's `rows`.
fn write_report(dir: &Path, summary: &str, rows: &str) {
    let columns = [
        ("Input", ":--"),
        ("Result", ":--"),
        ("Bytes that differ", "--:"),
        ("First difference", ":--"),
        ("Shiki", ":--"),
        ("nishiki", ":--"),
        ("Refused patterns", ":--"),
        ("Limits reached", ":--"),
    ];
    let headings: Vec<&str> = columns.iter().map(|&(heading, _)| heading).collect();
    let alignments: Vec<&str> = columns.iter().map(|&(_, alignment)| alignment).collect();
    let headings = headings.join(" | ");
    let alignments = alignments.join("|");
    let page = formatdoc! {"
        # Shiki fidelity

        {summary}

        | {headings} |
        |{alignments}|
        {rows}"};
    fs::write(dir.join("report.md"), page).unwrap();
}

/// Fails on a difference, a panic, a grammar that does not load or link, or a
/// refusal outside [`KNOWN_REFUSALS`].
/// It also fails on an entry of that list no grammar refuses any more, so the
/// list only shrinks.
///
/// A language with several inputs counts each of its refusals once.
///
/// A stall stops the run at once: its thread still runs, and would slow every
/// language after it.
#[test]
#[ignore = "needs the directory oracle/fidelity.ts writes"]
fn every_shiki_grammar_matches_shiki() {
    let Some(dir) = env::var_os("NISHIKI_FIDELITY") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let languages: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("languages.json")).unwrap()).unwrap();
    let mut rows = String::new();
    let mut details = String::new();
    let (mut equal, mut measured) = (0, 0);
    let mut unknown: Vec<String> = Vec::new();
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for language in languages.as_array().unwrap() {
        let id = language["id"].as_str().unwrap();
        let sample = language["sample"].as_str().unwrap();
        let (found, refusals) = outcome(&dir, language);
        measured += 1;
        let row = result(sample, &found, &mut details);
        if matches!(
            found,
            Outcome::Compared(Comparison {
                first: None,
                checked: _,
                missed: _,
                message: _,
                reached: _
            })
        ) {
            equal += 1;
        }
        for &(pattern, ref reason) in &refusals {
            if let Some(&known) = KNOWN_REFUSALS.iter().find(|&&known| known == (id, pattern)) {
                seen.push(known);
            } else {
                let refusal = format!("{id}: {reason} in {pattern}");
                if !unknown.contains(&refusal) {
                    unknown.push(refusal);
                }
            }
        }
        let refusal = refusals
            .first()
            .map_or_else(String::new, |(pattern, reason)| {
                format!("{}: {reason} in {}", refusals.len(), cell(pattern))
            });
        let limits = match &found {
            Outcome::Compared(comparison) => comparison
                .reached
                .iter()
                .map(|limit| format!("{limit:?}"))
                .collect::<Vec<_>>()
                .join(", "),
            Outcome::NoGrammar(_) | Outcome::Panicked(_) | Outcome::Stalled => String::new(),
        };
        let _ = writeln!(rows, "| {sample} | {row} | {refusal} | {limits} |");
        if matches!(found, Outcome::Stalled) {
            let summary = format!(
                "The run stopped at {sample}, which stalled past {} s.",
                STALL.as_secs()
            );
            write_report(&dir, &summary, &rows);
            panic!("{summary} See report.md.");
        }
    }
    let stale = stale_refusals(&seen);
    let summary = formatdoc!(
        "
        {equal} of {measured} inputs match Shiki on every non-whitespace byte.
        {} patterns are refused outside the known list, and {} known refusals no longer occur.",
        unknown.len(),
        stale.len()
    );
    write_report(&dir, &summary, &rows);
    eprintln!("{details}{summary}");
    assert_eq!(equal, measured, "{summary} See report.md.");
    assert!(
        unknown.is_empty(),
        "refusals outside KNOWN_REFUSALS:{nl}{joined}",
        nl = '\n',
        joined = unknown.join("\n")
    );
    assert!(
        stale.is_empty(),
        "remove these from KNOWN_REFUSALS, which no grammar refuses any more:{nl}{joined}",
        nl = '\n',
        joined = stale.join("\n")
    );
}

/// Task 2.3 of `openspec/changes/archive/2026-11-10-grammar-api`.
///
/// HTML's grammar, loaded from its JSON, hands each `<style>` to the CSS
/// lexer.
/// The `h5bp-404` fixture contains CSS in a `<style>` element and no script.
/// Shiki lexed that CSS with CSS's grammar.
/// Every non-whitespace byte must still get Shiki's stack.
#[cfg(feature = "lang-css")]
#[test]
fn html_from_json_hands_its_style_to_the_css_lexer() {
    let root = crate::workspace_root();
    let json = fs::read_to_string(root.join("tests/engine/grammars/html.json")).unwrap();
    let html = Grammar::from_json(&json).unwrap();
    let mut grammars = Grammars::new();
    grammars.hand_off(Language::Css);
    let mut highlighter =
        Highlighter::for_grammar_with_limits(html, &grammars, Limits::unlimited()).unwrap();
    let lines = parse(&root.join("tests/oracle/html/h5bp-404.txt"));
    let comparison = compare(&mut highlighter, &lines, &[]);
    assert!(comparison.checked > 0);
    assert!(
        comparison.first.is_none(),
        "{} of {} bytes differ{}",
        comparison.missed,
        comparison.checked,
        comparison.message
    );
}

/// Task 8.3 of `openspec/changes/archive/2026-12-01-shiki-exact-gaps`.
///
/// A `TextMate` grammar that hands off `source.objc` to the hand-written
/// Objective-C lexer answers Objective-C's `$base` slots with the embedder's
/// own root patterns, opening both match and begin/end root rules inside
/// Objective-C's current scopes.
#[cfg(feature = "lang-objective-c")]
#[test]
fn a_textmate_grammar_answers_objective_c_base_slots() {
    let host_json = indoc! {r##"
        {
            "scopeName": "text.host",
            "patterns": [
                { "name": "markup.heading.host", "match": "^= .*$" },
                { "name": "variable.other.hash.host", "match": "#[a-z]+" },
                { "name": "markup.quote.host", "begin": "(?:^|\\G)> ", "end": "$" },
                {
                    "name": "markup.code.objc.host",
                    "begin": "^```objc$",
                    "end": "^```$",
                    "patterns": [{ "include": "source.objc" }]
                }
            ]
        }
    "##};
    let host = Grammar::from_json(host_json).unwrap();
    let mut grammars = Grammars::new();
    grammars.hand_off(Language::ObjectiveC);
    let mut highlighter =
        Highlighter::for_grammar_with_limits(host, &grammars, Limits::unlimited()).unwrap();
    let lines = [
        "```objc",
        "int f() {",
        "= Heading",
        "> quoted",
        "}",
        "#define STR(x) #x",
        "#define CHR 'c'",
        "```",
    ];
    let mut state = State::default();
    let mut tokens = Vec::new();
    let mut rows: Vec<Vec<(String, Vec<String>)>> = Vec::new();
    for line in lines {
        tokens.clear();
        let _ = highlighter.line(line, &mut state, &mut tokens);
        let mut start = 0;
        let mut row = Vec::new();
        for token in &tokens {
            let scopes = highlighter
                .scopes(token.stack())
                .map(ToOwned::to_owned)
                .collect();
            row.push((line[start..token.end()].to_owned(), scopes));
            start = token.end();
        }
        rows.push(row);
    }
    assert!(
        rows[2].iter().any(|(text, scopes)| text == "= Heading"
            && scopes.iter().any(|s| s == "meta.block.objc")
            && scopes.iter().any(|s| s == "markup.heading.host")),
        "expected root heading inside Objective-C block scopes: {:?}",
        rows[2]
    );
    assert!(
        rows[3].iter().any(|(text, scopes)| text.contains("quoted")
            && scopes.iter().any(|s| s == "meta.block.objc")
            && scopes.iter().any(|s| s == "markup.quote.host")),
        "expected root begin/end quote inside Objective-C block scopes: {:?}",
        rows[3]
    );
    assert!(
        rows[4].iter().any(|(text, scopes)| text == "}"
            && scopes
                .iter()
                .any(|s| s == "punctuation.section.block.end.bracket.curly.objc")),
        "expected Objective-C block to close cleanly after root rules: {:?}",
        rows[4]
    );
    assert!(
        rows[5].iter().any(|(text, scopes)| text == "#x"
            && scopes.iter().any(|s| s == "meta.preprocessor.macro.objc")
            && scopes.iter().any(|s| s == "variable.other.hash.host")),
        "expected root match inside Objective-C macro: {:?}",
        rows[5]
    );
    assert!(
        rows[6].iter().any(|(text, scopes)| text == "define"
            && scopes
                .iter()
                .any(|s| s == "keyword.control.directive.define.objc")),
        "expected Objective-C macro to close at line end after root match: {:?}",
        rows[6]
    );
}

/// Compares a directory of `TextMate`-embedded Objective-C corpora (each
/// grammar loaded with `Language::ObjectiveC` handed off) against Shiki.
#[cfg(feature = "lang-objective-c")]
#[test]
#[ignore = "needs NISHIKI_OBJC_BASE directory with grammars/, samples/, languages.json"]
fn textmate_embedders_of_objective_c_match_shiki() {
    let Some(dir) = env::var_os("NISHIKI_OBJC_BASE") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let entries: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("languages.json")).unwrap()).unwrap();
    let mut diffs = Vec::new();
    let mut total_docs = 0_usize;
    let mut total_bytes = 0_usize;
    for entry in entries.as_array().unwrap() {
        let names: Vec<String> = entry["grammars"]
            .as_array()
            .unwrap()
            .iter()
            .map(|name| name.as_str().unwrap().to_owned())
            .collect();
        let scope = entry["scope"].as_str().unwrap();
        let sample = entry["sample"].as_str().unwrap();
        let mut grammars = Grammars::new();
        for name in &names {
            if name == "objective-c" {
                continue;
            }
            let path = dir.join("grammars").join(format!("{name}.json"));
            grammars.insert(Grammar::from_json(&fs::read_to_string(path).unwrap()).unwrap());
        }
        grammars.hand_off(Language::ObjectiveC);
        let root = grammars.get(scope).unwrap();
        let mut highlighter =
            Highlighter::for_grammar_with_limits(root, &grammars, Limits::unlimited()).unwrap();
        let lines = parse(&dir.join("samples").join(format!("{sample}.txt")));
        let comparison = compare(&mut highlighter, &lines, &[]);
        total_docs += 1;
        total_bytes += comparison.missed;
        if comparison.first.is_some() {
            diffs.push(format!(
                "{sample}: {} of {} bytes differ{}",
                comparison.missed, comparison.checked, comparison.message
            ));
        }
    }
    eprintln!(
        "{total_docs} documents, {} differ, {total_bytes} bytes differ",
        diffs.len()
    );
    assert!(
        diffs.is_empty(),
        "{}",
        diffs
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
