//! Built-in and audited permissive-corpus streaming scenarios for `stream-sim`.

use std::fmt::Write as _;
use std::path::Path;
use std::{fs, io};

use nishiki::Language;

/// One named streaming scenario with its source language and payload text.
#[derive(Clone, Debug)]
pub struct Scenario {
    /// Short CLI identifier, such as `agent-uv-docker` or `polyglot-md`.
    pub name: &'static str,
    /// Group label for the simulator selector (`"corpus"` or `"probe"`).
    pub group: &'static str,
    /// Human-readable one-line description for the simulator UI.
    pub description: &'static str,
    /// Highlighting language for [`nishiki::Document`].
    pub language: Language,
    /// Full UTF-8 text to stream incrementally.
    pub text: String,
}

struct CorpusSpec {
    name: &'static str,
    description: &'static str,
    language: Language,
    rel: &'static [&'static str],
}

const CORPUS_SPECS: &[CorpusSpec] = &[
    CorpusSpec {
        name: "agent-uv-docker",
        description: "20 KiB Markdown guide with Dockerfiles, Bash, TOML, and Python (MIT/Apache-2.0)",
        language: Language::Markdown,
        rel: &["markdown", "reply", "uv-docker.md"],
    },
    CorpusSpec {
        name: "agent-deno-ffi",
        description: "17 KiB Markdown FFI walkthrough with Rust, TypeScript, C, and Bash (MIT)",
        language: Language::Markdown,
        rel: &["markdown", "reply", "deno-ffi.md"],
    },
    CorpusSpec {
        name: "agent-hono-workers",
        description: "9 KiB Markdown Workers guide with TypeScript, JSON, and Bash (MIT)",
        language: Language::Markdown,
        rel: &["markdown", "reply", "hono-cloudflare-workers.md"],
    },
    CorpusSpec {
        name: "rust-regex-dfa",
        description: "26 KiB real regex-automata DFA determinizer in Rust (MIT/Apache-2.0)",
        language: Language::Rust,
        rel: &["rust", "medium", "regex-determinize.rs"],
    },
    CorpusSpec {
        name: "ts-nest-injector",
        description: "55 KiB real NestJS dependency injector in TypeScript (MIT)",
        language: Language::TypeScript,
        rel: &["typescript", "medium", "nest-injector.ts"],
    },
    CorpusSpec {
        name: "diff-cmake-patch",
        description: "22 KiB real multi-file unified diff patch (MIT)",
        language: Language::Diff,
        rel: &[
            "diff",
            "medium",
            "conan-center-index-ogre-cmake-fixes.patch",
        ],
    },
];

/// Loads all built-in scenarios plus long real-world documents from the
/// permissively licensed `bench/corpus/` (verified by `check:corpus`).
///
/// # Errors
///
/// Returns any I/O error from reading the scenario or corpus files.
pub fn load_scenarios() -> io::Result<Vec<Scenario>> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut scenarios = load_corpus_scenarios(&manifest.join("corpus"))?;
    scenarios.extend(load_probe_scenarios(
        &manifest.join("ghostty-sim").join("scenarios"),
    )?);
    Ok(scenarios)
}

fn load_corpus_scenarios(corpus_dir: &Path) -> io::Result<Vec<Scenario>> {
    let mut out = Vec::with_capacity(CORPUS_SPECS.len());
    for spec in CORPUS_SPECS {
        let mut path = corpus_dir.to_path_buf();
        for part in spec.rel {
            path.push(part);
        }
        out.push(Scenario {
            name: spec.name,
            group: "corpus",
            description: spec.description,
            language: spec.language,
            text: fs::read_to_string(&path)?,
        });
    }
    Ok(out)
}

fn load_probe_scenarios(sim_dir: &Path) -> io::Result<Vec<Scenario>> {
    let polyglot = fs::read_to_string(sim_dir.join("polyglot.md"))?;
    let recolor = fs::read_to_string(sim_dir.join("recolor-stress.rs"))?;
    let rust_deep = fs::read_to_string(sim_dir.join("rust-deep.rs"))?;
    Ok(vec![
        Scenario {
            name: "polyglot-md",
            group: "probe",
            description: "3.6 KiB polyglot Markdown probe highlighting Fast vs ZeroFlicker",
            language: Language::Markdown,
            text: polyglot,
        },
        Scenario {
            name: "recolor-stress",
            group: "probe",
            description: "Multi-line comments, nested blocks, and raw strings for flicker probes",
            language: Language::Rust,
            text: recolor,
        },
        Scenario {
            name: "rust-deep",
            group: "probe",
            description: "Idiomatic Rust module repeated 4x for sustained high-throughput firehose",
            language: Language::Rust,
            text: repeat_module(&rust_deep, 4),
        },
        Scenario {
            name: "burst-json",
            group: "probe",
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
