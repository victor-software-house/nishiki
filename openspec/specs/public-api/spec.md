# public-api Specification

## Purpose

Defines public API stability, generic streaming, trait interoperability, and `#[non_exhaustive]`
guarantees for `nishiki` and `nishiki-core`.

## Requirements

### Requirement: Streaming documents support any syntax

`Document<S: Syntax = Language>` SHALL stream deltas and apply incremental edits for any `Syntax`, including `Language`, `Grammar`, and `RuleSyntax<G>`.
`Document::replace` SHALL accept any `impl RangeBounds<usize>`.

#### Scenario: Streaming a custom TextMate grammar

- **WHEN** a caller pushes deltas and edits into `Document<Grammar>`
- **THEN** its final tokens equal lexing the finished text line by line with `Highlighter<Grammar>`

### Requirement: Public types satisfy Rust API interoperability guarantees

Growable public enums and option structs SHALL be marked `#[non_exhaustive]`.
Public iterators SHALL return named types, `Language` and `Color` SHALL implement `FromStr` and `Display`, and public types SHALL be `Send`, plus `Sync` where applicable (checked at compile time).
An opt-in `serde` feature SHALL derive `Serialize` and `Deserialize` on passive public data types.

#### Scenario: Compile-time trait guarantees hold

- **WHEN** the library builds with default features and with `--features serde`
- **THEN** all `Send`, applicable `Sync`, `FromStr`, `Display`, `FontStyle` flag, and `serde` round-trip tests pass
