//! A highlighter's scope stacks against Shiki's, byte by byte.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::Line;
use crate::{Highlighter, Limit, Stack, State, Syntax};

/// The first byte whose scope stack differs from Shiki's.
pub(super) struct Difference {
    /// The line, from 1.
    pub(super) line: usize,
    /// The byte in the line, from 1.
    pub(super) column: usize,
    pub(super) expected: String,
    pub(super) actual: String,
}

/// What lexing a fixture's lines found against Shiki's stacks.
pub(super) struct Comparison {
    /// The non-whitespace bytes compared.
    pub(super) checked: usize,
    /// How many of them differ.
    pub(super) missed: usize,
    /// A message for each of the first few lines that differ.
    pub(super) message: String,
    pub(super) first: Option<Difference>,
    /// Every limit a line reached.
    pub(super) reached: Vec<Limit>,
}

/// Lexes `lines` with `highlighter` and compares each non-whitespace byte
/// with Shiki's stack.
/// A line that `skip` marks is lexed but not compared.
pub(super) fn compare<S: Syntax>(
    highlighter: &mut Highlighter<S>,
    lines: &[Line],
    skip: &[bool],
) -> Comparison {
    let mut state = State::default();
    let mut names: HashMap<u32, String> = HashMap::new();
    let (mut checked, mut missed) = (0, 0);
    let mut message = String::new();
    let mut shown = 0;
    let mut first = None;
    let mut reached: Vec<Limit> = Vec::new();
    for (number, line) in lines.iter().enumerate() {
        let mut out = Vec::new();
        let report = highlighter.line(&line.text, &mut state, &mut out);
        for limit in report.limits() {
            if !reached.contains(&limit) {
                reached.push(limit);
            }
        }
        let mut actual: Vec<u32> = Vec::new();
        let mut start = 0;
        for token in &out {
            actual.extend((start..token.end()).map(|_| token.stack().raw()));
            start = token.end();
        }
        if skip.get(number).copied().unwrap_or(false) {
            continue;
        }
        let mut line_missed = 0;
        for (column, byte) in line.text.bytes().enumerate() {
            if byte.is_ascii_whitespace() {
                continue;
            }
            checked += 1;
            let expected = line.stacks.get(column).map_or("", String::as_str);
            let got = match actual.get(column) {
                Some(&stack) => names.entry(stack).or_insert_with(|| {
                    let mut scopes: Vec<&str> =
                        highlighter.scopes(Stack::from_raw(stack)).collect();
                    scopes.reverse();
                    scopes.join(" ")
                }),
                None => "",
            };
            if expected != got {
                missed += 1;
                line_missed += 1;
                if first.is_none() {
                    first = Some(Difference {
                        line: number + 1,
                        column: column + 1,
                        expected: expected.to_owned(),
                        actual: String::from(got),
                    });
                }
                if line_missed == 1 && shown < 8 {
                    shown += 1;
                    message.push('\n');
                    let _ = write!(
                        message,
                        "  line {} col {}: {:?}",
                        number + 1,
                        column + 1,
                        line.text
                    );
                    message.push('\n');
                    let _ = write!(message, "    expected {expected}");
                    message.push('\n');
                    let _ = write!(message, "    actual   {got}");
                }
            }
        }
    }
    Comparison {
        checked,
        missed,
        message,
        first,
        reached,
    }
}
