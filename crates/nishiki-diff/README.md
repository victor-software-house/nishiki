# nishiki-diff

Line and intraline diff engine and unified patch parser for [nishiki](https://github.com/victor-software-house/nishiki).

`nishiki-diff` computes line diffs with Histogram, Patience, and linear-space Myers algorithms.
It refines hunk boundaries with an indent-aware slider, computes word- and character-level intraline spans, detects moved blocks, and parses unified and `git diff` patches.

## Contents

- `diff_lines` and `diff_hunks`: compute structured line edits, grouped hunks, split rows, stats, and unified patch output.
- `DiffOptions`, `DiffAlgorithm`, `IntralineMode`, `MoveDetection`, `WhitespaceMode`, and `HunkSlider`: configurable comparison behaviour with builder and `with_*` APIs.
- `merge3`, `MergeOptions`, `MergeResult`, `MergeRegion`, and `ConflictStyle`: three-way merge with `Merge`, `Diff3`, and zealous `ZDiff3` conflict styles.
- `parse_unified_diff`, `FilePatch`, `PatchHeader`, and `ParsePatchError`: strict parser for unified and `git diff` patches.

## Example

```rust
use nishiki_diff::{DiffOptions, diff_lines};

let old = "fn main() {\n    println!(\"hello\");\n}\n";
let new = "fn main() {\n    println!(\"world\");\n}\n";
let result = diff_lines(old, new, &DiffOptions::new());

assert_eq!(result.stats.additions, 1);
assert_eq!(result.stats.deletions, 1);
assert_eq!(result.hunks.len(), 1);
```

## Features

- `std`: standard library support, enabled by default.
  Disable default features (`--no-default-features`) for `#![no_std]` with `alloc`.
- `serde`: enables `Serialize` and `Deserialize` on public types.
  Off by default.

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-diff).

## License

Dual-licensed under MIT or Apache-2.0.
