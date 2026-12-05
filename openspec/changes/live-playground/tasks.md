# Tasks

Each slice builds on [sans-io-renderers][render], [language-detection][detect], and
[gorgeous-streaming][stream].

## 1. Effect UI workbench and WASM bridge

- [x] 1.1 Scaffold the top-level `web/` Effect UI (`@effect/ui`, `@effect/ui-kit`, Effect 4.2)
  Ghostty Stream Lab workbench with Bun, Vite 8 (Rolldown + Oxc), Tailwind CSS v4, `@/*` import
  aliases, `bun check`, `oxlint --type-aware --type-check` on `tsrs`, and lazy-loaded
  `ghostty-web`.
  → verify: `bun run typecheck`, `bun run lint`, and `bun run build` pass with zero errors and
  split `ghostty-web` into a lazy chunk.
- [ ] 1.2 Build a thin `wasm32-unknown-unknown` playground binding exposing `Document`,
  `Highlighter`, `nishiki-render`, `nishiki-detect`, `nishiki-themes`, scope inspection, and
  `Grammar::from_json` / `Theme::from_json`.
  → verify: `cargo check --target wasm32-unknown-unknown` passes and the bundle loads in a browser
  with zero console errors.
- [ ] 1.3 Wire the live editor, searchable language + `Auto` picker, dual-theme switcher, curated
  samples (including Markdown replies with fences), and `localStorage` persistence into `web/`.
  → verify: editing code updates highlighting live and persists state across reloads.

## 2. Scope inspector, streaming simulator, and Highlight API toggle

- [ ] 2.1 Implement the bidirectional TextMate scope-stack inspector showing scope stack, winning
  theme selector, resolved color, and `Stack` id.
  → verify: hovering tokens in Rust, TypeScript, and Markdown displays exact scope stacks matching
  `Highlighter::scopes`.
- [ ] 2.2 Implement the client-side WASM streaming simulator with speed control, stability toggle,
  muted provisional tail, and live `us/delta` + flicker HUD, plus the `<span>` vs CSS Custom
  Highlight API toggle and custom grammar/theme JSON dropzone.
  → verify: streaming a Markdown reply completes with 0 DOM `<span>`s in Highlight API mode and
  reports exact flicker counts across stability modes.

## 3. Opt-in Linux Sandbox and static deployment

- [ ] 3.1 Add the opt-in, lazy-loaded In-Browser Linux Sandbox tab powered by the MIT
  `pithings/unkernel` SDK with a runtime-loaded Alpine arm64 image running prebuilt
  `aarch64-unknown-linux-musl` `rawr` and `nishiki-cli` binaries inside `ghostty-web`.
  → verify: opening the tab boots the sandbox and highlights sample files with `rawr` and
  `nishiki-cli` without shipping GPL kernel binaries in any Rust crate.
- [ ] 3.2 Add a GitHub Pages workflow building and publishing the content-hashed static bundle,
  and link the live playground from `README.md`.
  → verify: the workflow builds cleanly in CI and serves the live playground.

[render]: ../archive/2026-12-01-sans-io-renderers/proposal.md
[detect]: ../archive/2026-12-02-language-detection/proposal.md
[stream]: ../archive/2026-12-02-gorgeous-streaming/proposal.md
