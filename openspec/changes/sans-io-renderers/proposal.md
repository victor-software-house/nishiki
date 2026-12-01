# Proposal

## Motivation

`nishiki` resolves TextMate scopes into `Style` values, yet callers format HTML and ANSI by hand.
Naive per-token formatting costs more time than lexing itself.
Each consumer also repeats HTML escaping, CSS generation, dual themes, and color downgrade.

`nishiki-render` gives Rust callers, `nishiki-cli`, and WebAssembly bindings one fast renderer.
It performs no IO and depends only on `nishiki-core` and `memchr`.

## Changes

- Add `crates/nishiki-render/` depending only on `nishiki-core` and `memchr`.
  Re-export it behind additive `html` and `ansi` features on `nishiki`.
- Cache pre-formatted opening HTML tags and ANSI escape sequences per interned `Stack`.
  Store them in flat buffers indexed by stack id.
- Coalesce adjacent tokens that share the same resolved `Style` before emitting markup or escapes.
- Escape HTML with vectorized `memchr3` scans.
  Provide zero-warm-allocation `highlight_into` and `fmt::Write` entry points.
- Support inline styles, CSS classes, stylesheets, CSS variables, dual `light-dark()` themes,
  Shiki line wrappers, line numbers, element hooks, and provisional tail styles.
- Support 16-color, 256-color, and truecolor ANSI output.
  Minimize redundant escape resets, fill line backgrounds, and add `DEC 2026` frame helpers.

## Capabilities

### New Capabilities

- `rendering`: sans-IO, zero-warm-allocation HTML and ANSI renderers built on `nishiki-core`.

### Modified Capabilities

None.

## Impact

- New published crate `crates/nishiki-render/`, gated behind `html` and `ansi` on `crates/nishiki/`.
- No changes to lexing scopes, `Theme` resolution, or `nishiki-core` dependencies.
- `nishiki-render` keeps `unsafe_code = "deny"` and builds for `wasm32-unknown-unknown`.
