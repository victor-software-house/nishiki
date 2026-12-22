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

/// Every line of up to `longest` bytes of `alphabet`, shorter lines first.
fn lines_of(alphabet: &[u8], longest: usize) -> Vec<Vec<u8>> {
    let mut lines = vec![Vec::new()];
    let mut last = vec![Vec::new()];
    for _ in 0..longest {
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
    lines
}

/// The memos the walk and the memo test read.
#[derive(Default)]
struct Memos {
    /// The memo of the walk's own runs.
    walk: Runs,
    /// The memo that is reset before each opener.
    fresh: Runs,
    /// The memo that the line's earlier openers filled.
    kept: Runs,
}

/// Asserts that the fresh memo and the kept one open `emphasis` at `p` where
/// the walk does.
fn assert_memos_agree_with_the_walk(cx: &Cx<'_>, memos: &mut Memos, p: usize, emphasis: Emphasis) {
    let expected = walked(cx, &mut memos.walk, p, emphasis);
    let case = format!(
        "{:?} at {p}, ending at {}, {emphasis:?}",
        String::from_utf8_lossy(cx.line),
        cx.end
    );
    memos.fresh.reset();
    let mut captures = Captures::new();
    let first = emphasis_open_after(
        cx,
        &mut memos.fresh,
        p,
        emphasis,
        &mut captures,
        SHORT_PLAIN_STEPS,
    );
    assert_eq!(first, expected, "fresh memo, {case}");
    let again = emphasis_open_after(
        cx,
        &mut memos.kept,
        p,
        emphasis,
        &mut captures,
        SHORT_PLAIN_STEPS,
    );
    assert_eq!(again, expected, "kept memo, {case}");
}

/// The memo gives the answer the walk without it gives.
/// The test covers every line of up to six of `*_a \` and a backtick.
/// It tries each position, each end of the text, and bold and italic.
/// It uses a fresh memo, and one that the line's earlier openers filled.
#[test]
fn the_memo_opens_emphasis_where_the_walk_does() {
    let mut memos = Memos::default();
    for line in &lines_of(b"*_a `\\", 6) {
        let facts = LineFacts::for_test(line.len());
        memos.kept.reset();
        for end in 1..=line.len() + 1 {
            for p in 0..line.len().min(end) {
                let cx = Cx {
                    line,
                    end,
                    anchor: None,
                    facts: &facts,
                };
                assert_memos_agree_with_the_walk(&cx, &mut memos, p, Emphasis::Bold);
                assert_memos_agree_with_the_walk(&cx, &mut memos, p, Emphasis::Italic);
            }
        }
    }
}
