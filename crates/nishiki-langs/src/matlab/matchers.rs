//! The matchers, one for each regular expression of the grammar.
//! Each is the code that decides whether its expression matches at a
//! position, where it ends, and the capture groups the grammar names.
//!
//! Each follows its expression as Oniguruma's backtracking would.
//! `\w`, `\s` and `\d` take non-ASCII characters, as in Oniguruma, through
//! [`Chars`].
//! A class such as `[^%]` takes the line feed after the text, as Oniguruma's
//! does on the line Shiki matches.

mod command;
mod declarations;
mod literals;

use super::engine::Lexer;
use super::grammar::Rx;
use crate::rules::Chars;

/// The table of `bytes`: whether each byte is one of them.
///
/// A set of bytes is looked up in a table rather than searched with
/// `<[u8]>::contains`.
///
/// On 16 bytes or more, `contains` calls `memchr`.
/// `memchr` reads bytes one at a time up to the first aligned word.
/// So its cost follows where the set sits in the binary, and another
/// language's tables can move that place.
/// A table lookup costs one load wherever the table is placed.
/// A 256-byte membership set, tested without indexing.
#[derive(Clone, Copy)]
pub(super) struct ByteSet {
    lo: u128,
    hi: u128,
}

impl ByteSet {
    pub(super) const fn contains(self, b: u8) -> bool {
        if b < 128 {
            (self.lo & (1_u128 << b)) != 0
        } else {
            (self.hi & (1_u128 << (b - 128))) != 0
        }
    }
}

const fn table(bytes: &[u8]) -> ByteSet {
    let mut lo = 0_u128;
    let mut hi = 0_u128;
    let mut rest = bytes;
    while let Some((&b, tail)) = rest.split_first() {
        if b < 128 {
            lo |= 1_u128 << b;
        } else {
            hi |= 1_u128 << (b - 128);
        }
        rest = tail;
    }
    ByteSet { lo, hi }
}

/// The words of `Constants`.
const CONSTANTS: &[&[u8]] = &[
    b"eps",
    b"false",
    b"Inf",
    b"inf",
    b"intmax",
    b"intmin",
    b"namelengthmax",
    b"NaN",
    b"nan",
    b"on",
    b"off",
    b"realmax",
    b"realmin",
    b"true",
    b"pi",
];
/// The words of `Variables`.
const VARIABLES: &[&[u8]] = &[b"nargin", b"nargout", b"varargin", b"varargout"];
/// The access words of a `properties` block's attribute list.
const ACCESS: &[&[u8]] = &[b"public", b"protected", b"private"];

/// A class of name characters that [`Lexer::name_run`] measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NameClass {
    /// `[A-Za-z][.0-9A-Z_a-z]*`.
    Dotted,
    /// `[A-Za-z][.0-9?A-Z_a-z]*`.
    Validator,
}

impl Lexer<'_> {
    /// Whether `rx` matches at `p`, and where its match ends.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per expression: the table of what each matches"
    )]
    pub(super) fn matcher(&mut self, rx: Rx, p: usize) -> Option<usize> {
        match rx {
            Rx::ClassdefAt0 => {
                let (start, end) = self.line_word(p, b"classdef")?;
                let rest = self.space_end(end);
                self.capture(2, start, end);
                if rest > self.lim() {
                    self.capture(3, rest, rest);
                    return Some(rest);
                }
                self.capture(3, rest, self.lim());
                Some(self.lim())
            }
            Rx::ClassdefAt0End => self.block_word(p, &[b"end"]),
            Rx::ClassdefAt0Capture3At0 => self.class_head(p),
            Rx::ClassdefAt0Capture3At0Capture1At0 => self.ascii_ident(p),
            Rx::ClassdefAt0Capture3At0Capture1At1 => {
                let end = self.lit(p, b"=")?;
                Some(self.space_end(end))
            }
            Rx::ClassdefAt0Capture3At0Capture1At1End => match self.at(p) {
                b',' if p < self.lim() => Some(p + 1),
                b')' if p < self.lim() => Some(p),
                _ => None,
            },
            Rx::ClassdefAt0Capture3At0Capture1At1At0 => {
                self.lit(p, b"true").or_else(|| self.lit(p, b"false"))
            }
            Rx::StringAt0 => {
                if p != 0 {
                    return None;
                }
                let bang = self.blanks(0);
                if self.at(bang) != b'!' || bang >= self.lim() {
                    return None;
                }
                let end = self.line_end_with_feed();
                self.capture(1, bang, end);
                self.capture(2, bang, bang + 1);
                Some(end)
            }
            Rx::StringAt1 => self.open_quote(p, b'\''),
            Rx::StringAt2 => self.open_quote(p, b'"'),
            Rx::StringAt1End => self.close_quote(p, b'\''),
            Rx::StringAt2End => self.close_quote(p, b'"'),
            Rx::StringAt1At0 => self.lit(p, b"''"),
            Rx::StringAt2At0 => self.lit(p, br#""""#),
            Rx::StringAt1At1 => self.lone_quote(p, b'\''),
            Rx::StringAt2At1 => self.lone_quote(p, b'"'),
            Rx::StringAt1At2 => self.format_escape(p),
            Rx::ClassdefAt0Capture3At0Capture5At0 => self.dotted_name(p),
            Rx::ClassdefAt0Capture3At0Capture5At1 => self.lit(p, b"&"),
            Rx::CommandDual => self.command_dual(p),
            Rx::LineContinuation => {
                let dots = self.lit(p, b"...")?;
                self.capture(1, p, dots);
                self.capture(2, dots, self.lim());
                Some(self.lim())
            }
            Rx::CommentsAt0 => self.comment_ahead(p, b"%%"),
            Rx::CommentsAt2 => self.comment_ahead(p, b"%"),
            Rx::CommentsAt0End => (!self.at_g(p)).then_some(p),
            Rx::CommentsAt0At0 => self.lit(p, b"%%"),
            Rx::CommentsAt2At0 => self.lit(p, b"%"),
            Rx::CommentsAt0At0End => self.line_feed_at(p).then_some(p + 1),
            Rx::CommentsAt0At0At0 => {
                if !self.at_g(p) {
                    return None;
                }
                if p > self.lim() {
                    return Some(p);
                }
                let end = self.blanks(p);
                (end < self.lim() || !self.nl).then_some(end)
            }
            Rx::CommentsAt0At0At0End => self.line_feed_at(p).then_some(p),
            Rx::CommentBlock => {
                if p != 0 {
                    return None;
                }
                let open = self.blanks(0);
                let brace = self.lit(open, b"%{")?;
                let feed = self.blanks(brace);
                self.line_feed_at(feed).then(|| {
                    self.capture(1, 0, open);
                    feed + 1
                })
            }
            Rx::CommentBlockEnd => {
                if p != 0 {
                    return None;
                }
                let close = self.lit(self.blanks(0), b"%}")?;
                let end = self.blanks(close);
                if self.line_feed_at(end) {
                    return Some(end + 1);
                }
                self.at_eol(end).then_some(end)
            }
            Rx::CommentBlockAt1 => {
                (p == 0 && self.line_feed_at(self.lim())).then(|| self.lim() + 1)
            }
            Rx::ConjugateTranspose => {
                let after_text = p > 0 && self.space_at(self.char_start_before(p)) == 0;
                (after_text && self.at(p) == b'\'' && p < self.lim()).then_some(p + 1)
            }
            Rx::Transpose => self.lit(p, b".'"),
            Rx::Constants => self.unqualified_word(p, CONSTANTS),
            Rx::Variables => self.unqualified_word(p, VARIABLES),
            Rx::Numbers => self.number(p),
            Rx::Operators => self.spaced_operator(p),
            Rx::ClassdefAt0At0 => self.section(p, b"properties"),
            Rx::ClassdefAt0At1 => self.section(p, b"methods"),
            Rx::ClassdefAt0At2 => self.section(p, b"events"),
            Rx::ClassdefAt0At3 => self.section(p, b"enumeration"),
            Rx::FunctionAt0At1 => self.section(p, b"arguments"),
            Rx::ClassdefAt0At0Capture3At1At1 => ACCESS.iter().find_map(|word| self.lit(p, word)),
            Rx::Validators => {
                let start = self.space_end(p);
                if start > self.lim() {
                    return None;
                }
                let name = if self.at(start) == b';' && start < self.lim() {
                    self.space_end(start + 1)
                } else {
                    start
                };
                self.name_run(name, NameClass::Validator)
            }
            Rx::ValidatorsEnd => {
                let end = if self.line_feed_at(p) {
                    p + 1
                } else if matches!(self.at(p), b'%' | b';' | b'=') && p < self.lim() {
                    self.lim()
                } else {
                    return None;
                };
                self.capture(1, p, end);
                Some(end)
            }
            Rx::ValidatorsEndCapture1At0 => {
                self.lit(p, b"%")?;
                self.capture(1, p, self.lim());
                Some(self.lim())
            }
            Rx::ValidatorsEndCapture1At1 => {
                let equals = self.lit(p, b"=")?;
                let end = self.not_run(equals, b";");
                self.capture(1, p, end);
                Some(end)
            }
            Rx::ValidatorsEndCapture1At2 => {
                if !self.line_feed_at(p) && (self.at(p) != b';' || p >= self.lim()) {
                    return None;
                }
                let letter = self.space_end(p + 1);
                (letter < self.lim() && self.at(letter).is_ascii_alphabetic()).then(|| {
                    self.capture(1, p, self.lim());
                    self.lim()
                })
            }
            Rx::ValidatorsAt1 => {
                let open = self.space_end(p);
                if self.at(open) != b'(' || open >= self.lim() {
                    return None;
                }
                let close = self.not_run(open + 1, b")");
                (close < self.lim() && self.at(close) == b')').then_some(close + 1)
            }
            Rx::ValidatorsAt2 => self.name_run(p, NameClass::Dotted),
            Rx::BracedValidatorList => {
                let open = self.space_end(p);
                (self.at(open) == b'{' && open < self.lim()).then(|| {
                    self.capture(1, open, open + 1);
                    self.space_end(open + 1)
                })
            }
            Rx::BracedValidatorListEnd => {
                let end = self.lit(p, b"}")?;
                self.capture(1, p, end);
                Some(end)
            }
            Rx::ValidatorStringsAt0At0At2 => {
                let end = self.not_run(p, b"'");
                (end > p).then_some(end)
            }
            Rx::ValidatorStringsAt0At1At2 => {
                let end = self.not_run(p, br#"""#);
                (end > p).then_some(end)
            }
            Rx::BracedValidatorListAt3 => {
                let end = self.not_run(p, br#""'.{}"#);
                (end > p).then(|| {
                    self.capture(1, p, end);
                    end
                })
            }
            Rx::BracedValidatorListAt4 => self.lit(p, b"."),
            Rx::FunctionAt0 => self.function_head(p),
            Rx::FunctionAt0End => {
                let end = self.block_word(p, &[b"end"])?;
                let feed = self.space_end(end);
                Some(if feed > self.lim() { feed } else { end })
            }
            Rx::FunctionAt0Capture4At0 => {
                let end = self.word_end(p);
                (end > p).then_some(end)
            }
            Rx::FunctionAt0At0 => {
                (self.at_g(p) && self.at(p) == b'(' && p < self.lim()).then_some(p + 1)
            }
            Rx::FunctionAt0At0End => self.lit(p, b")"),
            Rx::BlocksAt0 => self.block_word(p, &[b"for"]),
            Rx::BlocksAt1 => self.block_word(p, &[b"if"]),
            Rx::BlocksAt2 => self.block_word(p, &[b"parfor"]),
            Rx::BlocksAt3 => self.block_word(p, &[b"spmd"]),
            Rx::BlocksAt4 => self.block_word(p, &[b"switch"]),
            Rx::BlocksAt5 => self.block_word(p, &[b"try"]),
            Rx::BlocksAt6 => self.block_word(p, &[b"while"]),
            Rx::ControlStatements => self.block_word(p, &[b"break", b"continue", b"return"]),
            Rx::BlocksAt1At0 => self.clause(p, b"elseif"),
            Rx::BlocksAt1At1 => self.clause(p, b"else"),
            Rx::BlocksAt4At0 => self.clause(p, b"case"),
            Rx::BlocksAt4At1 => self.clause(p, b"otherwise"),
            Rx::BlocksAt5At0 => self.clause(p, b"catch"),
            Rx::BlocksAt2At0 => (self.at_g(p) && !self.at_eol(p)).then_some(p),
            Rx::BlocksAt2At0End => self
                .at_eol(p)
                .then(|| if self.line_feed_at(p) { p + 1 } else { p }),
            Rx::GlobalPersistent => {
                if p != 0 {
                    return None;
                }
                let start = self.blanks(0);
                let end = self
                    .lit(start, b"global")
                    .or_else(|| self.lit(start, b"persistent"))
                    .filter(|&end| self.boundary(end))?;
                self.capture(1, start, end);
                Some(end)
            }
            Rx::Parens => self.lit(p, b"("),
            Rx::ParensEnd => self.close_or_feed(p, b')'),
            Rx::EndInParens => self.keyword(p, b"end"),
            Rx::SquareBrackets => self.lit(p, b"["),
            Rx::SquareBracketsEnd => self.lit(p, b"]"),
            Rx::IndexingCurlyBrackets => {
                let name = self.name_run(p, NameClass::Dotted)?;
                let open = self.space_end(name);
                (self.at(open) == b'{' && open < self.lim()).then(|| {
                    self.capture(1, p, open);
                    open + 1
                })
            }
            Rx::IndexingCurlyBracketsEnd => self.close_or_feed(p, b'}'),
            Rx::CurlyBrackets => self.lit(p, b"{"),
            Rx::CurlyBracketsEnd => self.lit(p, b"}"),
        }
    }

    // Line structure and names.

    /// The end of `\s*` from `i`, short of the line feed.
    fn blanks(&self, i: usize) -> usize {
        self.space_end(i).min(self.lim())
    }

    /// `\n` at `i`: the line feed after the text.
    fn line_feed_at(&self, i: usize) -> bool {
        i == self.lim() && self.nl
    }

    /// `.*$\n?` from the text: the end of the line, past its line feed when
    /// there is one.
    fn line_end_with_feed(&self) -> usize {
        if self.nl { self.lim() + 1 } else { self.lim() }
    }

    /// The end of the run from `i` of characters that are not one of `stop`,
    /// as `[^…]*` takes it.
    /// The run takes the line feed when it reaches it and `stop` contains no
    /// line feed.
    fn not_run(&self, i: usize, stop: &[u8]) -> usize {
        let end = self.skip(i, |b| !stop.contains(&b));
        if self.line_feed_at(end) && !stop.contains(&b'\n') { end + 1 } else { end }
    }

    /// `[A-Za-z][0-9A-Z_a-z]*` at `i`: where it ends.
    fn ascii_ident(&self, i: usize) -> Option<usize> {
        (self.at(i).is_ascii_alphabetic() && i < self.lim())
            .then(|| self.skip(i + 1, |b| b == b'_' || b.is_ascii_alphanumeric()))
    }

    /// `[A-Za-z][0-9A-Z_a-z]*(\.[A-Za-z][0-9A-Z_a-z]*)*` at `i`: where it ends.
    fn dotted_name(&self, i: usize) -> Option<usize> {
        let mut end = self.ascii_ident(i)?;
        while self.at(end) == b'.'
            && let Some(next) = self.ascii_ident(end + 1)
        {
            end = next;
        }
        Some(end)
    }

    /// A name of `class` at `i`: where it ends.
    /// The last run measured is kept, so a name tried at each of its bytes is
    /// walked once.
    fn name_run(&self, i: usize, class: NameClass) -> Option<usize> {
        if !self.at(i).is_ascii_alphabetic() || i >= self.lim() {
            return None;
        }
        let tag = match class {
            NameClass::Dotted => 1,
            NameClass::Validator => 2,
        };
        let (start, end, len, kept) = self.x.run.get();
        if kept == tag && len == self.s.len() && start <= i && i < end {
            return Some(end);
        }
        let end = self.skip(i + 1, |b| {
            b == b'_'
                || b == b'.'
                || b.is_ascii_alphanumeric()
                || (b == b'?' && class == NameClass::Validator)
        });
        self.x.run.set((i, end, self.s.len(), tag));
        Some(end)
    }

    /// `(?<!\.)\b(words)\b` at `p`.
    fn unqualified_word(&self, p: usize, words: &[&[u8]]) -> Option<usize> {
        (!self.prev_is(p, b'.')).then(|| self.word_in(p, words))?
    }
}
