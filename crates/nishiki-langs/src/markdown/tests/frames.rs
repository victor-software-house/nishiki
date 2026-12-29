//! Kept and rebuilt frames give a line the same tokens.

use rstest::rstest;

use crate::{Highlighter, Language, State, Token};

/// Front matter, then a quoted Rust fence with an open comment.
const FRONT_MATTER_AND_QUOTED_FENCE: [&str; 8] = [
    "---",
    "a: 1",
    "b: [",
    "---",
    "> ```rust",
    "> /* c",
    "> */",
    "> ```",
];

/// What one highlighter gave lines it lexed in order.
struct LexedLines {
    highlighter: Highlighter<Language>,
    /// The state before each line, then the state after the last.
    states: Vec<State>,
    /// Each line's tokens, from the frames kept after the line before it.
    tokens: Vec<Vec<Token>>,
}

/// Lexes `lines` in order.
fn lex_in_order(lines: &[&str]) -> LexedLines {
    let mut highlighter = Highlighter::new(Language::Markdown);
    let mut state = State::default();
    let mut states = vec![state];
    let mut tokens = Vec::new();
    for line in lines {
        let mut kept = Vec::new();
        let _ = highlighter.line(line, &mut state, &mut kept);
        tokens.push(kept);
        states.push(state);
    }
    LexedLines {
        highlighter,
        states,
        tokens,
    }
}

impl LexedLines {
    /// Lexes `line` again from the state before line `index`, after another
    /// line moved the highlighter on.
    /// The frames are then rebuilt from the arena.
    /// It returns the line's tokens and the state after it.
    fn lex_again(&mut self, index: usize, line: &str) -> (Vec<Token>, State) {
        let _ = self
            .highlighter
            .line("other", &mut State::default(), &mut Vec::new());
        let mut state = self.states.get(index).copied().unwrap_or_default();
        let mut rebuilt = Vec::new();
        let _ = self.highlighter.line(line, &mut state, &mut rebuilt);
        (rebuilt, state)
    }
}

/// Each line gets the same tokens from two sources.
///
/// One is the frames kept after the line before it. The other is frames
/// rebuilt from the arena, after another line moved the highlighter on.
#[rstest]
#[case(1)]
#[case(2)]
#[case(3)]
#[case(4)]
#[case(5)]
#[case(6)]
#[case(7)]
fn a_line_lexes_the_same_from_kept_and_rebuilt_frames(#[case] index: usize) {
    let mut lexed = lex_in_order(&FRONT_MATTER_AND_QUOTED_FENCE);
    let line = FRONT_MATTER_AND_QUOTED_FENCE[index];
    let (rebuilt, _) = lexed.lex_again(index, line);
    assert_eq!(rebuilt, lexed.tokens[index], "{line:?}");
}

/// The lines of a C++ fence and, per line, each token's text with the scopes
/// Shiki 4.6.0 gives it below the fence's `text.html.markdown
/// markup.fenced_code.block.markdown`. On body lines they also sit below
/// `meta.embedded.block.cpp source.cpp`.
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

/// One lexed line: each token's text and its scopes, outermost first and
/// separated by spaces.
#[cfg(feature = "lang-cpp")]
type Row = Vec<(String, String)>;

/// The row that `tokens` give `line`.
#[cfg(feature = "lang-cpp")]
fn row(highlighter: &Highlighter<Language>, line: &str, tokens: &[Token]) -> Row {
    let mut start = 0;
    tokens
        .iter()
        .map(|token| {
            let mut scopes: Vec<String> = highlighter
                .scopes(token.stack())
                .map(str::to_owned)
                .collect();
            scopes.reverse();
            let text = line[start..token.end()].to_owned();
            start = token.end();
            (text, scopes.join(" "))
        })
        .collect()
}

/// The row Shiki gives line `index` of [`CPP_FENCE`].
/// A body line has `meta.embedded.block.cpp source.cpp`, both from the
/// fence's `contentName`, under one frame.
#[cfg(feature = "lang-cpp")]
fn shiki_row(index: usize) -> Row {
    const FENCE: &str = "text.html.markdown markup.fenced_code.block.markdown";
    const CPP: &str = "meta.embedded.block.cpp source.cpp";
    let &(line, tokens) = CPP_FENCE.get(index).unwrap_or(&("", &[]));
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
}

/// The lines of [`CPP_FENCE`], lexed in order.
#[cfg(feature = "lang-cpp")]
fn lex_cpp_fence() -> LexedLines {
    lex_in_order(&CPP_FENCE.map(|(line, _)| line))
}

/// A C++ fence's lines, lexed in order, have the scopes Shiki gives.
#[cfg(feature = "lang-cpp")]
#[rstest]
#[case::opening_fence(0)]
#[case::comment_opens(1)]
#[case::comment_closes(2)]
#[case::statement(3)]
#[case::closing_fence(4)]
fn a_cpp_fence_has_its_scopes_from_kept_frames(#[case] index: usize) {
    let lexed = lex_cpp_fence();
    let line = CPP_FENCE[index].0;
    assert_eq!(
        row(&lexed.highlighter, line, &lexed.tokens[index]),
        shiki_row(index),
        "{line:?}"
    );
}

/// A C++ fence's line, lexed again from its saved state with rebuilt frames,
/// has the scopes Shiki gives and ends in the same state.
#[cfg(feature = "lang-cpp")]
#[rstest]
#[case::comment_opens(1)]
#[case::comment_closes(2)]
#[case::statement(3)]
#[case::closing_fence(4)]
fn a_cpp_fence_has_its_scopes_from_rebuilt_frames(#[case] index: usize) {
    let mut lexed = lex_cpp_fence();
    let line = CPP_FENCE[index].0;
    let (rebuilt, state) = lexed.lex_again(index, line);
    assert_eq!(
        row(&lexed.highlighter, line, &rebuilt),
        shiki_row(index),
        "{line:?}"
    );
    assert_eq!(state, lexed.states[index + 1], "{line:?}");
}
