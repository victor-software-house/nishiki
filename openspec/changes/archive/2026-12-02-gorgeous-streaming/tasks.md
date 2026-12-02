# Tasks

Each slice builds on [v02-api-overhaul][api], [sans-io-renderers][render], and
[language-detection][detect].

## 1. Syntax-aware provisional stability

- [x] 1.1 Add `Stability` (`Fast`, `Balanced`, `ZeroFlicker`) and embedded-language-aware
  `Freshness::Provisional { stable }` computation in `crates/nishiki-core/src/document/`.
  → verify: tests that measure flicker reach 0.00 flickers per KiB on Rust, Go, Python, and HTML
  under `Balanced`, and finished output matches `Highlighter::line` bit-for-bit.
  - 2026-12-01 (UTC): merged in [PR #107][pr107] ([`068e93ec`][c-068e93ec]) and verified on `main`
    by CI `verify`, `Identity`, and `Shiki fidelity`.
- [x] 1.2 Connect `DocumentLine::freshness` to `nishiki-render` provisional tail styles.
  → verify: HTML and ANSI tests check committed versus provisional spans on partial lines and
  clean promotion on `finish()`.
  - 2026-12-01 (UTC): merged in [PR #139][pr139] ([`eb2e1f7e`][c-eb2e1f7e]), [PR #141][pr141]
    ([`41c7b9da`][c-41c7b9da]), and [PR #142][pr142] ([`9e1ce335`][c-9e1ce335]); `HtmlRenderer`
    wraps provisional tails in `provisional_class`, `AnsiRenderer` blends/dims provisional tails,
    and `document_finish_promotes_provisional_tail_to_exact` proves clean promotion on `finish()`.

## 2. Mid-line safe checkpoints

- [x] 2.1 Implement mid-line safe checkpoints on provisional lines past 512 bytes for JSON and
  extensible `Syntax` hooks, clearing cleanly on edits and line completion.
  → verify: 16 KiB single-line JSON streamed in 8-byte deltas matches `Highlighter::line`
  bit-for-bit in linear time with zero uncolored trailing bytes.
  - 2026-12-01 (UTC): merged in [PR #107][pr107] ([`068e93ec`][c-068e93ec]) with unit tests for
    JSON checkpointing, edits, and completion parity.

## 3. Incremental style deltas and untagged fences

- [x] 3.1 Add `take_style_deltas()` and compact `(end, style_id)` span iterators on `Document<S>`,
  resetting on `set_theme`.
  → verify: unit tests confirm each `Style` emits once per theme and `set_theme` resets the
  watermark.
  - 2026-12-01 (UTC): merged `take_style_deltas` and `StyleDeltas` in [PR #107][pr107]
    ([`068e93ec`][c-068e93ec]) and [PR #133][pr133] ([`09da2391`][c-09da2391]).
- [x] 3.2 Add an untagged Markdown fence auto-detection hook requiring `nishiki-detect` confidence
  margin before locking the fence language.
  → verify: streaming tests with comment-header CSS, SQL, and Go fences never flash a wrong
  language before lock-in.
  - 2026-12-01 (UTC): merged in [PR #149][pr149] ([`958ae9d9`][c-958ae9d9]); added
    `FenceLockConfig`, `FenceDecision`, and `UntaggedFenceTracker` in
    `crates/nishiki-detect/src/fence.rs` and `FenceAutoDetector` in `crates/nishiki/src/detect.rs`,
    with streaming tests proving comment-header CSS, SQL, and Go fences stay pending until margin
    passes and lock once without flashing.

[api]: ../2026-12-02-v02-api-overhaul/proposal.md
[c-068e93ec]: https://github.com/victor-software-house/nishiki/commit/068e93ec
[c-09da2391]: https://github.com/victor-software-house/nishiki/commit/09da2391
[c-41c7b9da]: https://github.com/victor-software-house/nishiki/commit/41c7b9da
[c-958ae9d9]: https://github.com/victor-software-house/nishiki/commit/958ae9d9
[c-9e1ce335]: https://github.com/victor-software-house/nishiki/commit/9e1ce335
[c-eb2e1f7e]: https://github.com/victor-software-house/nishiki/commit/eb2e1f7e
[detect]: ../2026-12-02-language-detection/proposal.md
[pr107]: https://github.com/victor-software-house/nishiki/pull/107
[pr133]: https://github.com/victor-software-house/nishiki/pull/133
[pr139]: https://github.com/victor-software-house/nishiki/pull/139
[pr141]: https://github.com/victor-software-house/nishiki/pull/141
[pr142]: https://github.com/victor-software-house/nishiki/pull/142
[pr149]: https://github.com/victor-software-house/nishiki/pull/149
[render]: ../2026-12-01-sans-io-renderers/proposal.md
