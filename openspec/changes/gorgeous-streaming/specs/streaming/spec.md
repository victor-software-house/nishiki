## Purpose

Extends `streaming` with embedded-language-aware provisional stability, linear mid-line
checkpoints on long streamed lines, and incremental style-table delta batches.

## ADDED Requirements

### Requirement: Provisional stability adapts to trailing syntax and embedded languages

`Document::set_stability` SHALL let callers choose `Fast`, `Balanced`, or `ZeroFlicker`
provisional boundaries.
Under `Balanced`, `Freshness::Provisional { stable }` SHALL walk back past lookahead-sensitive
trailing tokens using the active embedded language on that line.

#### Scenario: Rust path separator on a partial line

- **WHEN** a partial Rust line ends with `use alloc::` before the next identifier arrives
- **THEN** `Freshness::Provisional { stable }` defers the lookahead-sensitive tail so earlier
  committed bytes keep their color when the identifier arrives

### Requirement: Long provisional lines resume from safe mid-line checkpoints

Past the checkpoint threshold in a syntax with safe mid-line boundaries, `Document::lex` SHALL
resume from the last checkpoint.
Its finished tokens SHALL equal whole-line lexing.

#### Scenario: Long minified JSON line streamed in small deltas

- **WHEN** a 16 KiB single-line JSON object arrives in 8-byte deltas
- **THEN** each delta lexes only from the last committed checkpoint and the finished line matches
  `Highlighter::line` token for token

### Requirement: Incremental style-table deltas emit each new style once

`Document::take_style_deltas` SHALL yield only styles resolved since the previous call.
It SHALL reset after `Document::set_theme`.

#### Scenario: Streaming updates emit incremental style entries

- **WHEN** new lines introduce two unseen `Stack` styles
- **THEN** `take_style_deltas` yields only those two entries and yields nothing on the next call
  until another new style appears
