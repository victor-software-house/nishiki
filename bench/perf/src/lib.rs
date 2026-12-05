//! Shared oracle fixture loader for `nishiki-perf`.

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::{env, fs};

use nishiki::{Highlighter, Language, State, Theme, Token};

/// Loaded oracle fixtures and theme for one language.
#[derive(Debug)]
pub struct Corpus {
    /// Target language.
    pub language: Language,
    /// Parsed `github-dark` theme.
    pub theme: Theme,
    /// Document lines stripped of the `L ` oracle prefix.
    pub documents: Vec<Vec<String>>,
}

fn repo_root() -> PathBuf {
    if let Ok(cwd) = env::current_dir() {
        for candidate in cwd.ancestors() {
            if candidate.join("tests/oracle").is_dir() {
                return candidate.to_path_buf();
            }
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Discovers every language directory under `tests/oracle/` with `.txt`
/// fixtures, sorted lexicographically so new languages enter automatically.
///
/// # Panics
///
/// Panics if `tests/oracle/` cannot be read.
#[must_use]
pub fn oracle_languages() -> Vec<String> {
    let oracle_dir = repo_root().join("tests/oracle");
    let mut languages = Vec::new();
    let entries = fs::read_dir(&oracle_dir)
        .unwrap_or_else(|err| panic!("cannot list {}: {err}", oracle_dir.display()));
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if Language::from_name(name).is_none() {
            continue;
        }
        let has_txt = fs::read_dir(&path).is_ok_and(|mut dir| {
            dir.any(|f| f.is_ok_and(|item| item.path().extension().is_some_and(|ext| ext == "txt")))
        });
        if has_txt {
            languages.push(name.to_owned());
        }
    }
    languages.sort();
    languages
}

/// Loads all oracle fixtures for `name` and runs one warmup pass so one-time
/// grammar tables are already built before the measured pass.
///
/// # Panics
///
/// Panics if `name` is unknown or its oracle fixtures or theme cannot be read.
#[expect(
    clippy::needless_pass_by_value,
    reason = "gungraun #[benches::all] setup functions receive owned arguments by value"
)]
#[must_use]
pub fn load_warm(name: String) -> Corpus {
    let Some(language) = Language::from_name(&name) else {
        panic!("unknown language {name:?}");
    };
    let root = repo_root();
    let theme_path = root.join("tests/oracle/themes/github-dark.json");
    let theme_json = fs::read_to_string(&theme_path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", theme_path.display()));
    let theme = Theme::from_json(&theme_json)
        .unwrap_or_else(|err| panic!("github-dark does not load: {err}"));

    let fixture_dir = root.join("tests/oracle").join(&name);
    let mut files: Vec<PathBuf> = fs::read_dir(&fixture_dir)
        .unwrap_or_else(|err| panic!("cannot list {}: {err}", fixture_dir.display()))
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .collect();
    files.sort();

    let mut documents = Vec::with_capacity(files.len());
    for file in &files {
        let text = fs::read_to_string(file)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", file.display()));
        let lines: Vec<String> = text
            .lines()
            .filter_map(|record| record.strip_prefix("L ").map(str::to_owned))
            .collect();
        documents.push(lines);
    }

    let corpus = Corpus {
        language,
        theme,
        documents,
    };
    let mut warmup_tokens = Vec::new();
    colour_all(&corpus, &mut warmup_tokens);
    black_box(&warmup_tokens);
    corpus
}

/// Lexes every document's lines from a fresh highlighter.
#[must_use]
pub fn lex_all(corpus: &Corpus) -> usize {
    let mut tokens = Vec::new();
    let mut total = 0_usize;
    for lines in &corpus.documents {
        let mut highlighter = Highlighter::new(corpus.language);
        let mut state = State::default();
        for line in lines {
            tokens.clear();
            let report = highlighter.line(line, &mut state, &mut tokens);
            black_box(&report);
            total = total.saturating_add(tokens.len());
        }
    }
    black_box(total)
}

/// Lexes and styles every document's tokens with `github-dark`.
pub fn colour_all(corpus: &Corpus, tokens: &mut Vec<Token>) -> usize {
    let mut total = 0_usize;
    for lines in &corpus.documents {
        let mut highlighter = Highlighter::new(corpus.language);
        let mut state = State::default();
        for line in lines {
            tokens.clear();
            let report = highlighter.line(line, &mut state, tokens);
            black_box(&report);
            for token in tokens.iter() {
                black_box(highlighter.style(&corpus.theme, token.stack()));
                total = total.saturating_add(1);
            }
        }
    }
    black_box(total)
}
