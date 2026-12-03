//! Reference links, reference images and autolinks.

use super::super::captures::Captures;
use super::super::text::Cx;
use super::links::label;

/// `(!\[)(label)(]) ?(\[)(.*?)(])`
pub(crate) fn image_reference(cx: &Cx<'_>, p: usize, captures: &mut Captures) -> Option<usize> {
    if !cx.starts(p, b"![") {
        return None;
    }
    let close = label(cx, p + 1)?;
    let mut i = close + 1;
    if cx.get(i) == Some(b' ') {
        i += 1;
    }
    if cx.get(i) != Some(b'[') {
        return None;
    }
    let end = (i + 1..cx.end)
        .take_while(|&k| cx.get(k) != Some(b'\n'))
        .find(|&k| cx.get(k) == Some(b']'))?;
    captures.set(1, p, p + 2);
    if close > p + 2 {
        captures.set(2, p + 2, close);
    }
    captures.set(4, close, close + 1);
    captures.set(5, i, i + 1);
    if end > i + 1 {
        captures.set(6, i + 1, end);
    }
    captures.set(7, end, end + 1);
    Some(end + 1)
}

/// `(<)((?:mailto:)?[!#-'*+\--9=?A-Z^-~]+@[-0-9A-Za-z]+(?:\.[-0-9A-Za-z]+)*
/// )(>)`
pub(crate) fn link_email(cx: &Cx<'_>, p: usize, captures: &mut Captures) -> Option<usize> {
    if cx.get(p) != Some(b'<') {
        return None;
    }
    let mut i = p + 1;
    if cx.starts(i, b"mailto:") {
        i += 7;
    }
    let is_local = |b: u8| {
        matches!(
            b,
            b'!' | b'#'..=b'\'' | b'*' | b'+' | b'-'..=b'9' | b'=' | b'?' | b'A'..=b'Z'
                | b'^'..=b'~'
        )
    };
    let local = cx.skip(i, is_local);
    if local == i || cx.get(local) != Some(b'@') {
        return None;
    }
    let is_label = |b: u8| b == b'-' || b.is_ascii_alphanumeric();
    let mut end = cx.skip(local + 1, is_label);
    if end == local + 1 {
        return None;
    }
    while cx.get(end) == Some(b'.') {
        let next = cx.skip(end + 1, is_label);
        if next == end + 1 {
            break;
        }
        end = next;
    }
    if cx.get(end) != Some(b'>') {
        return None;
    }
    captures.set(1, p, p + 1);
    captures.set(2, p + 1, end);
    Some(end + 1)
}

/// `(<)((?:https?|ftp)://.*?)(>)`
pub(crate) fn link_internet(cx: &Cx<'_>, p: usize, captures: &mut Captures) -> Option<usize> {
    if cx.get(p) != Some(b'<') {
        return None;
    }
    let i = p + 1;
    let scheme = if cx.starts(i, b"https") {
        5
    } else if cx.starts(i, b"http") {
        4
    } else if cx.starts(i, b"ftp") {
        3
    } else {
        return None;
    };
    if !cx.starts(i + scheme, b"://") {
        return None;
    }
    let end = (i + scheme + 3..cx.end)
        .take_while(|&k| cx.get(k) != Some(b'\n'))
        .find(|&k| cx.get(k) == Some(b'>'))?;
    captures.set(1, p, p + 1);
    captures.set(2, p + 1, end);
    captures.set(3, end, end + 1);
    Some(end + 1)
}

/// `(?<![]\\])`: no `]` or backslash before `p`.
fn not_after_bracket(cx: &Cx<'_>, p: usize) -> bool {
    !matches!(cx.before(p), Some(b']' | b'\\'))
}

/// `(?<![]\\])(\[)(label)(])(\[)([^]]*+)(])`
pub(crate) fn link_reference(cx: &Cx<'_>, p: usize, captures: &mut Captures) -> Option<usize> {
    if cx.get(p) != Some(b'[') || !not_after_bracket(cx, p) {
        return None;
    }
    let close = label(cx, p)?;
    if cx.get(close + 1) != Some(b'[') {
        return None;
    }
    let end = (close + 2..cx.end).find(|&k| cx.get(k) == Some(b']'))?;
    captures.set(1, p, p + 1);
    if close > p + 1 {
        captures.set(2, p + 1, close);
    }
    captures.set(4, close, close + 1);
    captures.set(5, close + 1, close + 2);
    if end > close + 2 {
        captures.set(6, close + 2, end);
    }
    captures.set(7, end, end + 1);
    Some(end + 1)
}

/// `(?<![]\\])(\[)(label)(]) ?(\[)(])`
pub(crate) fn link_reference_literal(
    cx: &Cx<'_>,
    p: usize,
    captures: &mut Captures,
) -> Option<usize> {
    if cx.get(p) != Some(b'[') || !not_after_bracket(cx, p) {
        return None;
    }
    let close = label(cx, p)?;
    let mut i = close + 1;
    if cx.get(i) == Some(b' ') {
        i += 1;
    }
    if cx.get(i) != Some(b'[') || cx.get(i + 1) != Some(b']') {
        return None;
    }
    captures.set(1, p, p + 1);
    if close > p + 1 {
        captures.set(2, p + 1, close);
    }
    captures.set(4, close, close + 1);
    captures.set(5, i, i + 1);
    captures.set(6, i + 1, i + 2);
    Some(i + 2)
}

/// `(?<![]\\])(\[)((?:[^]\[\\\s]|\\[]\[])+?)((?<!\\)])`
pub(crate) fn link_reference_shortcut(
    cx: &Cx<'_>,
    p: usize,
    captures: &mut Captures,
) -> Option<usize> {
    if cx.get(p) != Some(b'[') || !not_after_bracket(cx, p) {
        return None;
    }
    let start = p + 1;
    let mut i = start;
    loop {
        if i > start && cx.get(i) == Some(b']') && cx.before(i) != Some(b'\\') {
            captures.set(1, p, p + 1);
            captures.set(2, start, i);
            captures.set(3, i, i + 1);
            return Some(i + 1);
        }
        if cx.space_at(i) > 0 {
            return None;
        }
        match cx.get(i)? {
            b'\\' if matches!(cx.get(i + 1), Some(b'[' | b']')) => i += 2,
            b']' | b'[' | b'\\' => return None,
            _ => i += 1,
        }
    }
}
