# Tasks

Each group is one pull request unless the group states otherwise.

## 1. Hostile lines

- [ ] 1.1 Q7 of `bench-methodology`: move each language's hostile lines from `tests/it/limits/` into data that both the limit tests and a `hostile` bench read.
  Report the slowest line per language under the default limits.
  → verify: the limit tests pass in CI unchanged in what they check.
  A recorded run shows the new figure against the 4 ms target.

## 2. Binary size

- [ ] 2.1 The stripped binary size each language feature adds, in recorded runs.
  → verify: a record lists the size of a build with no language.
  It also lists the growth for each language alone.

## 3. Comparison stability and compile-time metrics

- [ ] 3.1 Pin `bench/compare/Cargo.toml` `[profile.release]` to `codegen-units = 1`, validate local wall-clock deltas with `-C llvm-args=-align-all-functions=6`, and record rejected optimization attempts in research notes.
  → verify: repeated comparison runs show stable comparator baselines and clean `bench:check`.
- [ ] 3.2 Add an opt-in compile-time and LLVM IR measurement script tracking clean builds,
  single-file incremental rebuilds, and `cargo llvm-lines` across workspace crates and feature
  tiers.
  → verify: script runs cleanly and records clean, incremental, and IR metrics per tier.
