## Purpose

Provides the `nishiki-cli` command-line highlighter and JavaScript/TypeScript N-API and
WebAssembly bindings.

## ADDED Requirements

### Requirement: CLI highlights files, stdin, and live streams

`nishiki-cli` SHALL highlight files, stdin, and streaming pipes using `nishiki-detect`,
`nishiki-render`, and `nishiki-themes`, supporting both ANSI and HTML output modes.

#### Scenario: Highlighting piped code with auto-detection

- **WHEN** source text is piped into `nishiki-cli` without `--lang`
- **THEN** the CLI detects the language and prints ANSI-highlighted output to stdout

### Requirement: JavaScript bindings expose batched spans and UTF-16 offsets

`@nishiki/core` and `@nishiki/wasm` SHALL expose highlighting, streaming `Document`, language
detection, UTF-16 span offsets, and incremental `StyleTable` deltas for CSS Custom Highlight API
integration.

#### Scenario: Streaming UTF-16 ranges in WebAssembly

- **WHEN** text containing multi-byte characters and emoji streams through `@nishiki/wasm`
- **THEN** emitted UTF-16 span offsets align with JavaScript `String` indices and browser `Range`
  boundaries
