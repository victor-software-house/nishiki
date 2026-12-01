# Proposal

## Motivation

`nishiki`'s biggest strengths are visual and interactive.
It delivers full TextMate scope stacks, Visual Studio Code theme parity, sub-microsecond
incremental streaming, and zero-flicker browser rendering.
Benchmark tables alone cannot show how smooth a streamed reply looks or how much richer TextMate
scopes look compared to flat lexical highlighters.

A zero-framework browser playground lets contributors and users test `nishiki` live.
They can inspect scope stacks, replay simulated token streams, and load custom themes or grammars.

## Changes

- Add a zero-framework static web playground under `web/` powered by WebAssembly (plus a local
  dev-server mode usable before the WebAssembly package publishes).
- Add a searchable language picker with alias matching and an `Auto` badge driven by
  `nishiki-detect`, plus a light/dark theme switcher over `nishiki-themes` persisted in
  `localStorage`.
- Add a bidirectional TextMate scope-stack inspector showing each token's scope stack, winning
  theme selector, resolved color, and `Stack` id.
- Add a live streaming simulator replaying 3–4 char deltas at 60–120 tokens/s.
  It lets users toggle `Fast`, `Balanced`, and `ZeroFlicker` stability with a live latency and
  flicker metrics bar.
- Add a live render toggle comparing coalesced `<span>` HTML with the CSS Custom Highlight API
  (zero `<span>` nodes), plus drag-and-drop for custom theme and grammar JSON files.
- Publish the static bundle to GitHub Pages through a dedicated workflow.

## Capabilities

### New Capabilities

- `playground`: interactive browser workbench for live highlighting, scope inspection, and
  streaming simulation.

### Modified Capabilities

None.

## Impact

- New `web/` directory and static GitHub Pages deployment workflow.
- Uses `nishiki-core`, `nishiki-langs`, `nishiki-textmate`, `nishiki-render`, `nishiki-detect`,
  and `nishiki-themes` via WebAssembly with no added dependency on the Rust library crates.
