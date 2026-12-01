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

## 3. Stable `0.2.0` Gate

- All pre-`0.2.0` work (`NSK-008` through `NSK-029`) completes and passes CI.
- Only after explicit operator approval does `.ctl/ver.yaml` drop `prerelease: rc` to publish
  stable `0.2.0`.

[workspace]: ../archive/2026-12-01-workspace-restructure/proposal.md
