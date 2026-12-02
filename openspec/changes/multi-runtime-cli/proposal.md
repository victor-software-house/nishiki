# Proposal

## Motivation

Once stable `0.2.0` ships the Rust workspace crates, renderers, detection, bundled assets, and
streaming upgrades, users need first-class terminal and JavaScript distribution in `0.2.x`.

## Changes

- Add `crates/nishiki-cli/` providing file, stdin, and live streaming highlighting with
  `nishiki-detect`, 16/256/truecolor ANSI, inline/class/dual-theme HTML, and `--list-langs` /
  `--list-themes`.
- Add `packages/` carrying native N-API bindings (`@nishiki/core`) for Node.js and Bun, plus
  lean tree-shakable WebAssembly bindings with UTF-16 offset mapping, mid-line preemption, and CSS
  Custom Highlight API helpers.
- Ship all CLI and JavaScript packages as non-breaking `0.2.x` releases after stable `0.2.0`.

## Capabilities

### New Capabilities

- `cli-and-bindings`: command-line tool, N-API bindings, and lean WebAssembly package.

### Modified Capabilities

None.

## Impact

- New `crates/nishiki-cli/` binary crate and `packages/` JavaScript workspace packages.
- Ships in `0.2.x` after stable `0.2.0` settles.
- `Until` is `#[non_exhaustive]` and `Document` internals are private.
  Mid-line preemption and UTF-16 helpers are therefore strictly additive.
