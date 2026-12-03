//! Matchers for LaTeX citations, labels and cross-references.

use memchr::memchr3;

use super::super::engine::Lexer;
use crate::rules::Chars;

/// The prefixes a citation command takes before `cite`, the empty one first.
const CITE_PREFIXES: &[&[u8]] = &[
    b"",
    b"Auto",
    b"auto",
    b"foot",
    b"full",
    b"footfull",
    b"no",
    b"ref",
    b"short",
    b"Text",
    b"text",
    b"Paren",
    b"paren",
    b"Smart",
    b"smart",
    b"Fvol",
    b"Pvol",
    b"fvol",
    b"pvol",
    b"vol",
];

/// The suffixes a citation command takes after `cite` or `citeal`.
const CITE_SUFFIXES: &[&[u8]] = &[
    b"", b"p", b"s", b"t", b"author", b"year", b"yearpar", b"title", b"url", b"date",
];

/// The punctuation of a citation key, `[-.:_\p{Alphabetic}\p{N}]`.
const KEY: &[u8] = b"-.:_";

/// The punctuation of a label, `[!*,-/:^_\p{Alphabetic}\p{N}]`.
const LABEL: &[u8] = b"!*,-./:^_";

/// What follows a citation command's arguments: an optional `<…>`, where
/// the `[…]` after it start, and where the `{` of the keys stands.
#[derive(Clone, Copy)]
struct CitationTail {
    angle: Option<(usize, usize)>,
    brackets: usize,
    brace: usize,
}

impl Lexer<'_> {
    /// `LabelMacroAt0`: a non-empty label key.
    pub(super) fn label_key(&self, p: usize) -> Option<usize> {
        self.nonempty_run(p, LABEL)
    }

    /// `AutocitesArgAt0`: one multicite round and the rest of its line.
    pub(super) fn autocites_arg(&mut self, p: usize) -> Option<usize> {
        let parens = self.closed_groups(p, b'(', b')', 2);
        let brackets = self.closed_groups(parens, b'[', b']', 2);
        let key = self.lit(brackets, b"{")?;
        let key_end = self.nonempty_run(key, KEY)?;
        let after = self.lit(key_end, b"}")?;
        self.capture(1, p, parens);
        self.capture(2, parens, brackets);
        self.capture(3, brackets, key);
        self.capture(4, key, key_end);
        self.capture(5, key_end, after);
        self.capture(6, after, self.lim());
        Some(self.lim())
    }

    /// `CitationMacroAt0`: a `%` comment inside a citation argument.
    pub(super) fn citation_comment(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'%' || p >= self.lim() {
            return None;
        }
        self.capture(1, p, self.lim());
        self.capture(2, p, p + 1);
        Some(self.lim())
    }

    /// `ReferencesMacroAt0`: `\…ref` or `\…Ref` up to its `{`.
    pub(super) fn reference_macro(&mut self, p: usize) -> Option<usize> {
        let (star, brace) = self.reference(p, b"ref", b"Ref")?;
        self.capture(1, p, star);
        self.capture(2, p, p + 1);
        self.capture(3, brace, brace + 1);
        Some(brace + 1)
    }

    /// `ReferencesMacroAt1`: `\…refrange{a}{b}` or `\…Refrange{a}{b}`.
    pub(super) fn refrange_macro(&mut self, p: usize) -> Option<usize> {
        let (star, brace) = self.reference(p, b"refrange", b"Refrange")?;
        let first = self.nonempty_run(brace + 1, LABEL)?;
        let second_open = self.lit(first, b"}")?;
        let second = self.lit(second_open, b"{")?;
        let second_end = self.nonempty_run(second, LABEL)?;
        let end = self.lit(second_end, b"}")?;
        self.capture(1, p, star);
        self.capture(2, p, p + 1);
        self.capture(3, brace, brace + 1);
        self.capture(4, brace + 1, first);
        self.capture(5, first, second_open);
        self.capture(6, second_open, second);
        self.capture(7, second, second_end);
        self.capture(8, second_end, end);
        Some(end)
    }

    /// `\\` and a name that `\w*` and `stem` or `upper` spell, a `*`, an
    /// optional `[…]` and `{` at `p`: where the name and its `*` end, and
    /// where the `{` stands.
    fn reference(&self, p: usize, stem: &[u8], upper: &[u8]) -> Option<(usize, usize)> {
        let name = self.lit(p, b"\\")?;
        let name_end = self.word_end(name);
        let word = self.text(name, name_end);
        if !word.ends_with(stem) && !word.ends_with(upper) {
            return None;
        }
        let star = self.star_end(name_end);
        let brace = self.closed_at(star, b'[', b']').unwrap_or(star);
        (self.at(brace) == b'{' && brace < self.lim()).then_some((star, brace))
    }

    /// `CitationMacro`: a citation command, its arguments and the `{` of its
    /// keys.
    ///
    /// The arguments repeat: up to two `(…)`, up to two `[…]` and a `{key}`.
    /// Each round is the only way its text can match, so the rounds run
    /// forward.
    ///
    /// When the tail after them, an optional `<…>`, any `[…]` and a `{`,
    /// fails, the regex gives back rounds.
    /// The first round it gives back to that can take the tail is the last
    /// one that held no `(…)`.
    pub(super) fn citation(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let name_end = self.skip(name, |b| b.is_ascii_alphabetic());
        if !cite_name(self.text(name, name_end)) {
            return None;
        }
        let args = self.star_end(name_end);
        let mut i = args;
        let mut last_plain = None;
        loop {
            let parens = self.closed_groups(i, b'(', b')', 2);
            let brackets = self.closed_groups(parens, b'[', b']', 2);
            let Some(key) = self.lit(brackets, b"{") else {
                break;
            };
            let key_end = self.label_run(key, KEY);
            let Some(round_end) = self.lit(key_end, b"}") else {
                break;
            };
            if parens == i {
                last_plain = Some(i);
            }
            i = round_end;
        }
        let (args_end, tail) = if let Some(tail) = self.citation_tail(i) {
            (i, tail)
        } else {
            let start = last_plain?;
            (start, self.citation_tail(start)?)
        };
        let CitationTail {
            angle,
            brackets,
            brace,
        } = tail;
        self.capture(1, p, args);
        self.capture(2, p, name);
        self.capture(3, args, args_end);
        if let Some((start, end)) = angle {
            self.capture(4, start, end);
        }
        self.capture(5, brackets, brace);
        self.capture(6, brace, brace + 1);
        Some(brace + 1)
    }

    /// `(<[^]<>]*>)?((?:\[[^]]*])*)(\{)` at `i`: the `<…>`, where the `[…]`
    /// start, and where the `{` stands.
    fn citation_tail(&self, i: usize) -> Option<CitationTail> {
        let mut angle = None;
        let mut j = i;
        if self.at(i) == b'<'
            && i < self.lim()
            && let Some(k) = memchr3(b']', b'<', b'>', self.text(i + 1, self.lim()))
            && self.at(i + 1 + k) == b'>'
        {
            angle = Some((i, i + k + 2));
            j = i + k + 2;
        }
        let brackets = j;
        while let Some(end) = self.closed_at(j, b'[', b']') {
            j = end;
        }
        (self.at(j) == b'{' && j < self.lim()).then_some(CitationTail {
            angle,
            brackets,
            brace: j,
        })
    }
}

/// The citation commands: an optional prefix, `cite` or `Cite`, an optional
/// `al`, an optional suffix and any of `A`, `N` and `P`.
fn cite_name(word: &[u8]) -> bool {
    CITE_PREFIXES.iter().any(|prefix| {
        let Some(rest) = word.strip_prefix(*prefix) else {
            return false;
        };
        let Some(rest) = rest
            .strip_prefix(b"cite")
            .or_else(|| rest.strip_prefix(b"Cite"))
        else {
            return false;
        };
        [Some(rest), rest.strip_prefix(b"al")]
            .into_iter()
            .flatten()
            .any(|rest| {
                CITE_SUFFIXES.iter().any(|suffix| {
                    rest.strip_prefix(*suffix)
                        .is_some_and(|tail| tail.iter().all(|b| b"ANP".contains(b)))
                })
            })
    })
}
