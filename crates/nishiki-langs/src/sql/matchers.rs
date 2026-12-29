//! The grammar's regular expressions as hand-written matchers.
//!
//! Each matcher reproduces its expression at a position, including where its
//! backtracking lands.
//! `Onig`'s `\s`, `\d` and `\w` read non-ASCII characters.
//! Those classes go through the table the JSON lexer measured on Shiki.
//! The keyword rules are case-insensitive for ASCII words.

mod scan;
mod statements;

use super::engine::{Closer, Hit, Lexer};
use super::rules::Pattern;
use super::scope::S;
use super::state::Rule;
use super::words::{FUNCTIONS, GLOBALS, KEYWORDS};
use crate::case_fold;
use crate::classes::{
    digit_width, is_ascii_space, is_ascii_word, space_width, word_before, word_width,
};
use crate::utf8::char_len;

/// The length of the longest word of the keyword, function and global
/// tables.
/// A word longer than it is in none of them.
pub(super) const LONGEST: usize = longest();

/// [`LONGEST`], computed from the tables.
/// A regenerated table then cannot outgrow it.
const fn longest() -> usize {
    let mut max = 0;
    let mut rest = KEYWORDS;
    while let Some((&word, tail)) = rest.split_first() {
        max = max_len(max, word);
        rest = tail;
    }
    let mut rest = FUNCTIONS;
    while let Some((&(word, _), tail)) = rest.split_first() {
        max = max_len(max, word);
        rest = tail;
    }
    let mut rest = GLOBALS;
    while let Some((&word, tail)) = rest.split_first() {
        max = max_len(max, word);
        rest = tail;
    }
    max
}

/// The greater of `max` and the length of `word`.
const fn max_len(max: usize, word: &str) -> usize {
    if word.len() > max { word.len() } else { max }
}

impl Lexer<'_> {
    // Characters.

    /// The width of the white space character at `i`, 0 when there is none.
    /// The line feed at the end of a line is white space.
    pub(super) fn space_w(&self, i: usize) -> usize {
        if i == self.lim() { usize::from(self.nl) } else { space_width(self.s, i) }
    }

    /// Whether a word starts at `i`: a word character after a non-word one.
    ///
    /// It is `#[inline]` because the keyword matchers, in another module, ask
    /// it at most positions.
    /// At the default sixteen codegen units, a generic method that is not
    /// `#[inline]` is called out of line across modules (`bench/AGENTS.md`
    /// rule 13).
    #[inline]
    pub(super) fn word_start(&self, i: usize) -> bool {
        let starts = match self.s.get(i) {
            Some(&b) if b < 0x80 => is_ascii_word(b),
            Some(_) => word_width(self.s, i) > 0,
            None => false,
        };
        if !starts {
            return false;
        }
        match i.checked_sub(1).and_then(|j| self.s.get(j)) {
            Some(&b) if b < 0x80 => !is_ascii_word(b),
            Some(_) => !word_before(self.s, i),
            None => true,
        }
    }

    /// The end of the word character run from `i`.
    #[inline]
    pub(super) fn word_run(&self, mut i: usize) -> usize {
        let from = i;
        let (start, end) = self.x.run.get();
        if start == from {
            return end;
        }
        let bytes = self.s;
        let lim = self.lim();
        while i < lim
            && let Some(&b) = bytes.get(i)
        {
            if b < 0x80 {
                if is_ascii_word(b) {
                    i += 1;
                    continue;
                }
                break;
            }
            i = self.word_run_utf8(i);
            break;
        }
        self.spend(i - from);
        self.x.run.set((from, i));
        i
    }

    #[cold]
    #[inline(never)]
    fn word_run_utf8(&self, mut i: usize) -> usize {
        while let width @ 1.. = word_width(self.s, i) {
            i += width;
        }
        i
    }

    /// The end of the digit run from `i`.
    #[inline]
    pub(super) fn digits(&self, mut i: usize) -> usize {
        let bytes = self.s;
        let lim = self.lim();
        while i < lim
            && let Some(&b) = bytes.get(i)
        {
            if b < 0x80 {
                if b.is_ascii_digit() {
                    i += 1;
                    continue;
                }
                break;
            }
            let width = digit_width(bytes, i);
            if width == 0 {
                break;
            }
            i += width;
        }
        i
    }

    /// The end of the white space from `i`, the regex `\s*`.
    #[inline]
    pub(super) fn spaces(&self, mut i: usize) -> usize {
        let from = i;
        let bytes = self.s;
        let lim = self.lim();
        while i < lim
            && let Some(&b) = bytes.get(i)
        {
            if b < 0x80 {
                if is_ascii_space(b) {
                    i += 1;
                    continue;
                }
                break;
            }
            let width = space_width(bytes, i);
            if width == 0 {
                break;
            }
            i += width;
        }
        if i == lim && self.nl {
            i += 1;
        }
        self.spend(i - from);
        i
    }

    /// The end of the white space from `i`, the regex `\s+`.
    #[inline]
    pub(super) fn spaces1(&self, i: usize) -> Option<usize> {
        let end = self.spaces(i);
        (end > i).then_some(end)
    }

    /// The end of the ASCII word `word` at `i`, matched without regard to
    /// case, as `(?i)` reads it.
    /// A character above ASCII stands for the letters it folds to, such as
    /// `ſ` for `s` and `ß` for `ss`.
    #[inline]
    pub(super) fn lit(&self, i: usize, word: &str) -> Option<usize> {
        case_fold::literal_end(self.s, i, word.as_bytes())
    }

    /// The regex `\b` after a word that ends at `i`.
    #[inline]
    pub(super) fn bnd(&self, i: usize) -> bool {
        match self.s.get(i) {
            Some(&b) if b < 0x80 => !is_ascii_word(b),
            Some(_) => word_width(self.s, i) == 0,
            None => true,
        }
    }

    /// The first of `words` at `i` (case-insensitive) that a boundary
    /// follows.
    fn word_of(&self, i: usize, words: &[&str]) -> Option<usize> {
        words
            .iter()
            .find_map(|word| self.lit(i, word).filter(|&end| self.bnd(end)))
    }

    /// The word `i..j` lowered in `buf`, each character above ASCII as the
    /// letters it folds to.
    /// It is `None` when the result is longer than any word of the tables.
    /// It is also `None` when a character above ASCII folds to no ASCII
    /// letters.
    #[inline]
    pub(super) fn lower<'b>(
        &self,
        i: usize,
        j: usize,
        buf: &'b mut [u8; LONGEST],
    ) -> Option<&'b [u8]> {
        let slice = self.s.get(i..j)?;
        let len = slice.len();
        if let Some(dst_slice) = buf.get_mut(..len) {
            let mut ascii = true;
            for (dst, &src) in dst_slice.iter_mut().zip(slice) {
                if src >= 0x80 {
                    ascii = false;
                    break;
                }
                *dst = src.to_ascii_lowercase();
            }
            if ascii {
                return buf.get(..len);
            }
        }
        let folded = case_fold::lower_into(slice, buf)?;
        buf.get(..folded)
    }

    // Ends.

    /// The end pattern of `rule` at `p`.
    ///
    /// The arms match, in order:
    /// - `Bracket`: `\]`;
    /// - `CommentDash` and `CommentHash`: `(?!\G)`, anywhere `\G` does not;
    /// - `LineComment`: `\n`;
    /// - `BlockComment`: `\*/`;
    /// - the strings: their closing quote or brace.
    #[inline]
    pub(super) fn end_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let one = |byte: u8, scope: S| {
            (p < self.lim() && self.s.get(p) == Some(&byte))
                .then(|| Hit::new(p, p + 1).capture(0, p, p + 1, scope))
        };
        match rule {
            Rule::Root => None,
            Rule::Bracket => one(b']', S::PunctBracketEnd),
            Rule::CommentDash | Rule::CommentHash => {
                (!self.g || p != self.pos).then(|| Hit::new(p, p))
            }
            Rule::LineComment => (p == self.lim() && self.nl).then(|| Hit::new(p, p + 1)),
            Rule::BlockComment => self
                .s
                .get(p..self.lim())
                .is_some_and(|rest| rest.starts_with(b"*/"))
                .then(|| Hit::new(p, p + 2).capture(0, p, p + 2, S::PunctComment)),
            Rule::StringSingle => one(b'\'', S::PunctStrEnd),
            Rule::StringBacktick => one(b'`', S::PunctStrEnd),
            Rule::StringDouble => one(b'"', S::PunctStrEnd),
            Rule::StringBrace | Rule::StringRegex => one(b'}', S::PunctStrEnd),
        }
    }

    // Patterns.

    /// The match of `pattern` at `p`.
    ///
    /// It is `#[inline]` because `hit`, in the engine module, calls it for
    /// every candidate pattern.
    /// At the default sixteen codegen units, a generic method that is not
    /// `#[inline]` is called out of line across modules (`bench/AGENTS.md`
    /// rule 13).
    /// The matchers it calls that inline at one unit are `#[inline]` too.
    /// Without them, sixteen units ran 11% more instructions than one.
    #[inline]
    pub(super) fn pattern_at(&self, pattern: Pattern, p: usize) -> Option<Hit> {
        match pattern {
            Pattern::Variable => self.variable(p),
            Pattern::BracketChar => self.bracket_char(p),
            Pattern::Create => self.create(p),
            Pattern::Drop => self.drop_object(p),
            Pattern::DropTable => self.drop_table(p),
            Pattern::Alter => self.alter(p),
            Pattern::Types => self.types(p),
            Pattern::Modifier => self.modifier(p),
            Pattern::Number => self.number(p),
            Pattern::Dml => self.dml(p),
            Pattern::Ddl => self.ddl(p),
            Pattern::Values => self.plain_word(p, &["values"]),
            Pattern::Luw => self.luw(p),
            Pattern::Authorization => self.authorization(p),
            Pattern::In => self.plain_word(p, &["in"]),
            Pattern::CommentOn => self.comment_on(p),
            Pattern::As => self.plain_word(p, &["as"]),
            Pattern::Order => self.plain_word(p, &["desc", "asc"]),
            Pattern::Star => self.single(p, b'*'),
            Pattern::Comparison => self.comparison(p),
            Pattern::Math => self
                .single(p, b'-')
                .or_else(|| self.single(p, b'+'))
                .or_else(|| self.single(p, b'/')),
            Pattern::Concat => self.text_hit(p, b"||"),
            Pattern::Function => self.function(p),
            Pattern::DbTable => self.db_table(p),
            Pattern::StringSingleFull => self.single_quoted(p),
            Pattern::StringBacktickFull => self.closed(p, b'`', |b| b == b'`' || b == b'\\'),
            Pattern::StringDoubleFull => self.closed(p, b'"', |b| b == b'"' || b == b'#'),
            Pattern::Keyword => self.keyword(p),
            Pattern::Parens => self.parens(p),
            Pattern::Escape => self.escape(p),
            Pattern::Interpolation => self.interpolation(p),
            Pattern::BracketBegin => self.begin(p, b"[", S::PunctBracketBegin),
            Pattern::CommentDashBegin => self.comment_begin(p, b"--"),
            Pattern::CommentHashBegin => self.comment_begin(p, b"#"),
            Pattern::LineCommentBegin => self.begin(p, b"--", S::PunctComment),
            Pattern::BlockBegin => self.begin(p, b"/*", S::PunctComment),
            Pattern::StringSingleBegin => self.begin(p, b"'", S::PunctStrBegin),
            Pattern::StringBacktickBegin => self.begin(p, b"`", S::PunctStrBegin),
            Pattern::StringDoubleBegin => self.begin(p, br#"""#, S::PunctStrBegin),
            Pattern::StringBraceBegin => self.begin(p, b"%{", S::PunctStrBegin),
            Pattern::StringRegexBegin => self.begin(p, b"%r{", S::PunctStrBegin),
            Pattern::End => self.end_at(self.top_rule(), p),
        }
    }

    /// A match of the one byte `b`.
    fn single(&self, p: usize, b: u8) -> Option<Hit> {
        (p < self.lim() && self.s.get(p) == Some(&b)).then(|| Hit::new(p, p + 1))
    }

    /// A match of the text `text`.
    fn text_hit(&self, p: usize, text: &[u8]) -> Option<Hit> {
        self.s
            .get(p..self.lim())
            .is_some_and(|rest| rest.starts_with(text))
            .then(|| Hit::new(p, p + text.len()))
    }

    /// A rule's begin: `text`, scoped as its punctuation.
    fn begin(&self, p: usize, text: &[u8], scope: S) -> Option<Hit> {
        self.text_hit(p, text)
            .map(|hit| hit.capture(0, p, p + text.len(), scope))
    }

    /// `[!<>]?=|<>|<|>`
    fn comparison(&self, p: usize) -> Option<Hit> {
        let b = *self.s.get(p).filter(|_| p < self.lim())?;
        let next = self.at(p + 1);
        let width = if next == b'=' && matches!(b, b'!' | b'<' | b'>') {
            2
        } else if b == b'=' {
            1
        } else if b == b'<' && next == b'>' {
            2
        } else if matches!(b, b'<' | b'>') {
            1
        } else {
            return None;
        };
        Some(Hit::new(p, p + width))
    }

    /// `((?<!@)@)\b(\w+)\b`
    fn variable(&self, p: usize) -> Option<Hit> {
        if self.at(p) != b'@' || p >= self.lim() || (p > 0 && self.s.get(p - 1) == Some(&b'@')) {
            return None;
        }
        let end = self.word_run(p + 1);
        (end > p + 1).then(|| Hit::new(p, end))
    }

    /// `\[|\]\]` inside brackets.
    fn bracket_char(&self, p: usize) -> Option<Hit> {
        self.single(p, b'[').or_else(|| self.text_hit(p, b"]]"))
    }

    /// `(\()(\))`
    fn parens(&self, p: usize) -> Option<Hit> {
        self.text_hit(p, b"()").map(|hit| {
            hit.capture(0, p, p + 1, S::PunctScopeBegin)
                .capture(1, p + 1, p + 2, S::PunctScopeEnd)
        })
    }

    /// `\\.`
    fn escape(&self, p: usize) -> Option<Hit> {
        if p + 1 < self.lim()
            && self.s.get(p) == Some(&b'\\')
            && let Some(&next) = self.s.get(p + 1)
        {
            return Some(Hit::new(p, p + 1 + char_len(next)));
        }
        None
    }

    /// `(#\{)([^\}]*)(\})`
    fn interpolation(&self, p: usize) -> Option<Hit> {
        if !self.s.get(p..self.lim())?.starts_with(b"#{") {
            return None;
        }
        let close = self.find_closer(Closer::Brace, p + 2)?;
        Some(
            Hit::new(p, close + 1)
                .capture(0, p, p + 2, S::PunctStrBegin)
                .capture(1, close, close + 1, S::PunctStrEnd),
        )
    }

    /// `(?:(?<![a-zA-Z0-9_])(N))?(')[^']*(')`
    fn single_quoted(&self, p: usize) -> Option<Hit> {
        let quote = match self.at(p) {
            b'\'' if p < self.lim() => p,
            b'N' if p < self.lim()
                && self.at(p + 1) == b'\''
                && p + 1 < self.lim()
                && !self
                    .prev(p)
                    .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_') =>
            {
                p + 1
            }
            _ => return None,
        };
        let close = self.find_closer(Closer::Quote, quote + 1)?;
        Some(
            Hit::new(p, close + 1)
                .capture(0, quote, quote + 1, S::PunctStrBegin)
                .capture(1, close, close + 1, S::PunctStrEnd),
        )
    }

    /// `(q)[^q...]*(q)`: a string closed on the line.
    /// Its body has none of the bytes `stop` takes.
    fn closed(&self, p: usize, quote: u8, stop: impl Fn(u8) -> bool) -> Option<Hit> {
        if p >= self.lim() || self.s.get(p) != Some(&quote) {
            return None;
        }
        let body = self
            .s
            .get(p + 1..self.lim())
            .unwrap_or_default()
            .iter()
            .position(|&b| stop(b))?;
        self.spend(body);
        let close = p + 1 + body;
        (self.s.get(close) == Some(&quote)).then(|| {
            Hit::new(p, close + 1)
                .capture(0, p, p + 1, S::PunctStrBegin)
                .capture(1, close, close + 1, S::PunctStrEnd)
        })
    }

    /// `(^[ \t]+)?(?=--)` and `(^[ \t]+)?(?=#)`
    fn comment_begin(&self, p: usize, text: &[u8]) -> Option<Hit> {
        if p == 0 && matches!(self.at(0), b' ' | b'\t') {
            let end = self
                .s
                .get(..self.lim())
                .unwrap_or_default()
                .iter()
                .take_while(|&&b| matches!(b, b' ' | b'\t'))
                .count();
            self.spend(end);
            return self
                .s
                .get(end..self.lim())
                .is_some_and(|rest| rest.starts_with(text))
                .then(|| Hit::new(0, end).capture(0, 0, end, S::LeadingSpace));
        }
        self.s
            .get(p..self.lim())
            .is_some_and(|rest| rest.starts_with(text))
            .then(|| Hit::new(p, p))
    }

    /// A whole word of `words`, case-insensitive: `\b(word|...)\b`.
    fn plain_word(&self, p: usize, words: &[&str]) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        self.word_of(p, words).map(|end| Hit::new(p, end))
    }
}
