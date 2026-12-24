//! Measures resident and peak heap memory for two multi-document and large-file
//! workloads (`openspec/changes/multi-doc-memory/proposal.md`):
//!
//! 1. 50 concurrent streamed [`Document`] instances across mixed languages
//!    (Rust, TypeScript, Python, Go, JSON, Markdown), streamed to completion
//!    and rendered with [`HtmlRenderer`] and [`AnsiRenderer`].
//! 2. One 100,000-line Rust file lexed in a single [`Document`] and edited in
//!    place with [`Document::replace`].

use std::mem::size_of;

use nishiki::{
    AnsiOptions, AnsiRenderer, Document, Highlighter, HtmlOptions, HtmlRenderer, Language, State,
    Theme, Token, Until, themes,
};
use nishiki_alloc_count::{CountingAllocator, Usage, live, measure};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

const CONCURRENT_DOCS: usize = 50;
const LARGE_FILE_LINES: usize = 100_000;
const STREAM_CHUNK_BYTES: usize = 64;

const SAMPLES: &[(Language, &[&str])] = &[
    (
        Language::Rust,
        &[
            "use std::collections::BTreeMap;",
            "",
            "/// Computes word frequencies for a slice of lines.",
            "pub fn count_words<'a>(lines: &[&'a str]) -> BTreeMap<&'a str, usize> {",
            "    let mut counts = BTreeMap::new();",
            "    for line in lines {",
            "        for word in line.split_whitespace() {",
            "            *counts.entry(word).or_insert(0) += 1;",
            "        }",
            "    }",
            "    counts",
            "}",
            "",
        ],
    ),
    (
        Language::TypeScript,
        &[
            "export interface MetricSample {",
            "  readonly name: string;",
            "  readonly values: readonly number[];",
            "}",
            "",
            "export function percentile(sample: MetricSample, p: number): number {",
            "  const sorted = [...sample.values].sort((a, b) => a - b);",
            "  const index = Math.min(sorted.length - 1, Math.floor(sorted.length * p));",
            "  return sorted[index] ?? 0;",
            "}",
            "",
        ],
    ),
    (
        Language::Python,
        &[
            "from dataclasses import dataclass",
            "",
            "@dataclass(frozen=True)",
            "class Record:",
            "    key: str",
            "    score: float",
            "",
            "def top_records(items: list[Record], limit: int = 10) -> list[Record]:",
            "    ranked = sorted(items, key=lambda r: (-r.score, r.key))",
            "    return ranked[:limit]",
            "",
        ],
    ),
    (
        Language::Go,
        &[
            "package metrics",
            "",
            r#"import "sort""#,
            "",
            "func Median(values []float64) float64 {",
            "\tif len(values) == 0 {",
            "\t\treturn 0",
            "\t}",
            "\tcp := append([]float64(nil), values...)",
            "\tsort.Float64s(cp)",
            "\tmid := len(cp) / 2",
            "\treturn cp[mid]",
            "}",
            "",
        ],
    ),
    (
        Language::Json,
        &[
            "{",
            r#"  "service": "nishiki-highlighter","#,
            r#"  "version": "0.2.0","#,
            r#"  "features": ["html", "ansi", "detect", "themes", "grammars"],"#,
            r#"  "limits": {"#,
            r#"    "line_bytes": 100000,"#,
            r#"    "nodes": 1000000"#,
            "  }",
            "}",
            "",
        ],
    ),
    (
        Language::Markdown,
        &[
            "# Streaming architecture",
            "",
            "`nishiki` highlights streamed deltas line by line.",
            "",
            "```rust",
            "let theme = nishiki::themes::GITHUB_DARK.clone();",
            r#"println!("{:?}", theme.color_scheme());"#,
            "```",
            "",
            "- Zero flicker under `Stability::Balanced`.",
            "- Shared theme handles across concurrent blocks.",
            "",
        ],
    ),
];

struct Snapshot {
    usage: Usage,
    live_bytes: usize,
}

fn measure_retained<T>(f: impl FnOnce() -> T) -> Snapshot {
    let base_live = live();
    let mut retained_live = 0_usize;
    let usage = measure(|| {
        let value = f();
        retained_live = live().saturating_sub(base_live);
        value
    });
    Snapshot {
        usage,
        live_bytes: retained_live,
    }
}

fn build_doc_text(lines: &[&str], repeats: usize) -> String {
    let base = lines.join("\n");
    let mut out = String::with_capacity(base.len() * repeats);
    for _ in 0..repeats {
        out.push_str(&base);
    }
    out
}

/// What happens to spare capacity after the last chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpareCapacity {
    /// `shrink_to_fit` gives it back.
    Released,
    /// The buffers keep it.
    Kept,
}

fn stream_into_doc(
    lang: Language,
    text: &str,
    theme: Theme,
    spare: SpareCapacity,
) -> Document<Language> {
    let mut doc = Document::new(lang, theme);
    for chunk in text.as_bytes().chunks(STREAM_CHUNK_BYTES) {
        doc.push(chunk);
        doc.lex(Until::End);
    }
    doc.finish();
    doc.lex(Until::End);
    if spare == SpareCapacity::Released {
        doc.shrink_to_fit();
    }
    doc
}

fn measure_concurrent_docs(theme: &Theme) -> (Snapshot, Snapshot, Snapshot, usize) {
    let inputs: Vec<(Language, String)> = (0..CONCURRENT_DOCS)
        .map(|i| {
            let (lang, sample) = SAMPLES[i % SAMPLES.len()];
            (lang, build_doc_text(sample, 4))
        })
        .collect();
    let source_bytes: usize = inputs.iter().map(|(_, text)| text.len()).sum();

    let warm_snap = measure_retained(|| {
        let mut docs = Vec::with_capacity(CONCURRENT_DOCS);
        for (lang, text) in &inputs {
            docs.push(stream_into_doc(
                *lang,
                text,
                theme.clone(),
                SpareCapacity::Kept,
            ));
        }
        docs
    });

    let shrunk_snap = measure_retained(|| {
        let mut docs = Vec::with_capacity(CONCURRENT_DOCS);
        for (lang, text) in &inputs {
            docs.push(stream_into_doc(
                *lang,
                text,
                theme.clone(),
                SpareCapacity::Released,
            ));
        }
        docs
    });

    let docs: Vec<Document<Language>> = inputs
        .iter()
        .map(|(lang, text)| stream_into_doc(*lang, text, theme.clone(), SpareCapacity::Released))
        .collect();
    let render_snap = measure_retained(|| {
        let mut html_renderer = HtmlRenderer::new(HtmlOptions::default());
        let mut ansi_renderer = AnsiRenderer::new(AnsiOptions::default());
        let mut html_out = String::new();
        let mut ansi_out = String::new();
        for doc in &docs {
            html_out.clear();
            ansi_out.clear();
            html_renderer.render_document_into(doc, &mut html_out);
            ansi_renderer.render_document_into(doc, &mut ansi_out);
        }
        (html_renderer, ansi_renderer)
    });
    drop(docs);

    (warm_snap, shrunk_snap, render_snap, source_bytes)
}

fn build_large_rust_file(lines: usize) -> String {
    let mut out = String::with_capacity(lines * 56);
    for i in 0..lines {
        let line = match i % 5 {
            0 => format!("pub fn compute_{i}(value: usize) -> usize {{\n"),
            1 => format!("    let label = \"row-{i}\"; // trailing comment\n"),
            2 => format!("    let scaled = value.wrapping_mul({i}).saturating_add(1);\n"),
            3 => "    if scaled.is_multiple_of(2) { scaled / 2 } else { label.len() }\n".to_owned(),
            _ => "}\n".to_owned(),
        };
        out.push_str(&line);
    }
    out
}

fn measure_large_file(theme: &Theme) -> (Snapshot, Snapshot, Snapshot, usize) {
    let source = build_large_rust_file(LARGE_FILE_LINES);
    let source_bytes = source.len();
    let lex_snap = measure_retained(|| {
        let mut doc = Document::new(Language::Rust, theme.clone());
        doc.push_str(&source);
        doc.finish();
        doc.lex(Until::End);
        doc
    });

    let shrunk_snap = measure_retained(|| {
        let mut doc = Document::new(Language::Rust, theme.clone());
        doc.push_str(&source);
        doc.finish();
        doc.lex(Until::End);
        doc.shrink_to_fit();
        doc
    });

    let mut doc = Document::new(Language::Rust, theme.clone());
    doc.push_str(&source);
    doc.finish();
    doc.lex(Until::End);
    let base_live = live();
    let mut after_live = 0_usize;
    let edit_usage = measure(|| {
        for round in 0..200_usize {
            let needle = format!("compute_{}", round * 500);
            if let Some(at) = doc.text().find(&needle) {
                let replacement = if round.is_multiple_of(2) { "compute" } else { "calc_fn" };
                let _ = doc.replace(at..at + 7, replacement);
                doc.lex(Until::End);
            }
        }
        after_live = live().saturating_sub(base_live);
    });
    let edit_snap = Snapshot {
        usage: edit_usage,
        live_bytes: after_live,
    };
    (lex_snap, shrunk_snap, edit_snap, source_bytes)
}

fn main() {
    println!("type sizes (bytes):");
    println!(
        "  Document<Language>={} Highlighter<Language>={} Theme={} Token={} State={}",
        size_of::<Document<Language>>(),
        size_of::<Highlighter<Language>>(),
        size_of::<Theme>(),
        size_of::<Token>(),
        size_of::<State>(),
    );

    let static_theme = themes::GITHUB_DARK.clone();
    // Warm up process-global lazy regex/grammar tables once per language so
    // per-document measurements reflect document residency alone.
    for &(lang, sample) in SAMPLES {
        let text = build_doc_text(sample, 1);
        let _ = stream_into_doc(lang, &text, static_theme.clone(), SpareCapacity::Released);
    }

    println!();
    println!("per-language single finished document (4x sample, warm process, shrink_to_fit):");
    for &(lang, sample) in SAMPLES {
        let text = build_doc_text(sample, 4);
        let snap = measure_retained(|| {
            stream_into_doc(lang, &text, static_theme.clone(), SpareCapacity::Released)
        });
        println!(
            "  {:12} source_kib={:5.1} live_kib={:6.1} peak_kib={:6.1} allocs={}",
            format!("{lang:?}"),
            kib(text.len()),
            kib(snap.live_bytes),
            kib(snap.usage.peak),
            snap.usage.allocations,
        );
    }

    let (fifty_warm, fifty_shrunk, renderers, fifty_source) =
        measure_concurrent_docs(&static_theme);
    println!();
    println!(
        "50 concurrent streamed documents ({:.1} KiB source, shared static Theme):",
        kib(fifty_source)
    );
    println!(
        "  warm:      live_kib={:.1} ({:.1} KiB/doc) peak_kib={:.1} total_kib={:.1} allocs={}",
        kib(fifty_warm.live_bytes),
        kib(fifty_warm.live_bytes) / 50.0,
        kib(fifty_warm.usage.peak),
        kib(fifty_warm.usage.bytes),
        fifty_warm.usage.allocations,
    );
    println!(
        "  shrunk:    live_kib={:.1} ({:.1} KiB/doc) peak_kib={:.1} total_kib={:.1} allocs={}",
        kib(fifty_shrunk.live_bytes),
        kib(fifty_shrunk.live_bytes) / 50.0,
        kib(fifty_shrunk.usage.peak),
        kib(fifty_shrunk.usage.bytes),
        fifty_shrunk.usage.allocations,
    );
    println!(
        "  renderers: live_kib={:.1} peak_kib={:.1} total_kib={:.1} allocs={}",
        kib(renderers.live_bytes),
        kib(renderers.usage.peak),
        kib(renderers.usage.bytes),
        renderers.usage.allocations,
    );

    let (large_lex, large_shrunk, large_edits, source_bytes) = measure_large_file(&static_theme);
    println!();
    println!(
        "{LARGE_FILE_LINES}-line Rust document ({:.1} KiB source):",
        kib(source_bytes)
    );
    println!(
        "  full_lex:  live_kib={:.1} peak_kib={:.1} total_kib={:.1} allocs={}",
        kib(large_lex.live_bytes),
        kib(large_lex.usage.peak),
        kib(large_lex.usage.bytes),
        large_lex.usage.allocations,
    );
    println!(
        "  shrunk:    live_kib={:.1} peak_kib={:.1} total_kib={:.1} allocs={}",
        kib(large_shrunk.live_bytes),
        kib(large_shrunk.usage.peak),
        kib(large_shrunk.usage.bytes),
        large_shrunk.usage.allocations,
    );
    println!(
        "  200_edits: delta_live_kib={:.1} peak_kib={:.1} total_kib={:.1} allocs={}",
        kib(large_edits.live_bytes),
        kib(large_edits.usage.peak),
        kib(large_edits.usage.bytes),
        large_edits.usage.allocations,
    );
}

fn kib(bytes: usize) -> f64 {
    let exact = u32::try_from(bytes).map_or_else(
        |_| {
            let whole = u32::try_from(bytes / 1_024).unwrap_or(u32::MAX);
            f64::from(whole) * 1_024.0
        },
        f64::from,
    );
    exact / 1_024.0
}
