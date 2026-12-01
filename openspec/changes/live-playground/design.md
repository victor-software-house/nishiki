# Design

## Context

`nishiki`'s workspace split ([workspace-restructure][workspace]) keeps `nishiki-core`,
`nishiki-render`, `nishiki-detect`, and `nishiki-themes` targeting `wasm32-unknown-unknown`.
The playground runs entirely client-side with zero backend servers and zero heavy frontend
frameworks.

## 1. Workbench Layout and Controls

- **Top bar:** brand wordmark, light/dark scheme toggle (`data-scheme`), GitHub link, and live
  metrics badge (tokenize time, render time, span count, and unique `Stack` count).
- **Language picker:** searchable popover covering all canonical names and aliases, with an `Auto`
  mode calling `nishiki-detect` live on edits and showing the detected language and confidence
  margin.
- **Theme picker:** dual-scheme switcher over bundled `nishiki-themes` with compact 4-color
  palette swatches and native `light-dark()` preview.
- **Persistence:** persists current code, sample selection, language, theme, and streaming mode in
  `localStorage` (capped at 200 KiB).

## 2. TextMate Scope-Stack Inspector

Clicking or hovering any token in the preview or token list highlights both sides simultaneously
and opens a compact inspector popover showing:

- Byte span `[start, end)` and UTF-16 span.
- Complete hierarchical TextMate scope stack (innermost first, matching `Highlighter::scopes`).
- Winning VS Code theme rule selector and resolved foreground/background/font style.
- Interned `Stack(u32)` handle and whether the token coalesced with neighbors in HTML output.

## 3. Live Streaming Simulator

A toolbar play/pause control replays the current snippet (or a built-in Markdown LLM reply with
multiple embedded code fences) in realistic 3–4 char BPE-like deltas:

- Speed selector (`30`, `60`, `120` tokens/s, or max speed).
- Stability mode toggle (`as-ended` comparison, `Fast`, `Balanced`, `ZeroFlicker`) plus muted
  provisional-tail toggle.
- Live HUD showing `p50`/`p99` microseconds per delta, dirty lines redrawn per delta, and live
  cumulative flicker count per KiB.

## 4. Render-Mode Toggle and Custom Dropzone

- **DOM vs Custom Highlight API toggle:** switches between coalesced `<span>` HTML (`nishiki-render`)
  and `CSS.highlights` (`::highlight(nk-N)`) driven by incremental `StyleTable` deltas, displaying
  live DOM `<span>` count (`0` in Highlight API mode).
- **Custom asset dropzone:** dropping any `.json` TextMate grammar or VS Code theme loads it live
  through `Grammar::from_json` or `Theme::from_json` in the browser with no server upload.

[workspace]: ../archive/2026-12-01-workspace-restructure/proposal.md
