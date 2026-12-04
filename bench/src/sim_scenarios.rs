//! Built-in high-throughput streaming scenarios for `stream-sim`.

use std::fmt::Write as _;
use std::path::Path;
use std::{fs, io};

use nishiki::Language;

/// One named streaming scenario with its source language and payload text.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Short CLI identifier, such as `polyglot-md` or `recolor-stress`.
    pub name: &'static str,
    /// Human-readable one-line description for the simulator UI.
    pub description: &'static str,
    /// Highlighting language for [`nishiki::Document`].
    pub language: Language,
    /// Full UTF-8 text to stream incrementally.
    pub text: String,
}

/// Loads all built-in streaming scenarios from `bench/ghostty-sim/scenarios/`
/// plus the procedurally generated 12 KiB single-line minified JSON burst.
///
/// # Errors
///
/// Returns any I/O error from reading the scenario fixture files.
pub fn load_scenarios() -> io::Result<Vec<Scenario>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("ghostty-sim")
        .join("scenarios");
    let polyglot = fs::read_to_string(dir.join("polyglot.md"))?;
    let recolor = fs::read_to_string(dir.join("recolor-stress.rs"))?;
    let rust_deep = fs::read_to_string(dir.join("rust-deep.rs"))?;
    Ok(vec![
        Scenario {
            name: "polyglot-md",
            description: "Markdown reply with Rust, TSX, SQL, Python, Bash, and diff fences",
            language: Language::Markdown,
            text: polyglot,
        },
        Scenario {
            name: "recolor-stress",
            description: "Multi-line comments, nested blocks, and raw strings for flicker probes",
            language: Language::Rust,
            text: recolor,
        },
        Scenario {
            name: "rust-deep",
            description: "Idiomatic Rust module repeated 4x for sustained high-throughput firehose",
            language: Language::Rust,
            text: repeat_module(&rust_deep, 4),
        },
        Scenario {
            name: "burst-json",
            description: "12 KiB single-line minified JSON payload testing mid-line checkpoints",
            language: Language::Json,
            text: build_minified_json(120),
        },
    ])
}

/// Builds a repeated multi-section Rust module for longer sustained firehose
/// runs.
fn repeat_module(base: &str, copies: usize) -> String {
    let mut out = String::with_capacity(base.len().saturating_mul(copies));
    for copy in 0..copies {
        if copy > 0 {
            out.push('\n');
            let _ = writeln!(out, "// --- section {} ---", copy + 1);
            out.push('\n');
        }
        out.push_str(base);
    }
    out
}

/// Procedurally builds a single-line minified JSON array of `records` objects.
fn build_minified_json(records: usize) -> String {
    let mut out = String::with_capacity(records.saturating_mul(110));
    out.push('[');
    for idx in 0..records {
        if idx > 0 {
            out.push(',');
        }
        let ok = idx % 7 != 0;
        let _ = write!(
            out,
            r#"{{"id":{idx},"lang":"rust","ok":{ok},"mib_s":{}.5,"p99_us":{},"tags":["ansi","stream","sync"]}}"#,
            110 + (idx % 35),
            12 + (idx % 9),
        );
    }
    out.push(']');
    out
}
