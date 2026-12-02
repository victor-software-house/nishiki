# Language detection evaluation (`nishiki-detect`)

This note records the offline training setup, binary table footprint, zero-allocation checks, and held-out repository-disjoint accuracy of `crates/nishiki-detect/` (`NSK-012`).

## 1. Corpus and repository-disjoint split

Training and evaluation read permissive source files from `tests/oracle/<lang>/*.txt` across 72 languages, paired with plain-text negative samples extracted from `LICENSE-APACHE`, `LICENSE-MIT`, and non-code paragraphs of project documentation.

Each oracle fixture maps to its upstream repository in `tests/oracle/SOURCES.md`.
A deterministic hash over upstream repository names holds out 25% of distinct repositories per language (minimum one held-out repository whenever two or more exist).
No repository appears in both training and held-out evaluation.

| Split | Samples | Languages | Description |
|:--|:--|--:|:--|
| Train | 2,617 | 73 | Full, medium (24 lines), and short (8 lines) slices from training repositories plus plain text. |
| Held-out full | 313 | 72 | Full files (`<= 4 KiB` window after leading comments) from unseen repositories. |
| Held-out medium | 471 | 72 | 24-line slices from unseen repositories. |
| Held-out short | 513 | 72 | 8-line slices from unseen repositories. |
| Held-out plain | 64 | 1 | Plain English prose chunks from unseen documentation files. |

## 2. Model format and footprint

The offline trainer (`oracle/train-detect.ts`) selects a balanced 4,200-feature vocabulary across structural markers, cross-file per-language cues, and shared syntax tokens.
It trains an L2-regularized multinomial linear classifier directly on those features using integer `isqrt(matched)` normalization, then quantizes weights to `i8` and biases to `i16`.
`codegen/src/detect_model.rs` writes the sorted compressed sparse row tables into `crates/nishiki-detect/src/model.rs`.

| Metric | Value |
|:--|:--|
| Classes | 72 programming/config languages + `plaintext` negative class |
| Features (`FEATURE_HASHES`) | 4,167 sorted collision-free FNV-1a `u32` hashes |
| Non-zero weights (`WEIGHTS`) | 20,919 packed `(u8, i8)` pairs |
| Estimated static table footprint | 73.6 KiB (75,320 bytes; under 90 KiB target) |
| Runtime heap allocations | 0 bytes (`nishiki-alloc-count` verified across all detectors) |
| Floating-point scoring ops | None during accumulation (pure `i32` integer math; bit-exact across targets) |

## 3. Held-out accuracy

All rows below run exact quantized `i32` inference matching `crates/nishiki-detect/src/content.rs` bit-for-bit.

| Held-out slice | Exact accuracy | Macro-F1 | Scope |
|:--|:--|:--|:--|
| Full (`<= 4 KiB`) | 61.3% (192/313) | 62.2% | All 72 languages (float baseline: 58.8%) |
| Medium (24 lines) | 52.7% (248/471) | 52.1% | All 72 languages |
| Short (8 lines) | 49.5% (254/513) | 48.7% | All 72 languages |
| Plain English prose | 89.1% (57/64) | 94.2% | Rejection against all 72 code classes |
| Top-25 scoped (`detect_content_in`) | 71.5% (98/137) | n/a | Common languages via candidate slice |

Most remaining 72-way errors occur inside closely related syntax families:
`jsx`/`tsx`/`javascript`/`typescript`, `less`/`css`/`postcss`, `objective-cpp`/`objective-c`, and `vb`/`csharp`.

## 4. Comment-header prefix safety and sibling probes

Leading comment headers (`/* ... */`, `<!-- ... -->`, `//`, `--`, and `#` license banners) are skipped before filling the 4 KiB window.
Comment-only streaming prefixes return `None` instead of guessing a wrong language before code arrives.

| Probe | Prediction | Margin |
|:--|:--|:--|
| CSS comment-only license header (4 lines) | `None` | 0.00 |
| SQL comment-only header (2 lines) | `None` | 0.00 |
| Go SPDX/copyright header (2 lines) | `None` | 0.00 |
| CSS after comment header (scoped `detect_content_in`) | `css` | > 0.00 |
| SQL after comment header | `sql` | 1.00 |
| Go after comment header | `go` | 1.00 |
| Rust snippet (`pub fn ... -> Result<...>`) | `rust` | 0.95 |
| TypeScript vs JavaScript sibling snippets | `typescript` / `javascript` | 0.25 / 1.00 |
| C++ vs C sibling snippets | `cpp` / `c` | 1.00 / 0.59 |
| TOML vs YAML vs JSON sibling snippets | `toml` / `yaml` / `json` | 1.00 / 1.00 / 0.76 |
| Plain English prose paragraph | `None` (`plaintext` wins) | 0.55 |

## 5. Deterministic signals

Every Shiki language id (242), alias (104), and upstream `fileTypes` entry resolves with zero allocations via `crates/nishiki-detect/src/shiki_table.rs` (generated from `oracle/facts/shiki-languages.json`).
Exact filenames (`Dockerfile`, `Makefile`, `Cargo.lock`, `.bashrc`), compound extensions (`.d.ts`, `.blade.php`, `.html.erb`), `#!` shebangs (`env -S`, versioned interpreters), Vim/Emacs/Kate modelines, and shell command targets (`cat >`, `tee`, `head`, `tail`, `less`, `bat`) all pass `nishiki-alloc-count` zero-allocation checks.
