//! Callgrind instruction-count benchmarks via Gungraun v0.20.1 on the same
//! six representative languages measured by `mise run callgrind`.

use std::hint::black_box;

use gungraun::{library_benchmark, library_benchmark_group, main};
use nishiki_gungraun_ab::{Corpus, colour_all, lex_all, load_warm};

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
fn lex(corpus: Corpus) -> (Corpus, usize) {
    let count = black_box(lex_all(black_box(&corpus)));
    (corpus, count)
}

#[library_benchmark(setup = load_warm, teardown = drop_corpus)]
#[bench::python("python")]
#[bench::rust("rust")]
#[bench::typescript("typescript")]
#[bench::go("go")]
#[bench::yaml("yaml")]
#[bench::json("json")]
fn colour(corpus: Corpus) -> (Corpus, usize) {
    let mut tokens = Vec::new();
    let count = black_box(colour_all(black_box(&corpus), &mut tokens));
    (corpus, count)
}

library_benchmark_group!(name = oracle_lex, benchmarks = lex);
library_benchmark_group!(name = oracle_colour, benchmarks = colour);

main!(library_benchmark_groups = [oracle_lex, oracle_colour]);
