# Tasks

Each slice is one pull request on top of [v02-api-overhaul][api] and [sans-io-renderers][render].

## 1. Syntax-aware provisional stability

- [ ] 1.1 Add `Stability` (`Fast`, `Balanced`, `ZeroFlicker`) and embedded-language-aware
  `Freshness::Provisional { stable }` computation in `crates/nishiki-core/src/document/`.
  → verify: tests that measure flicker reach 0.00 flickers per KiB on Rust, Go, Python, and HTML
  under `Balanced`, and finished output matches `Highlighter::line` bit-for-bit.
- [ ] 1.2 Connect `DocumentLine::freshness` to `nishiki-render` provisional tail styles.
  → verify: HTML and ANSI tests check committed versus provisional spans on partial lines and
  clean promotion on `finish()`.

## 2. Mid-line safe checkpoints

- [ ] 2.1 Implement mid-line safe checkpoints on provisional lines past 512 bytes for JSON and
  extensible `Syntax` hooks, clearing cleanly on edits and line completion.
  → verify: 16 KiB single-line JSON streamed in 8-byte deltas matches `Highlighter::line`
  bit-for-bit in linear time with zero uncolored trailing bytes.

## 3. Incremental style deltas and untagged fences

- [ ] 3.1 Add `take_style_deltas()` and compact `(end, style_id)` span iterators on `Document<S>`,
  resetting on `set_theme`.
  → verify: unit tests confirm each `Style` emits once per theme and `set_theme` resets the
  watermark.
- [ ] 3.2 Add an untagged Markdown fence auto-detection hook requiring `nishiki-detect` confidence
  margin before locking the fence language.
  → verify: streaming tests with comment-header CSS, SQL, and Go fences never flash a wrong
  language before lock-in.

[api]: ../v02-api-overhaul/proposal.md
[render]: ../sans-io-renderers/proposal.md
