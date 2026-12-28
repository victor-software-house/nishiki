# Decisions for `0.2.0-rc` modernization and packages

Date: 2026-12-28.

## Release safety

- Restore `prerelease: rc` on `nishiki` in `.config/ver.yaml` before any new changeset merges.
- Stay on `0.2.0-rc.*` pre-releases until explicit operator approval for stable `0.2.0`.

## Templates and dependencies

- Update the shared repository templates (`v0.0.263`) to adopt Vite+ `1.12.0` and `cf 1.4.0` across `bun-app` and `bun-package`.
- Update `nishiki` root and `apps/web` together so both stay on the same template tag.
- Update Rust (`1.101.0`), `mise` (`2026.12.18`), Shiki (`4.8.2`), and all dependencies.
- Keep our own crates on their latest versions, pre-releases included.

## Explicit deprecation ban

- Deny `deprecated`, `deprecated_in_future`, and `deprecated_safe` in Rust templates.
- Enforce `typescript/no-deprecated` and `vite-plus/vitest-matcher-types` in Vite+ templates.
- Fail early if legacy split config files or standalone superseded packages remain in Vite+ projects.
- Remove superseded code and APIs outright, with zero deprecated shims or compatibility aliases.

## Render option enums (`NSK-070`)

- Replace the six public `bool` setters on `AnsiOptionsBuilder` and `HtmlOptionsBuilder` with `#[non_exhaustive]` enums before `0.2.0`.
- Use `SyncFrame`, `ProvisionalStyle`, `LineEndReset`, `LineWrapper`, `LineNumbers`, and `TokenBackgrounds`.
- Evaluate `bok` (`0.0.4`, `default-features = false`) where builders and enums benefit without hurting size or speed.

## Web demo port (`NSK-071`)

- Port the Dec 24 `/8/` (`shore`) demo into `apps/web` on Vite+ `1.12.0` with Cloudflare Workers deployment (`nishiki.vsh.dev`).
- Keep its music, audio, sparks, Fira Code ligatures, and Linux sandbox intact.
- Capture a Playwright golden suite against the frozen `/8/` build before refactoring any TypeScript internals.

## Codegen modernization (`NSK-072`)

- Upgrade `codegen/` to the `bok/codegen` standard.
- Mirror strict root lints in `codegen/Cargo.toml`.
- Emit all Rust via `syn 3`, `quote!`, and `prettyplease`, retiring `.rs.j2` Rust templates and raw text writers.
- Move hardcoded specs to declarative TOML with `schemars` schemas, use `thiserror` errors, and add reviewed `rstest` and `insta` snapshots.

## First-class daily languages (`NSK-073` to `NSK-075`)

- Promote 18 daily and weekly languages to heavily optimized compiled lexers in `nishiki-langs`.
- Wave 1: `nushell`, `go-template`, `jq`, `dotenv`, `json5`, and `log`.
- Wave 2: `just`, `ssh-config`, `systemd`, `git-commit`, `git-rebase`, and `kdl`.
- Wave 3: `liquid`, `mdx`, `csv`, `tsv`, `rego`, and `jinja-html`.
- Match Shiki `4.8.2` at 100.00% fidelity with slice-scan fast paths and full `nishiki-detect` coverage.

## Low-level diff engine (`crates/nishiki-diff`, `NSK-076`)

- Build a pure-Rust diff crate from scratch with single-instruction multiple-data prefix and suffix trimming and `u32` line interning.
- Support Hybrid, Histogram, Patience, Wu, Myers, Hyyro bit-parallel longest common subsequence, and anchored line diffs.
- Add Haggerty indent-heuristic sliders and BDiff (arXiv:2510.21094) block move, copy, split, merge, and re-indent detection.
- Add `nishiki` token-aware intra-line diffs alongside `word-alt`, `word`, `char`, and `none` modes with Sorensen-Dice gating.
- Include zero-copy unified patch parsing, hydration, hunk accept and reject, and 3-way merge conflict resolution.

## Zero-copy WebAssembly core (`crates/nishiki-wasm`, `NSK-077`)

- Build a modular `wasm32-unknown-unknown` core using `simd128` and `bulk-memory`.
- Use reusable linear-memory input arenas, flat packed `Uint32Array` UTF-16 span and diff-row outputs, and `StylePalette` deltas.
- Support direct UTF-8 HTML emission, lazy language and theme chunks, and single-pass diff plus highlight.
- Migrate `apps/web` onto `crates/nishiki-wasm` and retire its monolithic demo bridge.

## Standalone npm packages (`NSK-078`, `NSK-079`)

- Ship two standalone packages under `packages/`.
- Package 1 provides the low-level WebAssembly core, windowed `StaticRange` CSS Custom Highlight API, Shiki v4 drop-in API, streaming `Document`, and `detect`.
- Package 2 replaces `@pierre/diffs` on top of `nishiki-diff` and `nishiki-wasm`.
- It provides virtualized Shadow DOM and windowed `StaticRange` views, annotations, move badges, hunk accept and reject, and React, server rendering, and Worker support.
- Finalize exact npm package and subpath names with the operator before publishing.

## Build environment

- Run Rust builds, tests, and benchmarks on Linux build hosts or CI.
