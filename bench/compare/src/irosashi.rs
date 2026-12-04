//! irosashi, a `TextMate` syntax highlighter in Rust with embedded Shiki
//! grammars and VS Code themes (MIT).

use std::hint::black_box;

use irosashi::{CodeToTokensOptions, Highlighter};
use nishiki::Language;

use crate::engines::{Colours, Engine};

/// Embedded irosashi highlighter configured with line-length limits off
/// (fairness rule 4).
pub struct Irosashi {
    highlighter: Highlighter,
    options: CodeToTokensOptions,
}

impl Irosashi {
    pub fn new(language: Language) -> Option<Self> {
        let highlighter = Highlighter::builder().max_line_length(None).build().ok()?;
        let lang = language.id();
        if !highlighter.languages().iter().any(|known| known == lang) {
            return None;
        }
        let options = CodeToTokensOptions::new(lang, "github-dark");
        let probe = highlighter.code_to_tokens("", &options).ok()?;
        if !probe.diagnostics.is_empty() {
            return None;
        }
        Some(Self {
            highlighter,
            options,
        })
    }
}

impl Engine for Irosashi {
    fn run(&mut self, text: &str) -> usize {
        match self.highlighter.code_to_tokens(text, &self.options) {
            Ok(result) => {
                let count = result.lines.iter().map(|line| line.tokens.len()).sum();
                black_box(result);
                count
            }
            Err(_) => 0,
        }
    }

    fn colours(&mut self, text: &str) -> Colours {
        let Ok(result) = self.highlighter.code_to_tokens(text, &self.options) else {
            return Colours::new();
        };
        let default = result.fg_of(0).to_lowercase();
        result
            .lines
            .iter()
            .map(|line| {
                line.tokens
                    .iter()
                    .map(|token| {
                        let colour = token.style.color.map_or_else(
                            || default.clone(),
                            |id| result.color_in(0, id).to_lowercase(),
                        );
                        (token.end, colour)
                    })
                    .collect()
            })
            .collect()
    }
}
