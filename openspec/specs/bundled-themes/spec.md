# bundled-themes Specification

## Purpose

Bundles license-audited permissive Shiki themes as pre-baked zero-parse Rust tables in
`nishiki-themes`.

## Requirements

### Requirement: Bundled themes load without runtime JSON parsing

`nishiki-themes` SHALL provide pre-baked permissive themes that resolve identical styles to
`Theme::from_json` without depending on `serde_json`.

#### Scenario: Loading a bundled theme by name

- **WHEN** a caller loads `github-dark` from `nishiki-themes`
- **THEN** its resolved styles match `Theme::from_json` on every oracle scope stack
