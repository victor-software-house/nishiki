# nishiki-sdk-wasm

Lean WebAssembly bridge for [nishiki](https://github.com/victor-software-house/nishiki).
It writes flat `u32` buffers and skips JSON on hot paths.

## Design

- Input buffers (`nk_input_a_ptr`, `nk_input_b_ptr`) stay in linear memory and reuse space across calls.
- Highlighting writes packed `u32` tokens (`[byte_start, byte_end, fg_rgba, style_flags, bg_rgba]`) and line offsets.
- Diffing writes packed `u32` rows for lines, hunks, intraline spans, moved blocks, and counts.
- Languages and themes map to dense `u32` IDs and cache on first use.
- Custom themes and `TextMate` grammars register once and get IDs from `0x8000_0000`.

## Files

- `src/lib.rs`: public `SdkEngine`, stride constants, and `abi` module.
- `src/state.rs`: thread-local state, scratch buffers, caches, and custom registration.
- `src/highlight.rs`: language and theme tables, packed tokens, HTML output, and detection.
- `src/diff.rs`: option bitflags, packed line diffs, and unified diff text.
- `src/abi.rs`: thin C-ABI exports calling into thread-local state.

## License

Dual-licensed under MIT or Apache-2.0.
