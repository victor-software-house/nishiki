//! ANSI terminal rendering for `nishiki-wasm` and its sandbox CLI.

use std::collections::HashMap;

use nishiki::{
    AnsiBackground, AnsiOptions, AnsiRenderer, ColorDepth, Grammar, Grammars, Highlighter,
    Language, LineEndReset, Theme, grammars,
};
use serde::{Deserialize, Serialize};

use crate::highlight::{DetectRequest, detect, resolve_theme};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnsiRequest {
    pub(crate) code: String,
    pub(crate) language: String,
    pub(crate) theme: String,
    pub(crate) depth: String,
    pub(crate) filename: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnsiResponse {
    pub(crate) resolved_language: String,
    pub(crate) ansi: String,
    pub(crate) lines: usize,
}

pub(crate) fn render_ansi(
    req: &AnsiRequest,
    custom_themes: &HashMap<String, Theme>,
    custom_grammars: &HashMap<String, Grammar>,
) -> AnsiResponse {
    let (_, theme) = resolve_theme(&req.theme, custom_themes);
    let depth = match req.depth.as_str() {
        "16" | "ansi16" => ColorDepth::Ansi16,
        "256" | "ansi256" => ColorDepth::Ansi256,
        _ => ColorDepth::TrueColor,
    };
    let mut renderer = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(depth)
            .background(AnsiBackground::None)
            .line_end_reset(LineEndReset::Reset)
            .build(),
    );

    let requested = if req.language.eq_ignore_ascii_case("auto") {
        detect(&DetectRequest {
            filename: req.filename.clone(),
            text: req.code.clone(),
        })
        .map_or_else(|| "markdown".to_owned(), |d| d.language)
    } else {
        req.language.clone()
    };

    let mut ansi = String::with_capacity(req.code.len().saturating_mul(2));
    let resolved_language = if let Some(&grammar) = custom_grammars.get(&requested) {
        let set = Grammars::new();
        if let Ok(mut hl) = Highlighter::for_grammar(grammar, &set) {
            renderer.highlight_with_highlighter_into(&req.code, &mut hl, &theme, &mut ansi);
            requested
        } else {
            ansi.push_str(&req.code);
            "plain".to_owned()
        }
    } else if let Some(lang) = Language::from_name(&requested) {
        renderer.highlight_into(&req.code, lang, &theme, &mut ansi);
        lang.id().to_owned()
    } else if let Some((grammar, set)) = grammars::load(&requested)
        && let Ok(mut hl) = Highlighter::for_grammar(grammar, &set)
    {
        renderer.highlight_with_highlighter_into(&req.code, &mut hl, &theme, &mut ansi);
        requested
    } else {
        ansi.push_str(&req.code);
        "plain".to_owned()
    };

    let lines = req.code.lines().count().max(1);
    AnsiResponse {
        resolved_language,
        ansi,
        lines,
    }
}
