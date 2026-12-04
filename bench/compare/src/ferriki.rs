//! ferriki, a synchronous `TextMate` syntax highlighter in Rust
//! (MIT OR Apache-2.0).

use std::fs;
use std::hint::black_box;
use std::path::Path;

use ferriki::{Highlighter, TokenizeOptions};
use nishiki::Language;
use nishiki_bench::github_dark_json;

use crate::engines::{Colours, Engine};

/// Ferriki highlighter loaded with Shiki's `github-dark` theme and the
/// repository's permissive Shiki `TextMate` JSON grammars.
pub struct Ferriki {
    highlighter: Highlighter,
    lang: String,
    options: TokenizeOptions,
}

impl Ferriki {
    pub fn new(language: Language) -> Option<Self> {
        let mut highlighter = Highlighter::builder().build().ok()?;
        let theme_json = github_dark_json().ok()?;
        highlighter.register_theme_json(&theme_json).ok()?;

        let grammar_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/engine/grammars");
        let target_id = language.id();
        let target_path = grammar_dir.join(format!("{target_id}.json"));
        if !target_path.is_file() {
            return None;
        }
        // Register the primary grammar first, plus any other permissive
        // grammars on disk so embedded languages resolve cleanly.
        let primary_raw = fs::read_to_string(&target_path).ok()?;
        highlighter.register_language_json(&primary_raw).ok()?;
        if let Ok(entries) = fs::read_dir(&grammar_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path == target_path || path.extension().and_then(|e| e.to_str()) != Some("json")
                {
                    continue;
                }
                if let Ok(raw) = fs::read_to_string(&path) {
                    let _ = highlighter.register_language_json(&raw);
                }
            }
        }
        let mut options = TokenizeOptions::default();
        options.time_limit_millis = 0;
        options.max_line_length = 0;
        let lang = target_id.to_owned();
        highlighter
            .highlight_with_options("", &lang, "github-dark", &options)
            .ok()?;
        Some(Self {
            highlighter,
            lang,
            options,
        })
    }
}

impl Engine for Ferriki {
    fn run(&mut self, text: &str) -> usize {
        match self.highlighter.highlight_with_options(
            text,
            &self.lang,
            "github-dark",
            &self.options,
        ) {
            Ok(result) => {
                let count = result.tokens.iter().map(Vec::len).sum();
                black_box(result);
                count
            }
            Err(_) => 0,
        }
    }

    fn colours(&mut self, text: &str) -> Colours {
        let Ok(result) =
            self.highlighter
                .highlight_with_options(text, &self.lang, "github-dark", &self.options)
        else {
            return Colours::new();
        };
        let default = result.foreground.to_lowercase();
        result
            .tokens
            .iter()
            .map(|line| {
                let mut end = 0;
                line.iter()
                    .map(|token| {
                        end += token.content.len();
                        let colour = token
                            .color
                            .as_deref()
                            .map_or_else(|| default.clone(), str::to_lowercase);
                        (end, colour)
                    })
                    .collect()
            })
            .collect()
    }
}
