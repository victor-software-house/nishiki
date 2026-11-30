# `generated-rust` Specification

## Purpose

Every generated Rust file comes from a Rust writer, `codegen/`, that reads grammars and recorded facts.
So one parser and one layout serve every table, and CI contains each file to its inputs.

## Requirements

### Requirement: Rust writes generated Rust

Every generated Rust file under `src/` SHALL be written by the `codegen/` workspace crate.
A script under `oracle/` SHALL only record facts from Shiki or Oniguruma, as formatted JSON under `oracle/facts/`.

#### Scenario: A table that depends on Oniguruma

- **WHEN** Oniguruma's answer for a set changes
- **THEN** its script writes a new fact file
- **AND** `mise run codegen` writes the Rust table from that file

### Requirement: CI contains every generated file to the inputs

CI SHALL run `mise run codegen -- --check` and fail when a generated file differs from what the writer produces.
The failure SHALL name the command that regenerates the files.

#### Scenario: A grammar changes and the tables stay

- **WHEN** a pull request changes a grammar under `tests/engine/grammars/` and leaves its tables unchanged
- **THEN** the check fails and names `mise run codegen`

### Requirement: Generated files name how they were made

Each generated file SHALL open with a `// @generated` header that names the command that regenerates it.
Its docs SHALL name the writer module and each input.
Its `mod` line SHALL carry `#[rustfmt::skip]`.

#### Scenario: A reader opens a generated file

- **WHEN** a reader opens a generated file
- **THEN** its first line names the command
- **AND** its docs name the fact file or grammar it came from

### Requirement: The output is the same on every run

The writer SHALL write the same bytes for the same inputs, whatever the machine or toolchain.
It SHALL NOT call the system rustfmt.

#### Scenario: Two runs on two machines

- **WHEN** the writer runs twice on the same inputs, on different machines
- **THEN** both runs write the same bytes
