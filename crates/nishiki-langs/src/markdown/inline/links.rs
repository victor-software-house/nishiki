//! Inline links, inline images, bracketed labels and link destinations.

use super::super::captures::Captures;
use super::super::runs::Runs;
use super::super::text::Cx;
use super::super::titles::Shut;

/// `(?<square>[^]\[\\]|\\.|\[\g<square>*+])*+`: the end of the label that
/// starts at `i`, where the closing `]` is.
/// Brackets inside nest, and a backslash escapes the byte after it.
fn label_end(cx: &Cx<'_>, mut i: usize, depth: usize) -> usize {
    while let Some(b) = cx.get(i) {
        match b {
            b']' => break,
            b'[' => {
                if cx.facts.type_depth_reached(depth) {
                    break;
                }
                let inner = label_end(cx, i + 1, depth + 1);
                if cx.get(inner) == Some(b']') {
                    i = inner + 1;
                } else {
                    break;
                }
            }
            b'\\' => {
                if cx.get(i + 1).is_some_and(|n| n != b'\n') {
                    i += 2;
                } else {
                    break;
                }
            }
            _ => i += 1,
        }
    }
    i
}

/// `((?<url>(?>[^()\s]+)|\(\g<url>*\))*)`: the end of the destination at `i`.
fn destination_end(cx: &Cx<'_>, mut i: usize, depth: usize) -> usize {
    while let Some(b) = cx.get(i) {
        if cx.space_at(i) > 0 {
            break;
        }
        match b {
            b'(' => {
                if cx.facts.type_depth_reached(depth) {
                    break;
                }
                let inner = destination_end(cx, i + 1, depth + 1);
                if cx.get(inner) == Some(b')') {
                    i = inner + 1;
                } else {
                    break;
                }
            }
            b')' => break,
            _ => i += 1,
        }
    }
    i
}

/// Whether the label that opens at `p` (a `[`) closes, and where.
pub(super) fn label(cx: &Cx<'_>, p: usize) -> Option<usize> {
    let end = label_end(cx, p + 1, 0);
    cx.spend(end - p);
    (cx.get(end) == Some(b']')).then_some(end)
}

/// The inline link or reference that the look-ahead of emphasis skips:
/// `\[label](( ?\[[^]]*+])|(\([\t ]*+<?(.*?)>?[\t
/// ]*+(("|')(.*?)\k<title>)?\)))`.
///
/// The reference form after the label is ` ?\[[^]]*+]`.
pub(super) fn bracketed_link(cx: &Cx<'_>, p: usize) -> Option<usize> {
    let close = label(cx, p)?;
    let after = close + 1;
    let bracket = if cx.get(after) == Some(b' ') {
        after + 1
    } else {
        after
    };
    if cx.get(bracket) == Some(b'[') {
        let rest = cx.line.get(bracket + 1..cx.end.min(cx.line.len()))?;
        if let Some(i) = memchr::memchr(b']', rest) {
            return Some(bracket + 1 + i + 1);
        }
    }
    if cx.get(after) != Some(b'(') {
        return None;
    }
    let start = cx.skip(after + 1, |b| matches!(b, b' ' | b'\t'));
    let angle = cx.get(start) == Some(b'<');
    angle_tail(cx, start + usize::from(angle))
        .or_else(|| angle.then(|| angle_tail(cx, start)).flatten())
}

/// `(.*?)>?[\t ]*+(("|')(.*?)\k<title>)?\)` from `i`: the end of the first
/// place the link can close.
fn angle_tail(cx: &Cx<'_>, i: usize) -> Option<usize> {
    let mut at = i;
    while let Some(b) = cx.get(at) {
        cx.spend(1);
        if b == b'\n' || cx.over() {
            return None;
        }
        let mut j = at;
        if cx.get(j) == Some(b'>') {
            j += 1;
        }
        j = cx.skip(j, |c| matches!(c, b' ' | b'\t'));
        match cx.get(j) {
            Some(b')') => return Some(j + 1),
            Some(quote @ (b'"' | b'\'')) => {
                let mut k = j + 1;
                while let Some(c) = cx.get(k) {
                    if c == b'\n' {
                        break;
                    }
                    if c == quote && cx.get(k + 1) == Some(b')') {
                        return Some(k + 2);
                    }
                    k += 1;
                }
                cx.spend(k - j);
                if cx.over() {
                    return None;
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// What closes a link's title: `)` after `(`, or the quote that opened it.
fn title_close(open: u8) -> u8 {
    if open == b'(' { b')' } else { open }
}

/// Which grammar rule a destination belongs to.
/// The link rule takes any title that contains no closing byte.
/// The image rule takes the first one that the closing parenthesis follows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Destination {
    Link,
    Image,
}

/// `(\()[\t ]*((<)((?:\\[<>]|[^\n<>])*)(>)|((?<url>…)*))[\t ]*(title)?\s*(\))`
/// from the opening parenthesis at `open`, filling groups 5 to 21.
fn destination(
    cx: &Cx<'_>,
    runs: &mut Runs,
    open: usize,
    owner: Destination,
    captures: &mut Captures,
) -> Option<usize> {
    captures.set(5, open, open + 1);
    let start = cx.skip(open + 1, |b| matches!(b, b' ' | b'\t'));
    if cx.get(start) == Some(b'<') {
        let mut i = start + 1;
        while let Some(b) = cx.get(i) {
            match b {
                b'\\' if matches!(cx.get(i + 1), Some(b'<' | b'>')) => i += 2,
                b'\n' | b'<' | b'>' => break,
                _ => i += 1,
            }
        }
        if cx.get(i) == Some(b'>') {
            let mut angle = *captures;
            angle.set(7, start, start + 1);
            if i > start + 1 {
                angle.set(8, start + 1, i);
            }
            angle.set(9, i, i + 1);
            if let Some(end) = destination_tail(cx, runs, i + 1, owner, &mut angle) {
                *captures = angle;
                return Some(end);
            }
        }
    }
    let url_end = destination_end(cx, start, 0);
    cx.spend(url_end - start);
    if url_end > start {
        captures.set(10, start, url_end);
    }
    destination_tail(cx, runs, url_end, owner, captures)
}

/// `[\t ]*(title)?\s*(\))` after the destination, ending at the parenthesis.
///
/// The link's title takes `[^()]*`, `[^"]*` or `[^']*`.
/// The image's title takes `.+?` up to the first closing byte that the final
/// parenthesis follows.
/// Its scan goes through the line's memo of title scans.
fn destination_tail(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    owner: Destination,
    captures: &mut Captures,
) -> Option<usize> {
    let at = cx.skip(p, |b| matches!(b, b' ' | b'\t'));
    let mut close = cx.skip_space(at);
    if let Some(open @ (b'(' | b'"' | b'\'')) = cx.get(at) {
        let (first, title) = match open {
            b'(' => (12, Shut::Paren),
            b'"' => (15, Shut::Double),
            _ => (18, Shut::Single),
        };
        let shut = title_close(open);
        let i = match owner {
            Destination::Link => {
                let mut i = at + 1;
                while let Some(b) = cx.get(i) {
                    if b == shut || (open == b'(' && b == b'(') {
                        break;
                    }
                    i += 1;
                }
                cx.spend(i - at);
                i
            }
            Destination::Image => image_title_end(cx, runs, at, title, shut),
        };
        if cx.over() {
            return None;
        }
        let closes = cx.get(i) == Some(shut)
            && (owner == Destination::Link || i > at + 1)
            && fits(cx, i + 1);
        if closes {
            captures.set(first, at, i + 1);
            captures.set(first + 1, at, at + 1);
            captures.set(first + 2, i, i + 1);
            close = cx.skip_space(i + 1);
        } else {
            return None;
        }
    }
    if cx.get(close) == Some(b')') {
        captures.set(21, close, close + 1);
        Some(close + 1)
    } else {
        None
    }
}

/// Where the scan of the image title that opens at `at` stops.
///
/// A newline or the end of the text right after the opening byte stops it
/// there.
/// Otherwise the scan starts one byte later, since a title contains at least
/// one byte.
/// It stops at a newline, at the end of the text, or at a `shut` byte that
/// `\s*\)` follows.
///
/// It spends two steps plus the positions the memo did not skip.
/// Without a skip, that is the distance from `at` to the stop.
fn image_title_end(cx: &Cx<'_>, runs: &mut Runs, at: usize, title: Shut, shut: u8) -> usize {
    if matches!(cx.get(at + 1), None | Some(b'\n')) {
        cx.spend(1);
        return at + 1;
    }
    let text = (cx.line.as_ptr().addr(), cx.line.len(), cx.end);
    let (stop, passed) = runs.title_stop(text, title, at + 2, |i| match cx.get(i) {
        None | Some(b'\n') => true,
        Some(b) => b == shut && fits(cx, i + 1),
    });
    cx.spend(passed + 2);
    stop
}

/// `\s*\)` at `p`.
fn fits(cx: &Cx<'_>, p: usize) -> bool {
    cx.get(cx.skip_space(p)) == Some(b')')
}

/// `(!?\[)(label)(])` and then the `(` of a destination.
fn inline_link(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    bang: bool,
    owner: Destination,
    captures: &mut Captures,
) -> Option<usize> {
    let open = p + usize::from(bang);
    if bang && cx.get(p) != Some(b'!') {
        return None;
    }
    if cx.get(open) != Some(b'[') {
        return None;
    }
    let close = label(cx, open)?;
    captures.set(1, p, open + 1);
    if close > open + 1 {
        captures.set(2, open + 1, close);
    }
    captures.set(4, close, close + 1);
    if cx.get(close + 1) != Some(b'(') {
        return None;
    }
    destination(cx, runs, close + 1, owner, captures)
}

/// `(!\[)(label)(])(\()…(\))`
pub(crate) fn image_inline(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    captures: &mut Captures,
) -> Option<usize> {
    inline_link(cx, runs, p, true, Destination::Image, captures)
}

/// `(\[)(label)(])(\()…(\))`
pub(crate) fn link_inline(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    captures: &mut Captures,
) -> Option<usize> {
    inline_link(cx, runs, p, false, Destination::Link, captures)
}
