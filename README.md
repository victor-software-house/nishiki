# nishiki

[![crates.io](https://img.shields.io/crates/v/nishiki.svg)](https://crates.io/crates/nishiki)
[![docs.rs](https://docs.rs/nishiki/badge.svg)](https://docs.rs/nishiki)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#licence)
[![Live Playground](https://img.shields.io/badge/playground-live%20demo-6b97ff.svg)](https://victor-software-house.com/nishiki/)

**Exact Shiki and Visual Studio Code syntax highlighting in pure Rust, at 120.6 MiB/s and 0.59 ms cold start.**

`nishiki` (from *nishiki-e*, 錦絵, "brocade picture") is a syntax highlighting engine written from scratch.
It matches Shiki's TextMate scope stacks and Visual Studio Code themes across 74 compiled languages and 153 bundled grammars.

The workspace ships 64 pre-baked themes, sans-IO HTML and ANSI renderers, sub-4 KiB language detection, and zero-flicker streaming.
Nothing is downloaded at run time, and the core crates target `wasm32-unknown-unknown`.

## Live Playground

Try `nishiki` in your browser at **[victor-software-house.com/nishiki](https://victor-software-house.com/nishiki/)** with zero backend server:

- **Playground and Scope Inspector:** edit across 227 languages (`Auto` detection via `nishiki-detect`) and 64 themes, inspect TextMate scopes and winning selectors (`Theme::explain`), toggle HTML against the CSS Custom Highlight API (`0` `<span>` nodes), or drop custom `.json` assets.
- **Ghostty Stream Lab:** compare `Stability::Fast` against `Stability::ZeroFlicker` inside `ghostty-web`, with latency sparklines, flicker inspection, timeline scrubbing, and `.cast` export.
- **Browser Linux Sandbox:** opt-in lazy-loaded Linux 7.x shell (`pithings/unkernel`) running `nishiki` over real files and pipes in 16-colour, 256-colour, and 24-bit TrueColor ANSI.

## Crates

| Crate | Purpose |
|:--|:--|
| `nishiki` | Public facade re-exporting core types, compiled languages, and opt-in features (`themes`, `grammars`, `html`, `ansi`, `detect`, `textmate`). |
| `nishiki-core` | Core types, scope arena, theme trie with `Theme::explain`, limits, `Highlighter`, and streaming `Document`. |
| `nishiki-langs` | 74 compiled-in Shiki-parity language lexers and shared rule engine. |
| `nishiki-textmate` | Pure-Rust TextMate grammar compiler, linker, Oniguruma regex engine, and runtime JSON/bytes loader. |
| `nishiki-grammars` | 153 audited permissive long-tail Shiki TextMate grammars in compact compressed bundles. |
| `nishiki-themes` | 64 pre-baked permissive Shiki themes compiled into zero-parse `.rodata` tables. |
| `nishiki-render` | Sans-IO coalesced HTML (`light-dark()`), UTF-16 CSS Custom Highlight API runs, and 16/256/TrueColor ANSI delta renderers. |
| `nishiki-detect` | Zero-allocation language detector over 242 Shiki languages (filenames, extensions, shebangs, modelines, shell commands, and a `<= 4 KiB` content classifier). |

## Usage

```sh
cargo add nishiki
```

Print each token in a Rust line with its scopes:

```rust
use nishiki::{Highlighter, Language, State};

let mut highlighter = Highlighter::new(Language::Rust);
let mut state = State::default();
let mut tokens = Vec::new();
let line = "let x = 42;";
let report = highlighter.line(line, &mut state, &mut tokens);
assert!(report.is_complete());

let mut start = 0;
for token in &tokens {
    let mut scopes: Vec<&str> = highlighter.scopes(token.stack()).collect();
    scopes.reverse();
    println!("{:?} {}", &line[start..token.end()], scopes.join(" "));
    start = token.end();
}
```

A `Document` highlights text as it streams in, such as a model's reply, and lexes each completed line once.

## Benchmarks

<!-- compare summary: rendered by `mise run bench:report summary` -->

Across all 87 medium and large corpus files, nishiki is the fastest engine with 100.00% median and 99.96% minimum Shiki fidelity (85 / 87 exact).
Warm throughput reaches 120.6 MiB/s (11.8x faster than ferriki, and 52.4x faster than Shiki (Oniguruma)) at 7.1 MiB peak RSS.

Cold startup (setup plus first document) takes 0.59 ms (0.01 ms setup), 72x faster than ferriki and 94x faster than Shiki, and 10.3x faster cold than pierre.

Every other 100%-median engine drops further on hard files (61.3% min for ferriki).
Approximate engines trade accuracy for speed: pierre matches 4 of 87 files exactly (72.99% median, 5.84% min) and uses 7.8x more RAM.

Single-language medium throughput reaches `diff` 2,306 MiB/s, `yaml` 1,204 MiB/s, `json` 670 MiB/s, `rust` 582 MiB/s, `markdown` 488 MiB/s, with 1.2 µs median steady per-line latency (p99).

Measured on linux-x64-amd-epyc-14c-36g: AMD EPYC, 14 CPUs (2 threads a core), 35.8 GiB, Ubuntu 26.04.1 LTS, Linux 6.18.60 (2026-12-04, commit [a8d9a578](https://github.com/victor-software-house/nishiki/commit/a8d9a578d941b91f45f5dc66940204f22438b724), tiers medium and large).
See the [full benchmark record](https://github.com/victor-software-house/nishiki/blob/a8d9a578d941b91f45f5dc66940204f22438b724/bench/compare/results/linux-x64-amd-epyc-14c-36g/2026-12-04-a8d9a578.md) and [methodology](https://github.com/victor-software-house/nishiki/blob/a8d9a578d941b91f45f5dc66940204f22438b724/bench/compare/README.md).

| Engine | Files | Setup ms | Cold total ms | Warm MiB/s | Peak RSS MiB | Fidelity med | Fidelity min | Exact (>=99.99%) |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|
| **nishiki** | **87** | **0.01** | **0.59** | **120.6** | **7.1** | **100.00%** | **99.96%** | **85 / 87** |
| ferriki | 85 | 26.05 | 42.62 | 10.2 | 42.1 | 100.00% | 61.31% | 79 / 87 |
| giallo | 87 | 17.86 | 28.39 | 9.1 | 48.9 | 100.00% | 59.19% | 81 / 87 |
| irosashi | 87 | 0.71 | 10.82 | 5.6 | 10.9 | 100.00% | 29.01% | 67 / 87 |
| shiki-javascript | 87 | 2.26 | 43.24 | 5.4 | 67.6 | 100.00% | 17.41% | 86 / 87 |
| shiki-oniguruma | 87 | 9.63 | 55.51 | 2.3 | 121.9 | 100.00% | 17.41% | 86 / 87 |
| pierre | 87 | 5.10 | 6.09 | 319.8 | 55.6 | 72.99% | 5.84% | 4 / 87 |
| tree-sitter | 29 | 3.50 | 11.80 | 12.0 | 10.9 | 72.13% | 45.18% | 0 / 87 |
| arborium | 71 | 2.51 | 12.90 | 9.2 | 7.3 | 63.88% | 3.46% | 0 / 87 |
| lumis | 75 | 0.04 | 41.80 | 6.3 | 10.1 | 67.13% | 5.84% | 0 / 87 |
| syntect | 81 | 0.92 | 16.08 | 2.9 | 9.2 | 82.87% | 11.18% | 3 / 87 |

<!-- end of compare summary -->

## Documentation

The API docs are on [docs.rs](https://docs.rs/nishiki):

- the quick start, themes, streaming, limits and cargo features, on the crate page;
- grammars a caller brings, under "Any language" on the crate page;
- each language's quirks, on its `Language` variant.

## Languages

Each language is a cargo feature.
The Tier column names the tier that turns each one on.
Tier `all` is on by default.
The opt-in `textmate` tier contains no language now.

Any other language takes a TextMate grammar, such as a file of Shiki's `tm-grammars` package.
With the `textmate` feature, `Grammar` loads it at run time from its JSON,
or from bytes a build script compiled.
The crate bundles no grammar for this; the caller brings each one.

| Language | Variant | Feature | Tier | Names `Language::from_name` takes |
|:--|:--|:--|:--|:--|
| Assembly | `Language::Asm` | `lang-asm` | `all` | `asm` |
| Astro | `Language::Astro` | `lang-astro` | `all` | `astro` |
| Batch | `Language::Bat` | `lang-bat` | `all` | `bat`, `batch`, `cmd` |
| Blade | `Language::Blade` | `lang-blade` | `all` | `blade` |
| C | `Language::C` | `lang-c` | `all` | `c` |
| CMake | `Language::CMake` | `lang-cmake` | `all` | `cmake` |
| CoffeeScript | `Language::CoffeeScript` | `lang-coffee` | `all` | `coffee`, `coffeescript` |
| Common Lisp | `Language::CommonLisp` | `lang-common-lisp` | `all` | `common-lisp`, `lisp` |
| C++ | `Language::Cpp` | `lang-cpp` | `all` | `cpp`, `c++` |
| C# | `Language::CSharp` | `lang-csharp` | `all` | `csharp`, `c#`, `cs` |
| CSS | `Language::Css` | `lang-css` | `all` | `css` |
| CSV | `Language::Csv` | `lang-csv` | `all` | `csv` |
| CUE | `Language::Cue` | `lang-cue` | `all` | `cue` |
| Dart | `Language::Dart` | `lang-dart` | `all` | `dart` |
| Diff | `Language::Diff` | `lang-diff` | `all` | `diff` |
| Dockerfile | `Language::Dockerfile` | `lang-dockerfile` | `all` | `docker`, `dockerfile` |
| Dotenv | `Language::Dotenv` | `lang-dotenv` | `all` | `dotenv`, `env` |
| Elixir | `Language::Elixir` | `lang-elixir` | `all` | `elixir` |
| ERB | `Language::Erb` | `lang-erb` | `all` | `erb` |
| GDScript | `Language::GdScript` | `lang-gdscript` | `all` | `gdscript`, `gd` |
| Git Commit | `Language::GitCommit` | `lang-git-commit` | `all` | `git-commit` |
| Git Rebase | `Language::GitRebase` | `lang-git-rebase` | `all` | `git-rebase` |
| Go | `Language::Go` | `lang-go` | `all` | `go`, `golang` |
| GraphQL | `Language::GraphQl` | `lang-graphql` | `all` | `graphql`, `gql` |
| Hack | `Language::Hack` | `lang-hack` | `all` | `hack` |
| HAML | `Language::Haml` | `lang-haml` | `all` | `haml` |
| Haskell | `Language::Haskell` | `lang-haskell` | `all` | `haskell`, `hs` |
| HCL | `Language::Hcl` | `lang-hcl` | `all` | `hcl` |
| HLSL | `Language::Hlsl` | `lang-hlsl` | `all` | `hlsl` |
| HTML | `Language::Html` | `lang-html` | `all` | `html` |
| HTML (Derivative) | `Language::HtmlDerivative` | `lang-html-derivative` | `all` | `html-derivative` |
| INI | `Language::Ini` | `lang-ini` | `all` | `ini`, `properties` |
| Java | `Language::Java` | `lang-java` | `all` | `java` |
| JavaScript | `Language::JavaScript` | `lang-javascript` | `all` | `javascript`, `js`, `cjs`, `mjs` |
| Jinja | `Language::Jinja` | `lang-jinja` | `all` | `jinja` |
| JSON | `Language::Json` | `lang-json` | `all` | `json` |
| JSON5 | `Language::Json5` | `lang-json5` | `all` | `json5` |
| JSON with comments | `Language::Jsonc` | `lang-json` | `all` | `jsonc` |
| JSON Lines | `Language::Jsonl` | `lang-json` | `all` | `jsonl` |
| JSX | `Language::Jsx` | `lang-jsx` | `all` | `jsx` |
| Julia | `Language::Julia` | `lang-julia` | `all` | `julia`, `jl` |
| KDL | `Language::Kdl` | `lang-kdl` | `all` | `kdl` |
| Kotlin | `Language::Kotlin` | `lang-kotlin` | `all` | `kotlin`, `kt`, `kts` |
| LaTeX | `Language::Latex` | `lang-latex` | `all` | `latex` |
| Less | `Language::Less` | `lang-less` | `all` | `less` |
| Log | `Language::Log` | `lang-log` | `all` | `log` |
| Lua | `Language::Lua` | `lang-lua` | `all` | `lua` |
| Makefile | `Language::Make` | `lang-make` | `all` | `make`, `makefile` |
| Markdown | `Language::Markdown` | `lang-markdown` | `all` | `markdown`, `md` |
| MATLAB | `Language::Matlab` | `lang-matlab` | `all` | `matlab` |
| Mermaid | `Language::Mermaid` | `lang-mermaid` | `all` | `mermaid`, `mmd` |
| Nix | `Language::Nix` | `lang-nix` | `all` | `nix` |
| Nushell | `Language::Nushell` | `lang-nushell` | `all` | `nushell`, `nu` |
| Objective-C | `Language::ObjectiveC` | `lang-objective-c` | `all` | `objective-c`, `objc` |
| Objective-C++ | `Language::ObjectiveCpp` | `lang-objective-cpp` | `all` | `objective-cpp` |
| Pascal | `Language::Pascal` | `lang-pascal` | `all` | `pascal` |
| Perl | `Language::Perl` | `lang-perl` | `all` | `perl` |
| PHP | `Language::Php` | `lang-php` | `all` | `php` |
| PostCSS | `Language::PostCss` | `lang-postcss` | `all` | `postcss` |
| PowerShell | `Language::PowerShell` | `lang-powershell` | `all` | `powershell`, `ps`, `ps1`, `pwsh` |
| Protobuf | `Language::Proto` | `lang-proto` | `all` | `proto`, `protobuf` |
| Python | `Language::Python` | `lang-python` | `all` | `python`, `py` |
| R | `Language::R` | `lang-r` | `all` | `r` |
| Ruby | `Language::Ruby` | `lang-ruby` | `all` | `ruby`, `rb` |
| Rust | `Language::Rust` | `lang-rust` | `all` | `rust`, `rs` |
| Sass | `Language::Sass` | `lang-sass` | `all` | `sass` |
| Scala | `Language::Scala` | `lang-scala` | `all` | `scala` |
| SCSS | `Language::Scss` | `lang-scss` | `all` | `scss` |
| ShaderLab | `Language::ShaderLab` | `lang-shaderlab` | `all` | `shaderlab`, `shader` |
| Shell | `Language::Shell` | `lang-shell` | `all` | `shellscript`, `bash`, `sh`, `shell`, `zsh` |
| SQL | `Language::Sql` | `lang-sql` | `all` | `sql` |
| SSH Config | `Language::SshConfig` | `lang-ssh-config` | `all` | `ssh-config` |
| Svelte | `Language::Svelte` | `lang-svelte` | `all` | `svelte` |
| Swift | `Language::Swift` | `lang-swift` | `all` | `swift` |
| Systemd | `Language::Systemd` | `lang-systemd` | `all` | `systemd` |
| TeX | `Language::Tex` | `lang-tex` | `all` | `tex` |
| TOML | `Language::Toml` | `lang-toml` | `all` | `toml` |
| TSV | `Language::Tsv` | `lang-tsv` | `all` | `tsv` |
| TSX | `Language::Tsx` | `lang-tsx` | `all` | `tsx` |
| TypeScript | `Language::TypeScript` | `lang-typescript` | `all` | `typescript`, `ts`, `cts`, `mts` |
| Visual Basic | `Language::Vb` | `lang-vb` | `all` | `vb` |
| Vue | `Language::Vue` | `lang-vue` | `all` | `vue` |
| XML | `Language::Xml` | `lang-xml` | `all` | `xml` |
| YAML | `Language::Yaml` | `lang-yaml` | `all` | `yaml`, `yml` |
| Zig | `Language::Zig` | `lang-zig` | `all` | `zig` |

## Status

- The API is unstable while the version is `0.x`.
- The scopes match Shiki's, quirks included.

## Licence

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](https://docs.rs/crate/nishiki/latest/source/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://docs.rs/crate/nishiki/latest/source/LICENSE-MIT))

at your option.

<!-- The standard dual-licence contribution clause, kept word for word. -->
<!-- vale Direct.Length = NO -->
<!-- vale ProseStyle.PrepositionChain = NO -->
Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
<!-- vale ProseStyle.PrepositionChain = YES -->
<!-- vale Direct.Length = YES -->
