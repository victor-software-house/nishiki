## Purpose

Provides an interactive, client-side browser playground showcasing `nishiki`'s TextMate scope
fidelity, language detection, dual themes, and zero-flicker incremental streaming.

## ADDED Requirements

### Requirement: Playground highlights live with searchable languages and auto-detection

The playground SHALL highlight user input live in the browser using `nishiki`, provide searchable
selection across canonical language names and aliases, and support an `Auto` mode powered by
`nishiki-detect`.

#### Scenario: Switching to Auto mode on an untagged Rust snippet

- **WHEN** the user enables `Auto` mode and pastes Rust source code
- **THEN** the playground detects Rust and highlights the snippet with Rust scopes

### Requirement: Scope inspector exposes full TextMate scope stacks

Hovering or selecting any highlighted token SHALL display its complete TextMate scope stack,
resolved theme color, and interned `Stack` handle with bidirectional highlighting between source
and token list.

#### Scenario: Inspecting a keyword token

- **WHEN** the user hovers over `fn` in a Rust snippet
- **THEN** the inspector displays its full scope stack and resolved foreground color

### Requirement: Streaming simulator replays token deltas with live stability metrics

The playground SHALL replay snippets in token-sized deltas with selectable stability modes and
render live per-delta latency, dirty-line count, and flicker-per-KiB metrics, alongside a toggle
between coalesced `<span>` HTML and the CSS Custom Highlight API.

#### Scenario: Replaying a Markdown reply in CSS Custom Highlight API mode

- **WHEN** the user starts the streaming simulator with CSS Custom Highlight API enabled
- **THEN** syntax colors stream live with zero `<span>` elements created inside the code surface
