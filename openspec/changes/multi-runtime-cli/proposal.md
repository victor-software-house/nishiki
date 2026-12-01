# Proposal

## Motivation

Once the Rust workspace crates, renderers, language detection, bundled assets, and streaming
upgrades settle on `0.2.0-rc.*`, users need first-class terminal and JavaScript distribution
before cutting stable `0.2.0`.

## Changes

- Add `crates/nishiki-cli/` providing file, stdin, and live streaming highlighting with
  `nishiki-detect`, 16/256/truecolor ANSI, inline/class/dual-theme HTML, and `--list-langs` /
  `--list-themes`.
- Add `packages/` carrying native N-API bindings (`@nishiki/core`) for Node.js and Bun, plus
  lean tree-shakable WebAssembly bindings with UTF-16 offset mapping, mid-line preemption, and CSS
  Custom Highlight API helpers.
- Cut stable `0.2.0` after operator approval drops `prerelease: rc`.

## Capabilities

### New Capabilities

- `cli-and-bindings`: command-line tool, N-API bindings, and lean WebAssembly package.

### Modified Capabilities

None.

## Impact

- New `crates/nishiki-cli/` binary crate and `packages/` JavaScript workspace packages.
- Final pre-`0.2.0` gate before dropping release-candidate pins on operator approval.
