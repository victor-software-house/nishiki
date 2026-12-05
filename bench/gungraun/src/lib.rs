//! Shared oracle fixture loader for the Gungraun vs Callgrind comparison.

use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};

use nishiki::{Highlighter, Language, State, Theme, Token};

/// Loaded oracle fixtures and theme for one language.
#[derive(Debug)]
pub struct Corpus {
    /// The target language.
    pub language: Language,
    /// The parsed `github-dark` theme.
    pub theme: Theme,
    /// Document lines stripped of the `L ` oracle prefix.
    pub documents: Vec<Vec<String>>,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Loads all oracle fixtures for `name` and runs one warmup colour pass so
/// one-time grammar tables are already built before the measured pass,
/// matching `examples/lex.rs`'s `first_pass` before `measured` and `colour_pass`.
///
/// # Panics
///
/// Panics if `name` is unknown or its oracle fixtures or theme cannot be read.
#[must_use]
pub fn load_warm(name: &str) -> Corpus {
    let Some(language) = Language::from_name(name) else {
        panic!("unknown language {name:?}");
    };
    let root = repo_root();
    let theme_path = root.join("tests/oracle/themes/github-dark.json");
    let theme_json = fs::read_to_string(&theme_path)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", theme_path.display()));
    let theme = Theme::from_json(&theme_json)
        .unwrap_or_else(|err| panic!("github-dark does not load: {err}"));

    let fixture_dir = root.join("tests/oracle").join(name);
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

/// Lexes every document's lines from a fresh highlighter, matching
/// `examples/lex.rs::lex`.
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

/// Lexes and styles every document's tokens with `github-dark`, matching
/// `examples/lex.rs::colour`.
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
