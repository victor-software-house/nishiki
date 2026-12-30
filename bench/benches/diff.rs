//! Line diff benchmarks for `nishiki-diff`.
//!
//! Measures Histogram, Patience, Myers, and Wu line differences alongside
//! `nishiki-diff` intraline word highlights and exact moved-block detection
//! across three realistic code diff sizes:
//! - `small_100`: ~100-line Rust module with a small patch.
//! - `medium_1000_refactor`: ~1,000-line module with a 48-line moved block and
//!   scattered edits.
//! - `large_5000_scattered`: ~5,000-line module with scattered edits throughout
//!   the file.

use std::{fmt::Write as _, hint::black_box, time::Duration};

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use nishiki_diff::{
    DiffAlgorithm, DiffOptions, IntralineMode, MoveDetection, diff_hunk_ranges, diff_lines,
};

/// One old/new source pair for diff benchmarking.
struct DiffCase {
    name: &'static str,
    old: String,
    new: String,
}

impl DiffCase {
    fn total_bytes(&self) -> u64 {
        u64::try_from(self.old.len().saturating_add(self.new.len())).unwrap_or(u64::MAX)
    }
}

/// Generates `block_count` realistic Rust-like functions (12 lines each).
fn generate_blocks(block_count: usize) -> Vec<String> {
    let mut blocks = Vec::with_capacity(block_count);
    for idx in 0..block_count {
        let mut block = String::with_capacity(320);
        let _ = writeln!(block, "/// Processes pipeline stage {idx}.");
        let _ = writeln!(
            block,
            "pub fn process_stage_{idx}(input: &[u8], limit: usize) -> Result<usize, StageError> {{"
        );
        let _ = writeln!(block, "    if input.is_empty() {{");
        let _ = writeln!(block, "        return Err(StageError::EmptyInput({idx}));");
        let _ = writeln!(block, "    }}");
        let _ = writeln!(
            block,
            "    let mut acc = input.len().saturating_add({idx});"
        );
        let _ = writeln!(block, "    for &byte in input.iter().take(limit) {{");
        let _ = writeln!(
            block,
            "        acc = acc.wrapping_mul(31).wrapping_add(usize::from(byte));"
        );
        let _ = writeln!(block, "    }}");
        let _ = writeln!(
            block,
            "    Ok(acc ^ 0x{:04x})",
            (idx.wrapping_mul(97)) & 0xffff
        );
        let _ = writeln!(block, "}}");
        let _ = writeln!(block);
        blocks.push(block);
    }
    blocks
}

/// Mutates a generated block to simulate a realistic code edit.
fn edit_block(idx: usize) -> String {
    let mut block = String::with_capacity(360);
    let _ = writeln!(
        block,
        "/// Processes pipeline stage {idx} with bounds check."
    );
    let _ = writeln!(
        block,
        "pub fn process_stage_{idx}(input: &[u8], max_bytes: usize) -> Result<usize, StageError> {{"
    );
    let _ = writeln!(block, "    if input.is_empty() || max_bytes == 0 {{");
    let _ = writeln!(block, "        return Err(StageError::EmptyInput({idx}));");
    let _ = writeln!(block, "    }}");
    let _ = writeln!(
        block,
        "    let mut total = input.len().saturating_add({idx});"
    );
    let _ = writeln!(block, "    for &byte in input.iter().take(max_bytes) {{");
    let _ = writeln!(
        block,
        "        total = total.wrapping_mul(33).wrapping_add(usize::from(byte));"
    );
    let _ = writeln!(block, "    }}");
    let _ = writeln!(
        block,
        "    let mask = 0x{:04x};",
        (idx.wrapping_mul(97)) & 0xffff
    );
    let _ = writeln!(block, "    Ok(total ^ mask)");
    let _ = writeln!(block, "}}");
    let _ = writeln!(block);
    block
}

fn join_blocks(blocks: &[String]) -> String {
    let total: usize = blocks.iter().map(String::len).sum();
    let mut out = String::with_capacity(total);
    for block in blocks {
        out.push_str(block);
    }
    out
}

/// ~100-line Rust file with a small 2-function patch.
fn small_case() -> DiffCase {
    let old_blocks = generate_blocks(9);
    let mut new_blocks = old_blocks.clone();
    new_blocks[2] = edit_block(2);
    new_blocks[6] = edit_block(6);
    DiffCase {
        name: "small_100",
        old: join_blocks(&old_blocks),
        new: join_blocks(&new_blocks),
    }
}

/// ~1,000-line Rust file with a moved 4-function (~48-line) block, scattered
/// edits, one inserted helper, and one deleted function.
fn medium_refactor_case() -> DiffCase {
    let old_blocks = generate_blocks(84);
    let mut new_blocks = old_blocks.clone();

    // Scattered edits across 8 functions.
    for idx in [5, 19, 31, 44, 53, 62, 71, 79] {
        new_blocks[idx] = edit_block(idx);
    }

    // Move a 4-block (~48-line) region from near the top to near the bottom.
    let moved: Vec<String> = new_blocks.drain(10..14).collect();
    let insert_at = new_blocks.len().saturating_sub(8);
    new_blocks.splice(insert_at..insert_at, moved);

    // Delete one obsolete block (index 41 is original block 45 after the drain
    // above, which is not in the edit list) and insert a new helper block.
    new_blocks.remove(41);
    new_blocks.insert(24, edit_block(999));

    DiffCase {
        name: "medium_1000_refactor",
        old: join_blocks(&old_blocks),
        new: join_blocks(&new_blocks),
    }
}

/// ~5,000-line Rust file with scattered edits across 40 functions.
fn large_scattered_case() -> DiffCase {
    let old_blocks = generate_blocks(420);
    let mut new_blocks = old_blocks.clone();
    for step in 0_usize..40 {
        let idx = step.saturating_mul(10).saturating_add(3);
        if idx < new_blocks.len() {
            new_blocks[idx] = edit_block(idx);
        }
    }
    DiffCase {
        name: "large_5000_scattered",
        old: join_blocks(&old_blocks),
        new: join_blocks(&new_blocks),
    }
}

fn nishiki_range_configs() -> [(&'static str, DiffOptions); 4] {
    [
        (
            "nishiki_histogram_ranges",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Histogram)
                .with_intraline(IntralineMode::Off),
        ),
        (
            "nishiki_patience_ranges",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Patience)
                .with_intraline(IntralineMode::Off),
        ),
        (
            "nishiki_myers_ranges",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Myers)
                .with_intraline(IntralineMode::Off),
        ),
        (
            "nishiki_wu_ranges",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Wu)
                .with_intraline(IntralineMode::Off),
        ),
    ]
}

fn nishiki_full_configs() -> [(&'static str, DiffOptions); 7] {
    [
        (
            "nishiki_histogram",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Histogram)
                .with_intraline(IntralineMode::Off),
        ),
        (
            "nishiki_patience",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Patience)
                .with_intraline(IntralineMode::Off),
        ),
        (
            "nishiki_myers",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Myers)
                .with_intraline(IntralineMode::Off),
        ),
        (
            "nishiki_wu",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Wu)
                .with_intraline(IntralineMode::Off),
        ),
        (
            "nishiki_intraline_word",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Histogram)
                .with_intraline(IntralineMode::Word),
        ),
        (
            "nishiki_moves",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Histogram)
                .with_intraline(IntralineMode::Off)
                .with_move_detection(MoveDetection::Exact { min_lines: 3 }),
        ),
        (
            "nishiki_full",
            DiffOptions::new()
                .with_algorithm(DiffAlgorithm::Histogram)
                .with_intraline(IntralineMode::Word)
                .with_move_detection(MoveDetection::Exact { min_lines: 3 }),
        ),
    ]
}

fn bench_case(c: &mut Criterion, case: &DiffCase) {
    let mut group = c.benchmark_group(format!("diff/{}", case.name));
    group.throughput(Throughput::Bytes(case.total_bytes()));

    for (name, options) in nishiki_range_configs() {
        group.bench_function(name, |b| {
            b.iter(|| {
                black_box(
                    diff_hunk_ranges(black_box(&case.old), black_box(&case.new), &options).len(),
                )
            });
        });
    }

    for (name, options) in nishiki_full_configs() {
        group.bench_function(name, |b| {
            b.iter(|| {
                let result = diff_lines(black_box(&case.old), black_box(&case.new), &options);
                black_box((result.hunks.len(), result.moves.len()))
            });
        });
    }

    group.finish();
}

fn diff_benchmarks(c: &mut Criterion) {
    let cases = [small_case(), medium_refactor_case(), large_scattered_case()];
    for case in &cases {
        bench_case(c, case);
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
    targets = diff_benchmarks
}
criterion_main!(benches);
