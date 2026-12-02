# Tasks

Each slice is one pull request in a `gh stack` on top of [v02-api-overhaul][api].

## 1. Crate scaffold and per-stack cache

- [x] 1.1 Create `crates/nishiki-render/` depending only on `nishiki-core` and `memchr`, with
  `AGENTS.md`, `README.md`, `ReadmeDoctests`, `wasm32-unknown-unknown` check, and `check:tree`
  boundary rules.
  → verify: `verify`, `check:tree`, and `cargo check -p nishiki-render --target wasm32-unknown-unknown` pass.
  - 2026-12-01: scaffolded `crates/nishiki-render/` with `nishiki-core` and `memchr` dependencies only, `README.md` + `ReadmeDoctests`, `AGENTS.md`, `LICENSE-APACHE`/`LICENSE-MIT`, and wired `check:tree`, `check:package`, and `check:features`.
- [x] 1.2 Implement the shared per-`Stack(u32)` packed buffer cache and adjacent same-`Style`
  coalescing iterator with zero warm allocations.
  → verify: `nishiki-alloc-count` confirms 0 warm allocations on a second pass over a multi-line
  document.
  - 2026-12-01: added `StyleKey`, `DualStyleKey`, `StackCache<K>`, `Run`, `CoalescedRuns`, `coalesce_runs`, and `memchr3`-backed `escape_html_text_into` / `escape_html_attr_into`, with `nishiki-alloc-count` tests verifying 0 warm allocations.

## 2. HTML renderer

- [x] 2.1 Implement `HtmlRenderer`, `HtmlOptions`, `HtmlOptionsBuilder`, `HtmlWrapper`,
  `memchr3` HTML escaping, inline styles, CSS classes, `render_css`, and `render_css_vars`.
  → verify: unit tests cover escaping, wrappers, classes, and coalesced span reduction; warm
  `highlight_into` allocates 0 bytes.
  - 2026-12-01: added `HtmlRenderer`, `HtmlOptions`, `HtmlOptionsBuilder`, `HtmlWrapper`, `HtmlStyleMode`, `render_css`, `render_css_vars`, and zero-warm-allocation `highlight_with_highlighter_into` / `render_line_into` / `render_document_into` / `render_to_writer`.
- [x] 2.2 Add dual light/dark themes (`light-dark()`), Shiki-compatible line preset, line numbers,
  element hooks, and `Freshness::Provisional` tail styling.
  → verify: tests verify dual-theme output, custom hooks, and provisional tail classes.
  - 2026-12-01: added `highlight_dual`, `render_line_dual_into`, `render_document_dual_into`, `HtmlOptions::shiki()`, `line_numbers`, `HtmlHooks` / `NoHooks`, and `Freshness::Provisional` tail wrapping with unit tests.

## 3. ANSI renderer

- [x] 3.1 Implement `AnsiRenderer`, `AnsiOptions`, `AnsiOptionsBuilder`, 16/256/truecolor
  profiles, SGR delta minimization, `\x1b[K` background fill, `DEC 2026` framing helpers, and
  provisional tail dimming.
  → verify: tests verify exact escape sequences across all three color depths and 0 warm
  allocations on `highlight_into`.
  - 2026-12-01: added `AnsiRenderer`, `AnsiOptions`, `AnsiOptionsBuilder`, `ColorDepth` (`Ansi16`, `Ansi256`, `TrueColor`), `SYNC_START`/`SYNC_END`/`write_sync_frame_into`, SGR delta minimization, `\x1b[K` line background fill, and provisional tail blending/faint styling with zero-warm-allocation tests.
- [x] 3.2 Re-export `nishiki-render` behind additive `html` and `ansi` features on `crates/nishiki/`
  and add end-to-end HTML/ANSI throughput benchmarks in `bench/`.
  → verify: `verify`, `check:features`, `check:size`, and `bench:check` pass.
  - 2026-12-01: gated `nishiki-render` modules behind `html` and `ansi` (default both), re-exported them behind additive `html` and `ansi` features on `crates/nishiki/`, wired `.ctl/ver.yaml` + `check:features`, and added `bench/benches/render.rs`.

[api]: ../v02-api-overhaul/proposal.md
