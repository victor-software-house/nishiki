//! Foreign function interface declarations, calling conventions and safety
//! qualifiers.

use super::super::super::engine::Lexer;
use super::super::{is_name, is_var_start};
use crate::rules::Chars;

impl Lexer<'_> {
    /// `^(\s*)(foreign)\s+(word)\s+` for `import` or `export`: a foreign
    /// declaration, with groups around the indentation, `foreign` and the
    /// word.
    pub(in crate::haskell) fn foreign_head(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let after = self.lit(indent, b"foreign")?;
        let blanks = self.space_end(after);
        if blanks == after {
            return None;
        }
        let word_end = self.lit(blanks, word)?;
        let end = self.space_end(word_end);
        if end == word_end {
            return None;
        }
        self.capture(1, 0, indent);
        self.capture(2, indent, after);
        self.capture(3, blanks, word_end);
        Some(end)
    }

    /// `\b(?<!')(ccall|cplusplus|dotnet|jvm|stdcall|prim|capi)\s+`, with
    /// group 1 around the first convention that blanks follow.
    pub(in crate::haskell) fn calling_convention(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'\'') || self.word_before(p) {
            return None;
        }
        let words: [&[u8]; 7] = [
            b"ccall",
            b"cplusplus",
            b"dotnet",
            b"jvm",
            b"stdcall",
            b"prim",
            b"capi",
        ];
        let (word, end) = words.iter().find_map(|word| {
            let word = self.lit(p, word)?;
            let end = self.space_end(word);
            (end > word).then_some((word, end))
        })?;
        self.capture(1, p, word);
        Some(end)
    }

    /// The end of `\b(?<!x)([_\p{Ll}]['_\p{Ll}\p{Lu}\p{Lt}\d]*)\b(?!')` at
    /// `i`, where `x` is `quotes`, the text that must not stand before it.
    fn variable_word(&self, i: usize, quotes: &[u8]) -> Option<usize> {
        if self.word_before(i) || (i >= quotes.len() && self.text(i - quotes.len(), i) == quotes) {
            return None;
        }
        let first = self.char_here(i).filter(|&(c, _)| is_var_start(c))?.1;
        let end = self.class_end(first, is_name);
        self.tail_end(first, end)
    }

    /// `(?=")|(?=\b(?<!')([_\p{Ll}]['_\p{Ll}\p{Lu}\p{Lt}\d]*)\b(?!'))`: a
    /// foreign function's string or name ahead.
    pub(in crate::haskell) fn foreign_name_ahead(&self, p: usize) -> Option<usize> {
        (self.at(p) == b'"' && p < self.lim() || self.variable_word(p, b"'").is_some()).then_some(p)
    }

    /// `(?=(::|∷)(?![OP]))`.
    pub(in crate::haskell) fn double_colon_ahead(&self, p: usize) -> Option<usize> {
        self.alone_after(p, &[b"::", "∷".as_bytes()]).map(|_| p)
    }

    /// `\b(?<!')(safe|unsafe|interruptible)\b(?!')` at `p`, and its end.
    fn safety(&self, p: usize) -> Option<usize> {
        [&b"safe"[..], b"unsafe", b"interruptible"]
            .iter()
            .find_map(|word| self.keyword_at(p, word))
    }

    /// `\b(?<!'')([_\p{Ll}]…)\b(?!')|(\()\s*(?!--+\))([OP]+)\s*(\))` at `i`:
    /// a foreign function's name or operator.
    fn foreign_name_at(&self, i: usize) -> Option<ForeignName> {
        if let Some(end) = self.variable_word(i, b"''") {
            return Some(ForeignName::Name(end));
        }
        let found = self.paren_op(i, |l, at| {
            if l.dashes_close(at) {
                None
            } else {
                l.ops(at, false)
            }
        })?;
        Some(ForeignName::Operator(found))
    }

    /// `\b(?<!')(safe|unsafe|interruptible)\b(?!')\s*("(?:\\"|[^"])*")?\s*(?:
    /// NAME|\(\s*(?!--+\))([OP]+)\s*\))`, with groups around the safety, the
    /// string, the name and the operator.
    ///
    /// Each way the string can close is tried, then no string.
    pub(in crate::haskell) fn safety_and_name(&mut self, p: usize) -> Option<usize> {
        let safety = self.safety(p)?;
        let string = self.space_end(safety);
        let found = self.quoted_try(string, |l, close| {
            let at = l.space_end(close);
            l.foreign_name_at(at).map(|name| (Some(close), at, name))
        });
        let (close, at, name) = match found {
            Some(found) => found,
            None => (None, string, self.foreign_name_at(string)?),
        };
        self.capture(1, p, safety);
        if let Some(close) = close {
            self.capture(2, string, close);
        }
        match name {
            ForeignName::Name(end) => {
                self.capture(3, at, end);
                Some(end)
            }
            ForeignName::Operator((start, end, close)) => {
                self.capture(4, start, end);
                Some(close + 1)
            }
        }
    }

    /// `\b(?<!')(safe|unsafe|interruptible)\b(?!')\s*("(?:\\"|[^"])*")?\s*$`,
    /// with groups around the safety and the string.
    pub(in crate::haskell) fn safety_to_end(&mut self, p: usize) -> Option<usize> {
        let safety = self.safety(p)?;
        let string = self.space_end(safety);
        let to_end = |l: &Self, at: usize| {
            let end = l.space_end(at);
            l.at_eol(end).then_some(end)
        };
        let found = self.quoted_try(string, |l, close| {
            to_end(l, close).map(|end| (Some(close), end))
        });
        let (close, end) = match found {
            Some(found) => found,
            None => (None, to_end(self, string)?),
        };
        self.capture(1, p, safety);
        if let Some(close) = close {
            self.capture(2, string, close);
        }
        Some(end)
    }

    /// `\b(?<!'')([_\p{Ll}]…)\b(?!')|(\()\s*(?!--+\))([OP]+)\s*(\))`: a
    /// foreign function's name or operator, with groups around it.
    pub(in crate::haskell) fn foreign_name(&mut self, p: usize) -> Option<usize> {
        match self.foreign_name_at(p)? {
            ForeignName::Name(end) => {
                self.capture(1, p, end);
                Some(end)
            }
            ForeignName::Operator(found) => Some(self.capture_paren([2, 3, 4], p, found)),
        }
    }
}

/// A foreign function's name or operator.
#[derive(Clone, Copy)]
enum ForeignName {
    /// A name, and its end.
    Name(usize),
    /// An operator in parentheses: where it starts and ends, and where the
    /// `)` stands.
    Operator((usize, usize, usize)),
}
