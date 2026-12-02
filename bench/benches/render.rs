//! End-to-end HTML and ANSI rendering throughput over `bench/corpus` medium
//! files using `HtmlRenderer` and `AnsiRenderer` with reused buffers.

use std::hint::black_box;
use std::time::Duration;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use nishiki::{AnsiOptions, AnsiRenderer, Highlighter, HtmlOptions, HtmlRenderer, Language, Theme};
use nishiki_bench::{Document, Tier, corpus, github_dark_json};

struct Files<'a> {
    language: Language,
    bytes: u64,
    texts: Vec<&'a str>,
}

fn medium_files(documents: &[Document]) -> Vec<Files<'_>> {
    let mut files: Vec<Files<'_>> = Vec::new();
    for document in documents
        .iter()
        .filter(|document| document.tier == Tier::Medium)
    {
        let bytes = u64::try_from(document.bytes()).unwrap_or(u64::MAX);
        match files
            .iter_mut()
            .find(|entry| entry.language == document.language)
        {
            Some(entry) => {
                entry.bytes = entry.bytes.saturating_add(bytes);
                entry.texts.push(document.text());
            }
            None => files.push(Files {
                language: document.language,
                bytes,
                texts: vec![document.text()],
            }),
        }
    }
    files
}

fn render(c: &mut Criterion) {
    let documents = match corpus() {
        Ok(documents) => documents,
        Err(error) => panic!("cannot read bench/corpus: {error}"),
    };
    let theme_json = match github_dark_json() {
        Ok(json) => json,
        Err(error) => panic!("cannot read github-dark: {error}"),
    };
    let theme = match Theme::from_json(&theme_json) {
        Ok(theme) => theme,
        Err(error) => panic!("github-dark does not load: {error}"),
    };

    for files in medium_files(&documents) {
        let mut html = HtmlRenderer::new(HtmlOptions::shiki().build());
        let mut html_hl = Highlighter::new(files.language);
        let mut out = String::with_capacity(
            usize::try_from(files.bytes)
                .unwrap_or(4096)
                .saturating_mul(4),
        );
        let mut group = c.benchmark_group(format!("render_html/{}", files.language.id()));
        group.throughput(Throughput::Bytes(files.bytes));
        group.bench_function("medium", |b| {
            b.iter(|| {
                for &text in &files.texts {
                    out.clear();
                    html.highlight_with_highlighter_into(text, &mut html_hl, &theme, &mut out);
                    black_box(out.as_str());
                }
            });
        });
        group.finish();

        let mut ansi = AnsiRenderer::new(AnsiOptions::new());
        let mut ansi_hl = Highlighter::new(files.language);
        let mut group = c.benchmark_group(format!("render_ansi/{}", files.language.id()));
        group.throughput(Throughput::Bytes(files.bytes));
        group.bench_function("medium", |b| {
            b.iter(|| {
                for &text in &files.texts {
                    out.clear();
                    ansi.highlight_with_highlighter_into(text, &mut ansi_hl, &theme, &mut out);
                    black_box(out.as_str());
                }
            });
        });
        group.finish();
    }
}

fn config() -> Criterion {
    Criterion::default()
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3))
        .sample_size(50)
}

criterion_group! {
    name = benches;
    config = config();
    targets = render
}
criterion_main!(benches);
