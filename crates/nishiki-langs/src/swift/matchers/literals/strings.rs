//! Matchers for Swift string and raw-string literals.

use super::{Stop, Triple};
use crate::classes::is_space;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The two string literals whose text stops before an interpolation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StringLiteral {
    /// `"""`, interpolated with `\(`.
    Plain,
    /// `#"""`, interpolated with `\#(`.
    Raw,
}

impl Lexer<'_> {
    /// `delimiter\s*\n`: a backslash that ends a line of a multi-line string.
    /// Only the line feed at the end of the line can match `\n`.
    /// The rest of the line must therefore be white space.
    fn continuation(&self, p: usize, delimiter: &[u8]) -> Option<usize> {
        let from = self.lit(p, delimiter)?;
        let end = self.space_end(from);
        self.spend(end - from);
        (end == self.lim() + 1).then_some(end)
    }

    /// `\h{1,8}}` after `\u{`: the end of an escape.
    fn unicode_escape_end(&self, from: usize) -> Option<usize> {
        let digits = self.skip(from, |b| b.is_ascii_hexdigit());
        ((1..=8).contains(&(digits - from)) && self.at(digits) == b'}').then_some(digits + 1)
    }

    /// `.` at `i`: any character but the line feed.
    fn any_char(&self, i: usize) -> Option<usize> {
        (i < self.lim()).then(|| self.char_end(i))
    }

    /// Where the last `"""` of the line starts.
    fn last_triple(&self) -> Option<usize> {
        match self.x.literals.triple.get() {
            Triple::At(i) => return Some(i),
            Triple::None => return None,
            Triple::Unknown => {}
        }
        self.spend(self.lim());
        let found = self.s.windows(3).rposition(|w| w == br#"""""#);
        self.x
            .literals
            .triple
            .set(found.map_or(Triple::None, Triple::At));
        found
    }

    /// Whether a `"` at or after `from` has `hashes` or more `#` after it,
    /// which is where `(?:[^"]|"(?!#{hashes}))*$` stops short of the end of
    /// the line.
    fn quote_then_hashes(&self, from: usize, hashes: usize) -> bool {
        let last = match self.x.literals.quote.get() {
            Some((known, last)) if known == hashes => last,
            _ => {
                self.spend(self.lim());
                let mut run = 0;
                let mut found = None;
                for (i, &b) in self.s.iter().enumerate().rev() {
                    match b {
                        b'#' => run += 1,
                        b'"' if run >= hashes => {
                            found = Some(i);
                            break;
                        }
                        _ => run = 0,
                    }
                }
                self.x.literals.quote.set(Some((hashes, found)));
                found
            }
        };
        last.is_some_and(|q| q >= from)
    }

    /// `\S((?!\\\().)*(?=""")`, or with `\\#(` for a raw string: a character
    /// that is not white space, then characters up to an interpolation, then
    /// `"""`.
    /// The star gives back to the last `"""` before the interpolation.
    /// Every start in a run searches for the same stop.
    /// The search is therefore kept.
    fn string_text_before_triple(&self, p: usize, literal: StringLiteral) -> Option<usize> {
        let (c, start) = self.char_at(p).filter(|_| p < self.lim())?;
        if is_space(c) {
            return None;
        }
        let cell = match literal {
            StringLiteral::Raw => &self.x.literals.raw,
            StringLiteral::Plain => &self.x.literals.plain,
        };
        let found = match cell.get() {
            Some(known) if known.from <= start && start <= known.end => known,
            _ => {
                let interpolation: &[u8] = match literal {
                    StringLiteral::Raw => b"\\#(",
                    StringLiteral::Plain => b"\\(",
                };
                let stop = (start..self.lim())
                    .find(|&i| self.starts(i, interpolation))
                    .unwrap_or_else(|| self.lim());
                self.spend(stop - start);
                let best = (start..=stop).rev().find(|&i| self.starts(i, br#"""""#));
                let known = Stop {
                    from: start,
                    end: stop,
                    best,
                };
                cell.set(Some(known));
                known
            }
        };
        found.best.filter(|&end| end >= start)
    }

    /// `"""`, for `LiteralsStringAt0`.
    pub(in crate::swift) fn rx_literals_string_at_0(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, br#"""""#)?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `"""(#*)`, for `LiteralsStringAt0End`.
    pub(in crate::swift) fn rx_literals_string_at_0_end(&mut self, p: usize) -> Option<usize> {
        let quotes = self.lit(p, br#"""""#)?;
        let end = self.skip(quotes, |b| b == b'#');
        self.capture(0, p, end);
        self.capture(1, quotes, end);
        Some(end)
    }

    /// `\G(?:.+(?=""")|.+)`, for `LiteralsStringAt0At0`,
    /// `LiteralsStringAt1At0`, `LiteralsStringAt2At0`.
    ///
    /// `.+` takes the rest of the line and gives back to the last `"""`
    /// that leaves it one character.
    pub(in crate::swift) fn rx_literals_string_at_0_at_0(&mut self, p: usize) -> Option<usize> {
        if !(self.g && p == self.pos) || p >= self.lim() {
            return None;
        }
        Some(
            self.last_triple()
                .filter(|&end| end > p)
                .unwrap_or_else(|| self.lim()),
        )
    }

    /// `\\\s*\n`, for `LiteralsStringAt0At1`.
    pub(in crate::swift) fn rx_literals_string_at_0_at_1(&mut self, p: usize) -> Option<usize> {
        self.continuation(p, b"\\")
    }

    /// `\S((?!\\\().)*(?=""")`, for `LiteralsStringAt0At3`.
    pub(in crate::swift) fn rx_literals_string_at_0_at_3(&mut self, p: usize) -> Option<usize> {
        self.string_text_before_triple(p, StringLiteral::Plain)
    }

    /// `\\["'0\\nrt]`, for `LiteralsStringStringGutsAt0`.
    pub(in crate::swift) fn rx_literals_string_string_guts_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"\\")?;
        (self.at(end) != b'\n' && b"\"'0\\nrt".contains(&self.at(end))).then_some(end + 1)
    }

    /// `\\u\{\h{1,8}}`, for `LiteralsStringStringGutsAt1`.
    pub(in crate::swift) fn rx_literals_string_string_guts_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"\\u{")?;
        self.unicode_escape_end(end)
    }

    /// `\\\(`, for `LiteralsStringStringGutsAt2`.
    pub(in crate::swift) fn rx_literals_string_string_guts_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"\\(")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `\)`, for `LiteralsStringStringGutsAt2End`, `AttributesAt0End`,
    /// `LiteralsStringRawStringGutsAt2End`, `AttributesAt1End`,
    /// `AttributesAt2At0End`, `DeclarationsTypeEnumAssociatedValuesEnd`,
    /// `LiteralsAt7End`, `LiteralsRegularExpressionLiteralRegexGutsAt1End`,
    /// `LiteralsRegularExpressionLiteralGroupOrConditionalAt0End`,
    /// `LiteralsRegularExpressionLiteralGroupOrConditionalAt1End`,
    /// `LiteralsRegularExpressionLiteralGroupOrConditionalAt2End`,
    /// `BuiltinGlobalFunctionsAt0End`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesAvailabilityConditionEnd`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesFunctionOrMacroCallExpressionAt0End`,
    /// `ExpressionsWithoutTrailingClosuresOrMemberReferencesFunctionOrMacroCallExpressionAt1End`,
    /// `LiteralsStringRawStringGutsAt2At1End`,
    /// `LiteralsStringStringGutsAt2At1End`.
    pub(in crate::swift) fn rx_literals_string_string_guts_at_2_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b")")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `\\.`, for `LiteralsStringStringGutsAt3`.
    pub(in crate::swift) fn rx_literals_string_string_guts_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let after = self.lit(p, b"\\")?;
        self.any_char(after)
    }

    /// `#"""(?!#)(?=(?:[^"]|"(?!#))*$)`, for `LiteralsStringAt1`.
    pub(in crate::swift) fn rx_literals_string_at_1(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, br#"#""""#)?;
        if self.at(end) == b'#' || self.quote_then_hashes(end, 1) {
            return None;
        }
        self.capture(0, p, end);
        Some(end)
    }

    /// `"""#(#*)`, for `LiteralsStringAt1End`.
    pub(in crate::swift) fn rx_literals_string_at_1_end(&mut self, p: usize) -> Option<usize> {
        let quotes = self.lit(p, br##""""#"##)?;
        let end = self.skip(quotes, |b| b == b'#');
        self.capture(0, p, end);
        self.capture(1, quotes, end);
        Some(end)
    }

    /// `\\#\s*\n`, for `LiteralsStringAt1At1`.
    pub(in crate::swift) fn rx_literals_string_at_1_at_1(&mut self, p: usize) -> Option<usize> {
        self.continuation(p, b"\\#")
    }

    /// `\S((?!\\#\().)*(?=""")`, for `LiteralsStringAt1At3`.
    pub(in crate::swift) fn rx_literals_string_at_1_at_3(&mut self, p: usize) -> Option<usize> {
        self.string_text_before_triple(p, StringLiteral::Raw)
    }

    /// `\\#["'0\\nrt]`, for `LiteralsStringRawStringGutsAt0`.
    pub(in crate::swift) fn rx_literals_string_raw_string_guts_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"\\#")?;
        (self.at(end) != b'\n' && b"\"'0\\nrt".contains(&self.at(end))).then_some(end + 1)
    }

    /// `\\#u\{\h{1,8}}`, for `LiteralsStringRawStringGutsAt1`.
    pub(in crate::swift) fn rx_literals_string_raw_string_guts_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"\\#u{")?;
        self.unicode_escape_end(end)
    }

    /// `\\#\(`, for `LiteralsStringRawStringGutsAt2`.
    pub(in crate::swift) fn rx_literals_string_raw_string_guts_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"\\#(")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `\\#.`, for `LiteralsStringRawStringGutsAt3`.
    pub(in crate::swift) fn rx_literals_string_raw_string_guts_at_3(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let after = self.lit(p, b"\\#")?;
        self.any_char(after)
    }

    /// `(?<!#)(##+)"""(?!\1)(?=(?:[^"]|"(?!\1))*$)`, for `LiteralsStringAt2`.
    ///
    /// `(?!\1)`: the closing delimiter must not follow at once.
    pub(in crate::swift) fn rx_literals_string_at_2(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'#') {
            return None;
        }
        let quotes = self.skip(p, |b| b == b'#');
        let hashes = quotes - p;
        if hashes < 2 {
            return None;
        }
        let end = self.lit(quotes, br#"""""#)?;
        if self.skip(end, |b| b == b'#') - end >= hashes || self.quote_then_hashes(end, hashes) {
            return None;
        }
        self.capture(0, p, end);
        self.capture(1, p, quotes);
        Some(end)
    }

    /// `"""\1(#*)`, for `LiteralsStringAt2End`.
    pub(in crate::swift) fn rx_literals_string_at_2_end(&mut self, p: usize) -> Option<usize> {
        let quotes = self.lit(p, br#"""""#)?;
        let hashes = quotes + self.begin_text_at(quotes)?;
        let end = self.skip(hashes, |b| b == b'#');
        self.capture(0, p, end);
        self.capture(1, hashes, end);
        Some(end)
    }

    /// `"`, for `LiteralsStringAt3`.
    pub(in crate::swift) fn rx_literals_string_at_3(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, br#"""#)?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `"(#*)`, for `LiteralsStringAt3End`.
    pub(in crate::swift) fn rx_literals_string_at_3_end(&mut self, p: usize) -> Option<usize> {
        let quote = self.lit(p, br#"""#)?;
        let end = self.skip(quote, |b| b == b'#');
        self.capture(0, p, end);
        self.capture(1, quote, end);
        Some(end)
    }

    /// `[\n\r]`, for `LiteralsStringAt3At0`, `LiteralsStringAt4At0`,
    /// `LiteralsStringAt5At0`.
    pub(in crate::swift) fn rx_literals_string_at_3_at_0(&mut self, p: usize) -> Option<usize> {
        matches!(self.at(p), b'\n' | b'\r').then_some(p + 1)
    }

    /// `(?<!#)(##+)"`, for `LiteralsStringAt4`.
    pub(in crate::swift) fn rx_literals_string_at_4(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'#') {
            return None;
        }
        let quote = self.skip(p, |b| b == b'#');
        if quote - p < 2 {
            return None;
        }
        let end = self.lit(quote, br#"""#)?;
        self.capture(0, p, end);
        self.capture(1, p, quote);
        Some(end)
    }

    /// `"\1(#*)`, for `LiteralsStringAt4End`.
    pub(in crate::swift) fn rx_literals_string_at_4_end(&mut self, p: usize) -> Option<usize> {
        let quote = self.lit(p, br#"""#)?;
        let hashes = quote + self.begin_text_at(quote)?;
        let end = self.skip(hashes, |b| b == b'#');
        self.capture(0, p, end);
        self.capture(1, hashes, end);
        Some(end)
    }

    /// `#"`, for `LiteralsStringAt5`.
    pub(in crate::swift) fn rx_literals_string_at_5(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, br#"#""#)?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `"#(#*)`, for `LiteralsStringAt5End`.
    pub(in crate::swift) fn rx_literals_string_at_5_end(&mut self, p: usize) -> Option<usize> {
        let quote = self.lit(p, br##""#"##)?;
        let end = self.skip(quote, |b| b == b'#');
        self.capture(0, p, end);
        self.capture(1, quote, end);
        Some(end)
    }
}
