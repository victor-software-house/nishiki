# Design

## Context

[proposal.md](proposal.md) sets the goal: `nishiki-detect` names a text's language from its
strongest available signal.
This crate depends only on `nishiki-core` (`SyntaxIdentity`) and never links compiled lexers or
regex engines.

## 1. Evidence Ladder

`Detector` checks signals from highest to lowest certainty.
It returns a `Detection` with `language`, `confidence` (`0.0..=1.0`), `margin` (top-1 minus top-2
score gap), and `source` (`Filename`, `Extension`, `Shebang`, `Modeline`, `ShellCommand`,
`Content`):

1. **Exact filename and compound extension:** covers every Shiki language id, alias, special
   filename (`Dockerfile`, `Makefile`, `Cargo.lock`, `.bashrc`), and compound extension (`.d.ts`,
   `.blade.php`, `.html.erb`).
2. **Shebang:** parses `#!` lines including `/usr/bin/env -S` flags and versioned interpreters
   (`python3.12`, `node`, `bun`, `pwsh`).
3. **Editor modeline:** recognizes Vim (`vim: ft=...`), Emacs (`-*- mode: ... -*-`), and Kate
   (`kate: hl ...`) headers on the first and last five lines.
4. **Shell command and here-document context:** extracts target filenames from redirections and
   file-printing commands (`cat > deploy.py <<'EOF'`, `tee x.ts`, `head foo.rs`).
5. **Zero-allocation content classifier:** scans up to 4 KiB in one pass with fixed stack arrays,
   zero heap allocations, and pure integer math for bit-exact parity across targets.

## 2. Quantized `int8` Sparse Content Classifier

- **Model format:** an offline linear classifier scores lexical, structural, and sibling-language
  contrast features (separating `c`/`cpp`, `js`/`ts`, and `yaml`/`toml`).
  Tables store sorted collision-free FNV-1a `u32` feature hashes beside packed
  `(lang_id: u8, weight: i8)` entries (~90 KiB binary size).
- **Comment-header skipping:** streaming prefix tests on open-source files showed a clear failure
  mode.
  Leading license and copyright comments (`/* ... */`, `// ...`) caused 2-line to 8-line prefixes
  of CSS, SQL, and Go to misclassify before code lines arrived.
  The scanner skips leading comment-only lines when filling its 4 KiB window.
- **Scoped detection (`detect_in`):** callers pass an allowed candidate slice (such as enabled
  `lang-*` features) and restrict scoring to that subset with zero allocations.
- **Confidence and margin gating:** low-margin results let untagged Markdown fences (` ```\n `)
  stay plain until margin passes a threshold instead of flashing wrong languages.

## 3. Training and Evaluation Contract

- Offline training uses repository-disjoint permissive corpora sliced into full (`<= 4 KiB`),
  medium (`10–32` lines), short (`1–8` lines), and plain-text sets.
- Held-out exact accuracy, macro-F1, prefix lock-in accuracy, and zero-allocation checks
  (`nishiki-alloc-count`) go into `openspec/research/`.
