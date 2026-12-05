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
- [x] 1.2 Build a thin `wasm32-unknown-unknown` playground binding (`web/wasm/`) exposing
  `Document`, `Highlighter`, `nishiki-render` (`HtmlRenderer`, `AnsiRenderer`,
  `coalesce_utf16_runs`), `nishiki-detect`, `nishiki-themes`, `Theme::explain` scope inspection,
  and `Grammar::from_json` / `Theme::from_json`.
  → verify: `pages.yml` builds `web/wasm` for `wasm32-unknown-unknown` and serves the browser
  bundle with zero console errors.
- [x] 1.3 Wire the live editor, searchable language + `Auto` picker, dual-theme switcher with
  swatches, curated samples (including Markdown replies with fences), and `localStorage`
  persistence into `web/`.
  → verify: editing code updates highlighting live and persists state across reloads.

## 2. Scope inspector, streaming simulator, and Highlight API toggle

- [x] 2.1 Implement the bidirectional TextMate scope-stack inspector showing scope stack, winning
  theme selector (`Theme::explain`), resolved colour, and `Stack` id (`Stack::as_u32`).
  → verify: hovering or clicking tokens in Rust, TypeScript, and Markdown displays exact scope
  stacks and winning VS Code theme selectors.
- [x] 2.2 Implement the client-side WASM streaming simulator with speed control, stability toggle,
  and live HUD, plus the `<span>` vs CSS Custom Highlight API (`0` `<span>` nodes) toggle and
  custom grammar/theme JSON dropzone.
  → verify: streaming a Markdown reply completes with 0 DOM `<span>`s in Highlight API mode and
  reports exact flicker counts across stability modes.

## 3. Opt-in Linux Sandbox and static deployment

- [x] 3.1 Add the opt-in, lazy-loaded In-Browser Linux Sandbox tab powered by `pithings/unkernel`.
  It runs a real Linux 7.x shell inside `ghostty-web` with mounted `/work` samples and a live
  `nishiki` ANSI command backed by `nishiki.wasm`, keeping GPL kernel binaries outside crates.
  → verify: opening the tab boots Linux 7.x on demand without loading kernel bytes upfront.
- [x] 3.2 Add a GitHub Pages workflow (`.github/workflows/pages.yml`) building and publishing the
  static bundle, and link the live playground from `README.md`.
  → verify: the workflow builds cleanly in CI and serves the live playground.

[render]: ../archive/2026-12-01-sans-io-renderers/proposal.md
[detect]: ../archive/2026-12-02-language-detection/proposal.md
[stream]: ../archive/2026-12-02-gorgeous-streaming/proposal.md
