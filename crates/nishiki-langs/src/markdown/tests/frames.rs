//! Kept and rebuilt frames give a line the same tokens.

use crate::{Highlighter, Language, State};

/// Each line gets the same tokens from two sources.
///
/// One is the frames kept after the line before it. The other is frames
/// rebuilt from the arena, after another line moved the highlighter on.
#[test]
fn a_line_lexes_the_same_from_kept_and_rebuilt_frames() {
    let lines = [
        "---",
        "a: 1",
        "b: [",
        "---",
        "> ```rust",
        "> /* c",
        "> */",
        "> ```",
    ];
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut kept = Vec::new();
    let mut states = Vec::new();
    for line in lines {
        states.push(state);
        let mut tokens = Vec::new();
        let _ = highlighter.line(line, &mut state, &mut tokens);
        kept.push(tokens);
    }
    for (index, line) in lines.iter().enumerate().skip(1) {
        let _ = highlighter.line("other", &mut State::default(), &mut Vec::new());
        let mut from = states[index];
        let mut rebuilt = Vec::new();
        let _ = highlighter.line(line, &mut from, &mut rebuilt);
        assert_eq!(rebuilt, kept[index], "{line:?}");
    }
}

/// The lines of `a_cpp_fence_keeps_its_scopes_from_kept_and_rebuilt_frames`
/// and, per line, each token's text with the scopes Shiki 4.6.0 gives it
/// below the fence's `text.html.markdown markup.fenced_code.block.markdown`.
/// On body lines they also sit below `meta.embedded.block.cpp source.cpp`.
#[cfg(feature = "lang-cpp")]
const CPP_FENCE: [(&str, &[(&str, &str)]); 5] = [
    (
        "```cpp",
        &[
            ("```", "punctuation.definition.markdown"),
            ("cpp", "fenced_code.block.language.markdown"),
        ],
    ),
    (
        "int a = 1; /* one",
        &[
            (
                "int",
                "storage.type.primitive.cpp storage.type.built-in.primitive.cpp",
            ),
            (" ", ""),
            ("a", "variable.lower-case.cpp variable.other.unknown.a.cpp"),
            (" ", ""),
            ("=", "keyword.operator.assignment.cpp"),
            (" ", ""),
            ("1", "constant.numeric.decimal.cpp"),
            (";", "punctuation.terminator.statement.cpp"),
            (" ", "comment.block.cpp"),
            (
                "/*",
                "comment.block.cpp punctuation.definition.comment.begin.cpp",
            ),
            (" one", "comment.block.cpp"),
        ],
    ),
    (
        "two */ int b;",
        &[
            ("two ", "comment.block.cpp"),
            (
                "*/",
                "comment.block.cpp punctuation.definition.comment.end.cpp",
            ),
            (" ", ""),
            (
                "int",
                "storage.type.primitive.cpp storage.type.built-in.primitive.cpp",
            ),
            (" ", ""),
            ("b", "variable.lower-case.cpp variable.other.unknown.b.cpp"),
            (";", "punctuation.terminator.statement.cpp"),
        ],
    ),
    (
        "return a;",
        &[
            ("return", "keyword.control.return.cpp"),
            (" ", ""),
            ("a", "variable.lower-case.cpp variable.other.unknown.a.cpp"),
            (";", "punctuation.terminator.statement.cpp"),
        ],
    ),
    ("```", &[("```", "punctuation.definition.markdown")]),
];

/// A C++ fence's lines, lexed in order and again from each saved state after
/// another line moved the highlighter on.
/// The frames are then rebuilt from the arena.
/// They give the scopes Shiki gives, with `meta.embedded.block.cpp
/// source.cpp`, both from the fence's `contentName`, under one frame.
#[cfg(feature = "lang-cpp")]
#[test]
fn a_cpp_fence_keeps_its_scopes_from_kept_and_rebuilt_frames() {
    const FENCE: &str = "text.html.markdown markup.fenced_code.block.markdown";
    const CPP: &str = "meta.embedded.block.cpp source.cpp";
    let row = |highlighter: &Highlighter<Language>, line: &str, tokens: &[crate::Token]| {
        let mut start = 0;
        tokens
            .iter()
            .map(|token| {
                let mut scopes: Vec<String> = highlighter
                    .scopes(token.stack())
                    .map(ToString::to_string)
                    .collect();
                scopes.reverse();
                let text = line[start..token.end()].to_owned();
                start = token.end();
                (text, scopes.join(" "))
            })
            .collect::<Vec<_>>()
    };
    let want = |index: usize| -> Vec<(String, String)> {
        let (line, tokens) = CPP_FENCE[index];
        let below: &[&str] = if line.starts_with("```") { &[FENCE] } else { &[FENCE, CPP] };
        tokens
            .iter()
            .map(|&(text, rest)| {
                let scopes: Vec<&str> = below
                    .iter()
                    .copied()
                    .chain(Some(rest).filter(|rest| !rest.is_empty()))
                    .collect();
                (text.to_owned(), scopes.join(" "))
            })
            .collect()
    };
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut states = Vec::new();
    for (index, &(line, _)) in CPP_FENCE.iter().enumerate() {
        states.push(state);
        let mut tokens = Vec::new();
        let _ = highlighter.line(line, &mut state, &mut tokens);
        assert_eq!(
            row(&highlighter, line, &tokens),
            want(index),
            "kept: {line:?}"
        );
    }
    states.push(state);
    for (index, &(line, _)) in CPP_FENCE.iter().enumerate().skip(1) {
        let _ = highlighter.line("other", &mut State::default(), &mut Vec::new());
        let mut from = states[index];
        let mut tokens = Vec::new();
        let _ = highlighter.line(line, &mut from, &mut tokens);
        assert_eq!(
            row(&highlighter, line, &tokens),
            want(index),
            "rebuilt: {line:?}"
        );
        assert_eq!(from, states[index + 1], "rebuilt: {line:?}");
    }
}
