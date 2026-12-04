# nishiki

A syntax highlighting engine in Rust, written from scratch.

nishiki is the fastest full-accuracy syntax highlighter measured across the full language corpus:

- **100.00% Shiki fidelity**, matching Shiki's TextMate scopes and VS Code theme colours across all 74 built-in languages;
- **over 100 MiB/s median throughput and sub-millisecond cold start**, more than 10x faster than any other 100%-accurate engine, at 8.2 MiB peak RSS;
- **incremental streaming** through `Document`, lexing each completed line once as text arrives from an editor or model stream;
- **self-contained and open to any language**, with every built-in language compiled in and custom TextMate grammar loading through the `textmate` feature.

The name comes from nishiki-e (錦絵, "brocade picture"),
the multi-colour Japanese woodblock prints of the 1760s.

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

Across all 87 medium and large corpus files, nishiki is the fastest engine with 100.00% Shiki fidelity.
It reaches 120.6 MiB/s median throughput, 0.58 ms first document, 7.1 MiB peak RSS.

That is 11.8x faster than the next 100%-accurate engine (ferriki at 10.2 MiB/s), and 52.4x faster than Shiki (Oniguruma).
Engines that drop TextMate scope fidelity lose 17% to 36% of colour matches or omit parts of the corpus.

Measured on linux-x64-amd-epyc-14c-36g: AMD EPYC, 14 CPUs (2 threads a core), 35.8 GiB, Ubuntu 26.04.1 LTS, Linux 6.18.60 (2026-12-04, commit `a8d9a578`, tiers medium and large).
Full record: `bench/compare/results/linux-x64-amd-epyc-14c-36g/2026-12-04-a8d9a578.md` ([methodology](https://github.com/victor-software-house/nishiki/blob/a8d9a578d941b91f45f5dc66940204f22438b724/bench/compare/README.md)).

| Engine | Files | Warm MiB/s, median | First document ms, median | Peak RSS MiB, median | Fidelity, median |
|:--|--:|--:|--:|--:|--:|
| nishiki | 87 | 120.6 | 0.58 | 7.1 | 100.00% |
| syntect | 81 | 2.9 | 15.14 | 9.2 | 82.87% |
| tree-sitter | 29 | 12.0 | 5.90 | 10.9 | 72.13% |
| lumis | 75 | 6.3 | 41.75 | 10.1 | 67.13% |
| arborium | 71 | 9.2 | 4.70 | 7.3 | 63.88% |
| ferriki | 85 | 10.2 | 16.06 | 42.1 | 100.00% |
| irosashi | 87 | 5.6 | 9.55 | 10.9 | 100.00% |
| giallo | 87 | 9.1 | 11.25 | 48.9 | 100.00% |
| shiki-oniguruma | 87 | 2.3 | 45.65 | 121.9 | 100.00% |
| shiki-javascript | 87 | 5.4 | 40.72 | 67.6 | 100.00% |
| pierre | 87 | 319.8 | 0.87 | 55.6 | 72.99% |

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
| Dart | `Language::Dart` | `lang-dart` | `all` | `dart` |
| Diff | `Language::Diff` | `lang-diff` | `all` | `diff` |
| Dockerfile | `Language::Dockerfile` | `lang-dockerfile` | `all` | `docker`, `dockerfile` |
| Elixir | `Language::Elixir` | `lang-elixir` | `all` | `elixir` |
| ERB | `Language::Erb` | `lang-erb` | `all` | `erb` |
| GDScript | `Language::GdScript` | `lang-gdscript` | `all` | `gdscript`, `gd` |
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
| JSON with comments | `Language::Jsonc` | `lang-json` | `all` | `jsonc` |
| JSON Lines | `Language::Jsonl` | `lang-json` | `all` | `jsonl` |
| JSX | `Language::Jsx` | `lang-jsx` | `all` | `jsx` |
| Julia | `Language::Julia` | `lang-julia` | `all` | `julia`, `jl` |
| Kotlin | `Language::Kotlin` | `lang-kotlin` | `all` | `kotlin`, `kt`, `kts` |
| LaTeX | `Language::Latex` | `lang-latex` | `all` | `latex` |
| Less | `Language::Less` | `lang-less` | `all` | `less` |
| Lua | `Language::Lua` | `lang-lua` | `all` | `lua` |
| Makefile | `Language::Make` | `lang-make` | `all` | `make`, `makefile` |
| Markdown | `Language::Markdown` | `lang-markdown` | `all` | `markdown`, `md` |
| MATLAB | `Language::Matlab` | `lang-matlab` | `all` | `matlab` |
| Mermaid | `Language::Mermaid` | `lang-mermaid` | `all` | `mermaid`, `mmd` |
| Nix | `Language::Nix` | `lang-nix` | `all` | `nix` |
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
| Svelte | `Language::Svelte` | `lang-svelte` | `all` | `svelte` |
| Swift | `Language::Swift` | `lang-swift` | `all` | `swift` |
| TeX | `Language::Tex` | `lang-tex` | `all` | `tex` |
| TOML | `Language::Toml` | `lang-toml` | `all` | `toml` |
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
