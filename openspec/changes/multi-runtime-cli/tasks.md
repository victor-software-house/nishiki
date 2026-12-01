# Tasks

Each slice builds on [bench-later-questions][bench], [live-playground][play], and
[multi-doc-memory][mem].

## 1. Command-line tool (`nishiki-cli`)

- [ ] 1.1 Create `crates/nishiki-cli/` supporting file, stdin, and `--stream` live modes with
  `nishiki-detect`, `nishiki-render` (ANSI 16/256/truecolor and HTML), and `nishiki-themes`.
  → verify: integration tests cover file, stdin, streaming pipe, auto-detection, and flag errors.

## 2. JavaScript and TypeScript bindings

- [ ] 2.1 Add UTF-16 offset mapping and mid-line preemption support for browser and editor
  consumers.
  → verify: unit tests verify multi-byte UTF-8 to UTF-16 span accuracy on surrogate pairs and
  preempted long lines.
- [ ] 2.2 Build `@nishiki/core` (N-API) and `@nishiki/wasm` (tree-shakable WebAssembly with
  batched `Uint32Array` spans, `StyleTable` deltas, and CSS Custom Highlight API helpers).
  → verify: end-to-end Node.js, Bun, and browser tests pass on both packages.

## 3. Stable `0.2.0` release

- [ ] 3.1 Request explicit operator approval to drop `prerelease: rc` and cut stable `0.2.0`.
  → verify: operator approval recorded and stable `0.2.0` publishes cleanly across all crates.

[bench]: ../bench-later-questions/proposal.md
[play]: ../live-playground/proposal.md
[mem]: ../multi-doc-memory/proposal.md
