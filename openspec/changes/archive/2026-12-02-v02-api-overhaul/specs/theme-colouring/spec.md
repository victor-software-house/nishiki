# theme-colouring Specification

## ADDED Requirements

### Requirement: Theme preserves non-hex CSS colour strings

A `Theme` SHALL preserve safe CSS functional colour notations (`var(--...)`, `color(display-p3 ...)`, `oklch(...)`, `rgb(...)`, `color-mix(...)`, `light-dark(...)`, and similar) and the CSS colour keywords `transparent` and `currentColor` from theme rules alongside parsed sRGB hex `Color` values.
Hex colour resolution SHALL remain allocation-free on the hot path.

#### Scenario: A theme uses CSS custom properties

- **WHEN** a theme rule sets foreground to `var(--syntax-keyword)`
- **THEN** styling a matching token exposes `var(--syntax-keyword)` without dropping the rule
- **AND** hex-only themes still match Shiki colours on every oracle fixture

#### Scenario: A theme names a bare CSS colour or an unsafe injection payload

- **WHEN** a theme rule sets foreground to a bare CSS named colour such as `red`, `url(...)`, or a string containing CSS/HTML delimiters (`;`, `:`, `{`, `}`, `<`, `>`, quotes, backslashes, control characters, or unbalanced parentheses)
- **THEN** the rule value is ignored and the inherited colour applies, matching VS Code and Shiki hex parity and preventing CSS/HTML injection
