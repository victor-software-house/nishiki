# bundled-grammars Specification

## Purpose

Bundles license-audited long-tail TextMate grammars for `nishiki-textmate` in `nishiki-grammars`.

## Requirements

### Requirement: Bundled grammars are permissively licensed and match Shiki

Every grammar in `nishiki-grammars` SHALL have an audited permissive license recorded in
`THIRD-PARTY-NOTICES.md` and SHALL match Shiki's token scopes on its oracle fixtures.

#### Scenario: Highlighting with a bundled long-tail grammar

- **WHEN** a caller loads a grammar from `nishiki-grammars` into `Highlighter::for_grammar`
- **THEN** lexed token scopes match Shiki's output on every non-whitespace byte
