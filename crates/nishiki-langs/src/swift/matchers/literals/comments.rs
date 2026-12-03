//! Matchers for Swift line, block, doc, and shebang comments.

use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `\A^(#!).*$\n?`, for `CommentsAt0`.
    pub(in crate::swift) fn rx_comments_at_0(&mut self, p: usize) -> Option<usize> {
        if p != 0 || !self.first_line {
            return None;
        }
        let end = self.lit(p, b"#!")?;
        self.capture(1, p, end);
        Some(self.lim() + 1)
    }

    /// `/\*\*(?!/)`, for `CommentsAt1`.
    pub(in crate::swift) fn rx_comments_at_1(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"/**")?;
        if self.at(end) == b'/' {
            return None;
        }
        self.capture(0, p, end);
        Some(end)
    }

    /// `\*/`, for `CommentsAt1End`, `CommentsNestedEnd`, `CommentsAt2End`,
    /// `CommentsAt3End`, `CommentsAt4`.
    pub(in crate::swift) fn rx_comments_at_1_end(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"*/")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `/\*`, for `CommentsNested`, `CommentsAt3`.
    pub(in crate::swift) fn rx_comments_nested(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"/*")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `/\*:`, for `CommentsAt2`.
    pub(in crate::swift) fn rx_comments_at_2(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"/*:")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `(^[\t ]+)?(?=//)`, for `CommentsAt5`.
    pub(in crate::swift) fn rx_comments_at_5(&mut self, p: usize) -> Option<usize> {
        if p == 0 {
            let end = self.skip(0, |b| b == b' ' || b == b'\t');
            if end > 0 && self.starts(end, b"//") {
                self.capture(1, 0, end);
                return Some(end);
            }
        }
        self.starts(p, b"//").then_some(p)
    }

    /// `///`, for `CommentsAt5At0`.
    pub(in crate::swift) fn rx_comments_at_5_at_0(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"///")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `$`, for `CommentsAt5At0End`, `CommentsAt5At1End`, `CommentsAt5At2End`.
    pub(in crate::swift) fn rx_comments_at_5_at_0_end(&mut self, p: usize) -> Option<usize> {
        self.at_eol(p).then_some(p)
    }

    /// `//:`, for `CommentsAt5At1`.
    pub(in crate::swift) fn rx_comments_at_5_at_1(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"//:")?;
        self.capture(0, p, end);
        Some(end)
    }

    /// `//`, for `CommentsAt5At2`.
    pub(in crate::swift) fn rx_comments_at_5_at_2(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"//")?;
        self.capture(0, p, end);
        Some(end)
    }
}
