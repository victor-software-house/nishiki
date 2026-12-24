//! Word-table lookup, short alternations, function heads and out-of-line
//! matchers shared across Less rules.

use super::super::engine::Lexer;
use super::chars::{Class, Escape};
use crate::case_fold;
use crate::rules::Chars;

/// The longest word of any table in `words`, in bytes;
/// `codegen/src/words/less.rs` fails on a longer one.
const LONGEST_WORD: usize = 64;

/// The word of `table` that `key` is, and whether a longer word of the
/// table starts with `key`. `table` is sorted, so such words sort right
/// after `key`.
fn find(table: &[Word], key: &[u8]) -> (Option<Word>, bool) {
    let (word, next) = match table.binary_search_by(|word| word.text.as_bytes().cmp(key)) {
        Ok(index) => (table.get(index).copied(), index + 1),
        Err(index) => (None, index),
    };
    let goes_on = table
        .get(next)
        .is_some_and(|word| word.text.as_bytes().starts_with(key));
    (word, goes_on)
}

/// A word of one of the grammar's big alternations: its text, its place in
/// the alternation and whether it ignores case.
#[derive(Clone, Copy, Debug)]
pub(in crate::less) struct Word {
    pub(in crate::less) text: &'static str,
    pub(in crate::less) order: u16,
    pub(in crate::less) folded: bool,
}

impl Lexer<'_> {
    /// `\s*(x)\s*` for the byte `byte`, in group 1.
    #[inline(never)]
    pub(super) fn separator(&mut self, p: usize, byte: u8) -> Option<usize> {
        let end = self.spaced_lit(p, byte)?;
        Some(self.spaces(end))
    }

    /// `\b(default(\()(\)))\b`.
    #[inline(never)]
    pub(super) fn default_word(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        self.default_call(p).filter(|&end| self.boundary(end))
    }

    /// `\b[abchlsw]\b`: a channel of a relative colour.
    #[inline(never)]
    pub(super) fn channel_letter(&self, p: usize) -> Option<usize> {
        (self.boundary(p)
            && matches!(self.at(p), b'a' | b'b' | b'c' | b'h' | b'l' | b's' | b'w')
            && self.boundary(p + 1))
        .then_some(p + 1)
    }

    /// `--|NAME`: two dashes, or a CSS name.
    #[inline(never)]
    pub(super) fn dashes_or_name(&mut self, p: usize) -> Option<usize> {
        self.lit(p, b"--")
            .or_else(|| self.name(p, Class::NameStart, Class::NameRest, Escape::Any))
    }

    /// `(?=([]\s]))`: the end of an unquoted attribute value.
    #[inline(never)]
    pub(super) fn attribute_value_end(&self, p: usize) -> Option<usize> {
        (self.at(p) == b']' || self.space_at(p) > 0).then_some(p)
    }

    /// `(((\+_?)?):)([\t\s]*)`: the colon of [`Lexer::merge_colon`], then
    /// blanks in group 4.
    #[inline(never)]
    pub(super) fn merge_colon_blanks(&mut self, p: usize) -> Option<usize> {
        let end = self.merge_colon(p)?;
        Some(self.blanks_capture(end, 4))
    }

    /// `(?=\s*})`: the end of a rule list.
    #[inline(never)]
    pub(super) fn rule_list_end(&self, p: usize) -> Option<usize> {
        self.spaces_then(p, b"}").map(|_| p)
    }

    /// `\s*;`.
    #[inline(never)]
    pub(super) fn through_semicolon(&self, p: usize) -> Option<usize> {
        self.spaces_then(p, b";").map(|end| end + 1)
    }

    /// `(((\+_?)?):)|(?=\))`: the colon of [`Lexer::merge_colon`], or the place
    /// before a `)`.
    #[inline(never)]
    pub(super) fn feature_name_end(&mut self, p: usize) -> Option<usize> {
        self.merge_colon(p)
            .or_else(|| (self.at(p) == b')').then_some(p))
    }

    /// `\b(portrait|landscape|progressive|interlace)`.
    #[inline(never)]
    pub(super) fn feature_keyword(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        self.first_of(
            p,
            &[b"portrait", b"landscape", b"progressive", b"interlace"],
        )
    }

    /// `\b(a|b|…)\b` at `p` for a big alternation, as a table: of the words
    /// that start at `p` and end where `\b` applies, the one the alternation
    /// tries first. Every word of a table is made of `[-.0-9:A-Za-z]` and is
    /// at most [`LONGEST_WORD`] bytes long, so the search ends there.
    ///
    /// Each end where `\b` contains is searched as written. When the text
    /// contains a capital, it is also searched lowered, for the words that
    /// ignore case ([`find`]). The search stops at the first end from which no
    /// word of the table goes on, in either spelling. No later end can then
    /// match.
    pub(super) fn table_word(&self, p: usize, table: &[Word]) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let run = self.bounded(p, LONGEST_WORD, |b| {
            b == b'-' || b == b'.' || b == b':' || b.is_ascii_alphanumeric()
        });
        let mut best: Option<(u16, usize)> = None;
        let mut lower = [0_u8; LONGEST_WORD];
        for end in p + 1..=run {
            if !self.boundary(end) {
                continue;
            }
            let text = self.text(p, end);
            let (mut word, mut goes_on) = find(table, text);
            if text.iter().any(u8::is_ascii_uppercase)
                && let Some(folded) = lower.get_mut(..text.len())
            {
                folded.copy_from_slice(text);
                folded.make_ascii_lowercase();
                let (found, more) = find(table, folded);
                word = word.or_else(|| found.filter(|word| word.folded));
                goes_on |= more;
            }
            if let Some(word) = word
                && best.is_none_or(|(order, _)| word.order < order)
            {
                best = Some((word.order, end));
            }
            if !goes_on {
                break;
            }
        }
        self.spend(run - p);
        if !self.at(run).is_ascii()
            && let Some((order, end)) = self.folded_table_word(p, run, table)
            && best.is_none_or(|(best_order, _)| order < best_order)
        {
            best = Some((order, end));
        }
        best.map(|(_, end)| end)
    }

    /// [`Lexer::table_word`] past `run`, where a character above ASCII
    /// stands. It finds, among the words that ignore case, the one the
    /// alternation tries first that the text spells. `(?i)` reads a character
    /// that folds to letters as those letters, `ſ` as `s` and the Kelvin sign
    /// as `k` ([`case_fold::lower_into`]). Any other such character ends the
    /// words. The function is out of line, because such text is rare.
    #[cold]
    fn folded_table_word(&self, p: usize, run: usize, table: &[Word]) -> Option<(u16, usize)> {
        let mut best: Option<(u16, usize)> = None;
        let mut lower = [0_u8; LONGEST_WORD];
        let mut end = run;
        while end < self.lim() {
            let byte = self.at(end);
            end = if byte.is_ascii() {
                if !(byte == b'-' || byte == b'.' || byte == b':' || byte.is_ascii_alphanumeric()) {
                    break;
                }
                end + 1
            } else {
                let Some((c, next)) = self.char_at(end) else {
                    break;
                };
                if case_fold::letters(c).is_none() {
                    break;
                }
                next
            };
            if !self.boundary(end) {
                continue;
            }
            let Some(len) = case_fold::lower_into(self.text(p, end), &mut lower) else {
                break;
            };
            let (word, goes_on) = find(table, lower.get(..len).unwrap_or_default());
            if let Some(word) = word.filter(|word| word.folded)
                && best.is_none_or(|(order, _)| word.order < order)
            {
                best = Some((word.order, end));
            }
            if !goes_on {
                break;
            }
        }
        self.spend(end - run);
        best
    }

    /// `\b(a|b|…)\b` at `p` for a short alternation: the first word, in the
    /// alternation's order, that starts at `p` and ends where `\b` holds.
    pub(super) fn alt(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        words
            .iter()
            .map(|word| p + word.len())
            .zip(words)
            .find(|&(end, word)| self.starts(p, word) && end <= self.lim() && self.boundary(end))
            .map(|(end, _)| end)
    }

    /// [`Lexer::alt`], the word in group 1.
    pub(super) fn alt_capture(&mut self, p: usize, words: &[&[u8]]) -> Option<usize> {
        let end = self.alt(p, words)?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `a|b|…` at `p`: the first word, in the alternation's order, that
    /// starts at `p`.
    pub(super) fn first_of(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        words.iter().find_map(|word| self.lit(p, word))
    }

    /// `\b(a|b|…)(?=\()` at `p`, the name in group 1. No word of a list is
    /// another followed by `(`, so the order does not matter.
    ///
    /// Every word is made of `[-\w]`, and `(` is not one of them. A word
    /// followed by `(` is therefore the whole run of `[-\w]` from `p`. The
    /// run is read once for the patterns tried at `p`
    /// ([`Lexer::dash_word_end`]). Only a run that `(` follows is compared
    /// with the words.
    pub(super) fn func(&mut self, p: usize, words: &[&[u8]]) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.dash_word_end(p);
        if end == p || end > self.lim() || self.at(end) != b'(' {
            return None;
        }
        let name = self.text(p, end);
        words.contains(&name).then(|| {
            self.capture(1, p, end);
            end
        })
    }

    /// `\b(a|b|…)(\()` at `p`, the name in group 1 and the `(` in group 2.
    pub(super) fn func_open(&mut self, p: usize, words: &[&[u8]]) -> Option<usize> {
        let end = self.func(p, words)?;
        self.capture(2, end, end + 1);
        Some(end + 1)
    }

    /// `(x)` for the literal `text`, in group 1.
    pub(super) fn group_lit(&mut self, p: usize, text: &[u8]) -> Option<usize> {
        let end = self.lit(p, text)?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `\s*(x)` for the byte `byte`, in group 1.
    pub(super) fn spaced_lit(&mut self, p: usize, byte: u8) -> Option<usize> {
        let at = self.spaces(p);
        (self.at(at) == byte && at < self.lim()).then(|| {
            self.capture(1, at, at + 1);
            at + 1
        })
    }
}
