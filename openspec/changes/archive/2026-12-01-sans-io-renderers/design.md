# Design

## Context

`nishiki-core` interns every scope stack into a dense `Stack(u32)` handle.
`Highlighter::style` caches resolved `Style` values per stack across two active themes.
A 50 KiB source file exercises only 20 to 1,800 distinct stacks across 10,000 tokens.

`nishiki-render` builds directly on that interning.
Warm rendering then adds under 1 ns per byte and zero heap allocations on reused buffers.

## 1. Per-`Stack` Pre-Formatted Buffers

Both `HtmlRenderer` and `AnsiRenderer` store a flat text buffer (`tag_buf` or `seq_buf`).
Beside it sits a dense `Vec<(StyleKey, u32, u32)>` indexed by `stack.raw()`:

1. On first sight of a `Stack`, a cold `#[cold] #[inline(never)]` helper runs.
   It queries `Highlighter::style` and packs `(foreground, background, font)` into a `u64` key
   (or `u128` for dual themes).
   It appends the opening `<span ...>` tag or ANSI escape sequence into the flat buffer and stores
   its `(start, end)` range.
2. Each later token with that stack reads one range and calls `push_str`.
3. Switching themes clears the range table while keeping the buffer's heap allocation.

## 2. Adjacent Same-`Style` Coalescing

TextMate grammars often emit adjacent punctuation and whitespace that share one theme `Style`.
Before writing markup or escape codes, the renderer merges consecutive tokens with equal keys.

- Cuts emitted HTML `<span>` nodes by 57% to 81% across common languages.
- Shrinks HTML byte size and terminal escape bytes without changing rendered output.
- Runs `memchr::memchr3_iter(b'<', b'>', b'&', bytes)` once per merged run and copies clean slices
  in bulk.

## 3. HTML Features

`HtmlOptions` and `HtmlOptionsBuilder` follow [coding standards][standards] 3.6.
Constructors and builders are `const fn`, and growable types are `#[non_exhaustive]`:

- **Wrappers:** `HtmlWrapper::Pre` (`<pre><code>...</code></pre>`), `HtmlWrapper::Code`
  (`<code>...</code>`), or `HtmlWrapper::None` (bare spans).
- **Styling modes:** inline `style="color:..."`, CSS classes with configurable prefix, generated
  stylesheets (`render_css`), CSS variables (`render_css_vars`), dual `light-dark()` themes, and
  a Shiki line-wrapper preset.
- **Extensibility:** line numbers, line and token hooks, and provisional tail styles for
  `Freshness::Provisional { stable }`.

## 4. ANSI Features

`AnsiOptions` and `AnsiOptionsBuilder` support `ColorDepth::Ansi16`, `ColorDepth::Ansi256`, and
`ColorDepth::TrueColor`:

- **Delta escape emission:** tracks active foreground, background, and font flags.
  Transitions emit only changed attributes instead of writing `\x1b[0m` between every token.
- **Line framing:** optional `\x1b[K` end-of-line background fills and `DEC 2026` synchronized
  output wrappers (`\x1b[?2026h` and `\x1b[?2026l`).
- **Provisional tails:** blends unstable bytes toward the background in truecolor mode, or emits
  faint styling in 16-color and 256-color modes.

## 5. Sans-IO Contract

Core methods write into `&mut String` or `&mut impl core::fmt::Write` (`highlight_into`,
`render_line_into`, `render_document_into`).
Convenience methods (`highlight -> String`) pre-size one `String` and delegate to the sans-IO path.
`nishiki-render` does no IO, denies unsafe code, and compiles for `wasm32-unknown-unknown`.

[standards]: ../../../../CODING_STANDARDS.md
