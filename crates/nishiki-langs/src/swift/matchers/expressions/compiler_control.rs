//! Matchers for Swift compiler-control statements.

use crate::classes::is_letter;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// Which `#if` a compiler-control head reads: any condition, or the literal
/// `false`.
/// The grammar lexes `false` as a disabled block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Condition {
    /// `^\s*(#)(if|elseif)\s+`.
    Any,
    /// The same, then `(false)\b`.
    False,
}

impl Lexer<'_> {
    /// The end of the first `//` or `/*` at or after `i`, or of the line: where
    /// `.*?(?=$|//|/\*)` stops.
    fn comment_or_eol(&self, mut i: usize) -> usize {
        loop {
            i = self.skip(i, |b| b != b'/');
            if i >= self.lim() || matches!(self.at(i + 1), b'/' | b'*') {
                return i;
            }
            i += 1;
        }
    }

    /// The `#` of a line that starts with `^\s*#`.
    fn line_hash(&self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let hash = self.spaces(0);
        (self.at(hash) == b'#').then_some(hash)
    }

    /// The parts of `^\s*(#)(if|elseif)\s+`, and for `Condition::False` of
    /// `(false)\b` after it: the `#`, the keyword's end, the end of the
    /// space and the end of `false`.
    fn compiler_control_head(
        &self,
        p: usize,
        condition: Condition,
    ) -> Option<(usize, usize, usize, usize)> {
        let hash = self.line_hash(p)?;
        for word in [b"if".as_slice(), b"elseif"] {
            let Some(e) = self.lit(hash + 1, word) else {
                continue;
            };
            let sp = self.spaces(e);
            if sp == e {
                continue;
            }
            if condition == Condition::Any {
                return Some((hash, e, sp, sp));
            }
            if let Some(f) = self.keyword(sp, b"false") {
                return Some((hash, e, sp, f));
            }
        }
        None
    }

    /// `\b(name)\s*(\()\s*(?:(one of words)|\w+)\s*(\))`: the condition
    /// `arch(…)` and `os(…)`.
    ///
    /// The word is `\w+` whole, because a listed word that is a prefix of it
    /// leaves a word character where `\s*\)` must continue.
    fn condition_call(&mut self, p: usize, name: &[u8], words: &[&[u8]]) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self.lit(p, name)?;
        let open = self.spaces(word);
        if self.at(open) != b'(' {
            return None;
        }
        let arg = self.spaces(open + 1);
        let e = self.word_run(arg);
        if e == arg {
            return None;
        }
        let close = self.spaces(e);
        if self.at(close) != b')' {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, open, open + 1);
        if words.contains(&self.text(arg, e)) {
            self.capture(3, arg, e);
        }
        self.capture(4, close, close + 1);
        Some(close + 1)
    }

    /// `\b(name)\s*(\()`.
    fn word_and_open(&mut self, p: usize, name: &[u8]) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self.lit(p, name)?;
        let open = self.spaces(word);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, open, open + 1);
        Some(open + 1)
    }

    /// `^\s*(#)(if|elseif)\s+(false)\b.*?(?=$|//|/\*)`, for
    /// `CompilerControlAt0`.
    pub(in crate::swift) fn rx_compiler_control_at_0(&mut self, p: usize) -> Option<usize> {
        let (hash, keyword, sp, f) = self.compiler_control_head(p, Condition::False)?;
        let end = self.comment_or_eol(f);
        self.capture(0, p, end);
        self.capture(1, hash, hash + 1);
        self.capture(2, hash + 1, keyword);
        self.capture(3, sp, f);
        Some(end)
    }

    /// `(?=^\s*(#(e(?:lseif|lse|ndif)))\b)`, for `CompilerControlAt0End`.
    pub(in crate::swift) fn rx_compiler_control_at_0_end(&mut self, p: usize) -> Option<usize> {
        let hash = self.line_hash(p)?;
        self.word_in(hash + 1, &[b"elseif", b"else", b"endif"])?;
        Some(p)
    }

    /// `^\s*(#)(if|elseif)\s+`, for `CompilerControlAt1`.
    pub(in crate::swift) fn rx_compiler_control_at_1(&mut self, p: usize) -> Option<usize> {
        let (hash, keyword, sp, _) = self.compiler_control_head(p, Condition::Any)?;
        self.capture(1, hash, hash + 1);
        self.capture(2, hash + 1, keyword);
        Some(sp)
    }

    /// `(?=\s*/[*/])|$`, for `CompilerControlAt1End`.
    pub(in crate::swift) fn rx_compiler_control_at_1_end(&mut self, p: usize) -> Option<usize> {
        let q = self.spaces(p);
        if self.at(q) == b'/' && matches!(self.at(q + 1), b'/' | b'*') {
            return Some(p);
        }
        self.at_eol(p).then_some(p)
    }

    /// `(&&|\|\|)`, for `CompilerControlAt1At0`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_0(&mut self, p: usize) -> Option<usize> {
        (self.starts(p, b"&&") || self.starts(p, b"||")).then_some(p + 2)
    }

    /// `\b(true|false)\b`, for `CompilerControlAt1At1`, `LiteralsBoolean`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_1(&mut self, p: usize) -> Option<usize> {
        self.keyword(p, b"true")
            .or_else(|| self.keyword(p, b"false"))
    }

    /// `\b(arch)\s*(\()\s*(?:
    /// (arm|arm64|powerpc64|powerpc64le|i386|x86_64|s390x)|\w+)\s*(\))`, for
    /// `CompilerControlAt1At2`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_2(&mut self, p: usize) -> Option<usize> {
        self.condition_call(
            p,
            b"arch",
            &[
                b"arm",
                b"arm64",
                b"powerpc64",
                b"powerpc64le",
                b"i386",
                b"x86_64",
                b"s390x",
            ],
        )
    }

    /// `\b(os)\s*(\()\s*(?:
    /// (macOS|OSX|iOS|tvOS|watchOS|visionOS|Android|Linux|FreeBSD|Windows|PS4)|\
    /// w+)\s*(\))`, for `CompilerControlAt1At3`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_3(&mut self, p: usize) -> Option<usize> {
        self.condition_call(
            p,
            b"os",
            &[
                b"macOS",
                b"OSX",
                b"iOS",
                b"tvOS",
                b"watchOS",
                b"visionOS",
                b"Android",
                b"Linux",
                b"FreeBSD",
                b"Windows",
                b"PS4",
            ],
        )
    }

    /// `\b(canImport)\s*(\()([_\p{L}][_\p{L}\p{N}\p{M}]*)(\))`, for
    /// `CompilerControlAt1At4`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_4(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self.lit(p, b"canImport")?;
        let open = self.spaces(word);
        if self.at(open) != b'(' {
            return None;
        }
        let (c, next) = self.char_at(open + 1)?;
        if !(c == '_' || is_letter(c)) {
            return None;
        }
        let name_end = self.ident_tail_end(next);
        if self.at(name_end) != b')' {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, open, open + 1);
        self.capture(3, open + 1, name_end);
        self.capture(4, name_end, name_end + 1);
        Some(name_end + 1)
    }

    /// `\b(targetEnvironment)\s*(\()`, for `CompilerControlAt1At5`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_5(&mut self, p: usize) -> Option<usize> {
        self.word_and_open(p, b"targetEnvironment")
    }

    /// `(\))|$`, for `CompilerControlAt1At5End`, `CompilerControlAt1At6End`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_5_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) == b')' {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        self.at_eol(p).then_some(p)
    }

    /// `\b(simulator|UIKitForMac)\b`, for `CompilerControlAt1At5At0`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_5_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.word_in(p, &[b"simulator", b"UIKitForMac"])
    }

    /// `\b(swift|compiler)\s*(\()`, for `CompilerControlAt1At6`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_6(&mut self, p: usize) -> Option<usize> {
        self.word_and_open(p, b"swift")
            .or_else(|| self.word_and_open(p, b"compiler"))
    }

    /// `>=|<`, for `CompilerControlAt1At6At0`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_6_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.starts(p, b">=") {
            Some(p + 2)
        } else {
            self.starts(p, b"<").then_some(p + 1)
        }
    }

    /// `\b[0-9]+(?:\.[0-9]+)*\b`, for `CompilerControlAt1At6At1`,
    /// `AttributesAt0At1At0`.
    pub(in crate::swift) fn rx_compiler_control_at_1_at_6_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        self.version_end(p)
    }

    /// `^\s*(#)(e(?:lse|ndif))(.*?)(?=$|//|/\*)`, for `CompilerControlAt2`.
    pub(in crate::swift) fn rx_compiler_control_at_2(&mut self, p: usize) -> Option<usize> {
        let hash = self.line_hash(p)?;
        let e = self
            .lit(hash + 1, b"else")
            .or_else(|| self.lit(hash + 1, b"endif"))?;
        let end = self.comment_or_eol(e);
        self.capture(1, hash, hash + 1);
        self.capture(2, hash + 1, e);
        self.capture(3, e, end);
        Some(end)
    }

    /// `^\s*(#)(sourceLocation)((\()([^)]*)(\)))(.*?)(?=$|//|/\*)`, for
    /// `CompilerControlAt3`.
    pub(in crate::swift) fn rx_compiler_control_at_3(&mut self, p: usize) -> Option<usize> {
        let hash = self.line_hash(p)?;
        let word = self.lit(hash + 1, b"sourceLocation")?;
        if self.at(word) != b'(' {
            return None;
        }
        let close = self.skip(word + 1, |b| b != b')');
        if close >= self.lim() {
            return None;
        }
        let end = self.comment_or_eol(close + 1);
        self.capture(1, hash, hash + 1);
        self.capture(2, hash + 1, word);
        self.capture(4, word, word + 1);
        self.capture(5, word + 1, close);
        self.capture(6, close, close + 1);
        self.capture(7, close + 1, end);
        Some(end)
    }
}
