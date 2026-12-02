# Proposal

## Motivation

`Document<S>` streams lines incrementally with sub-microsecond per-delta latency.
Three visual and latency gaps still remain on live token streams:

1. Deferring only the last token (`hold-last`) flickers on lookahead-heavy syntax.
   Examples include HTML closing tags (`</section>`), Rust paths (`alloc::`), Go receivers,
   leading indent before `//` in C++, TypeScript modifier chains (`public readonly async`), and
   fenced code lines checked under outer Markdown rules.
2. Long single-line streams (such as 16 KiB minified JSON tool calls) face a hard trade-off.
   `Tail::EveryDelta` does quadratic work, while `Tail::Amortized` leaves up to 12.5% of the live
   line uncolored.
3. Browser CSS Custom Highlight API and terminal renderers need compact span batches and
   incremental style-table updates instead of full per-token style structs.

## Changes

- Add configurable provisional stability (`Stability::Fast`, `Stability::Balanced`,
  `Stability::ZeroFlicker`).
  Compute each provisional line's boundary from its active embedded language.
- Add mid-line safe checkpoints for long provisional lines past a byte threshold.
  Lexing stays linear without leaving uncolored trailing text.
- Add incremental `StyleTable` delta batches and compact `(end, style_id)` spans on `Document<S>`.
- Support untagged streamed Markdown fences (` ```\n `) locking in once `nishiki-detect` passes a
  confidence margin, preventing wrong-language flashes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `streaming`: syntax-aware provisional stability, mid-line checkpoints on long lines, and
  incremental style-table delta batches.

## Impact

- `crates/nishiki-core/src/document/` adds `Stability`, mid-line checkpoints, and incremental
  style-table deltas.
- Finished output stays 100% identical to `Highlighter::line`.
- No new dependency is added.
