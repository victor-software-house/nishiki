//! Standalone comparison runner for `lumis` (MIT).
//!
//! Kept in its own workspace so `lumis`'s vendored C tree-sitter parsers do
//! not collide at link time with the `tree-sitter-*` crates in
//! `bench/compare/`. Emits the exact same `--tsv` schema as `nishiki-compare`.

use std::convert::Infallible;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use lumis::highlight::highlight_iter;
use lumis::languages::Language as LumisLang;
use lumis::themes::{self, Theme as LumisTheme};
use nishiki::Language;
use nishiki_bench::{Document, Tier, corpus};

const ROUND: Duration = Duration::from_millis(300);

type Colours = Vec<Vec<(usize, String)>>;

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

fn peak_rss_mib() -> f64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0.0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:")
            && let Some(kib) = rest.split_whitespace().next()
            && let Ok(value) = kib.parse::<u32>()
        {
            return f64::from(value) / 1024.0;
        }
    }
    0.0
}

fn lumis_language(language: Language) -> Option<LumisLang> {
    let name = match language {
        Language::Asm => "asm",
        Language::Astro => "astro",
        Language::C => "c",
        Language::CMake => "cmake",
        Language::CommonLisp => "commonlisp",
        Language::Cpp => "cpp",
        Language::CSharp => "csharp",
        Language::Css => "css",
        Language::Dart => "dart",
        Language::Diff => "diff",
        Language::Dockerfile => "dockerfile",
        Language::Elixir => "elixir",
        Language::Erb => "erb",
        Language::Go => "go",
        Language::GraphQl => "graphql",
        Language::Haskell => "haskell",
        Language::Hcl => "hcl",
        Language::Html | Language::HtmlDerivative => "html",
        Language::Ini => "ini",
        Language::Java => "java",
        Language::JavaScript | Language::Jsx => "javascript",
        Language::Jinja => "jinja",
        Language::Json | Language::Jsonc | Language::Jsonl => "json",
        Language::Julia => "julia",
        Language::Kotlin => "kotlin",
        Language::Latex | Language::Tex => "latex",
        Language::Lua => "lua",
        Language::Make => "make",
        Language::Markdown => "markdown",
        Language::Matlab => "matlab",
        Language::Mermaid => "mermaid",
        Language::Nix => "nix",
        Language::ObjectiveC | Language::ObjectiveCpp => "objc",
        Language::Pascal => "pascal",
        Language::Perl => "perl",
        Language::Php => "php",
        Language::PowerShell => "powershell",
        Language::Proto => "protobuf",
        Language::Python => "python",
        Language::R => "r",
        Language::Ruby => "ruby",
        Language::Rust => "rust",
        Language::Scala => "scala",
        Language::Scss => "scss",
        Language::Shell => "bash",
        Language::Sql => "sql",
        Language::Svelte => "svelte",
        Language::Swift => "swift",
        Language::Toml => "toml",
        Language::Tsx => "tsx",
        Language::TypeScript => "typescript",
        Language::Vue => "vue",
        Language::Xml => "xml",
        Language::Yaml => "yaml",
        Language::Zig => "zig",
        _ => return None,
    };
    name.parse().ok()
}

/// Maps a Tree-sitter highlight capture name to a `TextMate` scope for
/// Shiki's `github-dark` theme (fairness rule 2).
fn capture_to_tm_scope(capture: &str) -> Option<&'static str> {
    let mut name = capture;
    loop {
        let mapped = match name {
            "attribute" => Some("entity.other.attribute-name"),
            "comment" => Some("comment"),
            "constant" => Some("constant"),
            "constant.builtin" | "boolean" => Some("constant.language"),
            "constructor" | "function" | "function.method" => Some("entity.name.function"),
            "function.builtin" | "function.macro" | "macro" => Some("support.function"),
            "embedded" => Some("source"),
            "escape" | "string.escape" => Some("constant.character.escape"),
            "keyword" | "include" | "conditional" | "repeat" | "exception" | "storageclass" => {
                Some("keyword")
            }
            "keyword.operator" | "operator" => Some("keyword.operator"),
            "label" => Some("entity.name.label"),
            "module" | "namespace" => Some("entity.name.namespace"),
            "number" | "float" => Some("constant.numeric"),
            "property" | "field" => Some("variable.other.property"),
            "punctuation" => Some("punctuation"),
            "string" | "character" => Some("string"),
            "string.special" | "string.regexp" => Some("string.regexp"),
            "tag" => Some("entity.name.tag"),
            "type" => Some("entity.name.type"),
            "type.builtin" => Some("support.type"),
            "variable" => Some("variable"),
            "variable.builtin" => Some("variable.language"),
            "variable.parameter" => Some("variable.parameter"),
            _ => None,
        };
        if mapped.is_some() {
            return mapped;
        }
        name = name.rsplit_once('.')?.0;
    }
}

struct Ready {
    language: LumisLang,
    theme: LumisTheme,
    shiki_theme: nishiki::Theme,
    default: String,
}

impl Ready {
    fn new(language: Language) -> Option<Self> {
        let lang = lumis_language(language)?;
        let theme = themes::get("github_dark").ok()?;
        let shiki_theme = nishiki_themes::GITHUB_DARK.clone();
        let default = shiki_theme.defaults().foreground.to_string().to_lowercase();
        Some(Self {
            language: lang,
            theme,
            shiki_theme,
            default,
        })
    }

    fn run(&mut self, text: &str) -> usize {
        let mut count = 0_usize;
        let _ = highlight_iter(
            text,
            self.language,
            Some(self.theme.clone()),
            |_chunk, _lang, range, _scope, style| -> Result<(), Infallible> {
                count += 1;
                black_box((range, style));
                Ok(())
            },
        );
        count
    }

    fn colours(&mut self, text: &str) -> Colours {
        let mut per_byte = vec![self.default.clone(); text.len()];
        let _ = highlight_iter(
            text,
            self.language,
            Some(self.theme.clone()),
            |_chunk, _lang, range, scope, _style| -> Result<(), Infallible> {
                let colour = capture_to_tm_scope(scope).map_or_else(
                    || self.default.clone(),
                    |tm| {
                        self.shiki_theme
                            .style([tm])
                            .foreground
                            .to_string()
                            .to_lowercase()
                    },
                );
                for slot in per_byte.get_mut(range).into_iter().flatten() {
                    slot.clone_from(&colour);
                }
                Ok(())
            },
        );
        let mut colours = Vec::new();
        let mut offset = 0;
        for line in text.split('\n') {
            let content = line.strip_suffix('\r').unwrap_or(line);
            let mut spans: Vec<(usize, String)> = Vec::new();
            for (at, colour) in per_byte
                .get(offset..offset + content.len())
                .into_iter()
                .flatten()
                .enumerate()
            {
                match spans.last_mut() {
                    Some((end, last)) if last == colour => *end = at + 1,
                    _ => spans.push((at + 1, colour.clone())),
                }
            }
            colours.push(spans);
            offset += line.len() + 1;
        }
        if text.ends_with('\n') {
            colours.pop();
        }
        colours
    }
}

fn reference(name: &str) -> Option<Colours> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../target/compare/shiki/{name}.colors"));
    let text = std::fs::read_to_string(path).ok()?;
    let colours = text
        .lines()
        .map(|row| {
            row.split_whitespace()
                .filter_map(|span| {
                    let (end, colour) = span.split_once(':')?;
                    Some((end.parse().ok()?, colour.to_lowercase()))
                })
                .collect()
        })
        .collect();
    Some(colours)
}

fn per_byte(spans: &[(usize, String)], len: usize) -> Vec<&str> {
    let mut colours = vec![""; len];
    let mut start = 0;
    for (end, colour) in spans {
        let end = (*end).min(len);
        for slot in colours.get_mut(start..end).into_iter().flatten() {
            *slot = colour;
        }
        start = end.max(start);
    }
    colours
}

fn fidelity(text: &str, colours: &Colours, shiki: &Colours) -> f64 {
    let (mut same, mut total) = (0_u64, 0_u64);
    for (index, line) in text
        .lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .enumerate()
    {
        let theirs = per_byte(shiki.get(index).map_or(&[], Vec::as_slice), line.len());
        let ours = per_byte(colours.get(index).map_or(&[], Vec::as_slice), line.len());
        for (at, byte) in line.bytes().enumerate() {
            if byte == b' ' || byte == b'\t' {
                continue;
            }
            total += 1;
            if theirs[at] == ours[at] {
                same += 1;
            }
        }
    }
    if total == 0 {
        return 100.0;
    }
    f64::from(u32::try_from(same).unwrap_or(u32::MAX)) * 100.0
        / f64::from(u32::try_from(total).unwrap_or(u32::MAX))
}

fn sample(name: &str) -> Result<(), String> {
    let language = name
        .split('/')
        .next()
        .and_then(Language::from_name)
        .ok_or_else(|| format!("{name} is not a corpus path"))?;
    let text = std::fs::read_to_string(corpus_root().join(name))
        .map_err(|error| format!("{name}: {error}"))?;
    let start = Instant::now();
    let mut ready = Ready::new(language).ok_or_else(|| format!("lumis has no {name}"))?;
    let set_up = start.elapsed();
    ready.run(&text);
    let first = start.elapsed().saturating_sub(set_up);
    println!(
        "{} {} {}",
        set_up.as_secs_f64() * 1e3,
        first.as_secs_f64() * 1e3,
        peak_rss_mib()
    );
    Ok(())
}

fn cold_sample(name: &str) -> Result<(f64, f64, f64), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let output = Command::new(exe)
        .args(["--sample", name])
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut numbers = text.split_whitespace().map(str::parse::<f64>);
    match (numbers.next(), numbers.next(), numbers.next()) {
        (Some(Ok(setup)), Some(Ok(first)), Some(Ok(rss))) => Ok((setup, first, rss)),
        _ => Err(format!("unreadable sample: {text:?}")),
    }
}

fn join_f64(values: &[f64]) -> String {
    values
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn runner(args: &[String]) -> Result<(), String> {
    let (mut rounds, mut cold, mut tier) = (5_usize, 11_usize, Tier::Medium);
    let mut languages: Vec<Language> = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--rounds" => {
                rounds = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--rounds needs a number")?;
            }
            "--cold" => {
                cold = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--cold needs a number")?;
            }
            "--tier" => {
                let value = iter.next().ok_or("--tier needs a tier")?;
                tier = Tier::ALL
                    .into_iter()
                    .find(|t| t.name() == value)
                    .ok_or_else(|| format!("unknown tier {value:?}"))?;
            }
            "--tsv" => {}
            name => {
                languages.push(
                    Language::from_name(name)
                        .ok_or_else(|| format!("unknown language {name:?}"))?,
                );
            }
        }
    }
    let documents = corpus().map_err(|error| format!("cannot read bench/corpus: {error}"))?;
    let selected: Vec<&Document> = documents
        .iter()
        .filter(|doc| {
            doc.tier == tier && (languages.is_empty() || languages.contains(&doc.language))
        })
        .collect();
    println!("file\tengine\tsetup_ms\tfirst_ms\tmib_per_s\trss_mib\ttokens\tfidelity");
    for document in selected {
        let Some(mut ready) = Ready::new(document.language) else {
            continue;
        };
        let text = std::fs::read_to_string(corpus_root().join(&document.name))
            .map_err(|error| error.to_string())?;
        let bytes = f64::from(u32::try_from(text.len()).unwrap_or(u32::MAX));
        ready.run(&text);
        let mut speeds = Vec::with_capacity(rounds);
        for _ in 0..rounds {
            let start = Instant::now();
            let mut iterations = 0_u32;
            while start.elapsed() < ROUND {
                ready.run(&text);
                iterations += 1;
            }
            let seconds = start.elapsed().as_secs_f64();
            speeds.push(bytes * f64::from(iterations) / seconds / f64::from(1_u32 << 20));
        }
        let (mut setups, mut firsts, mut rss) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..cold {
            let (s, f, r) = cold_sample(&document.name)?;
            setups.push(s);
            firsts.push(f);
            rss.push(r);
        }
        let tokens = ready.run(&text);
        let score = reference(&document.name)
            .map(|shiki| fidelity(&text, &ready.colours(&text), &shiki))
            .map_or_else(|| "n/a".to_owned(), |s| s.to_string());
        println!(
            "{}\tlumis\t{}\t{}\t{}\t{}\t{tokens}\t{score}",
            document.name,
            join_f64(&setups),
            join_f64(&firsts),
            join_f64(&speeds),
            join_f64(&rss),
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [flag, name] if flag == "--sample" => sample(name),
        _ => runner(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
