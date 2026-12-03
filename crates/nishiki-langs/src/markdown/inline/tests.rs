use super::{Emphasis, emphasis_atom, emphasis_open_after};
use crate::markdown::captures::Captures;
use crate::markdown::runs::Runs;
use crate::markdown::text::{Cx, LineFacts};

/// The opening delimiter's end at `p`, found by the walk without a memo.
fn walked(cx: &Cx<'_>, runs: &mut Runs, p: usize, emphasis: Emphasis) -> Option<usize> {
    let (mark, len) = super::delimiter(cx, p, emphasis)?;
    let start = p + len;
    if !cx.non_space_at(start) {
        return None;
    }
    let mut q = start;
    while let Some(next) = emphasis_atom(cx, runs, q, mark, len, emphasis) {
        if next == q {
            break;
        }
        q = next;
    }
    let closes = q > start
        && cx.non_space_before(q)
        && (0..len).all(|k| cx.get(q + k) == Some(mark))
        && (mark == b'*' || !cx.word_at(q + len));
    closes.then_some(start)
}

/// The plain steps the memo test takes, few enough that six-byte lines
/// reach the memo.
const SHORT_PLAIN_STEPS: usize = 2;

/// The memo gives the answer the walk without it gives.
/// The test covers every line of up to six of `*_a \` and a backtick.
/// It tries each position, each end of the text, and bold and italic.
/// It uses a fresh memo, and one that the line's earlier openers filled.
#[test]
fn the_memo_opens_emphasis_where_the_walk_does() {
    let alphabet = b"*_a `\\";
    let mut lines = vec![Vec::new()];
    let mut last = vec![Vec::new()];
    for _ in 0..6 {
        last = last
            .iter()
            .flat_map(|line: &Vec<u8>| {
                alphabet.iter().map(move |&b| {
                    let mut longer = line.clone();
                    longer.push(b);
                    longer
                })
            })
            .collect();
        lines.extend(last.iter().cloned());
    }
    let mut runs = Runs::default();
    let mut fresh = Runs::default();
    let mut kept = Runs::default();
    for line in &lines {
        let facts = LineFacts::for_test(line.len());
        kept.reset();
        for end in 1..=line.len() + 1 {
            for p in 0..line.len().min(end) {
                for emphasis in [Emphasis::Bold, Emphasis::Italic] {
                    let cx = Cx {
                        line,
                        end,
                        anchor: None,
                        facts: &facts,
                    };
                    let expected = walked(&cx, &mut runs, p, emphasis);
                    let case = format!(
                        "{:?} at {p}, ending at {end}, {emphasis:?}",
                        String::from_utf8_lossy(line)
                    );
                    fresh.reset();
                    let mut captures = Captures::new();
                    let first = emphasis_open_after(
                        &cx,
                        &mut fresh,
                        p,
                        emphasis,
                        &mut captures,
                        SHORT_PLAIN_STEPS,
                    );
                    assert_eq!(first, expected, "fresh memo, {case}");
                    let again = emphasis_open_after(
                        &cx,
                        &mut kept,
                        p,
                        emphasis,
                        &mut captures,
                        SHORT_PLAIN_STEPS,
                    );
                    assert_eq!(again, expected, "kept memo, {case}");
                }
            }
        }
    }
}
