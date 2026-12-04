//! Lexed rows cut to each token's innermost scope: what a theme colours.

use super::rows::Row;

/// One lexed line with each token cut to its innermost scope, neighbouring
/// tokens of the same scope merged.
pub(crate) type LeafRow = Vec<(String, String)>;

/// `rows` with each token cut to its innermost scope and neighbouring tokens
/// of the same innermost scope merged into one.
pub(crate) fn merge_by_leaf(rows: Vec<Row>) -> Vec<LeafRow> {
    rows.into_iter()
        .map(|row| {
            let mut merged = LeafRow::new();
            for (text, mut scopes) in row {
                let leaf = scopes.pop().unwrap_or_default();
                match merged.last_mut() {
                    Some((last, scope)) if *scope == leaf => last.push_str(&text),
                    _ => merged.push((text, leaf)),
                }
            }
            merged
        })
        .collect()
}

/// A [`LeafRow`] from `(text, innermost scope)` pairs, to compare a lexed one
/// with.
#[cfg(any(
    feature = "lang-dockerfile",
    feature = "lang-ini",
    feature = "lang-xml"
))]
pub(crate) fn leaf_row(parts: &[(&str, &str)]) -> LeafRow {
    parts
        .iter()
        .map(|&(text, scope)| (text.to_owned(), scope.to_owned()))
        .collect()
}

/// The innermost scope of the merged token in `row` whose text is `token`.
#[cfg(feature = "_test-leaves")]
pub(crate) fn leaf_in(row: &LeafRow, token: &str) -> String {
    row.iter()
        .find(|(text, _)| text == token)
        .unwrap_or_else(|| panic!("no token {token:?} in {row:?}"))
        .1
        .clone()
}

/// Lexes one `line` with `highlighter` and `state` into merged
/// `(text, innermost_scope)` pairs.
#[cfg(any(feature = "lang-graphql", feature = "lang-ruby"))]
pub(crate) fn lex_line(
    highlighter: &mut crate::Highlighter<crate::Language>,
    state: &mut crate::State,
    line: &str,
) -> LeafRow {
    let mut tokens = Vec::new();
    let report = highlighter.line(line, state, &mut tokens);
    assert!(report.is_complete(), "{line:?} reached a limit");
    let mut start = 0;
    let mut row = LeafRow::new();
    for token in &tokens {
        let innermost = highlighter
            .scopes(token.stack())
            .next()
            .unwrap_or_default()
            .to_owned();
        let text = &line[start..token.end()];
        match row.last_mut() {
            Some((last, scope)) if *scope == innermost => last.push_str(text),
            _ => row.push((text.to_owned(), innermost)),
        }
        start = token.end();
    }
    assert_eq!(start, line.len(), "the tokens cover the line {line:?}");
    row
}
