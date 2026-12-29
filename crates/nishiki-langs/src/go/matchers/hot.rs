//! Hand-written matchers for the expressions that would run most often
//! through the backtracking matcher.
//! They start at every word or every position of a line.

use super::super::engine::Lexer;
use crate::rules::{CachedRuns, Chars};
use crate::{bytes, classes};

/// Whether an ASCII byte matches `[-\]!%*+./:<=>\[_[:alnum:]]`.
#[inline]
fn ascii_control_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'-' | b']'
                | b'!'
                | b'%'
                | b'*'
                | b'+'
                | b'.'
                | b'/'
                | b':'
                | b'<'
                | b'='
                | b'>'
                | b'['
                | b'_'
        )
}

impl Lexer<'_> {
    /// The text `word` ends at `p`, with a `\b` on both sides.
    #[inline]
    pub(in crate::go) fn word_ends_at(&self, p: usize, word: &[u8]) -> bool {
        let Some(start) = p.checked_sub(word.len()) else {
            return false;
        };
        if let Some(&last) = word.last()
            && self.at(p - 1) != last
        {
            return false;
        }
        bytes::same(self.text(start, p), word)
            && !self.word_before(start)
            && self.word_at(p).is_none()
    }

    /// `(?<=\brange\b|;|\bif\b|\bfor\b|[<>]|<=|>=|==|!=|\w[-%*+/]|
    /// \w[-%*+/]=|\|\||&&)` at `p`.
    fn after_control_behind(&self, p: usize) -> bool {
        let Some(prev_idx) = p.checked_sub(1) else {
            return false;
        };
        let before = |back: usize| p.checked_sub(back).map(|i| self.at(i));
        let sign = |b: Option<u8>| matches!(b, Some(b'-' | b'%' | b'*' | b'+' | b'/'));
        match self.at(prev_idx) {
            b';' | b'<' | b'>' => true,
            b'e' => self.word_ends_at(p, b"range"),
            b'f' => self.word_ends_at(p, b"if"),
            b'r' => self.word_ends_at(p, b"for"),
            b'=' => {
                matches!(before(2), Some(b'<' | b'>' | b'=' | b'!'))
                    || p.checked_sub(2)
                        .is_some_and(|at| sign(Some(self.at(at))) && self.word_before(at))
            }
            b'-' | b'%' | b'*' | b'+' | b'/' => self.word_before(prev_idx),
            b'|' => before(2) == Some(b'|'),
            b'&' => before(2) == Some(b'&'),
            _ => false,
        }
    }

    /// `(?<=\brange\b|;|...)\s*((?![]\[]+)[-\]!%*+./:<=>\[_[:alnum:]]+)\s*
    /// (?=\{)`
    ///
    /// The run and the blanks around it share no character.
    /// Each quantifier therefore has one end that lets the rest match.
    pub(in crate::go) fn after_control_variables(&mut self, p: usize) -> Option<usize> {
        if !self.after_control_behind(p) {
            return None;
        }
        let start = self.spaces(p).min(self.lim());
        if matches!(self.at(start), b']' | b'[') {
            return None;
        }
        let mut end = start;
        while let Some(&b) = self.s.get(end) {
            if b < 0x80 {
                if !ascii_control_char(b) {
                    break;
                }
                end += 1;
            } else if let Some((c, next)) = self.char_at(end)
                && classes::is_alnum(c)
            {
                end = next;
            } else {
                break;
            }
        }
        if end == start {
            return None;
        }
        let after = self.spaces(end).min(self.lim());
        (self.at(after) == b'{' && after < self.lim()).then(|| {
            self.capture(1, start, end);
            after
        })
    }

    /// The end of the balanced `\[(?:[^]\[]|\g<brackets>)*]` at `p`.
    fn balanced_brackets(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'[' || p >= self.lim() {
            return None;
        }
        let mut depth = 0_u32;
        let mut i = p;
        while i < self.lim() {
            match self.at(i) {
                b'[' => depth += 1,
                b']' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// `\b(?!(?:struct|interface)\b)([.\w]+)(?<brackets>\[(?:[^]\[]|\
    /// g<brackets>)*])?(?=\{)`
    pub(in crate::go) fn other_struct_interface_expressions_at1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.word_before(p) == self.word_at(p).is_some() {
            return None;
        }
        let end = self.run_of(4, p, |lx, i| lx.at(i) == b'.' || lx.class_word_at(i));
        if end == p {
            return None;
        }
        let brackets = self.balanced_brackets(end);
        let after = brackets.unwrap_or(end);
        if after >= self.lim() || self.at(after) != b'{' {
            return None;
        }
        if self.keyword(p, b"struct").is_some() || self.keyword(p, b"interface").is_some() {
            return None;
        }
        self.capture(1, p, end);
        if let Some(close) = brackets {
            self.capture(2, end, close);
        }
        Some(after)
    }

    /// `(?:((?<=\.)\b\w+)|\b(\w+))(?<brackets>\[(?:[^]\[]|\g<brackets>)*])?(?=\
    /// ()`
    pub(in crate::go) fn support_functions(&mut self, p: usize) -> Option<usize> {
        if p >= self.lim() || self.word_at(p).is_none() || self.word_before(p) {
            return None;
        }
        let end = self.word_run(p);
        let brackets = self.balanced_brackets(end);
        let after = brackets.unwrap_or(end);
        if self.at(after) != b'(' || after >= self.lim() {
            return None;
        }
        if p > 0 && self.at(p - 1) == b'.' {
            self.capture(1, p, end);
        } else {
            self.capture(2, p, end);
        }
        if let Some(close) = brackets {
            self.capture(3, end, close);
        }
        Some(after)
    }

    /// The end of the run of characters `class` accepts from `p`.
    /// The cache `slot` remembers the run.
    /// A search from inside a run ends where the run does.
    fn run_of(&self, slot: usize, p: usize, class: impl Fn(&Self, usize) -> bool) -> usize {
        self.sync_runs();
        if let Some(cell) = self.x.runs.get(slot) {
            let (from, to) = cell.get();
            if from <= p && p < to {
                self.spend(1);
                return to;
            }
        }
        let mut i = p;
        while let Some(&b) = self.s.get(i) {
            if !class(self, i) {
                break;
            }
            i = if b < 0x80 { i + 1 } else { self.char_end(i) };
        }
        self.spend(i - p + 1);
        if i > p
            && let Some(cell) = self.x.runs.get(slot)
        {
            cell.set((p, i));
        }
        i
    }

    /// The end of the comma list `item(?:,\s*item)*` from `p`.
    /// An `item` is a run of characters `class` accepts.
    /// `slot` caches the list, and `item_slot` caches its items.
    fn comma_list(
        &self,
        slot: usize,
        item_slot: usize,
        p: usize,
        class: impl Fn(&Self, usize) -> bool + Copy,
    ) -> usize {
        self.sync_runs();
        if let Some(cell) = self.x.runs.get(slot) {
            let (from, to) = cell.get();
            if from <= p && p < to {
                self.spend(1);
                return to;
            }
        }
        let mut end = self.run_of(item_slot, p, class);
        loop {
            if self.at(end) != b',' || end >= self.lim() {
                break;
            }
            let next = self.spaces(end + 1).min(self.lim());
            let item_end = self.run_of(item_slot, next, class);
            if item_end == next {
                break;
            }
            end = item_end;
        }
        if let Some(cell) = self.x.runs.get(slot) {
            cell.set((p, end));
        }
        end
    }

    /// `\b\w+(?:,\s*\w+)*(?=\s*:=)`
    pub(in crate::go) fn variable_assignment_at0(&self, p: usize) -> Option<usize> {
        if p >= self.lim() || self.word_at(p).is_none() || self.word_before(p) {
            return None;
        }
        let end = self.comma_list(2, 0, p, |lx: &Self, i: usize| lx.word_at(i).is_some());
        let after = self.spaces(end).min(self.lim());
        self.starts(after, b":=").then_some(end)
    }

    /// `\b[*.\w]+(?:,\s*[*.\w]+)*(?=\s*=(?!=))`
    pub(in crate::go) fn variable_assignment_at1(&self, p: usize) -> Option<usize> {
        let in_class = |lx: &Self, i: usize| matches!(lx.at(i), b'*' | b'.') || lx.class_word_at(i);
        if p >= self.lim() || !in_class(self, p) || self.word_before(p) == self.word_at(p).is_some()
        {
            return None;
        }
        let end = self.comma_list(3, 1, p, in_class);
        let after = self.spaces(end).min(self.lim());
        (self.at(after) == b'=' && after < self.lim() && self.at(after + 1) != b'=').then_some(end)
    }

    /// `\b([.\w]+:(?!=))`
    pub(in crate::go) fn property_variables(&mut self, p: usize) -> Option<usize> {
        let in_class = |lx: &Self, i: usize| lx.at(i) == b'.' || lx.class_word_at(i);
        if p >= self.lim() || !in_class(self, p) || self.word_before(p) == self.word_at(p).is_some()
        {
            return None;
        }
        let end = self.run_of(4, p, in_class);
        (self.at(end) == b':' && end < self.lim() && self.at(end + 1) != b'=').then(|| {
            self.capture(1, p, end + 1);
            end + 1
        })
    }
}
