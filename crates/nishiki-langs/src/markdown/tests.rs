mod blocks;
mod embedding;
mod feature_fences;
mod fence_lines;
mod fence_names;
mod fences;
mod frames;
mod front_matter;
#[cfg(feature = "lang-html-derivative")]
mod html;
mod nested_fences;
#[cfg(feature = "lang-objective-c")]
mod objective_c_fences;
#[cfg(feature = "lang-vue")]
mod vue_fences;
mod work_budget;

use crate::{Highlighter, Language, State};

/// Lexes `text` and returns, per line, each token's text with its scope stack.
fn lex(text: &str) -> Vec<Vec<(String, Vec<String>)>> {
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let mut tokens = Vec::new();
        let report = highlighter.line(line, &mut state, &mut tokens);
        assert!(report.is_complete(), "{line:?} reached a limit");
        let mut start = 0;
        let mut row = Vec::new();
        for token in &tokens {
            let mut scopes: Vec<String> = highlighter
                .scopes(token.stack())
                .map(ToString::to_string)
                .collect();
            scopes.reverse();
            row.push((line[start..token.end()].to_owned(), scopes));
            start = token.end();
        }
        assert_eq!(start, line.len(), "tokens must cover the line: {line:?}");
        lines.push(row);
    }
    lines
}

/// The innermost scope of the first token of `text` that reads `token`.
#[expect(clippy::panic, reason = "test helper fails on a missing token")]
fn scope_of(text: &str, token: &str) -> String {
    let lines = lex(text);
    let found = lines.iter().flatten().find(|(t, _)| t == token);
    let (_, scopes) = found.unwrap_or_else(|| panic!("no token {token:?} in {lines:?}"));
    scopes.last().cloned().unwrap_or_default()
}

/// The full scope stack of the first token of `text` that reads `token`.
#[expect(clippy::panic, reason = "test helper fails on a missing token")]
fn stack_of(text: &str, token: &str) -> Vec<String> {
    let lines = lex(text);
    let found = lines.iter().flatten().find(|(t, _)| t == token);
    let (_, scopes) = found.unwrap_or_else(|| panic!("no token {token:?} in {lines:?}"));
    scopes.clone()
}

#[test]
fn empty_line_passes_over_the_state() {
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let _ = highlighter.line("> quote", &mut state, &mut tokens);
    let before = state;
    tokens.clear();
    let _ = highlighter.line("", &mut state, &mut tokens);
    assert_eq!(tokens, []);
    assert_eq!(state, before);
}

#[test]
fn a_line_of_spaces_is_lexed() {
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let _ = highlighter.line("   ", &mut state, &mut tokens);
    assert_eq!(tokens.len(), 1);
}

#[test]
fn emphasis_and_code() {
    let text = "a *b* **c** `d` ~~e~~";
    assert_eq!(scope_of(text, "b"), "markup.italic.markdown");
    assert_eq!(scope_of(text, "c"), "markup.bold.markdown");
    assert_eq!(scope_of(text, "d"), "markup.inline.raw.string.markdown");
    assert_eq!(scope_of(text, "e"), "markup.strikethrough.markdown");
}

#[test]
fn a_delimiter_with_no_closer_is_text() {
    assert_eq!(scope_of("a *b", "a *b"), "meta.paragraph.markdown");
    assert_eq!(scope_of("**b **", "**b **"), "meta.paragraph.markdown");
}

#[test]
fn heading_with_closing_hashes() {
    let text = "## title ##";
    assert_eq!(scope_of(text, "title"), "entity.name.section.markdown");
    let tokens = lex(text);
    assert_eq!(tokens[0].last().map(|(t, _)| t.as_str()), Some("##"));
    assert_eq!(
        tokens[0]
            .last()
            .and_then(|(_, s)| s.last())
            .map(String::as_str),
        Some("punctuation.definition.heading.markdown")
    );
}

#[test]
fn a_heading_needs_a_blank_after_the_hashes() {
    assert_eq!(scope_of("#x", "#x"), "meta.paragraph.markdown");
    assert_eq!(
        scope_of("####### x", "####### x"),
        "meta.paragraph.markdown"
    );
}

#[test]
fn links_and_images() {
    let text = r#"[t](http://u "ti") ![a](b) <https://x.y> [r][s]"#;
    assert_eq!(scope_of(text, "t"), "string.other.link.title.markdown");
    assert_eq!(scope_of(text, "http://u"), "markup.underline.link.markdown");
    assert_eq!(
        scope_of(text, "ti"),
        "string.other.link.description.title.markdown"
    );
    assert_eq!(scope_of(text, "b"), "markup.underline.link.image.markdown");
    assert_eq!(
        scope_of(text, "https://x.y"),
        "markup.underline.link.markdown"
    );
    assert_eq!(
        scope_of(text, "s"),
        "constant.other.reference.link.markdown"
    );
}
