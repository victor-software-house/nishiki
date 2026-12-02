# rendering Specification

## Purpose

Provides sans-IO, zero-warm-allocation HTML and ANSI renderers built on `nishiki-core`'s interned
scope stacks and themes.

## Requirements

### Requirement: Renderers coalesce identical styles and escape HTML safely

`HtmlRenderer` SHALL escape `<`, `>`, and `&` in all emitted source text and SHALL coalesce
adjacent tokens whose resolved `Style` is identical before emitting `<span>` wrappers.

#### Scenario: Adjacent tokens sharing one style emit one span

- **WHEN** two adjacent tokens resolve to the same foreground, background, and font style
- **THEN** `HtmlRenderer` emits a single `<span>` covering both tokens with escaped HTML text

### Requirement: Sans-IO rendering allocates nothing on warm buffers

`HtmlRenderer::highlight_into` and `AnsiRenderer::highlight_into` SHALL write directly into a
caller-provided buffer with zero heap allocations once the renderer cache and buffer are warm.

#### Scenario: Second render pass into a reused buffer

- **WHEN** a document is rendered twice into the same pre-allocated `String`
- **THEN** the second pass performs zero heap allocations under `nishiki-alloc-count`

### Requirement: HTML supports inline, class, dual-theme, and provisional output

`HtmlRenderer` SHALL support inline styles, CSS classes with generated stylesheets and custom
properties, dual light/dark themes using `light-dark()`, wrapper selection, and distinct styling
for `Freshness::Provisional` tails.

#### Scenario: Dual light and dark theme rendering

- **WHEN** `HtmlRenderer` renders with a light and a dark `Theme`
- **THEN** emitted styles contain `light-dark(...)` color values matching both themes

### Requirement: ANSI supports 16, 256, and truecolor with minimal SGR transitions

`AnsiRenderer` SHALL support 16-color, 256-color, and 24-bit truecolor profiles, emit delta SGR
sequences without redundant resets between styled tokens, and provide `DEC 2026` synchronized
frame helpers.

#### Scenario: Truecolor ANSI output with SGR deltas

- **WHEN** `AnsiRenderer` renders a line of styled tokens in truecolor mode
- **THEN** each colored run emits valid 24-bit SGR sequences and ends with a clean reset
