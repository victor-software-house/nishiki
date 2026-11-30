# line-limits Specification

## MODIFIED Requirements

### Requirement: Every limit is configurable

A caller SHALL be able to set, raise, lower, or turn off every limit through `Limits::builder()` for each highlighter it creates.
That set SHALL include line length, work per line, nesting depth, interned stacks, TextMate engine bounds, and per-language recursion bounds.
`Limits` and `Limit` SHALL be marked `#[non_exhaustive]`.

#### Scenario: A caller turns a limit off

- **WHEN** a caller builds limits with the work limit turned off
- **THEN** no line is truncated for work, however long it runs

#### Scenario: A caller lowers a limit

- **WHEN** a caller sets the line length limit to 1,000 bytes
- **THEN** a line of 1,001 bytes is emitted as one token under the current stack and the state passes over it unchanged

#### Scenario: A caller configures a TextMate or language bound

- **WHEN** a caller lowers a TextMate or per-language recursion bound through `Limits::builder()`
- **THEN** a line exceeding that bound stops cleanly, covers the line, and reports the reached `Limit`
