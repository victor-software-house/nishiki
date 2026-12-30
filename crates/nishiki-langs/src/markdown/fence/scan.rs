//! Word-matching and attribute-checking helpers for Markdown fence info
//! strings.

use memchr::memchr;

use super::Embed;
#[cfg(feature = "lang-vue")]
use crate::Language;
use crate::{case_fold, markdown::text::Cx};

/// The end of a fence name's `word` matched at `i`.
/// The word's letters match as in [`fold_end`].
/// Each dot matches any one character but a line feed, as the grammar's
/// unescaped dot does: `css.erb` also reads `cssXerb` and `css一erb`.
pub(super) fn word_end(cx: &Cx<'_>, i: usize, word: &[u8]) -> Option<usize> {
    let Some(dot) = memchr(b'.', word) else {
        return fold_end(cx, i, word);
    };
    let at = fold_end(cx, i, word.get(..dot)?)?;
    if cx.get(at)? == b'\n' {
        return None;
    }
    let after = at + cx.char_len(at);
    word_end(cx, after, word.get(dot + 1..)?)
}

/// The end of `word` matched at `i` the way a case-insensitive Oniguruma
/// pattern matches it.
///
/// Such a pattern folds more than ASCII case: the long s reads as `s`, `ß` as
/// `ss` and the ligature `ﬁ` as `fi`.
///
/// The word is compared as ASCII in one pass that stops at the first byte
/// that differs. Up to there the text has spelled the word one ASCII byte a
/// letter. A fold can therefore start only at that byte, and only when it is
/// above ASCII. Only then is the rest read through [`folded_end`].
pub(super) fn fold_end(cx: &Cx<'_>, i: usize, word: &[u8]) -> Option<usize> {
    let rest = cx.line.get(i..cx.end.min(cx.line.len()))?;
    match rest
        .iter()
        .zip(word)
        .position(|(have, want)| !have.eq_ignore_ascii_case(want))
    {
        None => (rest.len() >= word.len()).then_some(i + word.len()),
        Some(k) if rest.get(k).is_some_and(|b| !b.is_ascii()) => {
            folded_end(cx, i + k, word.get(k..)?)
        }
        Some(_) => None,
    }
}

/// [`fold_end`] from the first byte that differs, at `i`, which is above
/// ASCII, with the rest of the word ([`case_fold::literal_end`]).
#[cold]
fn folded_end(cx: &Cx<'_>, i: usize, rest: &[u8]) -> Option<usize> {
    case_fold::literal_end(cx.line.get(..cx.end.min(cx.line.len()))?, i, rest)
}

/// The attributes that may follow a language name at `i`.
/// They are nothing, or a space or one of `,:?{` and then anything but a
/// backtick, to the end of the line.
/// `backtick` is the line's last backtick at or after the info string.
pub(super) fn attributes_ok(cx: &Cx<'_>, i: usize, backtick: Option<usize>) -> bool {
    match cx.get(i) {
        None | Some(b'\n') => true,
        Some(b) if cx.space_at(i) > 0 || matches!(b, b',' | b':' | b'?' | b'{') => {
            backtick.is_none_or(|last| last < i)
        }
        Some(_) => false,
    }
}

fn tail_from<'a>(cx: &'a Cx<'_>, i: usize) -> Option<&'a [u8]> {
    cx.line.get(i..cx.end.min(cx.line.len()))
}

/// Whether the attributes at `i` allow a fence of `embed`.
/// Only Vue's rule has more to check: its attributes hold no tilde.
#[cfg(feature = "lang-vue")]
pub(super) fn vue_attributes_ok(cx: &Cx<'_>, embed: Embed, i: usize) -> bool {
    !matches!(embed, Embed::Lang(Language::Vue))
        || tail_from(cx, i).is_none_or(|rest| memchr(b'~', rest).is_none())
}

/// Whether the attributes at `i` allow a fence of `embed`: always, with no
/// Vue rule.
#[cfg(not(feature = "lang-vue"))]
pub(super) const fn vue_attributes_ok(_: &Cx<'_>, _: Embed, _: usize) -> bool {
    true
}

/// The last backtick in the text from `i`, found once per info string so
/// that each place the attributes may start costs nothing more to check.
pub(super) fn last_backtick(cx: &Cx<'_>, i: usize) -> Option<usize> {
    let rest = tail_from(cx, i)?;
    cx.spend(rest.len());
    memchr::memrchr(b'`', rest).map(|at| i + at)
}

/// Whether a backtick is anywhere in the text from `i`.
pub(crate) fn has_backtick(cx: &Cx<'_>, i: usize) -> bool {
    tail_from(cx, i).is_some_and(|rest| memchr(b'`', rest).is_some())
}
