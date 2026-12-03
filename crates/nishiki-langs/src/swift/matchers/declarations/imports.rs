//! Matchers for Swift import declarations.

use super::super::names::Dots;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The declaration keywords an import may name: `import struct A.B`.
const IMPORT_KEYWORDS: [&[u8]; 8] = [
    b"typealias",
    b"struct",
    b"class",
    b"actor",
    b"enum",
    b"protocol",
    b"var",
    b"func",
];

impl Lexer<'_> {
    /// The `\G` of a lookbehind `(?<=\G|\.)`.
    fn after_anchor_or_dot(&self, p: usize) -> bool {
        (self.g && p == self.pos) || self.prev_is(p, b'.')
    }

    /// `(?<=\G|\.)` then `\$[0-9]+`.
    fn dollar_number(&self, p: usize) -> Option<usize> {
        if !self.after_anchor_or_dot(p) || self.at(p) != b'$' {
            return None;
        }
        let mut i = p + 1;
        while self.at(i).is_ascii_digit() && i < self.lim() {
            i += 1;
        }
        self.spend(i - p);
        (i > p + 1).then_some(i)
    }

    /// Pattern ids: `DeclarationsImport`.
    ///
    /// ```text
    /// (?<!\.)\b(import)\s+
    /// ```
    pub(in crate::swift) fn rx_declarations_import(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') {
            return None;
        }
        let end = self.keyword(p, b"import")?;
        let next = self.blank_end(end);
        if next == end {
            return None;
        }
        self.capture(1, p, end);
        Some(next)
    }

    /// Pattern ids: `DeclarationsImportEnd`, `DeclarationsOperatorEnd`.
    ///
    /// ```text
    /// (;)|$\n?|(?=/[*/])
    /// ```
    ///
    /// `\n?` takes the line feed when it is still there.
    pub(in crate::swift) fn rx_declarations_import_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b';' {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        if self.at_eol(p) {
            return Some(p + usize::from(p == self.lim() && self.nl));
        }
        (self.at(p) == b'/' && matches!(self.at(p + 1), b'/' | b'*')).then_some(p)
    }

    /// Pattern ids: `DeclarationsImportAt0`.
    ///
    /// ```text
    /// \G(?!;|$|//|/\*)(?:(typealias|struct|class|actor|enum|protocol|var|func)\s+)?
    /// ```
    pub(in crate::swift) fn rx_declarations_import_at_0(&mut self, p: usize) -> Option<usize> {
        if !(self.g && p == self.pos) || self.at_statement_end(p) {
            return None;
        }
        for keyword in IMPORT_KEYWORDS {
            if let Some(end) = self.lit(p, keyword) {
                let next = self.blank_end(end);
                if next > end {
                    self.capture(1, p, end);
                    return Some(next);
                }
            }
        }
        Some(p)
    }

    /// Pattern ids: `DeclarationsImportAt0End`.
    ///
    /// ```text
    /// (?=;|$|//|/\*)
    /// ```
    pub(in crate::swift) fn rx_declarations_import_at_0_end(&mut self, p: usize) -> Option<usize> {
        self.at_statement_end(p).then_some(p)
    }

    /// Pattern ids: `DeclarationsImportAt0At0`.
    ///
    /// ```text
    /// (?<=\G|\.)(?<q>`?)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>)
    /// ```
    pub(in crate::swift) fn rx_declarations_import_at_0_at_0(&mut self, p: usize) -> Option<usize> {
        if !self.after_anchor_or_dot(p) {
            return None;
        }
        let id = self.ident_at(p)?;
        self.capture_quotes(1, p, id);
        Some(id.end)
    }

    /// Pattern ids: `DeclarationsImportAt0At1`.
    ///
    /// ```text
    /// (?<=\G|\.)\$[0-9]+
    /// ```
    pub(in crate::swift) fn rx_declarations_import_at_0_at_1(&mut self, p: usize) -> Option<usize> {
        self.dollar_number(p)
    }

    /// Pattern ids: `DeclarationsImportAt0At2`.
    ///
    /// ```text
    /// (?<=\G|\.)(?:((?<oph>[-!%\&*+/<-?^|~¡-§©«¬®°±¶»¿×÷‖‗†-‧‰-‾⁁-⁓⁕-⁞←-⏿─-❵➔-⯿⸀-⹿、。〃〈-〰])(\g<oph>|(?<opc>[̀-ͯ᷀-᷿⃐-⃿︀-️︠-︯\x{E0100}-\x{E01EF}]))*)|(\.(\g<oph>|\g<opc>|\.)+))(?=[.;]|$|//|/\*|\s)
    /// ```
    ///
    /// The run gives characters back until a dot, a semicolon, the end of
    /// the line, a comment start or a blank follows.
    pub(in crate::swift) fn rx_declarations_import_at_0_at_2(&mut self, p: usize) -> Option<usize> {
        if !self.after_anchor_or_dot(p) {
            return None;
        }
        let look = |this: &Self, i: usize| {
            let c = this.at(i);
            (matches!(c, b'.' | b';') || this.at_statement_end(i) || this.space_at(i) > 0)
                .then_some(i)
        };
        if let Some(width) = self.op_head_at(p) {
            let max = self.op_run_end(p + width, Dots::Refused);
            let (end, _) = self.operator_then(p + width, max, look)?;
            self.capture(1, p, end);
            return Some(end);
        }
        if self.at(p) != b'.' {
            return None;
        }
        let max = self.op_run_end(p + 1, Dots::Taken);
        let width = self.op_elem_at(p + 1)?;
        let (end, _) = self.operator_then(p + 1 + width, max, look)?;
        Some(end)
    }

    /// Pattern ids: `DeclarationsImportAt0At4`.
    ///
    /// ```text
    /// (?!\s*(;|$|//|/\*))
    /// ```
    pub(in crate::swift) fn rx_declarations_import_at_0_at_4(&mut self, p: usize) -> Option<usize> {
        let end = self.blank_end(p);
        (!self.at_statement_end(end)).then_some(p)
    }

    /// Pattern ids: `DeclarationsImportAt0At4End`.
    ///
    /// ```text
    /// (?=\s*(;|$|//|/\*))
    /// ```
    pub(in crate::swift) fn rx_declarations_import_at_0_at_4_end(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.blank_end(p);
        self.at_statement_end(end).then_some(p)
    }
}
