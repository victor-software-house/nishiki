# Multi-document and large-file resident memory

Measured on macOS arm64 (release build, Rust 1.100.0) using `bench/src/bin/memory-probe.rs` and `nishiki-alloc-count`.

## Scenarios

1. **50 concurrent streamed documents:** 50 `Document<Language>` instances across Rust, TypeScript, Python, Go, JSON, and Markdown (`53.0 KiB` total source), streamed in 64-byte deltas to `finish()` and `lex(Until::End)`, sharing one pre-baked `Theme` (`nishiki::themes::GITHUB_DARK`), then rendered through `HtmlRenderer` and `AnsiRenderer`.
2. **100,000-line Rust document:** one `4,427.1 KiB` Rust file lexed to `Until::End`, followed by 200 localized identifier edits via `Document::replace`.

## Type sizes (64-bit)

| Type | Before | After | Delta |
|:--|:--:|--:|--:|
| `Document<Language>` | 6,472 B | 2,416 B | -62.7% |
| `Highlighter<Language>` | 6,120 B | 2,064 B | -66.3% |
| `Entry` (per completed line) | 48 B | 32 B | -33.3% |
| `Arena` child cache | 1,024 B | 768 B | -25.0% |
| `Theme` | 24 B | 24 B | 0.0% |
| `Token` | 16 B | 16 B | 0.0% |
| `State` | 4 B | 4 B | 0.0% |

## Measured cuts

Five targeted layout and lifecycle changes cut resident memory while keeping zero-allocation warm re-streaming, zero per-line overhead in `lex_line`, and `unsafe_code = "deny"`:

1. **Shared `Theme` handles (`#151`, `#152`):** owned `Theme` tries live inside `Arc<OwnedTheme>` and bundled themes point directly to `.rodata` `StaticTheme` tables, so cloning a `Theme` into 50 documents allocates zero bytes.
2. **Compact 32-byte `Entry` (`crates/nishiki-core/src/document.rs`):** replaced `next: usize` with `eol_len: u8` (`1` for `\n`, `2` for `\r\n`) and shrunk `token_count` to `u32`, saving 16 bytes per completed line (`1,562.5 KiB` on 100,000 lines).
3. **Padding-free `Arena` child cache (`crates/nishiki-core/src/arena.rs`):** split `[(u64, u32); 64]` into parallel `[u64; 64]` and `[u32; 64]` arrays, removing 256 bytes of struct padding per document.
4. **Lazy `shell::Scratch::pushes` and boxed rule-engine scratches (`crates/nishiki-langs/src/scratch.rs`, `shell/engine.rs`):** removed the eager `8.0 KiB` `pushes` allocation from `shell::Scratch::default()` so non-shell highlighters pay zero bytes for it, and boxed the remaining 16 rule-engine and shell scratch fields (`c`, `cpp`, `csharp`, `css`, `go`, `java`, `kotlin`, `less`, `lua`, `make`, `python`, `ruby`, `scss`, `shell`, `sql`, `swift`) to match the other 50 languages.
5. **Explicit `Document::shrink_to_fit` (`crates/nishiki-core/src/document.rs`, `highlighter.rs`):** active documents keep scratch warm across edits and zero-allocation re-streaming.
   Calling `Document::shrink_to_fit()` once a streamed document finishes resets `Highlighter` scratch to its empty default, compacts token garbage, and trims excess `Vec` capacity.

## Before and after measurements

### 50 concurrent streamed documents (53.0 KiB source)

| Metric | Before | After (warm) | After (`shrink_to_fit`) | Delta (`shrink_to_fit`) |
|:--|:--:|--:|--:|--:|
| Documents live | 2,085.7 KiB (41.7 KiB/doc) | 1,441.5 KiB (28.8 KiB/doc) | 743.4 KiB (14.9 KiB/doc) | -64.4% |
| Documents peak | 2,085.7 KiB | 1,441.5 KiB | 754.3 KiB | -63.8% |
| Documents total allocated | 3,000.1 KiB | 2,309.0 KiB | 2,752.0 KiB | -8.3% |
| Renderers (`Html` + `Ansi`) live | 9.6 KiB | 9.6 KiB | 9.6 KiB | 0.0% |
| Renderers (`Html` + `Ansi`) peak | 40.1 KiB | 40.1 KiB | 40.1 KiB | 0.0% |

### Per-language finished single document (4x sample, warm process, `shrink_to_fit`)

| Language | Source | Live after `shrink_to_fit` | Peak during stream |
|:--|:--:|--:|--:|
| Rust | 1.3 KiB | 13.0 KiB | 16.0 KiB |
| TypeScript | 1.3 KiB | 17.8 KiB | 28.8 KiB |
| Python | 1.0 KiB | 14.3 KiB | 43.2 KiB |
| Go | 0.8 KiB | 13.7 KiB | 50.8 KiB |
| JSON | 0.7 KiB | 9.6 KiB | 13.9 KiB |
| Markdown | 1.1 KiB | 8.7 KiB | 12.3 KiB |

### 100,000-line Rust document (4,427.1 KiB source)

| Metric | Before | After (warm) | After (`shrink_to_fit`) | Delta (`shrink_to_fit`) |
|:--|:--:|--:|--:|--:|
| Full lex live | 43,349.6 KiB | 41,293.6 KiB | 33,179.5 KiB | -23.5% (-9.9 MiB) |
| Full lex peak | 43,349.6 KiB | 41,293.6 KiB | 41,293.6 KiB | -4.7% (-2.0 MiB) |
| Full lex total allocated | 82,263.4 KiB | 78,159.5 KiB | 106,909.9 KiB | +30.0% |
| 200 localized edits delta live | 0.0 KiB | 0.0 KiB | — | 0.0 KiB |
| 200 localized edits total allocated | 3.1 KiB | 3.1 KiB | — | 0.0% |

## Standing resident-memory budgets

- **50 concurrent finished streamed documents (`53 KiB` source, shared theme, `shrink_to_fit`):** <= 850 KiB live (`<= 17 KiB/doc`).
- **50 concurrent warm streamed documents (`53 KiB` source, shared theme, no `shrink_to_fit`):** <= 1,550 KiB live (`<= 31 KiB/doc`).
- **`HtmlRenderer` + `AnsiRenderer` caches across 50 documents:** <= 16 KiB live.
- **100,000-line Rust document (`4.4 MiB` source, `shrink_to_fit`):** <= 35,000 KiB live (`<= 8x` source bytes).
- **`Entry` layout:** pinned at `32` bytes on 64-bit (`const` assertion in `crates/nishiki-core/src/document.rs`).
