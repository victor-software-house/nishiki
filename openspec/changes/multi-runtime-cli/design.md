# Design

## Context

`nishiki`'s virtual workspace places Rust crates under `crates/` and reserves `packages/` for
JavaScript and TypeScript packages ([workspace-restructure][workspace]).
All heavy lifting lives in `nishiki-core`, `nishiki-langs`, `nishiki-textmate`, `nishiki-render`,
`nishiki-detect`, and `nishiki-themes`.

## 1. `nishiki-cli`

- Highlights files, stdin, or live piped streams (`--stream`) using `Document` and `nishiki-render`.
- Resolves languages automatically through `nishiki-detect` unless `--lang` is given.
- Supports `--theme`, `--html`, `--classes`, `--inline`, `--line-numbers`, `--color-depth`,
  `--list-langs`, and `--list-themes`.

## 2. JavaScript and TypeScript Bindings (`packages/`)

- **N-API (`@nishiki/core`):** exposes native Rust lexing, rendering, detection, and `Document`
  streaming to Node.js and Bun at full native speed.
- **WebAssembly (`@nishiki/wasm`):** tree-shakable subpath exports (`sideEffects: false`), batched
  `Uint32Array` `(end, style_id)` spans, incremental `StyleTable` deltas, UTF-16 offset conversion
  for browser `Range` APIs, mid-line preemption, and CSS Custom Highlight API helpers.

## 3. Non-Breaking `0.2.x` Rollout

- Starts after stable `0.2.0` ships the core Rust library stack (`NSK-031`), matching
  [AGENTS.md][agents] Invariant 8.
- Mid-line preemption extends `#[non_exhaustive]` `Until` and UTF-16 offset helpers add methods on
  `Document`, keeping every change semver-compatible for `0.2.x` releases.

[agents]: ../../../AGENTS.md
[workspace]: ../archive/2026-12-01-workspace-restructure/proposal.md
