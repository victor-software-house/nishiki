# Benchmarks

How nishiki measures its speed and memory.
The rules for measuring are in [AGENTS.md](AGENTS.md).
The reasons are in the `bench-methodology` change under `openspec/changes/`.

## Figures and their questions

| Question | Figure | Run with |
|:--|:--|:--|
| How fast does nishiki lex a document? | MiB/s per language and tier | `mise run bench lex/` |
| What does creating a highlighter cost? | time per `Highlighter::new` | `mise run bench new/` |
| How fast does it style tokens? | time per token, github-dark | `mise run bench style/` |
| How fast does it colour a document? | MiB/s from text to colours | `mise run bench colour/` |
| What does one streamed line cost? | µs per line: steady p50, p99 and maximum, and the first-contact maximum | `mise run bench:latency` |
| What does one streamed delta cost? | µs per delta on the stream traces: setup, first delta, steady p50, p99 and maximum, and a whole file in one delta | `mise run bench:stream` |
| How soon is the first line coloured? | µs in a fresh process to create a highlighter, lex the first line and the whole file; theme loading | `mise run bench:cold` |
| What does loading a grammar a caller brings cost? | µs in a fresh process for `Grammar::from_json`, `Grammar::from_bytes` and the first `Highlighter::for_grammar`, on TypeScript's grammar | `mise run bench:cold` |
| Did a change make lexing, the first document or colouring slower? | instructions, head over base | `mise run callgrind`, in CI on a pull request labelled `bench` |
| How much memory does a document take? | allocations, bytes and peak | printed below the callgrind table |

The worst line under the default limits and the comparison with other highlighters come in later steps of the change.

## Layout

- [corpus/](corpus/README.md): the files the wall-clock benchmarks read, and [corpus.toml](corpus.toml), which lists them.
- [traces/](traces/README.md): the delta traces the stream benchmarks replay, written by [traces.ts](traces.ts).
- `Cargo.toml`, `src/` and `benches/`: the bench workspace, apart from the crate's, with Criterion.
- [targets.toml](targets.toml): what a recorded run is judged against.
  Its throughput floors come from the first record, at main `0a58343a`.
  That record predates the speed work of 2026-11-04.
  The floors catch a regression; they are not targets.
  The next reference record raises them.
  First-contact and first-line times have no floor until a record shows them stable.
- `results/`: recorded runs, one folder per host class.

## The newest record

`mise run bench:record` records a session as `results/<host-class>/<date>-<sha8>.json`, capturing the Linux host's CPU model, core topology, RAM, OS, and kernel dynamically.
`mise run bench:report` renders each record's page and the summaries in this file, `bench/compare/README.md`, and the root `README.md`.
`check:bench-report` fails when any rendered file differs from its JSON.

<!-- record summary: rendered by `mise run bench:report summary` -->

linux-x64-amd-epyc-16c-36g: AMD EPYC, 16 CPUs (2 threads a core), 35.8 GiB, Ubuntu 26.04.1 LTS, Linux 6.18.60, 2026-12-04, commit `b229b78b`; [the full record](results/linux-x64-amd-epyc-16c-36g/2026-12-04-b229b78b.md).

These figures are indicative only.
No host class keeps two runs of one build within 2%, and this one moves by up to 11% ([probe](../openspec/research/2026-11-04-bench-host-probe-criterion.md)).
Speed decisions rest on Callgrind instruction counts.

| Figure | Median over languages | Worst | Median spread over rounds |
|:--|--:|--:|--:|
| Medium throughput, MiB/s | 105.2 | 11.1 (cpp) | 4.1% |
| Medium steady p99 per line, µs | 1.3 | 12.5 (cpp) | 46.3% |
| Medium first-contact max per line, µs | 30.1 | 393.6 (shellscript) | 344.7% |
| Small first line in a fresh process, µs | 58.4 | 440.5 (shellscript) | per process |

<!-- end of record summary -->

## Running

`mise run bench` runs every benchmark, and an argument filters them by name.
Criterion's `--save-baseline <name>` and `--baseline <name>` compare two runs on one machine.
A figure from a laptop compares two commits on that laptop and nothing else.
Recorded figures come from the host class AGENTS.md lists.
