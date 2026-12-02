# Multi-document and large-file resident memory

Measured on macOS arm64 (release build, Rust 1.100.0) using `bench/src/bin/memory-probe.rs` and `nishiki-alloc-count`.

## Scenarios

1. **50 concurrent streamed documents:** 50 `Document<Language>` instances across Rust, TypeScript, Python, Go, JSON, and Markdown (`53.0 KiB` total source), streamed in 64-byte deltas to `finish()` and `lex(Until::End)`, sharing one pre-baked `Theme` (`nishiki::themes::GITHUB_DARK`), then rendered through `HtmlRenderer` and `AnsiRenderer`.
2. **100,000-line Rust document:** one `4,427.1 KiB` Rust file lexed to `Until::End`, followed by 200 localized identifier edits via `Document::replace`.

## Type sizes (64-bit)

| Type | Before | After | Delta |
|:--|:--:|--:|--:|
| `Document<Language>` | 6,472 B | 1,608 B | -75.2% |
| `Highlighter<Language>` | 6,120 B | 1,256 B | -79.5% |
| `Entry` (per completed line) | 48 B | 32 B | -33.3% |
| `Arena` child cache | 1,024 B | 768 B | -25.0% |
| `Theme` | 24 B | 24 B | 0.0% |
| `Token` | 16 B | 16 B | 0.0% |
| `State` | 4 B | 4 B | 0.0% |

## Measured cuts

Four targeted layout changes cut resident memory without altering `Highlighter::line` output or `unsafe_code = "deny"`:

1. **Shared `Theme` handles (`#151`, `#152`):** owned `Theme` tries live inside `Arc<OwnedTheme>` and bundled themes point directly to `.rodata` `StaticTheme` tables, so cloning a `Theme` into 50 documents allocates zero bytes.
2. **Compact 32-byte `Entry` (`crates/nishiki-core/src/document.rs`):** replaced `next: usize` with `eol_len: u8` (`1` for `\n`, `2` for `\r\n`) and shrunk `token_count` to `u32`, saving 16 bytes per completed line (`1,562.5 KiB` on 100,000 lines).
3. **Padding-free `Arena` child cache (`crates/nishiki-core/src/arena.rs`):** split `[(u64, u32); 64]` into parallel `[u64; 64]` and `[u32; 64]` arrays, removing 256 bytes of struct padding per document.
4. **Lazy boxed `Scratch` released on stream finish (`crates/nishiki-core/src/highlighter.rs`, `document/lex.rs`):** `Highlighter<S>` stores `Option<Box<S::Scratch>>`, allocated lazily on first lex and dropped once when `Document::finish()` completes via `Stream::Finishing -> Stream::Finished`.
   Later `Document::replace()` edits keep scratch warm without repeated reallocations.

## Before and after measurements

### 50 concurrent streamed documents (53.0 KiB source)

| Metric | Before | After | Delta |
|:--|:--:|--:|--:|
| Documents live | 2,085.7 KiB (41.7 KiB/doc) | 944.6 KiB (18.9 KiB/doc) | -54.7% |
| Documents peak | 2,085.7 KiB | 957.3 KiB | -54.1% |
| Documents total allocated | 3,000.1 KiB | 2,891.1 KiB | -3.6% |
| Renderers (`Html` + `Ansi`) live | 9.6 KiB | 9.6 KiB | 0.0% |
| Renderers (`Html` + `Ansi`) peak | 40.1 KiB | 40.1 KiB | 0.0% |

### Per-language finished single document (4x sample, warm process)

| Language | Source | Live after cuts | Peak during stream |
|:--|:--:|--:|--:|
| Rust | 1.3 KiB | 16.0 KiB | 28.5 KiB |
| TypeScript | 1.3 KiB | 28.6 KiB | 41.3 KiB |
| Python | 1.0 KiB | 18.3 KiB | 55.5 KiB |
| Go | 0.8 KiB | 17.4 KiB | 63.0 KiB |
| JSON | 0.7 KiB | 13.9 KiB | 26.5 KiB |
| Markdown | 1.1 KiB | 11.4 KiB | 24.8 KiB |

### 100,000-line Rust document (4,427.1 KiB source)

| Metric | Before | After | Delta |
|:--|:--:|--:|--:|
| Full lex live | 43,349.6 KiB | 41,293.6 KiB | -2,056.0 KiB (-4.7%) |
| Full lex peak | 43,349.6 KiB | 41,306.1 KiB | -2,043.5 KiB (-4.7%) |
| Full lex total allocated | 82,263.4 KiB | 78,172.0 KiB | -4,091.4 KiB (-5.0%) |
| 200 localized edits delta live | 0.0 KiB | 12.5 KiB | +12.5 KiB (one-time scratch re-warm) |
| 200 localized edits total allocated | 3.1 KiB | 15.6 KiB | +12.5 KiB (one-time scratch re-warm) |

## Standing resident-memory budgets

- **50 concurrent finished streamed documents (`53 KiB` source, shared theme):** <= 1,100 KiB live (`<= 22 KiB/doc`).
- **`HtmlRenderer` + `AnsiRenderer` caches across 50 documents:** <= 16 KiB live.
- **100,000-line Rust document (`4.4 MiB` source):** <= 43,000 KiB live (`<= 10x` source bytes, including `3.1 MiB` `Entry` table and `~32 MiB` `Token` buffer).
- **`Entry` layout:** pinned at `32` bytes on 64-bit (`const` assertion in `crates/nishiki-core/src/document.rs`).
