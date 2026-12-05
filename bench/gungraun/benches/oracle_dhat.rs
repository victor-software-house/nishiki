//! DHAT heap-profiling benchmarks via Gungraun v0.20.1 on the same six
//! languages measured by `examples/memory.rs`.

use std::hint::black_box;

use gungraun::{LibraryBenchmarkConfig, Tool, library_benchmark, library_benchmark_group, main};
use nishiki_gungraun_ab::{Corpus, lex_all, load_warm};

fn drop_corpus(result: (Corpus, usize)) {
    drop(black_box(result));
}

#[library_benchmark(setup = load_warm, teardown = drop_corpus)]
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
