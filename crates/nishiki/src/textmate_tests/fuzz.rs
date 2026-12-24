//! Differential fuzz runner for the `TextMate` engine across every grammar
//! Shiki 4.6.2 bundles (tasks 8.1 and 8.2 of
//! `openspec/changes/archive/2026-12-01-shiki-exact-gaps`).
//!
//! `oracle/fidelity-fuzz.ts` writes the directory `NISHIKI_FIDELITY_FUZZ`
//! names (`grammars/`, `corpora/`, and `manifest.json`).
//! Each language compiles its grammar set once and lexes every mutated
//! document in `corpora/<id>/`, reporting differing documents and bytes per
//! language in `report.md` and `report.tsv`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::Builder;
use std::time::Duration;
use std::{env, fs, panic};

use indoc::formatdoc;
use nishiki_textmate::Grammars;
use serde_json::Value;

use super::comparison::{Comparison, compare};
use super::parse;
use crate::{Grammar, GrammarError, Highlighter, Limits};

/// How long one language's corpus may take before it counts as stalled.
const STALL: Duration = Duration::from_secs(180);

/// Thread stack for deeply nested grammars.
const STACK: usize = 256 << 20;

/// Loads the grammars in `names` without default hand-offs to built-in lexers.
/// This matches the exact grammar set Shiki loaded.
/// Builds one highlighter rooted at `scope` with no per-line limits.
fn build_highlighter(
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

/// Summary for one language's fuzz corpus.
struct LangResult {
    id: String,
    mode: String,
    seed: u64,
    total_docs: usize,
    diff_docs: usize,
    diff_bytes: usize,
    checked_bytes: usize,
    status: String,
    stalled: bool,
    first_doc: String,
    first_loc: String,
    first_expected: String,
    first_actual: String,
    detail: String,
}

/// Why a language's run failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    /// It ran past the time limit.
    Stall,
    /// It gave an error or panicked.
    Error,
}

impl LangResult {
    /// Result row for a grammar load failure, panic, or timeout.
    fn failed(
        id: String,
        mode: String,
        seed: u64,
        total_docs: usize,
        status: String,
        cause: Cause,
    ) -> Self {
        let detail = format!("{id}: {status}\n");
        let first_loc = status.clone();
        Self {
            id,
            mode,
            seed,
            total_docs,
            diff_docs: total_docs,
            diff_bytes: 0,
            checked_bytes: 0,
            status,
            stalled: cause == Cause::Stall,
            first_doc: String::new(),
            first_loc,
            first_expected: String::new(),
            first_actual: String::new(),
            detail,
        }
    }
}

/// Runs every document of one language corpus against its compiled highlighter.
fn eval_docs(
    dir: &Path,
    id: String,
    mode: String,
    seed: u64,
    scope: &str,
    names: &[String],
    docs: &[String],
) -> LangResult {
    let total_docs = docs.len();
    let mut highlighter = match build_highlighter(dir, names, scope) {
        Ok(hl) => hl,
        Err(error) => {
            return LangResult::failed(
                id,
                mode,
                seed,
                total_docs,
                format!("no grammar: {error}"),
                Cause::Error,
            );
        }
    };
    let (mut diff_docs, mut diff_bytes, mut checked_bytes) = (0, 0, 0);
    let mut first_doc = String::new();
    let mut first_pos = String::new();
    let mut first_expected = String::new();
    let mut first_actual = String::new();
    let mut detail = String::new();
    for doc in docs {
        let lines = parse(&dir.join(doc));
        let Comparison {
            checked,
            missed,
            message,
            first,
            reached: _,
        } = compare(&mut highlighter, &lines, &[]);
        checked_bytes += checked;
        diff_bytes += missed;
        if let Some(diff) = first {
            diff_docs += 1;
            if first_doc.is_empty() {
                first_doc = doc.clone();
                first_pos = format!("{}:{}", diff.line, diff.column);
                first_expected = diff.expected;
                first_actual = diff.actual;
                let _ = writeln!(
                    detail,
                    "{id} ({doc}): {missed} of {checked} bytes differ{message}\n"
                );
            }
        }
    }
    let status = if diff_docs == 0 { "equal" } else { "differs" }.to_owned();
    LangResult {
        id,
        mode,
        seed,
        total_docs,
        diff_docs,
        diff_bytes,
        checked_bytes,
        status,
        stalled: false,
        first_doc,
        first_loc: first_pos,
        first_expected,
        first_actual,
        detail,
    }
}

/// Evaluates all documents of one `manifest.json` entry on a dedicated thread.
fn run_entry(dir: &Path, entry: &Value) -> LangResult {
    let id = entry["id"].as_str().unwrap().to_owned();
    let mode = entry["mode"].as_str().unwrap().to_owned();
    let seed = entry["seed"].as_u64().unwrap();
    let scope = entry["scope"].as_str().unwrap().to_owned();
    let names: Vec<String> = entry["grammars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_owned())
        .collect();
    let docs: Vec<String> = entry["docs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|doc| doc.as_str().unwrap().to_owned())
        .collect();
    let total_docs = docs.len();
    let dir = dir.to_owned();
    let id_clone = id.clone();
    let mode_clone = mode.clone();
    let (tx, rx) = mpsc::channel();
    Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let found = panic::catch_unwind(|| {
                eval_docs(&dir, id_clone, mode_clone, seed, &scope, &names, &docs)
            });
            let _ = tx.send(found);
        })
        .unwrap();
    match rx.recv_timeout(STALL) {
        Ok(Ok(result)) => result,
        Ok(Err(panic_payload)) => {
            let text = panic_payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| {
                    panic_payload
                        .downcast_ref::<&str>()
                        .map(|text| (*text).to_owned())
                })
                .unwrap_or_default();
            LangResult::failed(
                id,
                mode,
                seed,
                total_docs,
                format!("panic: {text}"),
                Cause::Error,
            )
        }
        Err(_) => LangResult::failed(
            id,
            mode,
            seed,
            total_docs,
            format!("stalled past {} s", STALL.as_secs()),
            Cause::Stall,
        ),
    }
}

/// Escapes pipes for Markdown tables.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// Writes `report.md` and `report.tsv` into `dir`.
fn write_reports(dir: &Path, summary: &str, rows: &str, tsv: &str) {
    let page = formatdoc! {"
        # TextMate fuzz fidelity

        {summary}

        | Language | Mode | Seed | Documents that differ | Bytes that differ | First difference | Shiki | nishiki |
        |:--|:--|--:|--:|--:|:--|:--|:--|
        {rows}"};
    fs::write(dir.join("report.md"), page).unwrap();
    fs::write(dir.join("report.tsv"), tsv).unwrap();
}

/// Runs every language corpus written by `oracle/fidelity-fuzz.ts`, writes
/// `report.md` and `report.tsv`, and fails if any document differs from Shiki.
///
/// A stall stops the run at once: its thread still runs, and would slow every
/// language after it.
#[test]
#[ignore = "needs the directory oracle/fidelity-fuzz.ts writes"]
fn every_shiki_grammar_fuzz_matches_shiki() {
    let Some(dir) = env::var_os("NISHIKI_FIDELITY_FUZZ") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap();
    let entries = manifest.as_array().unwrap();
    let mut rows = String::new();
    let mut tsv = [
        "id",
        "mode",
        "seed",
        "docs",
        "diff_docs",
        "diff_bytes",
        "checked_bytes",
        "status",
        "first_doc",
        "first_loc",
    ]
    .join("\t");
    tsv.push('\n');
    let mut details = String::new();
    let (mut equal_langs, mut total_docs, mut total_diff_docs, mut total_diff_bytes) = (0, 0, 0, 0);
    for entry in entries {
        let res = run_entry(&dir, entry);
        total_docs += res.total_docs;
        total_diff_docs += res.diff_docs;
        total_diff_bytes += res.diff_bytes;
        if res.status == "equal" {
            equal_langs += 1;
        }
        let _ = writeln!(
            tsv,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            res.id,
            res.mode,
            res.seed,
            res.total_docs,
            res.diff_docs,
            res.diff_bytes,
            res.checked_bytes,
            res.status,
            res.first_doc,
            res.first_loc
        );
        if res.diff_docs > 0 {
            let _ = writeln!(
                rows,
                "| {} | {} | {} | {} of {} | {} of {} | {} | `{}` | `{}` |",
                res.id,
                res.mode,
                res.seed,
                res.diff_docs,
                res.total_docs,
                res.diff_bytes,
                res.checked_bytes,
                cell(&res.first_loc),
                cell(&res.first_expected),
                cell(&res.first_actual),
            );
            details.push_str(&res.detail);
        }
        if res.stalled {
            let summary = format!(
                "The run stopped at {}, which stalled past {} s.",
                res.id,
                STALL.as_secs()
            );
            write_reports(&dir, &summary, &rows, &tsv);
            eprintln!("{details}{summary}");
            panic!("{summary} See report.md and report.tsv.");
        }
    }
    let count = entries.len();
    let mut summary = String::new();
    let _ = write!(
        summary,
        "{equal_langs} of {count} languages equal across {total_docs} documents "
    );
    let _ = write!(
        summary,
        "({total_diff_docs} documents, {total_diff_bytes} bytes differ)."
    );
    write_reports(&dir, &summary, &rows, &tsv);
    eprintln!("{details}{summary}");
    assert_eq!(
        total_diff_docs, 0,
        "{summary} See report.md and report.tsv."
    );
}
