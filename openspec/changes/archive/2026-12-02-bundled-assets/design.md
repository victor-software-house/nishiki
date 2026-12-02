# Design

## Context

Today `Theme::from_json` requires `serde_json` and parses JSON at startup.
Loading all long-tail grammars also requires callers to fetch and manage grammar files themselves.
Separate opt-in workspace crates keep `nishiki-core` lean while offering instant zero-config setup.

## 1. Pre-Baked `nishiki-themes`

- `codegen/` reads audited permissive Shiki theme JSON files once at repository generation time
  and emits static trie and palette tables into `crates/nishiki-themes/`.
- Each theme exposes a constant or lazy static accessor (`nishiki_themes::GITHUB_DARK`,
  `nishiki_themes::TOKYO_NIGHT`, `nishiki_themes::by_name`) returning a resolved `Theme` with zero
  runtime JSON parsing.
- `check:tree` confirms `crates/nishiki-themes/` has no dependency on `serde_json`.

## 2. Compressed `nishiki-grammars`

- Bundles ~170 permissive long-tail grammars audited in `oracle/licences.ts` (never copyleft or
  unlicensed files).
- Stores pre-normalized grammar payloads in compact binary form decoded lazily on first request
  through `nishiki-textmate`.
- Feature groups let callers select only needed subsets or `all`.

## 3. Idempotent Multi-Crate Publishing

- Publishing 6 to 8 workspace crates for `0.2.0-rc.*` can hit crates.io new-crate rate limits
  mid-run.
- Before publishing each crate, the release step checks the crates.io sparse index for that exact
  version and skips crates already live, making reruns idempotent.
