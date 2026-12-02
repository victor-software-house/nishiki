use super::Runs;
use crate::markdown::captures::Captures;
use crate::markdown::inline::{code_span, strikethrough};
use crate::markdown::text::{Cx, LineFacts};

/// Every line of up to `max` bytes drawn from `alphabet`.
fn lines(alphabet: &[u8], max: usize) -> Vec<Vec<u8>> {
    let mut all = vec![Vec::new()];
    let mut last = vec![Vec::new()];
    for _ in 0..max {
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
        all.extend(last.iter().cloned());
    }
    all
}

/// The code span at `p`, found by the grammar's own scan.
/// It tries each opening length from the whole run down.
/// For each, it looks for the first later run of exactly that length.
fn code_scanned(cx: &Cx<'_>, p: usize) -> Option<(usize, usize, usize)> {
    let line_end = cx.end.min(cx.line.len());
    let open_end = cx.skip(p, |b| b == b'`');
    for open_len in (1..=open_end - p).rev() {
        let mut i = open_end;
        while i < line_end {
            if cx.line[i] == b'`' {
                let stop = cx.skip(i, |b| b == b'`').min(line_end);
                if stop - i == open_len {
                    return Some((open_len, i, stop));
                }
                i = stop;
            } else {
                i += 1;
            }
        }
    }
    None
}

/// The strikethrough at `p`, found by the grammar's own scan.
/// It tries each opening length from the whole run down to two.
/// For each, it looks for the first later unescaped run of exactly that
/// length. That run closes unless `_` comes before it and a word after it.
fn strike_scanned(cx: &Cx<'_>, p: usize) -> Option<(usize, usize, usize)> {
    if cx.before(p) == Some(b'\\') {
        return None;
    }
    let line_end = cx.end.min(cx.line.len());
    let run_end = cx.skip(p, |b| b == b'~');
    for open_len in (2..=run_end - p).rev() {
        let open_end = p + open_len;
        if cx.get(open_end) == Some(b'_')
            && open_end >= 3
            && cx.get(open_end - 1) == Some(b'~')
            && cx.get(open_end - 2) == Some(b'~')
            && cx.word_before(open_end - 2)
        {
            continue;
        }
        let mut i = run_end;
        while i < line_end {
            if cx.line[i] != b'~' {
                i += 1;
                continue;
            }
            let stop = cx.skip(i, |b| b == b'~').min(line_end);
            let start = i;
            i = stop;
            if stop - start != open_len || cx.before(start) == Some(b'\\') {
                continue;
            }
            if cx.before(start) == Some(b'_') && cx.word_at(stop) {
                break;
            }
            return Some((open_len, start, stop));
        }
    }
    None
}

/// The strikethrough at `p`, found by the rule, as its spans.
fn strike_found(cx: &Cx<'_>, runs: &mut Runs, p: usize) -> Option<(usize, usize, usize)> {
    let mut captures = Captures::new();
    let end = strikethrough(cx, runs, p, &mut captures)?;
    let group = |index: usize| {
        captures
            .iter()
            .find_map(|(group, span)| (group == index).then_some(span))
    };
    let (_, open_end) = group(1)?;
    let (close, _) = group(3)?;
    Some((open_end - p, close, end))
}

/// The rule finds the span the scan finds.
/// The test covers each line, each delimiter in it and each end of its
/// text.
/// It uses a fresh table, which takes the first scan.
/// It also uses a table that the line's earlier spans built.
fn check(
    alphabet: &[u8],
    max: usize,
    delim: u8,
    found: impl Fn(&Cx<'_>, &mut Runs, usize) -> Option<(usize, usize, usize)>,
    scanned: impl Fn(&Cx<'_>, usize) -> Option<(usize, usize, usize)>,
) {
    let mut fresh = Runs::default();
    let mut kept = Runs::default();
    for line in lines(alphabet, max) {
        let facts = LineFacts::for_test(line.len());
        kept.reset();
        for end in 1..=line.len() + 1 {
            for p in (0..line.len().min(end)).filter(|&p| line[p] == delim) {
                let cx = Cx {
                    line: &line,
                    end,
                    anchor: None,
                    facts: &facts,
                };
                let expected = scanned(&cx, p);
                let case = format!(
                    "{:?} at {p}, ending at {end}",
                    String::from_utf8_lossy(&line)
                );
                fresh.reset();
                assert_eq!(found(&cx, &mut fresh, p), expected, "first scan, {case}");
                assert_eq!(found(&cx, &mut kept, p), expected, "kept table, {case}");
            }
        }
    }
}

/// A highlighter that never needs the tables pays one pointer for them.
#[test]
fn the_tables_cost_one_pointer_until_used() {
    assert_eq!(size_of::<Runs>(), size_of::<usize>());
}

#[test]
fn code_spans_close_where_a_scan_closes_them() {
    check(
        b"`a",
        10,
        b'`',
        |cx, runs, p| code_span(cx, runs, p).map(|span| (span.open_len, span.close, span.end)),
        code_scanned,
    );
}

#[test]
fn strikethroughs_close_where_a_scan_closes_them() {
    check(b"~a_\\", 7, b'~', strike_found, strike_scanned);
}
