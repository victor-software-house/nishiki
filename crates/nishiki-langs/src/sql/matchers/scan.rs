//! Byte-level skipping for SQL rules and root-level pattern starts.

use memchr::memchr2;

use crate::classes::is_ascii_space;
use crate::language::{Halts, NO_HALTS};
use crate::sql::engine::Lexer;
use crate::sql::state::Rule;
use crate::utf8::{char_len, char_start};

impl Lexer<'_> {
    /// The first position from `p` where `rule` can match.
    /// The bytes between start none of its patterns and end it nowhere.
    ///
    /// It is `#[inline]` because the scan in the engine module calls it after
    /// every miss.
    /// At the default sixteen codegen units, a generic method that is not
    /// `#[inline]` is called out of line across modules (`bench/AGENTS.md`
    /// rule 13).
    #[inline]
    pub(in super::super) fn skip_to(&self, rule: Rule, p: usize) -> usize {
        let text = self
            .s
            .get(p.min(self.lim())..self.lim())
            .unwrap_or_default();
        let found = match rule {
            Rule::LineComment => None,
            Rule::StringSingle => memchr2(b'\'', b'\\', text),
            Rule::StringBacktick => memchr2(b'`', b'\\', text),
            Rule::StringDouble => memchr2(b'"', b'#', text),
            Rule::StringBrace | Rule::StringRegex => memchr2(b'}', b'#', text),
            Rule::Bracket => memchr2(b'[', b']', text),
            Rule::BlockComment => memchr2(b'/', b'*', text),
            Rule::Root => return self.root_skip::<false>(p, &NO_HALTS),
            Rule::CommentDash | Rule::CommentHash => return p,
        };
        let skipped = found.unwrap_or(text.len());
        self.spend(skipped);
        p + skipped
    }

    /// The first position from `p` where a pattern of the root can start.
    ///
    /// When `HALTING`, for SQL that another language embeds, it also stops
    /// where `halt` or `after` holds.
    /// The search then asks there.
    /// Without `HALTING` the tests compile out.
    pub(in super::super) fn root_skip<const HALTING: bool>(
        &self,
        mut p: usize,
        halts: &Halts<'_>,
    ) -> usize {
        let from = p;
        while p < self.lim()
            && !self.root_start(p)
            && !(HALTING
                && (halts.0.holds(self.s, p)
                    || halts.1.is_some_and(|after| after.holds(self.s, p))))
        {
            p += char_len(self.s.get(p).copied().unwrap_or(0));
        }
        self.spend(p - from);
        p.min(self.lim() + usize::from(self.nl)).max(from)
    }

    /// Whether a pattern of the root can start at `p`.
    ///
    /// `(\w+?)\.(\w+)` needs no boundary.
    /// A search that starts inside a word can therefore match there.
    ///
    /// The halting and the plain root skip both call it.
    /// Out of line, it cost a call per place.
    #[expect(
        clippy::inline_always,
        reason = "the root skip's two instances kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    fn root_start(&self, p: usize) -> bool {
        let Some(&b) = self.s.get(p) else {
            return false;
        };
        if b >= 0x80 || b.is_ascii_alphanumeric() || b == b'_' {
            return match b {
                b'd' | b'D' | b'N' => true,
                _ => {
                    if self.space_w(p) > 0 {
                        return p == 0 || p == self.pos || self.space_w(p - 1) == 0;
                    }
                    p == self.pos || self.word_start(p)
                }
            };
        }
        if is_ascii_space(b) {
            return p == 0 || p == self.pos || !self.after_space(p);
        }
        matches!(
            b,
            b'@' | b'['
                | b'-'
                | b'#'
                | b'/'
                | b'*'
                | b'='
                | b'<'
                | b'>'
                | b'!'
                | b'+'
                | b'|'
                | b'\''
                | b'`'
                | b'"'
                | b'%'
                | b'('
        )
    }

    /// Whether the character before `p` is white space.
    pub(super) fn after_space(&self, p: usize) -> bool {
        let Some(mut start) = p.checked_sub(1) else {
            return false;
        };
        if start >= self.lim() {
            return start == self.lim() && self.nl;
        }
        start = char_start(self.s, start);
        self.space_w(start) > 0
    }
}
