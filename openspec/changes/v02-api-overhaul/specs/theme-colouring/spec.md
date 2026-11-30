# theme-colouring Specification

## ADDED Requirements

### Requirement: Theme preserves non-hex CSS colour strings

A `Theme` SHALL preserve valid CSS variable and non-hex colour strings from theme rules alongside parsed sRGB hex `Color` values.
Hex colour resolution SHALL remain allocation-free on the hot path.

#### Scenario: A theme uses CSS custom properties

- **WHEN** a theme rule sets foreground to `var(--syntax-keyword)`
- **THEN** styling a matching token exposes `var(--syntax-keyword)` without dropping the rule
- **AND** hex-only themes still match Shiki colours on every oracle fixture
