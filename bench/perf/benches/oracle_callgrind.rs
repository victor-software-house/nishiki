//! Callgrind instruction and cache benchmarks across every oracle language.

use std::hint::black_box;

use gungraun::{library_benchmark, library_benchmark_group, main};
use nishiki_perf::{Corpus, colour_all, lex_all, load_warm, oracle_languages};

fn drop_corpus(result: (Corpus, usize)) {
    drop(black_box(result));
}

#[library_benchmark]
#[benches::all(iter = oracle_languages(), setup = load_warm, teardown = drop_corpus)]
fn lex(corpus: Corpus) -> (Corpus, usize) {
    let count = black_box(lex_all(black_box(&corpus)));
    (corpus, count)
}

#[library_benchmark]
#[benches::all(iter = oracle_languages(), setup = load_warm, teardown = drop_corpus)]
fn colour(corpus: Corpus) -> (Corpus, usize) {
    let mut tokens = Vec::new();
    let count = black_box(colour_all(black_box(&corpus), &mut tokens));
    (corpus, count)
}

library_benchmark_group!(name = oracle_lex, benchmarks = lex);
library_benchmark_group!(name = oracle_colour, benchmarks = colour);

main!(library_benchmark_groups = [oracle_lex, oracle_colour]);
