//! The inline rules: emphasis, code spans, escapes, links and images.
//!
//! Each function matches one rule of the grammar at `p`.
//! It returns where the match ends and fills in the capture groups the
//! grammar gives scopes to.
//! The regular expressions backtrack.
//! Where that changes a result, the functions try the same alternatives in
//! the same order.

mod links;
mod references;

#[cfg(test)]
mod tests;

pub(crate) use links::{image_inline, link_inline};
pub(crate) use references::{
    image_reference, link_email, link_internet, link_reference, link_reference_literal,
    link_reference_shortcut,
};

use super::captures::Captures;
use super::runs::{Closer, Delim, Open, Runs, Span};
use super::stops::{Opener, PLAIN_STEPS, Step};
use super::text::Cx;

/// `&(?!([0-9A-Za-z]+|#[0-9]+|#x\h+);)`: an `&` that starts no entity.
pub(crate) fn ampersand(cx: &Cx<'_>, p: usize) -> Option<usize> {
    if cx.get(p) != Some(b'&') {
        return None;
    }
    let i = p + 1;
    let named = cx.skip(i, |b| b.is_ascii_alphanumeric());
    let entity = (named > i && cx.get(named) == Some(b';'))
        || (cx.get(i) == Some(b'#') && {
            let digits = cx.skip(i + 1, |b| b.is_ascii_digit());
            let hex = if matches!(cx.get(i + 1), Some(b'x')) {
                cx.skip(i + 2, |b| b.is_ascii_hexdigit())
            } else {
                0
            };
            (digits > i + 1 && cx.get(digits) == Some(b';'))
                || (hex > i + 2 && cx.get(hex) == Some(b';'))
        });
    (!entity).then_some(p + 1)
}

/// `<(?![!$/?A-Za-z])`: a `<` that starts no tag.
pub(crate) fn bracket(cx: &Cx<'_>, p: usize) -> Option<usize> {
    if cx.get(p) != Some(b'<') {
        return None;
    }
    let tag = cx
        .get(p + 1)
        .is_some_and(|b| matches!(b, b'!' | b'$' | b'/' | b'?') || b.is_ascii_alphabetic());
    (!tag).then_some(p + 1)
}

/// The bytes that follow a backslash to make an escape: the ASCII punctuation
/// `- ] ! # ( ) * + . > [ \ _ { }` and the backtick.
fn is_escapable(b: u8) -> bool {
    matches!(
        b,
        b'-' | b']'
            | b'!'
            | b'#'
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b'.'
            | b'>'
            | b'['
            | b'\\'
            | b'_'
            | b'`'
            | b'{'
            | b'}'
    )
}

/// A backslash and the byte it escapes.
pub(crate) fn escape(cx: &Cx<'_>, p: usize) -> Option<usize> {
    (cx.get(p) == Some(b'\\') && cx.get(p + 1).is_some_and(is_escapable)).then_some(p + 2)
}

/// What a delimiter run opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Emphasis {
    Bold,
    Italic,
}

/// The opening delimiter of `emphasis` at `p`, as the grammar's `open` group
/// matches it: `**` or `__` for bold, `*` or `_` for italic.
///
/// A `*` opens when a word character follows or none precedes.
/// A `_` opens only when none precedes.
fn delimiter(cx: &Cx<'_>, p: usize, emphasis: Emphasis) -> Option<(u8, usize)> {
    let mark = cx.get(p).filter(|b| matches!(b, b'*' | b'_'))?;
    let len = match emphasis {
        Emphasis::Bold => 2,
        Emphasis::Italic => 1,
    };
    if (0..len).any(|k| cx.get(p + k) != Some(mark)) {
        return None;
    }
    let ok = match mark {
        b'*' => cx.word_at(p + len) || !cx.word_before(p),
        _ => !cx.word_before(p),
    };
    ok.then_some((mark, len))
}

/// The bold and italic begin rules: the opening delimiter, when a closing one
/// follows later in the line.
///
/// The grammar looks ahead over everything that cannot close the span.
/// Tags, code spans, escapes and links count as units.
/// Anything else is one character, except that italic skips a doubled
/// delimiter whole.
/// A look-ahead past [`PLAIN_STEPS`] steps goes through the line's memo of
/// stops.
pub(crate) fn emphasis_open(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    emphasis: Emphasis,
    captures: &mut Captures,
) -> Option<usize> {
    emphasis_open_after(cx, runs, p, emphasis, captures, PLAIN_STEPS)
}

/// [`emphasis_open`], with the memo taking over after `plain_steps` steps.
/// Tests pass a small number, so that short lines reach the memo.
fn emphasis_open_after(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    emphasis: Emphasis,
    captures: &mut Captures,
    plain_steps: usize,
) -> Option<usize> {
    let (mark, len) = delimiter(cx, p, emphasis)?;
    let start = p + len;
    if !cx.non_space_at(start) {
        return None;
    }
    let mut q = start;
    let mut taken = 0;
    let q = loop {
        let next = emphasis_atom(cx, runs, q, mark, len, emphasis).unwrap_or(q);
        if next == q {
            break q;
        }
        cx.spend(next - q);
        if cx.over() {
            return None;
        }
        q = next;
        taken += 1;
        if taken == plain_steps {
            break long_look_ahead(cx, runs, q, mark, len, emphasis)?;
        }
    };
    let closes = q > start
        && cx.non_space_before(q)
        && (0..len).all(|k| cx.get(q + k) == Some(mark))
        && (mark == b'*' || !cx.word_at(q + len));
    if !closes {
        return None;
    }
    captures.set(1, p, start);
    Some(start)
}

/// The rest of a long look-ahead from `q`, through the line's memo of stops.
/// None means the line ran out of work.
fn long_look_ahead(
    cx: &Cx<'_>,
    runs: &mut Runs,
    q: usize,
    mark: u8,
    len: usize,
    emphasis: Emphasis,
) -> Option<usize> {
    let opener = match (emphasis, mark) {
        (Emphasis::Bold, b'*') => Opener::BoldStar,
        (Emphasis::Bold, _) => Opener::BoldUnderscore,
        (Emphasis::Italic, b'*') => Opener::ItalicStar,
        (Emphasis::Italic, _) => Opener::ItalicUnderscore,
    };
    let text = (cx.line.as_ptr().addr(), cx.line.len(), cx.end);
    runs.walk_long(text, opener, q, |runs, at| {
        let next = emphasis_atom(cx, runs, at, mark, len, emphasis).unwrap_or(at);
        if next == at {
            return Step::Stop;
        }
        cx.spend(next - at);
        if cx.over() {
            Step::GiveUp
        } else {
            Step::Next(next)
        }
    })
}

/// One step of the look-ahead: the end of the unit at `q`, or none when the
/// look-ahead stops there.
///
/// A tag is `<[^>]*+>`.
/// A character is `(?!(?<=\S)\k<open>).`.
///
/// Out of line, it cost a call per step.
#[expect(
    clippy::inline_always,
    reason = "the plain loop and the memo's walk kept it out of line at one codegen unit"
)]
#[inline(always)]
fn emphasis_atom(
    cx: &Cx<'_>,
    runs: &mut Runs,
    q: usize,
    mark: u8,
    len: usize,
    emphasis: Emphasis,
) -> Option<usize> {
    let b = cx.get(q)?;
    match b {
        b'<' => {
            let rest = cx.line.get(q + 1..cx.end.min(cx.line.len()))?;
            if let Some(gt) = memchr::memchr(b'>', rest) {
                return Some(q + 1 + gt + 1);
            }
        }
        b'`' => {
            if let Some(span) = code_span(cx, runs, q) {
                return Some(span.end);
            }
        }
        b'\\' => {
            return Some(if cx.get(q + 1).is_some_and(is_escapable) {
                q + 2
            } else {
                q + 1
            });
        }
        b'[' => {
            if let Some(end) = links::bracketed_link(cx, q) {
                return Some(end);
            }
        }
        _ => {}
    }
    if emphasis == Emphasis::Italic && cx.starts(q, &[mark, mark]) {
        return Some(q + 2);
    }
    let closes_here = cx.non_space_before(q) && (0..len).all(|k| cx.get(q + k) == Some(mark));
    (b != b'\n' && !closes_here).then_some(q + cx.char_len(q))
}

/// `(?<=\S)(\1)` at `p`: the closing delimiter of bold.
pub(crate) fn bold_close(
    cx: &Cx<'_>,
    p: usize,
    mark: u8,
    captures: &mut Captures,
) -> Option<usize> {
    if !cx.non_space_before(p) || !cx.starts(p, &[mark, mark]) {
        return None;
    }
    captures.set(1, p, p + 2);
    Some(p + 2)
}

/// `(?<=\S)(\1)((?!\1)|(?=\1\1))` at `p`: the closing delimiter of italic,
/// not followed by one more delimiter, or followed by two.
pub(crate) fn italic_close(
    cx: &Cx<'_>,
    p: usize,
    mark: u8,
    captures: &mut Captures,
) -> Option<usize> {
    if !cx.non_space_before(p) || cx.get(p) != Some(mark) {
        return None;
    }
    if cx.get(p + 1) == Some(mark) && !cx.starts(p + 1, &[mark, mark]) {
        return None;
    }
    captures.set(1, p, p + 1);
    Some(p + 1)
}

/// A code span's closing run.
/// Any backtick run of the right length closes it.
struct Code;

impl Closer for Code {
    const DELIM: Delim = Delim::Backtick;
    const SHORTEST: usize = 1;

    fn eligible(&self, _start: usize) -> bool {
        true
    }

    fn closes(&self, _start: usize, _end: usize) -> bool {
        true
    }
}

/// A strikethrough's closing run.
/// It is a tilde run without a `\` before it: `(?<![\\~])\1(?!~)`.
/// It must also pass `(?!(?<=_\1)\w)`.
/// If the first such run of a length fails, no run of that length closes.
struct Strike<'a>(Cx<'a>);

impl Closer for Strike<'_> {
    const DELIM: Delim = Delim::Tilde;
    const SHORTEST: usize = 2;

    fn eligible(&self, start: usize) -> bool {
        self.0.before(start) != Some(b'\\')
    }

    fn closes(&self, start: usize, end: usize) -> bool {
        !(self.0.before(start) == Some(b'_') && self.0.word_at(end))
    }
}

/// A run of backticks, then the first later run of the same length. When none
/// of that length follows, the opening run gives back backticks one at a time,
/// and the ones given back become text.
/// The closing run comes from the line's backtick runs.
pub(crate) fn code_span(cx: &Cx<'_>, runs: &mut Runs, p: usize) -> Option<Span> {
    if cx.get(p) != Some(b'`') {
        return None;
    }
    let open = Open {
        p,
        widest: usize::MAX,
        line_end: cx.end.min(cx.line.len()),
    };
    let (span, steps) = runs.closing(cx.line, open, &Code, &Code);
    cx.spend(steps);
    span
}

/// The raw rule: a code span, its backtick runs and its text.
pub(crate) fn raw(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    captures: &mut Captures,
) -> Option<usize> {
    let span = code_span(cx, runs, p)?;
    captures.set(1, p, p + span.open_len);
    if span.close > p + span.open_len {
        captures.set(2, p + span.open_len, span.close);
    }
    captures.set(3, span.close, span.end);
    Some(span.end)
}

/// `(?<!\\)(~{2,})(?!(?<=\w~~)_)((?:[^~]|(?!(?<![\\~])\1(?!~))~)*+)(\1)
/// (?!(?<=_\1)\w)`: a run of at least two `~`, the first later run of the
/// same length, and what lies between.
/// An opening run can fail `(?!(?<=\w~~)_)` at its whole length.
/// That happens when `_` follows it and a word and two tildes end it.
pub(crate) fn strikethrough(
    cx: &Cx<'_>,
    runs: &mut Runs,
    p: usize,
    captures: &mut Captures,
) -> Option<usize> {
    if cx.get(p) != Some(b'~') || cx.before(p) == Some(b'\\') {
        return None;
    }
    let run = cx.skip(p, |b| b == b'~') - p;
    let open_end = p + run;
    let after_word_tildes = cx.get(open_end) == Some(b'_')
        && open_end >= 3
        && cx.get(open_end - 1) == Some(b'~')
        && cx.get(open_end - 2) == Some(b'~')
        && cx.word_before(open_end - 2);
    let open = Open {
        p,
        widest: if after_word_tildes { run - 1 } else { run },
        line_end: cx.end.min(cx.line.len()),
    };
    let full = Cx {
        end: cx.line.len() + 1,
        ..*cx
    };
    let (span, steps) = runs.closing(cx.line, open, &Strike(*cx), &Strike(full));
    cx.spend(steps);
    let span = span?;
    let open_end = p + span.open_len;
    captures.set(1, p, open_end);
    if span.close > open_end {
        captures.set(2, open_end, span.close);
    }
    captures.set(3, span.close, span.end);
    Some(span.end)
}
