# Tasks

Each slice is one pull request in a `gh stack` on top of [v02-api-overhaul][api].

## 1. Crate scaffold and per-stack cache

- [x] 1.1 Create `crates/nishiki-render/` depending only on `nishiki-core` and `memchr`, with
  `AGENTS.md`, `README.md`, `ReadmeDoctests`, `wasm32-unknown-unknown` check, and `check:tree`
  boundary rules.
  → verify: `verify`, `check:tree`, and `cargo check -p nishiki-render --target wasm32-unknown-unknown` pass.
  - 2026-12-01 (UTC): merged in [PR #138][pr138] ([`1b81ef28`][c-1b81ef28]); scaffolded
    `crates/nishiki-render/` with `nishiki-core` and `memchr` only, `README.md` + `ReadmeDoctests`,
    `AGENTS.md`, licences, and `check:tree`/`check:package`/`check:features` wiring.
- [x] 1.2 Implement the shared per-`Stack(u32)` packed buffer cache and adjacent same-`Style`
  coalescing iterator with zero warm allocations.
  → verify: `nishiki-alloc-count` confirms 0 warm allocations on a second pass over a multi-line
  document.
  - 2026-12-01 (UTC): merged in [PR #138][pr138] ([`1b81ef28`][c-1b81ef28]) and [PR #141][pr141]
    ([`41c7b9da`][c-41c7b9da]); added `StyleKey`, `DualStyleKey`, `StackCache<K>`, `Run`,
    `CoalescedRuns`, `coalesce_runs`, `for_each_run`, and `memchr3` HTML escaping with
    `nishiki-alloc-count` proof of 0 warm allocations.

## 2. HTML renderer

- [x] 2.1 Implement `HtmlRenderer`, `HtmlOptions`, `HtmlOptionsBuilder`, `HtmlWrapper`,
  `memchr3` HTML escaping, inline styles, CSS classes, `render_css`, and `render_css_vars`.
  → verify: unit tests cover escaping, wrappers, classes, and coalesced span reduction; warm
  `highlight_into` allocates 0 bytes.
  - 2026-12-01 (UTC): merged in [PR #139][pr139] ([`eb2e1f7e`][c-eb2e1f7e]) and [PR #142][pr142]
    ([`9e1ce335`][c-9e1ce335]); added `HtmlRenderer`, `const fn` `HtmlOptions` +
    `HtmlOptionsBuilder`, `HtmlWrapper`, `HtmlStyleMode`, `render_css`, `render_css_vars`, and 0
    warm allocation tests.
- [x] 2.2 Add dual light/dark themes (`light-dark()`), Shiki-compatible line preset, line numbers,
  element hooks, and `Freshness::Provisional` tail styling.
  → verify: tests verify dual-theme output, custom hooks, and provisional tail classes.
  - 2026-12-01 (UTC): merged in [PR #139][pr139] ([`eb2e1f7e`][c-eb2e1f7e]) and [PR #142][pr142]
    ([`9e1ce335`][c-9e1ce335]); added `highlight_dual`, `render_line_dual_into`,
    `render_document_dual_into`, `color-scheme:light dark`, `@media (prefers-color-scheme: dark)`
    font overrides, `HtmlOptions::shiki()`, `line_numbers`, `HtmlHooks`, and provisional tail
    wrapping + `Document::finish()` promotion tests.

## 3. ANSI renderer

- [x] 3.1 Implement `AnsiRenderer`, `AnsiOptions`, `AnsiOptionsBuilder`, 16/256/truecolor
  profiles, SGR delta minimization, `\x1b[K` background fill, `DEC 2026` framing helpers, and
  provisional tail dimming.
  → verify: tests verify exact escape sequences across all three color depths and 0 warm
  allocations on `highlight_into`.
  - 2026-12-01 (UTC): merged in [PR #141][pr141] ([`41c7b9da`][c-41c7b9da]) and [PR #142][pr142]
    ([`9e1ce335`][c-9e1ce335]); added `AnsiRenderer`, `AnsiOptions`, `AnsiOptionsBuilder`,
    `AnsiBackground`, `ColorDepth`, `SYNC_START`/`SYNC_END`/`write_sync_frame_into`, SGR delta
    minimization, `\x1b[K` line fill, C0/C1 control neutralization (`push_terminal_safe`), and
    provisional tail dimming + `Document::finish()` promotion tests.
- [x] 3.2 Re-export `nishiki-render` behind additive `html` and `ansi` features on `crates/nishiki/`
  and add end-to-end HTML/ANSI throughput benchmarks in `bench/`.
  → verify: `verify`, `check:features`, `check:size`, and `bench:check` pass.
  - 2026-12-01 (UTC): merged in [PR #142][pr142] ([`9e1ce335`][c-9e1ce335]); gated `nishiki-render`
    behind `html`/`ansi`, re-exported on `crates/nishiki/`, wired `.ctl/ver.yaml` + `check:features`,
    and added `bench/benches/render.rs` (CI `verify`, `Shiki fidelity`, `Identity`, and `Bench` green).

[api]: ../2026-12-02-v02-api-overhaul/proposal.md
[c-1b81ef28]: https://github.com/victor-software-house/nishiki/commit/1b81ef28
[c-41c7b9da]: https://github.com/victor-software-house/nishiki/commit/41c7b9da
[c-9e1ce335]: https://github.com/victor-software-house/nishiki/commit/9e1ce335
[c-eb2e1f7e]: https://github.com/victor-software-house/nishiki/commit/eb2e1f7e
[pr138]: https://github.com/victor-software-house/nishiki/pull/138
[pr139]: https://github.com/victor-software-house/nishiki/pull/139
[pr141]: https://github.com/victor-software-house/nishiki/pull/141
[pr142]: https://github.com/victor-software-house/nishiki/pull/142
