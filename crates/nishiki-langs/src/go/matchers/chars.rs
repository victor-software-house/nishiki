//! The runs of characters the grammar's expressions are built from, which
//! its lookaheads and lookbehinds look at, on the shared character classes of
//! [`Chars`].

use memchr::memchr;

use super::super::engine::Lexer;
use crate::classes;
use crate::rules::Chars;

impl Lexer<'_> {
    /// Forgets the remembered runs when the end of the text has moved since
    /// they were found.
    pub(in crate::go) fn sync_runs(&self) {
        let end = self.lim() * 2 + usize::from(self.nl);
        if self.x.runs_end.get() != end {
            self.x.runs_end.set(end);
            self.x.space_run.set((usize::MAX, 0));
            for run in &self.x.runs {
                run.set((usize::MAX, 0));
            }
        }
    }

    /// The end of the white space from `p`: `\s*`.
    #[inline]
    pub(in crate::go) fn spaces(&self, p: usize) -> usize {
        if let Some(&b) = self.s.get(p)
            && b > b' '
            && b < 0x80
        {
            self.spend(1);
            return p;
        }
        self.spaces_slow(p)
    }

    /// Cached white-space scan for [`Lexer::spaces`] when `p` may stand on
    /// white space or at end of line.
    fn spaces_slow(&self, p: usize) -> usize {
        self.sync_runs();
        let (from, to) = self.x.space_run.get();
        if from <= p && p < to {
            self.spend(1);
            return to;
        }
        let i = self.space_end(p);
        self.spend(i - p + 1);
        if i > p {
            self.x.space_run.set((p, i));
        }
        i
    }

    /// Whether the character at `p` is a hex digit, `\h`.
    pub(in crate::go) fn hex_at(&self, p: usize) -> bool {
        p < self.lim() && self.at(p).is_ascii_hexdigit()
    }

    /// Whether the character at `p` matches `\w` inside a character class
    /// (`[\w]`), as Oniguruma 6.9.8 reads it.
    ///
    /// Oniguruma's bare `\w` includes the six Latin-1 `No` characters
    /// (`²`, `³`, `¹`, `¼`, `½`, `¾`), while `[\w]` excludes them.
    #[inline]
    pub(in crate::go) fn class_word_at(&self, p: usize) -> bool {
        if p >= self.lim() {
            return false;
        }
        let b = self.at(p);
        if b < 0x80 {
            return classes::is_ascii_word(b);
        }
        self.class_word_wide(p)
    }

    /// Non-ASCII branch of [`Lexer::class_word_at`], kept out of line.
    #[cold]
    #[inline(never)]
    fn class_word_wide(&self, p: usize) -> bool {
        self.char_at(p).is_some_and(|(c, _)| {
            !matches!(c, '²' | '³' | '¹' | '¼' | '½' | '¾') && classes::is_word(c)
        })
    }

    /// The end of the run from `p` of `[\w]` characters and the ASCII bytes
    /// `extra` accepts: a class such as `[*.\w]`.
    pub(in crate::go) fn words_and(&self, p: usize, extra: impl Fn(u8) -> bool) -> usize {
        let mut i = p;
        while i < self.lim() {
            let b = self.at(i);
            if b < 0x80 {
                if !(extra(b) || b.is_ascii_alphanumeric() || b == b'_') {
                    break;
                }
                i += 1;
            } else if self.class_word_wide(i) {
                i = self.char_end(i);
            } else {
                break;
            }
        }
        self.spend(i - p + 1);
        i
    }

    /// The end of `[.\w]*` from `p`.
    pub(in crate::go) fn dot_words(&self, p: usize) -> usize {
        self.words_and(p, |b| b == b'.')
    }

    /// The end of `[*.\w]*` from `p`.
    pub(in crate::go) fn star_dot_words(&self, p: usize) -> usize {
        self.words_and(p, |b| matches!(b, b'*' | b'.'))
    }

    /// The end of `[]*.\[\w]*` from `p`: a type with its slice and pointer
    /// marks.
    pub(in crate::go) fn type_run(&self, p: usize) -> usize {
        self.words_and(p, |b| matches!(b, b']' | b'*' | b'.' | b'['))
    }

    /// The end of `[]*\[]+{0,1}` from `p`: slice and pointer marks.
    pub(in crate::go) fn marks(&self, p: usize) -> usize {
        self.skip(p, |b| matches!(b, b']' | b'*' | b'['))
    }

    /// The end of the text with its line feed: where `[\s\S]+` stops.
    pub(in crate::go) fn text_end(&self) -> usize {
        self.lim() + usize::from(self.nl)
    }

    /// `/[*/].*` at `p`: the end of a comment that runs to the end of the
    /// line.
    pub(in crate::go) fn trailing_comment(&self, p: usize) -> Option<usize> {
        (self.at(p) == b'/' && p + 1 < self.lim() && matches!(self.at(p + 1), b'*' | b'/'))
            .then(|| self.lim())
    }

    /// The first `close` at or after `p` in the text: where `[^close]*close`
    /// ends its run.
    pub(in crate::go) fn find_byte(&self, p: usize, close: u8) -> Option<usize> {
        let found = self
            .s
            .get(p..self.lim())
            .and_then(|rest| memchr(close, rest))
            .map(|at| p + at);
        self.spend(found.map_or_else(|| self.lim().saturating_sub(p), |at| at - p) + 1);
        found
    }
}
