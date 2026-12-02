# Tasks

Each slice builds on stable `0.2.0` (`NSK-031`), [sans-io-renderers][render],
[language-detection][detect], and [bundled-assets][assets].

## 1. Command-line tool (`nishiki-cli`)

- [ ] 1.1 Create `crates/nishiki-cli/` supporting file, stdin, and `--stream` live modes with
  `nishiki-detect`, `nishiki-render` (ANSI 16/256/truecolor and HTML), and `nishiki-themes`.
  → verify: integration tests cover file, stdin, streaming pipe, auto-detection, and flag errors.

## 2. JavaScript and TypeScript bindings

- [ ] 2.1 Add additive UTF-16 offset mapping and mid-line preemption support for browser and editor
  consumers.
  → verify: unit tests verify multi-byte UTF-8 to UTF-16 span accuracy on surrogate pairs and
  preempted long lines, and `cargo semver-checks` passes against `0.2.0`.
- [ ] 2.2 Build `@nishiki/core` (N-API) and `@nishiki/wasm` (tree-shakable WebAssembly with
  batched `Uint32Array` spans, `StyleTable` deltas, and CSS Custom Highlight API helpers).
  → verify: end-to-end Node.js, Bun, and browser tests pass on both packages.

[assets]: ../archive/2026-12-02-bundled-assets/proposal.md
[detect]: ../archive/2026-12-02-language-detection/proposal.md
[render]: ../archive/2026-12-01-sans-io-renderers/proposal.md
