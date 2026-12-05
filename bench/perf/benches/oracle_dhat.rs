//! Valgrind DHAT heap profiling benchmarks across representative languages.

use std::hint::black_box;

use gungraun::{LibraryBenchmarkConfig, Tool, library_benchmark, library_benchmark_group, main};
use nishiki_perf::{Corpus, lex_all, load_warm};

fn drop_corpus(result: (Corpus, usize)) {
    drop(black_box(result));
}

fn load_static(name: &str) -> Corpus {
    load_warm(name.to_owned())
}

#[library_benchmark(setup = load_static, teardown = drop_corpus)]
#[bench::python("python")]
#[bench::rust("rust")]
#[bench::typescript("typescript")]
#[bench::go("go")]
#[bench::yaml("yaml")]
#[bench::json("json")]
fn lex_heap(corpus: Corpus) -> (Corpus, usize) {
    let count = black_box(lex_all(black_box(&corpus)));
    (corpus, count)
}

library_benchmark_group!(name = oracle_dhat, benchmarks = lex_heap);

main!(
    config = LibraryBenchmarkConfig::default().default_tool(Tool::DHAT),
    library_benchmark_groups = oracle_dhat
);
