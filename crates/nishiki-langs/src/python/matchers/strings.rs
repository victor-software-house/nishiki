//! The matchers of plain strings: their prefixes and quotes, escapes,
//! formatting placeholders and docstrings.

use super::Quotes;
use crate::python::engine::{Ahead, Lexer, Stops};
use crate::python::grammar::StringPattern;
use crate::rules::Chars;
use crate::word_set::byte_table;

/// How a string closes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Close {
    /// The quote text only: a triple-quoted string.
    Quote,
    /// The quote text, or a line feed that no backslash precedes.
    QuoteOrNewline,
    /// The quote text, or any line feed.
    /// A single-quoted docstring ends this way.
    /// Its end `(\1)|(\n)` closes it at the line feed after a backslash too.
    QuoteOrAnyNewline,
}

impl Lexer<'_> {
    pub(super) fn string_matcher(&mut self, pattern: StringPattern, p: usize) -> Option<usize> {
        match pattern {
            StringPattern::StringQuotedMultiLine => self.plain_begin(p, Quotes::Three),
            StringPattern::StringQuotedSingleLine => self.plain_begin(p, Quotes::One),
            StringPattern::StringBinQuotedMultiLine => self.bin_begin(p, Quotes::Three),
            StringPattern::StringBinQuotedSingleLine => self.bin_begin(p, Quotes::One),
            StringPattern::StringRawQuotedMultiLine => self.raw_begin(p, Quotes::Three),
            StringPattern::StringRawQuotedSingleLine => self.raw_begin(p, Quotes::One),
            StringPattern::StringRawBinQuotedMultiLine => self.raw_bin_begin(p, Quotes::Three),
            StringPattern::StringRawBinQuotedSingleLine => self.raw_bin_begin(p, Quotes::One),
            StringPattern::StringQuotedMultiLineEnd
            | StringPattern::StringBinQuotedMultiLineEnd
            | StringPattern::StringRawQuotedMultiLineEnd
            | StringPattern::StringRawBinQuotedMultiLineEnd
            | StringPattern::DocstringAt0End
            | StringPattern::DocstringAt1End => self.string_end(p, Close::Quote),
            StringPattern::StringQuotedSingleLineEnd
            | StringPattern::StringBinQuotedSingleLineEnd
            | StringPattern::StringRawQuotedSingleLineEnd
            | StringPattern::StringRawBinQuotedSingleLineEnd
            | StringPattern::DocstringAt3End => self.string_end(p, Close::QuoteOrNewline),
            StringPattern::DocstringAt2End => self.string_end(p, Close::QuoteOrAnyNewline),
            StringPattern::DocstringAt0 => self.docstring_triple(p),
            StringPattern::DocstringAt1 => self.docstring_raw(p, Quotes::Three),
            StringPattern::DocstringAt2 => self.docstring_single(p),
            StringPattern::DocstringAt3 => self.docstring_raw(p, Quotes::One),
            StringPattern::DocstringStatement => self.docstring_statement_begin(p),
            StringPattern::DocstringStatementEnd => self.docstring_statement_end(p),
            StringPattern::DocstringPrompt => self.docstring_prompt(p),
            StringPattern::EscapeSequenceUnicodeAt0 => self.unicode_escape(p),
            StringPattern::EscapeSequence => self.escape(p),
            StringPattern::StringLineContinuation => {
                (self.at(p) == b'\\' && p < self.lim() && self.at_eol(p + 1)).then_some(p + 1)
            }
            StringPattern::StringConsumeEscape => self.consume_escape(p),
            StringPattern::StringFormatting => self.percent_format(p),
            StringPattern::StringBraceFormattingAt0 => self.brace_format(p),
            StringPattern::StringBraceFormattingAt1 => self.brace_format_nested(p),
            StringPattern::StringMultiBadBrace1FormattingUnicode
            | StringPattern::StringMultiBadBrace1FormattingRaw
            | StringPattern::StringSingleBadBrace1FormattingUnicode
            | StringPattern::StringSingleBadBrace1FormattingRaw => self.bad_brace1(p),
            StringPattern::StringMultiBadBrace2FormattingUnicode
            | StringPattern::StringMultiBadBrace2FormattingRaw => self.bad_brace2(p, Quotes::Three),
            StringPattern::StringSingleBadBrace2FormattingUnicode
            | StringPattern::StringSingleBadBrace2FormattingRaw => self.bad_brace2(p, Quotes::One),
            StringPattern::StringMultiBadBrace1FormattingUnicodeEnd
            | StringPattern::StringMultiBadBrace1FormattingRawEnd
            | StringPattern::StringMultiBadBrace2FormattingUnicodeEnd
            | StringPattern::StringMultiBadBrace2FormattingRawEnd => {
                self.triple_ahead(p).then_some(p)
            }
            StringPattern::StringSingleBadBrace1FormattingUnicodeEnd
            | StringPattern::StringSingleBadBrace1FormattingRawEnd
            | StringPattern::StringSingleBadBrace2FormattingUnicodeEnd
            | StringPattern::StringSingleBadBrace2FormattingRawEnd => {
                self.quote_or_newline_ahead(p).then_some(p)
            }
        }
    }

    /// Whether `'''` or `"""` starts at `p`.
    fn triple_ahead(&self, p: usize) -> bool {
        self.starts(p, b"'''") || self.starts(p, br#"""""#)
    }

    /// Whether a quote starts at `p`, or a line feed that no backslash
    /// precedes: `(?=(["'])|((?<!\\)\n))`.
    fn quote_or_newline_ahead(&self, p: usize) -> bool {
        (matches!(self.at(p), b'"' | b'\'') && p < self.lim())
            || (p == self.lim() && !self.prev_is(p, b'\\'))
    }

    /// The width of the quote at `p`, when `quotes` names the quotes the rule
    /// takes.
    /// It is three for a triple quote and one for a single one.
    fn quote_width(&self, p: usize, quotes: Quotes) -> Option<usize> {
        if quotes == Quotes::Three {
            self.triple_ahead(p).then_some(3)
        } else {
            (matches!(self.at(p), b'"' | b'\'') && p < self.lim()).then_some(1)
        }
    }

    /// The begin `(?:\b([Rr])(?=[Uu]))?([Uu])?('''|""")`, or the same with
    /// `(["'])` for a single-line string.
    fn plain_begin(&mut self, p: usize, quotes: Quotes) -> Option<usize> {
        let mut q = p;
        let mut groups = [None; 2];
        if self.boundary(p)
            && matches!(self.at(p), b'R' | b'r')
            && matches!(self.at(p + 1), b'U' | b'u')
            && p + 1 < self.lim()
        {
            groups[0] = Some((p, p + 1));
            q = p + 1;
        }
        if matches!(self.at(q), b'U' | b'u')
            && q < self.lim()
            && self.quote_width(q + 1, quotes).is_some()
        {
            groups[1] = Some((q, q + 1));
            q += 1;
        }
        let width = self.quote_width(q, quotes)?;
        if let Some((a, b)) = groups[0] {
            self.capture(1, a, b);
        }
        if let Some((a, b)) = groups[1] {
            self.capture(2, a, b);
        }
        self.capture(3, q, q + width);
        if quotes == Quotes::One {
            self.capture(4, q, q + width);
        }
        Some(q + width)
    }

    /// The begin `\b([Bb])('''|""")` or `\b([Bb])((["']))`.
    fn bin_begin(&mut self, p: usize, quotes: Quotes) -> Option<usize> {
        if !self.boundary(p) || !matches!(self.at(p), b'B' | b'b') || p >= self.lim() {
            return None;
        }
        let width = self.quote_width(p + 1, quotes)?;
        self.capture(1, p, p + 1);
        self.capture(2, p + 1, p + 1 + width);
        if quotes == Quotes::One {
            self.capture(3, p + 1, p + 1 + width);
        }
        Some(p + 1 + width)
    }

    /// The begin `\b(([Uu]R)|(R))('''|""")` or its single-line form.
    fn raw_begin(&mut self, p: usize, quotes: Quotes) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let (prefix_end, group) = if matches!(self.at(p), b'U' | b'u') && self.at(p + 1) == b'R' {
            (p + 2, 2)
        } else if self.at(p) == b'R' {
            (p + 1, 3)
        } else {
            return None;
        };
        let width = self.quote_width(prefix_end, quotes)?;
        self.capture(1, p, prefix_end);
        self.capture(group, p, prefix_end);
        self.capture(4, prefix_end, prefix_end + width);
        if quotes == Quotes::One {
            self.capture(5, prefix_end, prefix_end + width);
        }
        Some(prefix_end + width)
    }

    /// The begin `\b(R[Bb]|[Bb]R)('''|""")` or its single-line form.
    fn raw_bin_begin(&mut self, p: usize, quotes: Quotes) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let ok = (self.at(p) == b'R' && matches!(self.at(p + 1), b'B' | b'b'))
            || (matches!(self.at(p), b'B' | b'b') && self.at(p + 1) == b'R');
        if !ok || p + 1 >= self.lim() {
            return None;
        }
        let width = self.quote_width(p + 2, quotes)?;
        self.capture(1, p, p + 2);
        self.capture(2, p + 2, p + 2 + width);
        if quotes == Quotes::One {
            self.capture(3, p + 2, p + 2 + width);
        }
        Some(p + 2 + width)
    }

    /// The end of a string: its quote text, the one the begin kept.
    /// A single-line string also ends at a line feed that no backslash
    /// precedes.
    fn string_end(&mut self, p: usize, close: Close) -> Option<usize> {
        if let Some(width) = self.begin_text_at(p) {
            self.capture(1, p, p + width);
            return Some(p + width);
        }
        let newline = match close {
            Close::Quote => false,
            Close::QuoteOrNewline => !self.prev_is(p, b'\\'),
            Close::QuoteOrAnyNewline => true,
        };
        if newline && p == self.lim() {
            self.capture(2, p, p + 1);
            return Some(p + 1);
        }
        None
    }

    /// The begin `('''|""")` of a docstring.
    fn docstring_triple(&mut self, p: usize) -> Option<usize> {
        let width = self.quote_width(p, Quotes::Three)?;
        self.capture(1, p, p + width);
        Some(p + width)
    }

    /// The begin `([Rr])('''|""")` or `([Rr])(["'])` of a raw docstring.
    fn docstring_raw(&mut self, p: usize, quotes: Quotes) -> Option<usize> {
        if !matches!(self.at(p), b'R' | b'r') || p >= self.lim() {
            return None;
        }
        let width = self.quote_width(p + 1, quotes)?;
        self.capture(1, p, p + 1);
        self.capture(2, p + 1, p + 1 + width);
        Some(p + 1 + width)
    }

    /// The begin `(["'])` of a single-line docstring.
    fn docstring_single(&mut self, p: usize) -> Option<usize> {
        let width = self.quote_width(p, Quotes::One)?;
        self.capture(1, p, p + width);
        Some(p + width)
    }

    /// The begin `^(?=\s*[Rr]?('''|"""|["']))` of a docstring statement: the
    /// quote the line starts with is group 1.
    fn docstring_statement_begin(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let (start, width) = self.string_start(self.space_end(0))?;
        self.capture(1, start, start + width);
        Some(p)
    }

    /// `[Rr]?('''|"""|["'])` at `q`: where the quote starts and how wide it is.
    ///
    /// `[Rr]?` is optional, so the quote may start at `q` itself.
    fn string_start(&self, q: usize) -> Option<(usize, usize)> {
        let start = if matches!(self.at(q), b'R' | b'r') && q < self.lim() { q + 1 } else { q };
        if let Some(width) = self
            .quote_width(start, Quotes::Three)
            .or_else(|| self.quote_width(start, Quotes::One))
        {
            return Some((start, width));
        }
        let width = self
            .quote_width(q, Quotes::Three)
            .or_else(|| self.quote_width(q, Quotes::One))?;
        Some((q, width))
    }

    /// The end `((?<=\1)|^)(?!\s*[Rr]?('''|"""|["']))`.
    fn docstring_statement_end(&self, p: usize) -> Option<usize> {
        if !(self.begin_text_before(p) || p == 0) {
            return None;
        }
        self.string_start(self.space_end(p)).is_none().then_some(p)
    }

    /// The match `(?:^|\G)\s*((?:>>>|\.\.\.)\s)(?=\s*\S)`.
    ///
    /// `(?=\s*\S)` needs a character that is not white space later on.
    fn docstring_prompt(&mut self, p: usize) -> Option<usize> {
        if !(p == 0 || (self.g && p == self.pos)) {
            return None;
        }
        let q = self.space_end(p);
        if !(self.starts(q, b">>>") || self.starts(q, b"...")) {
            return None;
        }
        let w = self.space_at(q + 3);
        if w == 0 {
            return None;
        }
        let r = q + 3 + w;
        if self.space_end(r) >= self.lim() {
            return None;
        }
        self.capture(1, q, r);
        Some(r)
    }

    /// The match `\\(u\h{4}|U\h{8}|N\{[\w\s]+?})`.
    ///
    /// `[\w\s]+?}` is one or more word or space characters, then `}`.
    fn unicode_escape(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'\\' || p >= self.lim() {
            return None;
        }
        let hex = |from: usize, n: usize| {
            (from..from + n).all(|i| self.at(i).is_ascii_hexdigit() && i < self.lim())
        };
        match self.at(p + 1) {
            b'u' if hex(p + 2, 4) => Some(p + 6),
            b'U' if hex(p + 2, 8) => Some(p + 10),
            b'N' if self.at(p + 2) == b'{' && p + 2 < self.lim() => {
                let mut i = p + 3;
                loop {
                    if self.at(i) == b'}' && i < self.lim() {
                        return (i > p + 3).then_some(i + 1);
                    }
                    let width = self
                        .word_at(i)
                        .or_else(|| Some(self.space_at(i)).filter(|&w| w > 0))?;
                    i += width;
                }
            }
            _ => None,
        }
    }

    /// The match `\\(x\h{2}|[0-7]{1,3}|["'\\abfnrtv])`.
    fn escape(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'\\' || p >= self.lim() {
            return None;
        }
        let c = self.at(p + 1);
        if p + 1 >= self.lim() {
            return None;
        }
        if c == b'x'
            && self.at(p + 2).is_ascii_hexdigit()
            && self.at(p + 3).is_ascii_hexdigit()
            && p + 3 < self.lim()
        {
            return Some(p + 4);
        }
        if matches!(c, b'0'..=b'7') {
            let mut e = p + 2;
            while e < p + 4 && matches!(self.at(e), b'0'..=b'7') && e < self.lim() {
                e += 1;
            }
            return Some(e);
        }
        matches!(
            c,
            b'"' | b'\'' | b'\\' | b'a' | b'b' | b'f' | b'n' | b'r' | b't' | b'v'
        )
        .then_some(p + 2)
    }

    /// The match `\\[\n"'\\]`.
    ///
    /// The line feed counts, as the end of the line.
    fn consume_escape(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'\\' || p >= self.lim() {
            return None;
        }
        let c = self.at(p + 1);
        matches!(c, b'\n' | b'"' | b'\'' | b'\\').then_some(p + 2)
    }

    /// The match `(%(\([\w\s]*\))?[-
    /// #+0]*(\d+|\*)?(\.(\d+|\*))?([Lhl])?[%EFGXa-giorsux])`.
    ///
    /// The parts match, in order:
    /// - `(\([\w\s]*\))?`;
    /// - `(\d+|\*)?`;
    /// - `(\.(\d+|\*))?`;
    /// - `([Lhl])?`, then the conversion.
    ///
    /// The length modifier gives itself back when no conversion follows it.
    fn percent_format(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'%' || p >= self.lim() {
            return None;
        }
        let mut i = p + 1;
        if self.at(i) == b'(' && i < self.lim() {
            let mut j = i + 1;
            loop {
                if self.at(j) == b')' && j < self.lim() {
                    i = j + 1;
                    break;
                }
                let Some(width) = self
                    .word_at(j)
                    .or_else(|| Some(self.space_at(j)).filter(|&w| w > 0))
                else {
                    break;
                };
                j += width;
            }
        }
        i = self.skip(i, |b| matches!(b, b'-' | b' ' | b'#' | b'+' | b'0'));
        if self.at(i) == b'*' && i < self.lim() {
            i += 1;
        } else {
            i = self.digit_end(i);
        }
        if self.at(i) == b'.' && i < self.lim() {
            if self.at(i + 1) == b'*' && i + 1 < self.lim() {
                i += 2;
            } else {
                let e = self.digit_end(i + 1);
                if e > i + 1 {
                    i = e;
                }
            }
        }
        let conversion = |b: u8| {
            const CONVERSION: [bool; 256] = byte_table(b"%EFGXabcdefgiorsux");
            CONVERSION.get(usize::from(b)).copied().unwrap_or(false)
        };
        if matches!(self.at(i), b'L' | b'h' | b'l')
            && conversion(self.at(i + 1))
            && i + 1 < self.lim()
        {
            self.capture(1, p, i + 2);
            return Some(i + 2);
        }
        if conversion(self.at(i)) && i < self.lim() {
            self.capture(1, p, i + 1);
            return Some(i + 1);
        }
        None
    }

    /// The end of `\{\w*(\.[_[:alpha:]]\w*|\[[^]"']+])*(![ars])?` at `p`, which
    /// starts with the brace.
    /// It gives where the field name, attributes and conversion end, and the
    /// conversion's span.
    fn field_head(&self, p: usize) -> (usize, Option<(usize, usize)>) {
        let mut i = self.word_end(p + 1);
        loop {
            if self.at(i) == b'.' && i < self.lim() {
                let Some(e) = self.ident_end(i + 1) else {
                    break;
                };
                i = e;
            } else if self.at(i) == b'[' && i < self.lim() {
                let mut j = i + 1;
                while j < self.lim() && !matches!(self.at(j), b']' | b'"' | b'\'') {
                    j = self.char_end(j);
                }
                if j > i + 1 && self.at(j) == b']' && j < self.lim() {
                    i = j + 1;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        if self.at(i) == b'!' && matches!(self.at(i + 1), b'a' | b'r' | b's') && i + 1 < self.lim()
        {
            return (i + 2, Some((i, i + 2)));
        }
        (i, None)
    }

    /// The match `(\{\{|}}|\{\w*(\.[_[:alpha:]]\w*|\[[^]"']+])*(![ars])?(:\w?
    /// [<=>^]?[- +]?#?\d*,?(\.\d+)?[%EFGXb-gnosx]?)?})`.
    ///
    /// `(:spec)?` and then `}` are tried with the spec first, then without it.
    fn brace_format(&mut self, p: usize) -> Option<usize> {
        if self.starts(p, b"{{") || self.starts(p, b"}}") {
            self.capture(1, p, p + 2);
            return Some(p + 2);
        }
        if self.at(p) != b'{' || p >= self.lim() {
            return None;
        }
        let (head_end, conversion) = self.field_head(p);
        if self.at(head_end) == b':'
            && head_end < self.lim()
            && let Some(close) = self.format_spec(head_end + 1)
        {
            self.capture(1, p, close + 1);
            if let Some((a, b)) = conversion {
                self.capture(3, a, b);
            }
            self.capture(4, head_end, close);
            return Some(close + 1);
        }
        if self.at(head_end) == b'}' && head_end < self.lim() {
            self.capture(1, p, head_end + 1);
            if let Some((a, b)) = conversion {
                self.capture(3, a, b);
            }
            return Some(head_end + 1);
        }
        None
    }

    /// The format spec `\w?[<=>^]?[- +]?#?\d*,?(\.\d+)?[%EFGXb-gnosx]?` that
    /// ends at a `}`: where that brace is.
    /// Each part is optional and takes what it can.
    /// A part gives back what it took when the rest does not fit.
    pub(super) fn format_spec(&self, start: usize) -> Option<usize> {
        self.spec_from(start, 0)
    }

    /// The format spec from part `stage` on, at `i`: where its closing `}` is.
    ///
    /// The part takes a character when it can.
    /// The digit run may give digits back one at a time.
    fn spec_from(&self, i: usize, stage: u8) -> Option<usize> {
        self.spend(1);
        if stage == 8 {
            return (self.at(i) == b'}' && i < self.lim()).then_some(i);
        }
        let b = self.at(i);
        let live = i < self.lim();
        let taken = match stage {
            0 => self.word_at(i).map(|w| i + w),
            1 => (live && matches!(b, b'<' | b'=' | b'>' | b'^')).then_some(i + 1),
            2 => (live && matches!(b, b'-' | b' ' | b'+')).then_some(i + 1),
            3 => (live && b == b'#').then_some(i + 1),
            4 => {
                let e = self.digit_end(i);
                (e > i).then_some(e)
            }
            5 => (live && b == b',').then_some(i + 1),
            6 => {
                if live && b == b'.' {
                    let e = self.digit_end(i + 1);
                    (e > i + 1).then_some(e)
                } else {
                    None
                }
            }
            _ => {
                const SPEC_END: [bool; 256] = byte_table(b"%EFGXbcdefgnosx");
                (live && SPEC_END.get(usize::from(b)).copied().unwrap_or(false)).then_some(i + 1)
            }
        };
        if let Some(next) = taken {
            if let Some(close) = self.spec_from(next, stage + 1) {
                return Some(close);
            }
            if stage == 4 {
                let mut e = next;
                while e > i + 1 {
                    e = self.char_before(e).map_or(i, |c| e - c.len_utf8());
                    if e > i
                        && let Some(close) = self.spec_from(e, stage + 1)
                    {
                        return Some(close);
                    }
                }
            }
        }
        self.spec_from(i, stage + 1)
    }

    /// The match `(\{\w*(\.[_[:alpha:]]\w*|\[[^]"']+])*(![ars])?(:)[^\n"'{}]*(?
    /// :\{[^\n"'}]*?}[^\n"'{}]*)*})`.
    ///
    /// `\{[^\n"'}]*?}` reaches up to the first `}`, with no quote.
    fn brace_format_nested(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'{' || p >= self.lim() {
            return None;
        }
        let (head_end, conversion) = self.field_head(p);
        if self.at(head_end) != b':' || head_end >= self.lim() {
            return None;
        }
        let mut i = self.next_stop(head_end + 1, Stops::QuoteOrBrace);
        loop {
            match self.at(i) {
                b'}' if i < self.lim() => break,
                b'{' if i < self.lim() => {
                    let j = self.next_stop(i + 1, Stops::QuoteOrClose);
                    if !(self.at(j) == b'}' && j < self.lim()) {
                        return None;
                    }
                    i = self.next_stop(j + 1, Stops::QuoteOrBrace);
                }
                _ => return None,
            }
        }
        self.capture(1, p, i + 1);
        if let Some((a, b)) = conversion {
            self.capture(3, a, b);
        }
        self.capture(4, head_end, head_end + 1);
        Some(i + 1)
    }

    /// The begin `(?=\{%(.*?(?!...))%})`: a `{%` with a `%}` after it on the
    /// line.
    /// The negative lookahead sits before the `%}`, so it holds.
    fn bad_brace1(&self, p: usize) -> Option<usize> {
        if !self.starts(p, b"{%") {
            return None;
        }
        (self.last(Ahead::PercentBrace)? >= p + 2).then_some(p)
    }

    /// The begin `(?!\{\{)(?=\{(\w*?(?!q)[^!.:\[}\w]).*?(?!q)})`.
    /// It finds a brace group whose first character after the name is none of
    /// `!.:[}`.
    /// Such a group is not a placeholder.
    ///
    /// `(?!q)` is checked before the class character.
    /// `.*?(?!q)}` finds the first brace after it, on this line.
    fn bad_brace2(&self, p: usize, quotes: Quotes) -> Option<usize> {
        if self.at(p) != b'{' || p >= self.lim() || self.at(p + 1) == b'{' && p + 1 < self.lim() {
            return None;
        }
        let t = self.word_end(p + 1);
        let blocked = |at: usize| {
            if quotes == Quotes::Three {
                self.triple_ahead(at)
            } else {
                (matches!(self.at(at), b'"' | b'\'') && at < self.lim())
                    || (at == self.lim() && !self.prev_is(at, b'\\'))
            }
        };
        if blocked(t) || t > self.lim() {
            return None;
        }
        let c = self.at(t);
        if t < self.lim() && matches!(c, b'!' | b'.' | b':' | b'[' | b'}') {
            return None;
        }
        let after = if t < self.lim() { self.char_end(t) } else { t + 1 };
        (self.last(Ahead::CloseBrace)? >= after).then_some(p)
    }
}
