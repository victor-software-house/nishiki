use indoc::indoc;

use super::{Shut, Titles};

/// The first stop at or after `from` in `line`, found by a plain scan.
fn plain(line: &[u8], from: usize) -> usize {
    (from..line.len())
        .find(|&i| matches!(line[i], b')' | b'\n'))
        .unwrap_or(line.len())
}

/// A line whose stops are its `)`s and a line feed.
fn line_with_stops() -> &'static [u8] {
    indoc! {"
        ab)cd  ef)g
        hi)jk
    "}
    .trim_end()
    .as_bytes()
}

/// Asserts that one memo, asked from each start of `order` in turn, gives the
/// stop the plain scan gives.
fn assert_stops_as_the_plain_scan(order: &[usize]) {
    let line = line_with_stops();
    let text = (line.as_ptr().addr(), line.len(), line.len());
    let mut titles = Titles::default();
    for &from in order {
        let (stop, _) = titles.stop(text, Shut::Paren, from, |i| {
            line.get(i).is_none_or(|&b| matches!(b, b')' | b'\n'))
        });
        assert_eq!(stop, plain(line, from), "from {from} in {order:?}");
    }
}

#[test]
fn the_memo_stops_where_the_plain_scan_does_for_rising_starts() {
    let rising: Vec<usize> = (0..=line_with_stops().len()).collect();
    assert_stops_as_the_plain_scan(&rising);
}

#[test]
fn the_memo_stops_where_the_plain_scan_does_for_falling_starts() {
    let falling: Vec<usize> = (0..=line_with_stops().len()).rev().collect();
    assert_stops_as_the_plain_scan(&falling);
}

#[test]
fn the_memo_stops_where_the_plain_scan_does_for_starts_in_mixed_order() {
    assert_stops_as_the_plain_scan(&[5, 1, 9, 0, 14, 3, 12, 7, 17, 2]);
}

/// Rising starts on a line, with no stop before its end, and steps past
/// each position once in all.
#[test]
fn rising_starts_without_a_stop_step_past_each_position_once() {
    let line = [b'x'; 64];
    let text = (line.as_ptr().addr(), line.len(), line.len());
    let mut titles = Titles::default();
    let tested: usize = (0..line.len())
        .map(|from| titles.stop(text, Shut::Paren, from, |i| i == line.len()).1)
        .sum();
    assert_eq!(tested, line.len());
}
