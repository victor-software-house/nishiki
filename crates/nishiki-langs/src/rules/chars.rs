//! The character classes the matchers of the grammars on the rule engine
//! share.
//!
//! They are `\w`, `\s`, `\d` and `\b` as Oniguruma reads them in UTF-8, and the
//! literal and keyword tests built on them.

use super::{Grammar, Lexer};
use crate::bytes;
use crate::classes::{is_ascii_word, is_digit, is_space, is_word};
#[cfg(any(
    test,
    feature = "lang-cpp",
    feature = "lang-elixir",
    feature = "lang-gdscript",
    feature = "lang-go",
    feature = "lang-jinja",
    feature = "lang-latex",
    feature = "lang-nix",
    feature = "lang-objective-c",
    feature = "lang-perl",
    feature = "lang-postcss",
    feature = "lang-python",
    feature = "lang-ruby",
    feature = "lang-sass",
    feature = "lang-scala",
    feature = "lang-zig"
))]
use crate::word_set::WordSet;

/// The character classes and literal tests that the matchers of every grammar
/// on the rule engine share.
///
/// A method of the same name that a language defines on its own lexer takes
/// precedence.
/// A language therefore moves to these one at a time.
pub(crate) trait Chars {
    /// The width of the `\w` character at `i`, when there is one.
    fn word_at(&self, i: usize) -> Option<usize>;

    /// Whether the character before `i` is a `\w`.
    fn word_before(&self, i: usize) -> bool;

    /// The regex `\b` at `i`.
    fn boundary(&self, i: usize) -> bool;

    /// The width of the `\s` character at `i`, which includes the line feed
    /// that ends the line.
    fn space_at(&self, i: usize) -> usize;

    /// The end of the run of `\w` characters from `i`.
    fn word_end(&self, i: usize) -> usize;

    /// The end of the `\s*` from `i`.
    fn space_end(&self, i: usize) -> usize;

    /// The end of the run of `\d` characters from `i`.
    fn digit_end(&self, i: usize) -> usize;

    /// Whether the character before `i` is `byte`.
    fn prev_is(&self, i: usize, byte: u8) -> bool;

    /// Where the character that ends at `i` starts; the line feed after the
    /// text is one character.
    fn char_start_before(&self, i: usize) -> usize;

    /// The end of `text` at `i` when the line has it there.
    fn lit(&self, i: usize, text: &[u8]) -> Option<usize>;

    /// The end of the word `text` at `i`, with `\b` before and after it.
    fn keyword(&self, i: usize, text: &[u8]) -> Option<usize>;

    /// [`Chars::keyword`], kept out of line.
    ///
    /// Less, Lua, SCSS and Ruby call it.
    /// Their matchers absorb an inlined `keyword` and compile worse.
    fn keyword_out_of_line(&self, i: usize, text: &[u8]) -> Option<usize>;

    /// The end of the word at `i` when `\b` contains before it and the whole
    /// word is one of `words`.
    ///
    /// This is what `\b(a|b|c)\b` accepts when no word of the list is a prefix
    /// of a word that follows it.
    fn word_in(&self, i: usize, words: &[&[u8]]) -> Option<usize>;

    /// Like [`Chars::word_in`], using a precomputed [`WordSet`].
    #[cfg(any(
        test,
        feature = "lang-cpp",
        feature = "lang-elixir",
        feature = "lang-gdscript",
        feature = "lang-go",
        feature = "lang-jinja",
        feature = "lang-latex",
        feature = "lang-nix",
        feature = "lang-objective-c",
        feature = "lang-perl",
        feature = "lang-postcss",
        feature = "lang-python",
        feature = "lang-ruby",
        feature = "lang-sass",
        feature = "lang-scala",
        feature = "lang-zig"
    ))]
    fn word_in_set(&self, i: usize, set: &WordSet) -> Option<usize>;
}

/// Every method is `#[inline]`.
///
/// A language's matchers call them in their own codegen unit.
/// Without it, Python lexed about 3% slower than with the inherent copies these
/// replace.
impl<G: Grammar> Chars for Lexer<'_, G> {
    /// The width of the `\w` character at `i`, when there is one.
    #[inline]
    fn word_at(&self, i: usize) -> Option<usize> {
        match self.s.get(i) {
            None => None,
            Some(&b) if b < 0x80 => is_ascii_word(b).then_some(1),
            Some(_) => {
                let (c, end) = self.char_at(i)?;
                is_word(c).then_some(end - i)
            }
        }
    }

    /// Whether the character before `i` is a `\w`.
    #[inline]
    fn word_before(&self, i: usize) -> bool {
        match i.checked_sub(1).and_then(|k| self.s.get(k)) {
            Some(&b) if b < 0x80 => is_ascii_word(b),
            Some(_) => self.char_before(i).is_some_and(is_word),
            None => false,
        }
    }

    /// The regex `\b` at `i`.
    #[inline]
    fn boundary(&self, i: usize) -> bool {
        self.word_before(i) != self.word_at(i).is_some()
    }

    /// The width of the `\s` character at `i`, which includes the line feed
    /// that ends the line.
    #[inline]
    fn space_at(&self, i: usize) -> usize {
        if i > self.lim() {
            return 0;
        }
        let b = self.at(i);
        if b < 0x80 {
            return usize::from(matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r'));
        }
        match self.char_at(i) {
            Some((c, end)) if is_space(c) => end - i,
            _ => 0,
        }
    }

    /// The end of the run of `\w` characters from `i`.
    #[inline]
    fn word_end(&self, i: usize) -> usize {
        let bytes = self.s;
        let lim = bytes.len();
        if i >= lim {
            return i;
        }
        let first = bytes[i];
        if first < 0x80 && !is_ascii_word(first) {
            return i;
        }
        let (memo_from, memo_to) = self.word_memo.get();
        let (memo_from, memo_to) = (
            usize::try_from(memo_from).unwrap_or(0),
            usize::try_from(memo_to).unwrap_or(0),
        );
        if memo_from <= i && i < memo_to {
            self.spend(memo_to - i);
            return memo_to;
        }
        let end = if first < 0x80 {
            let mut end = i + 1;
            while end < lim {
                let b = bytes[end];
                if b < 0x80 {
                    if is_ascii_word(b) {
                        end += 1;
                        continue;
                    }
                    break;
                }
                end = self.word_end_utf8(end);
                break;
            }
            end
        } else {
            self.word_end_utf8(i)
        };
        self.spend(end - i);
        if let (Ok(from), Ok(to)) = (u32::try_from(i), u32::try_from(end)) {
            self.word_memo.set((from, to));
        }
        end
    }

    /// The end of the `\s*` from `i`.
    #[inline]
    fn space_end(&self, mut i: usize) -> usize {
        let bytes = self.s;
        let lim = bytes.len();
        while i < lim {
            let b = bytes[i];
            if b < 0x80 {
                if matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
                    i += 1;
                    continue;
                }
                return i;
            }
            return self.space_end_utf8(i);
        }
        i + usize::from(i == lim && self.nl)
    }

    /// The end of the run of `\d` characters from `i`.
    #[inline]
    fn digit_end(&self, mut i: usize) -> usize {
        while let Some((c, end)) = self.char_at(i)
            && i < self.lim()
            && is_digit(c)
        {
            i = end;
        }
        i
    }

    /// Whether the character before `i` is `byte`.
    #[inline]
    fn prev_is(&self, i: usize, byte: u8) -> bool {
        i > 0 && self.s.get(i - 1) == Some(&byte)
    }

    /// Where the character that ends at `i` starts; the line feed after the
    /// text is one character.
    #[inline]
    fn char_start_before(&self, i: usize) -> usize {
        if i > self.lim() {
            return self.lim();
        }
        let mut start = i - 1;
        while start > 0 && self.s[start] & 0xc0 == 0x80 {
            start -= 1;
        }
        start
    }

    /// The end of `text` at `i` when the line has it there. An empty `text`
    /// matches anywhere in the line, its end included, as an empty literal
    /// does in a regular expression.
    #[inline]
    fn lit(&self, i: usize, text: &[u8]) -> Option<usize> {
        if text.is_empty() {
            return (i <= self.lim()).then_some(i);
        }
        self.starts(i, text).then(|| i + text.len())
    }

    /// The end of the word `text` at `i`, with `\b` before and after it.
    ///
    /// Always inlined.
    /// C#'s `try_match` contains its hand matchers too, and is large.
    /// LLVM kept `keyword` out of line there, at a call per word pattern.
    /// Go, Swift, Java and Kotlin also run fewer instructions with it inlined.
    ///
    /// Out of line, it cost a call per word pattern.
    /// The count contains at one and at sixteen codegen units.
    #[expect(
        clippy::inline_always,
        reason = "inside C#'s large try_match, keyword went out of line"
    )]
    #[inline(always)]
    fn keyword(&self, i: usize, text: &[u8]) -> Option<usize> {
        let end = self.lit(i, text)?;
        (self.boundary(i) && self.word_at(end).is_none()).then_some(end)
    }

    /// [`Chars::keyword`], kept out of line.
    ///
    /// Less, Lua, SCSS and Ruby call it.
    /// With `keyword` inlined, Less, Lua and SCSS each ran about 6% more
    /// instructions: each language's matcher absorbed its body.
    /// Ruby ran 0.06% more, and two of its matchers went out of line.
    #[inline(never)]
    fn keyword_out_of_line(&self, i: usize, text: &[u8]) -> Option<usize> {
        self.keyword(i, text)
    }

    /// The end of the word at `i` when `\b` contains before it and the whole
    /// word is one of `words`.
    ///
    /// This is what `\b(a|b|c)\b` accepts when no word of the list is a prefix
    /// of a word that follows it.
    #[inline]
    fn word_in(&self, i: usize, words: &[&[u8]]) -> Option<usize> {
        if !self.boundary(i) {
            return None;
        }
        let end = self.word_end(i);
        let word = self.text(i, end);
        let len = word.len();
        let &first = word.first()?;
        let last = word[len - 1];
        words
            .iter()
            .any(|&cand| {
                cand.len() == len
                    && cand[0] == first
                    && cand[len - 1] == last
                    && bytes::same(cand, word)
            })
            .then_some(end)
    }

    #[cfg(any(
        test,
        feature = "lang-cpp",
        feature = "lang-elixir",
        feature = "lang-gdscript",
        feature = "lang-go",
        feature = "lang-jinja",
        feature = "lang-latex",
        feature = "lang-nix",
        feature = "lang-objective-c",
        feature = "lang-perl",
        feature = "lang-postcss",
        feature = "lang-python",
        feature = "lang-ruby",
        feature = "lang-sass",
        feature = "lang-scala",
        feature = "lang-zig"
    ))]
    #[inline]
    fn word_in_set(&self, i: usize, set: &WordSet) -> Option<usize> {
        if !self.boundary(i) {
            return None;
        }
        let end = self.word_end(i);
        set.contains(self.text(i, end)).then_some(end)
    }
}

impl<G: Grammar> Lexer<'_, G> {
    /// Cold non-ASCII continuation of [`Chars::word_end`].
    #[cold]
    #[inline(never)]
    fn word_end_utf8(&self, mut i: usize) -> usize {
        while let Some(width) = self.word_at(i) {
            i += width;
        }
        i
    }

    /// Cold non-ASCII continuation of [`Chars::space_end`].
    #[cold]
    #[inline(never)]
    fn space_end_utf8(&self, mut i: usize) -> usize {
        loop {
            let width = self.space_at(i);
            if width == 0 {
                return i;
            }
            i += width;
        }
    }
}
