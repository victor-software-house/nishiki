# Tasks

Each slice builds on [sans-io-renderers][render], [language-detection][detect], and
[gorgeous-streaming][stream].

## 1. Local workbench and WASM bridge

- [ ] 1.1 Build a thin `wasm32-unknown-unknown` playground binding exposing `Document`,
  `Highlighter`, `nishiki-render`, `nishiki-detect`, `nishiki-themes`, scope inspection, and
  `Grammar::from_json` / `Theme::from_json`.
  → verify: `cargo check --target wasm32-unknown-unknown` passes and the bundle loads in a browser
  with zero console errors.
- [ ] 1.2 Create the zero-framework `web/` workbench with searchable language + `Auto` picker,
  dual-theme switcher, curated samples (including Markdown replies with fences), and
  `localStorage` persistence.
  → verify: editing code updates highlighting live and persists state across reloads.

## 2. Scope inspector, streaming simulator, and Highlight API toggle

- [ ] 2.1 Implement the bidirectional TextMate scope-stack inspector showing scope stack, winning
  theme selector, resolved color, and `Stack` id.
  → verify: hovering tokens in Rust, TypeScript, and Markdown displays exact scope stacks matching
  `Highlighter::scopes`.
- [ ] 2.2 Implement the live LLM streaming simulator with speed control, stability toggle, muted
  provisional tail, and live `us/delta` + flicker HUD, plus the `<span>` vs CSS Custom Highlight
  API toggle and custom grammar/theme JSON dropzone.
  → verify: streaming a Markdown reply completes with 0 DOM `<span>`s in Highlight API mode and
  reports exact flicker counts across stability modes.

## 3. Static deployment

- [ ] 3.1 Add a GitHub Pages workflow building and publishing the content-hashed static bundle,
  and link the live playground from `README.md`.
  → verify: the workflow builds cleanly in CI and serves the live playground.

[render]: ../archive/2026-12-01-sans-io-renderers/proposal.md
[detect]: ../archive/2026-12-02-language-detection/proposal.md
[stream]: ../archive/2026-12-02-gorgeous-streaming/proposal.md
