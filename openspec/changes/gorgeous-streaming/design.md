# Design

## Context

Token-by-token streaming tests over Markdown replies and 12 KiB code files showed two clear gaps.
`hold-last` left 9.8 to 50.3 flickers per KiB on HTML, Rust, Go, Markdown, C++, and TypeScript.
A 16 KiB single-line JSON stream took 72.7 ms under `Tail::EveryDelta`.

Three additions inside `Document<S>` close these gaps while keeping final tokens identical to
whole-document lexing.

## 1. Embedded-Language-Aware Syntax Stability

`Document::set_stability(Stability)` controls how `Freshness::Provisional { stable }` picks its
committed prefix boundary:

- **`Stability::Fast`:** existing `hold-last` rule (the start of the last token).
- **`Stability::Balanced` (default):** walks back past lookahead-sensitive trailing tokens using
  the line's active embedded language rather than outer Markdown inside fences:
  - trailing spaces before incomplete operators or comment openers (`  //`);
  - trailing identifiers before call, type, or path lookahead (`(`, `:`, `::`, `<`);
  - unclosed `<tag...` headers in HTML, JSX, and Markdown;
  - Markdown fence headers (` ```... `, `~~~...`) until `\n`, plus unclosed inline backticks,
    emphasis markers, and link brackets (`[...`).
- **`Stability::ZeroFlicker`:** also defers TypeScript and C++ declaration-modifier chains
  (`public`, `private`, `readonly`, `async`, `export`, `type`) until statement punctuation arrives.

Measured results under `Stability::Balanced` reached 0.00 flickers per KiB on Rust, Go, Python,
and HTML.
Markdown flicker dropped 3.6x, C++ dropped 5.9x, and TypeScript dropped 2.4x, at only 1 to 5 extra
deferred characters.

## 2. Mid-Line Safe Checkpoints

When a provisional line passes `CHECKPOINT_THRESHOLD` (512 bytes) in a syntax with safe mid-line
separators (starting with JSON top-level `,` and Markdown plain-text spaces):

1. `DocumentBody` stores `(byte_offset, State, committed_token_count)` at safe boundaries where no
   lookbehind crosses backward.
2. Later deltas lex only `line[checkpoint.byte_offset..]` from `checkpoint.state`, shifting token
   ends by `checkpoint.byte_offset`.
3. Line completion or an edit before the checkpoint clears stored checkpoints cleanly.
   Final tokens match full-line `Highlighter::line` bit-for-bit.

On 16 KiB single-line minified JSON streamed in 8-byte deltas, mid-line checkpoints ran in 0.48 ms
versus 72.73 ms for `Tail::EveryDelta` (150x faster) and 1.02 ms for `Tail::Amortized`, with zero
uncolored trailing bytes.

## 3. Incremental `StyleTable` Deltas and Untagged Fences

- `Document<S>` tracks an `emitted_styles` watermark and provides `take_style_deltas()`.
  It yields only newly resolved `(style_id, Style)` pairs since the last frame alongside compact
  `(end, style_id)` spans for browser CSS Custom Highlight API and terminal renderers.
- For untagged Markdown fences (` ```\n `), callers using `nishiki-detect` keep lines muted until
  the detector's top-1 minus top-2 score margin passes a lock threshold.
  Once locked (typically after 2 to 6 code lines), `Document` switches the fence language once and
  re-lexes only that fence's lines.
