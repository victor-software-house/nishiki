//! Matchers for the regular expression of the TSV grammar, deciding whether
//! it matches at a position and where.
//! Each matcher records the ten capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use memchr::memchr;

use super::{engine::Lexer, grammar::Pattern};

impl Lexer<'_> {
    /// Whether `pattern` matches at `p`, and where its match ends.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::RootAt0 => self.match_rainbow_group(p),
        }
    }

    /// Matches `([^\t]*\t?){10}`.
    fn match_rainbow_group(&mut self, p: usize) -> Option<usize> {
        let lim = self.lim();
        let end = lim + usize::from(self.nl);
        if p > end {
            return None;
        }
        let mut cur = p;
        for group in 1..=10 {
            let next = if cur < lim {
                let rest = self.text(cur, lim);
                memchr(b'\t', rest).map_or(end, |rel| cur + rel + 1)
            } else {
                end
            };
            self.capture(group, cur, next);
            cur = next;
        }
        self.spend(cur - p);
        Some(cur)
    }
}
