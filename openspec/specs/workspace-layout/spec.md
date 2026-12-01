# workspace-layout Specification

## Purpose

Defines nishiki's virtual Cargo workspace layout, one-way crate boundaries, shared versioning, documentation requirements, and hand-written file-size ceiling.

## Requirements

### Requirement: Virtual Cargo workspace with one-way crate boundaries

The repository SHALL use a virtual Cargo workspace with separate crates for `nishiki-core`, `nishiki-langs`, `nishiki-textmate`, and the `nishiki` facade.
`nishiki-langs` and `nishiki-textmate` SHALL depend on `nishiki-core` and SHALL NOT depend on each other.

#### Scenario: Dependency tree check runs in CI

- **WHEN** `mise run check:tree` inspects the workspace dependency graph
- **THEN** `nishiki-core` contains no `regex-automata` or lexer crate
- **AND** `nishiki-langs` contains no `serde` or `regex-automata` crate
- **AND** `nishiki-textmate` contains no `nishiki-langs` crate

### Requirement: Every workspace crate inherits workspace lints and documentation checks

Every workspace member SHALL set `[lints] workspace = true` and SHALL carry its own `AGENTS.md` and `README.md` with a compiled `ReadmeDoctests` check.
Rustdoc SHALL pass with default features, all features, and no default features.

#### Scenario: Rustdoc checks all feature combinations

- **WHEN** `verify` runs `doc`, `doc:default-features`, and `doc:no-default-features`
- **THEN** every crate builds documentation with zero warnings and no broken intra-doc links

### Requirement: Workspace crates release at one shared version

Every published crate in the workspace SHALL inherit `version.workspace = true` and require sibling crates at exact version `={version}`.
`.ctl/ver.yaml` SHALL update all internal version pins together on each release candidate.

#### Scenario: Version check validates internal pins

- **WHEN** `mise run ver check` runs on a branch
- **THEN** all sibling crate requirements match the workspace version

### Requirement: Hand-written Rust files stay within the file-size ceiling

Every hand-written Rust file outside the shrinking ratchet allowlist SHALL stay at or below 600 lines, and the ratchet allowlist SHALL reach zero entries before the stable `0.2.0` release.

#### Scenario: File-size check enforces the ceiling and ratchet

- **WHEN** `mise run check:file-size` runs in `check:local` or `verify`
- **THEN** any hand-written Rust file above 600 lines not in `mise-tasks/check/file-size.json` fails the check
- **AND** any allowlisted file whose line count exceeds its recorded cap, or whose entry is stale because the file is now 600 lines or fewer, fails the check
