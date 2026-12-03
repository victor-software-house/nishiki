//! Whole-literal scanners and delimiters for Swift regex literals.

use super::Scan;
use crate::classes::is_space;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// A scan this long (in iterations) leaves its path in the memo.
const LONG_SCAN: usize = 48;

/// How a walk through a literal's contents treats the memo's path.
#[derive(Clone, Copy, Debug)]
enum Mode {
    /// Walks, and stops where the remembered path was (when `merge`).
    Walk { merge: bool },
    /// Walks and writes the path.
    Record,
}

/// One step through the contents of a literal.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// An atom of the contents ends here.
    Atom(usize),
    /// A `(` opened a group.
    /// Its contents start here.
    Open(usize),
    /// No item starts here.
    Stop,
}

impl Lexer<'_> {
    /// `(#+)/\n`, for `LiteralsRegularExpressionLiteralAt0`.
    ///
    /// The `/` must be the last character.
    /// The match therefore takes the line feed.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let hashes = self.hash_run_end(p);
        if hashes == p || hashes + 1 != self.lim() || self.at(hashes) != b'/' {
            return None;
        }
        self.capture(1, p, hashes);
        Some(hashes + 2)
    }

    /// `/\1`, for `LiteralsRegularExpressionLiteralAt0End`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_at_0_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'/' {
            return None;
        }
        self.begin_text_at(p + 1).map(|width| p + 1 + width)
    }

    /// `\\Q`, for `LiteralsRegularExpressionLiteralQuote`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_quote(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"\\Q")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `\\E|(\n)`, for `LiteralsRegularExpressionLiteralQuoteEnd`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_quote_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if let Some(end) = self.lit(p, b"\\E") {
            self.capture(0, p, end);
            return Some(end);
        }
        if p == self.lim() && self.nl {
            self.capture(0, p, p + 1);
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        None
    }

    /// `(#).*$`, for `LiteralsRegularExpressionLiteralLineComment`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_line_comment(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"#")?;
        self.capture(1, p, a);
        Some(self.lim())
    }

    /// `(/)(?!\s)(?!/)(?:\\\s(?=/)|(?<guts>(?>(?:\\Q(?:(?!\\E)(?!/).)*+(?:\\
    /// E|(?=/))|\\.|\(\?#[^)]*\)|\(\?(?>\{(?:[^{].*?|\{[^{].*?}|\{\{[^{].*?}}|\
    /// {\{\{[^{].*?}}}|\{\{\{\{[^{].*?}}}}|\{\{\{\{\{.+?}}}}})})(?:\[(?!\d)\
    /// w+])?[<>X]?\)|\[(?:\\.|[^]\[\\]|\[(?:\\.|[^]\[\\]|\[(?:\\.|[^]\[\\]|\[(?
    /// :\\.|[^]\[\\])+])+])+])+]|\(\g<guts>?+\)|(?:(?!/)[^()\[\\])+)+))?+(?<!\
    /// s))(/)`, for `LiteralsRegularExpressionLiteralAt1`.
    ///
    /// `\\\s(?=/)`: an escaped blank.
    /// The contents cannot hold it, because a literal may not end in one.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"/")?;
        if self.space_at(a) > 0 || self.at(a) == b'/' {
            return None;
        }
        if self.at(a) == b'\\' {
            let close = a + 1 + self.space_at(a + 1);
            if close > a + 1 && self.at(close) == b'/' {
                self.capture(0, p, close + 1);
                self.capture(1, p, a);
                self.capture(3, close, close + 1);
                return Some(close + 1);
            }
        }
        let end = self.contents_end(a, 1, &[])?;
        if self.at(end) != b'/' || self.char_before(end).is_some_and(is_space) {
            return None;
        }
        self.capture(0, p, end + 1);
        self.capture(1, p, a);
        self.capture(3, end, end + 1);
        Some(end + 1)
    }

    /// `((#+)/)(?<guts>(?>(?:\\Q(?:(?!\\E)(?!/\2).)*+(?:\\E|(?=/\2))|\\.|\(\?#
    /// [^)]*\)|\(\?(?>\{(?:[^{].*?|\{[^{].*?}|\{\{[^{].*?}}|\{\{\{[^{].*?}}}|\
    /// {\{\{\{[^{].*?}}}}|\{\{\{\{\{.+?}}}}})})(?:\[(?!\d)\w+])?[<>X]?\)|\[(?:\
    /// \.|[^]\[\\]|\[(?:\\.|[^]\[\\]|\[(?:\\.|[^]\[\\]|\[(?:\\.|[^]\[\\
    /// ])+])+])+])+]|\(\g<guts>?+\)|(?:(?!/\2)[^()\[\\])+)+))?+(/\2)|#+/.+(\
    /// n)`, for `LiteralsRegularExpressionLiteralAt2`.
    ///
    /// `#+/.+(\n)`: an unterminated literal runs to the end of the line.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let hashes_end = self.hash_run_end(p);
        if hashes_end == p || self.at(hashes_end) != b'/' {
            return None;
        }
        let a = hashes_end + 1;
        let hashes = self.text(p, hashes_end);
        if let Some(end) = self.contents_end(a, hashes.len() + 1, hashes)
            && self.closes(end, hashes)
        {
            let after = end + 1 + hashes.len();
            self.capture(0, p, after);
            self.capture(1, p, a);
            self.capture(4, end, after);
            return Some(after);
        }
        if a < self.lim() {
            self.capture(0, p, self.lim() + 1);
            self.capture(5, self.lim(), self.lim() + 1);
            return Some(self.lim() + 1);
        }
        None
    }

    /// Whether the literal's closing `/` and its `#`s stand at `i`.
    fn closes(&self, i: usize, hashes: &[u8]) -> bool {
        self.at(i) == b'/' && (hashes.is_empty() || self.starts(i + 1, hashes))
    }

    /// The end of a literal's contents from `start`: the position after
    /// the last item, where the closing delimiter must stand.
    /// It is `None` when an unbalanced `(` makes the match fail.
    ///
    /// The contents are items: an escape, a quote, a comment, a class, a code
    /// block, a group or a run of plain characters.
    /// The grammar takes them possessively.
    /// A position and the parenthesis depth therefore decide everything after
    /// them.
    ///
    /// A scan that passes through many items leaves its path in the memo.
    /// A later start of the same literal kind that lands on that path ends
    /// the same way.
    fn contents_end(&mut self, start: usize, key: usize, hashes: &[u8]) -> Option<usize> {
        if let Some(scan) = self.x.regex_literals.scan.get()
            && scan.key == key
            && scan.start == start
        {
            return scan.end;
        }
        let merge = self
            .x
            .regex_literals
            .scan
            .get()
            .is_some_and(|scan| scan.key == key);
        let (end, items) = self.scan_contents(start, hashes, Mode::Walk { merge });
        if items >= LONG_SCAN {
            self.x.regex_literals.path.borrow_mut().clear();
            self.scan_contents(start, hashes, Mode::Record);
            let scan = Scan { key, start, end };
            self.x.regex_literals.scan.set(Some(scan));
        }
        end
    }

    /// Walks the contents from `start`, and returns where they end and how
    /// many items they had.
    /// A recording walk notes each `(position, depth)` in the memo's path.
    /// A merging walk that reaches a state of the remembered path ends as
    /// that path did.
    fn scan_contents(&self, start: usize, hashes: &[u8], mode: Mode) -> (Option<usize>, usize) {
        let mut i = start;
        let mut depth = 0_usize;
        let mut items = 0;
        loop {
            if i >= self.lim() {
                return (None, items);
            }
            match mode {
                Mode::Walk { merge: true } => {
                    if let Some(scan) = self.merged(i, depth) {
                        return (scan.end, items);
                    }
                }
                Mode::Walk { merge: false } => {}
                Mode::Record => self.x.regex_literals.path.borrow_mut().push((i, depth)),
            }
            match self.atom(i, hashes) {
                Step::Atom(end) => i = end,
                Step::Open(end) => {
                    depth += 1;
                    i = end;
                }
                Step::Stop if depth == 0 => return (Some(i), items),
                Step::Stop if self.at(i) == b')' => {
                    depth -= 1;
                    i += 1;
                }
                Step::Stop => return (None, items),
            }
            self.spend(1);
            items += 1;
        }
    }

    /// The remembered scan, when it passed through the state `(i, depth)`:
    /// a walk from there ends as it did.
    fn merged(&self, i: usize, depth: usize) -> Option<Scan> {
        let scan = self.x.regex_literals.scan.get()?;
        let path = self.x.regex_literals.path.borrow();
        let at = path
            .binary_search_by_key(&i, |&(position, _)| position)
            .ok()?;
        path.get(at)
            .filter(|&&(_, seen)| seen == depth)
            .map(|_| scan)
    }

    /// The item that starts at `i` in a literal's contents.
    fn atom(&self, i: usize, hashes: &[u8]) -> Step {
        match self.at(i) {
            b'\\' => self.escape_atom(i, hashes),
            b'(' => {
                if self.starts(i, b"(?#") {
                    let close = self.paren_from(i + 3);
                    if close < self.lim() {
                        return Step::Atom(close + 1);
                    }
                }
                if self.starts(i, b"(?{")
                    && let Some(end) = self.code_atom(i)
                {
                    return Step::Atom(end);
                }
                Step::Open(i + 1)
            }
            b'[' => self.class_end(i, 1).map_or(Step::Stop, Step::Atom),
            b')' => Step::Stop,
            _ => {
                let mut j = i;
                while j < self.lim()
                    && !self.closes(j, hashes)
                    && !matches!(self.at(j), b'(' | b')' | b'[' | b'\\')
                {
                    j += 1;
                }
                self.spend(j - i);
                if j > i { Step::Atom(j) } else { Step::Stop }
            }
        }
    }

    /// An item that starts with a backslash: a `\Q` quote or an escape.
    ///
    /// `\\.`: the escaped character is any but the line feed.
    fn escape_atom(&self, i: usize, hashes: &[u8]) -> Step {
        if self.starts(i, b"\\Q") {
            let memo = &self.x.regex_literals.quote;
            let stop = self.find_from(memo, hashes.len(), i + 2, |j| {
                self.starts(j, b"\\E") || self.closes(j, hashes)
            });
            if self.starts(stop, b"\\E") {
                return Step::Atom(stop + 2);
            }
            if self.closes(stop, hashes) {
                return Step::Atom(stop);
            }
        }
        if i + 1 < self.lim() {
            Step::Atom(self.char_end(i + 1))
        } else {
            Step::Stop
        }
    }

    /// The end of the code block `(?{…}[tag]X)` at `i` in a literal.
    /// The body is `{` and as many `{` as the longest form below, up to the
    /// matching run of `}`.
    ///
    /// `\{(?:[^{].*?|\{[^{].*?}|…|\{\{\{\{\{.+?}}}}})}`: with `extra` more
    /// `{` (up to five) the body ends at the first run of `extra + 1` `}`
    /// after a character that is not `{` (any character for five).
    fn code_atom(&self, i: usize) -> Option<usize> {
        let open = i + 2;
        let extra = (0..5).take_while(|k| self.at(open + 1 + k) == b'{').count();
        let body = open + extra + 1;
        if extra == 5 {
            if body >= self.lim() {
                return None;
            }
        } else if body > self.lim() {
            return None;
        }
        let close = self.braces_from(body + 1, extra + 1);
        if close >= self.lim() {
            return None;
        }
        let (end, _) = self.tag_end(close + extra + 1);
        let end = end + usize::from(matches!(self.at(end), b'<' | b'>' | b'X'));
        (self.at(end) == b')').then_some(end + 1)
    }

    /// The end of the character class `\[(?:\\.|[^]\[\\]|\[…])+]` at `i`,
    /// which nests four deep.
    fn class_end(&self, i: usize, level: u8) -> Option<usize> {
        let mut j = i + 1;
        let mut members = 0_usize;
        loop {
            match self.at(j) {
                b'\\' if j + 1 < self.lim() => j = self.char_end(j + 1),
                b'[' if level < 4 => j = self.class_end(j, level + 1)?,
                b'\\' | b'[' | b']' => break,
                _ if j > self.lim() => break,
                _ if j == self.lim() => j += 1,
                _ => j = self.char_end(j),
            }
            members += 1;
        }
        self.spend(members + 1);
        (members > 0 && self.at(j) == b']').then_some(j + 1)
    }
}
