# nishiki-render

Sans-IO HTML and ANSI syntax highlight renderers for [nishiki](https://github.com/victor-software-house/nishiki).
This guide covers this crate only.
The repository's root [`AGENTS.md`](../../AGENTS.md) contains the workspace rules, and they apply here too.

## Scope

- Per-`Stack` packed tag and escape-sequence buffer cache (`StackCache`, `StyleKey`, `DualStyleKey`).
- Adjacent same-`Style` token coalescing (`CoalescedRuns`, `Run`, `coalesce_runs`).
- Sans-IO HTML and ANSI renderers writing into caller-owned `String` or `core::fmt::Write` sinks with zero warm allocations.

It depends only on `nishiki-core` and `memchr`.

## Boundaries

- `nishiki-render` performs no IO and builds cleanly for `wasm32-unknown-unknown`.
- No compiled language lexer (`nishiki-langs`), TextMate grammar engine (`nishiki-textmate`), regex crate (`regex-automata`, `regex-syntax`), or `serde` enters `nishiki-render`'s dependency tree.
- `unsafe_code` stays denied through `[lints] workspace = true`.
- `README.md` is the crates.io page; its example runs as a doctest through `ReadmeDoctests` in `src/lib.rs`.
