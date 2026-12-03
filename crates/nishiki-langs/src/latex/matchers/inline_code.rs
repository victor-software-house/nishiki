//! Matchers for `verbatim` and inline-code LaTeX commands.

use memchr::{memchr, memchr2, memmem, memrchr};

use super::super::engine::Lexer;
use crate::classes::is_space;
use crate::rules::Chars;

/// What one code argument of an inline code command contains: a delimited
/// body, or a braced one.
#[derive(Clone, Copy)]
enum Body {
    /// `([^…])(.*?)(\N)`: the delimiter, the text up to its next copy and
    /// that copy.
    Delimited {
        open: usize,
        text: usize,
        close: usize,
        end: usize,
    },
    /// `(\{)(.*?)(})`: the brace, the text up to the next `}` and the `}`.
    Braced { open: usize, close: usize },
}

impl Lexer<'_> {
    /// `\\(?:[Vv]|spv)erb\*?` at `p`: where it ends.
    fn verb_name(&self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let stem = self.lit(name, b"spv").or_else(|| {
            (matches!(self.at(name), b'V' | b'v') && name < self.lim()).then_some(name + 1)
        })?;
        let end = self.lit(stem, b"erb")?;
        Some(self.star_end(end))
    }

    /// `VerbMacroAt0`: `\verb \scantokens{`.
    pub(super) fn verb_scantokens(&mut self, p: usize) -> Option<usize> {
        let name = self.verb_name(p)?;
        let scan = self.space_end(name);
        let scan_end = self.lit(scan, b"\\scantokens")?;
        let end = self.lit(scan_end, b"{")?;
        self.capture(1, p, name);
        self.capture(2, p, p + 1);
        self.capture(3, scan, scan_end);
        self.capture(4, scan, scan + 1);
        self.capture(5, scan_end, end);
        Some(end)
    }

    /// `VerbMacroAt1`: `\verb`, its delimiter, the text up to the next copy of
    /// it, and that copy or the end of the line.
    ///
    /// The delimiter is the first character after the blanks: any one after a
    /// blank, or one that is not a letter.
    /// When none stands there, the blanks give back their last character.
    pub(super) fn verb(&mut self, p: usize) -> Option<usize> {
        let name = self.verb_name(p)?;
        let blanks = self.space_end(name);
        let open = match self.char_at(blanks) {
            Some((c, _)) if blanks < self.lim() && (blanks > name || !c.is_ascii_alphabetic()) => {
                blanks
            }
            _ if blanks > name => self.char_start_before(blanks),
            _ => return None,
        };
        let text = if open == self.lim() {
            open + 1
        } else {
            self.char_end(open)
        };
        let delimiter = self.text(open, text);
        let close = if open == self.lim() {
            text
        } else {
            memmem::find(self.text(text, self.lim()), delimiter).map_or(self.lim(), |k| text + k)
        };
        let end = if close < self.lim() {
            close + delimiter.len()
        } else {
            close
        };
        self.capture(1, p, name);
        self.capture(2, p, p + 1);
        self.capture(3, open, text);
        self.capture(4, text, close);
        self.capture(5, close, end);
        Some(end)
    }

    /// `InlineCodeMacroAt0`: `\addplot`, its options, `gnuplot`, more options
    /// and the `{` of the gnuplot code.
    pub(super) fn addplot(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\addplot")?;
        let plus = if self.at(name) == b'+' && name < self.lim() {
            name + 1
        } else {
            name
        };
        let (first, (second, gnuplot, brace)) = self.greedy_brackets(plus, |lexer, i| {
            let gnuplot = lexer.space_end(i);
            let after = lexer.lit(gnuplot, b"gnuplot")?;
            let (second, brace) = lexer.greedy_brackets(lexer.space_end(after), |lexer, j| {
                let brace = lexer.space_end(j);
                lexer.lit(brace, b"{").map(|_| brace)
            })?;
            Some((second, gnuplot, brace))
        })?;
        self.capture(1, p, name);
        self.capture(2, p, p + 1);
        if let Some((start, end)) = first {
            self.capture(3, start, end);
        }
        self.capture(4, gnuplot, gnuplot + 7);
        if let Some((start, end)) = second {
            self.capture(5, start, end);
        }
        self.capture(6, brace, brace + 1);
        Some(brace + 1)
    }

    /// `InlineCodeMacroAt0End`: `};` closing an `\addplot gnuplot` body.
    pub(super) fn addplot_end(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let end = self.lit(start, b"};")?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `InlineCodeMacroAt1`: `\mint` or `\mintinline`, an optional `[…]`,
    /// `{language}` and the code.
    pub(super) fn mint(&mut self, p: usize) -> Option<usize> {
        let mint = self.lit(p, b"\\mint")?;
        for name_end in [Some(mint), self.lit(mint, b"inline")]
            .into_iter()
            .flatten()
        {
            let found = self.optional_bracket(name_end, |lexer, i| {
                let open = lexer.lit(i, b"{")?;
                let close = lexer.skip(open, |b| b.is_ascii_alphabetic());
                let after = lexer.lit(close, b"}")?;
                lexer
                    .code_body(after, letter_or_brace)
                    .map(|body| (i, close, body))
            });
            if let Some((bracket_end, (open, close, body))) = found {
                self.capture(1, p, name_end);
                self.capture(2, p, p + 1);
                self.capture(3, name_end, bracket_end);
                self.capture(4, open, open + 1);
                self.capture(5, close, close + 1);
                return Some(self.capture_body(body, 6));
            }
        }
        None
    }

    /// `InlineCodeMacroAt2`: `\<lowercase>inline` commands.
    pub(super) fn generic_inline_code(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let name_end = self.skip(name, |b| b.is_ascii_alphabetic());
        let word = self.text(name, name_end);
        let inline =
            word.len() > 6 && word.ends_with(b"inline") && word.iter().all(u8::is_ascii_lowercase);
        if !inline {
            return None;
        }
        self.inline_code(p, name_end, letter_or_brace)
    }

    /// `InlineCodeMacroAt3`: `\py` and its `pythontex` inline commands.
    pub(super) fn python_inline_code(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let name_end = self.skip(name, |b| b.is_ascii_alphabetic());
        if !python_inline(self.text(name, name_end)) {
            return None;
        }
        self.inline_code(p, name_end, |c| {
            c.is_ascii_alphabetic()
                || matches!(c, ']' | '(' | ')' | ',' | ';' | '[' | '{' | '}')
                || is_space(c)
        })
    }

    /// `InlineCodeMacroAt4`: `\jl`, `\julia` and their `c`/`v` variants.
    pub(super) fn julia_inline_code(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let name_end = self.skip(name, |b| b.is_ascii_alphabetic());
        let word = self.text(name, name_end);
        let stem = word
            .strip_suffix(b"c")
            .or_else(|| word.strip_suffix(b"v"))
            .unwrap_or(word);
        let julia =
            [&b"jl"[..], b"julia"].contains(&word) || [&b"jl"[..], b"julia"].contains(&stem);
        if !julia {
            return None;
        }
        self.inline_code(p, name_end, letter_or_brace)
    }

    /// `InlineCodeMacroAt25`: `\sys_get_shell:nnN{` or `\sys_get_shell:nnNTF{`.
    pub(super) fn sys_get_shell(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\sys_get_shell:nnN")?;
        let name = self.lit(name, b"TF").unwrap_or(name);
        let name = name + self.space_at(name);
        let end = self.lit(name, b"{")?;
        self.capture(1, p, name);
        self.capture(2, p, p + 1);
        self.capture(3, name, end);
        Some(end)
    }

    /// `((?:\[[^\[]*?])?)` and the code of an inline code command at
    /// `name_end`, the delimiter any character that `excluded` rejects.
    fn inline_code(
        &mut self,
        p: usize,
        name_end: usize,
        excluded: fn(char) -> bool,
    ) -> Option<usize> {
        let (bracket_end, body) =
            self.optional_bracket(name_end, |lexer, i| lexer.code_body(i, excluded))?;
        self.capture(1, p, name_end);
        self.capture(2, p, p + 1);
        self.capture(3, name_end, bracket_end);
        Some(self.capture_body(body, 4))
    }

    /// `(?:\[[^\[]*?])?` at `i` and then `rest`, tried in the regex's order:
    /// the group up to each `]` before the next `[`, nearest first, and then
    /// no group.
    fn optional_bracket<T>(
        &self,
        i: usize,
        rest: impl Fn(&Self, usize) -> Option<T>,
    ) -> Option<(usize, T)> {
        if self.at(i) == b'[' && i < self.lim() {
            let mut j = i + 1;
            while let Some(k) = memchr2(b'[', b']', self.text(j, self.lim())) {
                let at = j + k;
                if self.at(at) == b'[' {
                    break;
                }
                if let Some(found) = rest(self, at + 1) {
                    return Some((at + 1, found));
                }
                j = at + 1;
            }
        }
        rest(self, i).map(|found| (i, found))
    }

    /// `(?:([DELIMITER])(.*?)(\N)|(\{)(.*?)(}))` at `i`, the delimiter any
    /// character that `excluded` rejects.
    fn code_body(&self, i: usize, excluded: fn(char) -> bool) -> Option<Body> {
        let (c, text) = self.char_at(i)?;
        if i < self.lim() && !excluded(c) {
            let delimiter = self.text(i, text);
            let k = memmem::find(self.text(text, self.lim()), delimiter)?;
            let close = text + k;
            return Some(Body::Delimited {
                open: i,
                text,
                close,
                end: close + delimiter.len(),
            });
        }
        if c != '{' || i >= self.lim() {
            return None;
        }
        let close = i + 1 + memchr(b'}', self.text(i + 1, self.lim()))?;
        Some(Body::Braced { open: i, close })
    }

    /// Records `body` as groups `first` to `first + 5`: the first three for
    /// a delimited body, the last three for a braced one.
    fn capture_body(&mut self, body: Body, first: usize) -> usize {
        match body {
            Body::Delimited {
                open,
                text,
                close,
                end,
            } => {
                self.capture(first, open, text);
                self.capture(first + 1, text, close);
                self.capture(first + 2, close, end);
                end
            }
            Body::Braced { open, close } => {
                self.capture(first + 3, open, open + 1);
                self.capture(first + 4, open + 1, close);
                self.capture(first + 5, close, close + 1);
                close + 1
            }
        }
    }

    /// `(\[[^\[]*])*` at `i` and then `rest`, tried in the regex's order.
    ///
    /// Each group takes its text up to the last `]` before the next `[`.
    /// A group whose last `]` a `[` follows can be followed by another.
    ///
    /// When `rest` fails, the last group gives back to its earlier `]`s, from
    /// the right; then the group before it does, and then no group is tried.
    /// The first value is the last group's span.
    fn greedy_brackets<T>(
        &self,
        i: usize,
        rest: impl Fn(&Self, usize) -> Option<T>,
    ) -> Option<(Option<(usize, usize)>, T)> {
        let lim = self.lim();
        let next_open = |from: usize| memchr(b'[', self.text(from, lim)).map_or(lim, |k| from + k);
        let mut last = None;
        let mut s = i;
        while self.at(s) == b'[' && s < lim {
            let q = next_open(s + 1);
            if memchr(b']', self.text(s + 1, q)).is_none() {
                break;
            }
            last = Some(s);
            if q < lim && self.at(q - 1) == b']' {
                s = q;
            } else {
                break;
            }
        }
        if let Some(mut s) = last {
            let mut q = next_open(s + 1);
            loop {
                let mut end = q;
                while let Some(k) = memrchr(b']', self.text(s + 1, end)) {
                    let close = s + 1 + k;
                    if let Some(found) = rest(self, close + 1) {
                        return Some((Some((s, close + 1)), found));
                    }
                    end = close;
                }
                if s <= i {
                    break;
                }
                q = s;
                let Some(k) = memrchr(b'[', self.text(i, s)) else {
                    break;
                };
                s = i + k;
            }
        }
        rest(self, i).map(|found| (None, found))
    }
}

/// The commands of `InlineCodeMacroAt3`: `\py` and its kin, with an optional
/// `c` or `v`, and `\pyq`, `\pycq` and `\pyif`.
fn python_inline(word: &[u8]) -> bool {
    const STEMS: &[&[u8]] = &[
        b"py",
        b"pycon",
        b"pylab",
        b"pylabcon",
        b"sympy",
        b"sympycon",
    ];
    let stem = word.strip_suffix(b"c").or_else(|| word.strip_suffix(b"v"));
    STEMS.contains(&word)
        || stem.is_some_and(|stem| STEMS.contains(&stem))
        || [&b"pyq"[..], b"pycq", b"pyif"].contains(&word)
}

/// `[A-Za-{]`: what an inline code delimiter cannot be.
fn letter_or_brace(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '{'
}
