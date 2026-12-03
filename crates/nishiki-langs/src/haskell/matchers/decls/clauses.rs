//! Deriving clauses, layout heralds, contexts, keywords and fixity
//! declarations.

use super::super::super::engine::Lexer;
use super::super::is_op;
use crate::classes::is_title_or_upper;
use crate::rules::Chars;

impl Lexer<'_> {
    /// `(?<!')\b(where)\s*(\{)(?!-)`, with groups around `where` and the brace.
    pub(in crate::haskell) fn where_brace(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'\'') || self.word_before(p) {
            return None;
        }
        let word = self.lit(p, b"where")?;
        let brace = self.space_end(word);
        if !(brace < self.lim() && self.at(brace) == b'{' && self.at(brace + 1) != b'-') {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, brace, brace + 1);
        Some(brace + 1)
    }

    /// The end of `\s+(stock|newtype|anyclass)` at `i`, and where the word
    /// starts.
    fn strategy(&self, i: usize) -> Option<(usize, usize)> {
        let blanks = self.space_end(i);
        if blanks == i {
            return None;
        }
        let end = [&b"stock"[..], b"newtype", b"anyclass"]
            .iter()
            .find_map(|word| self.lit(blanks, word))?;
        Some((blanks, end))
    }

    /// `^(\s*)(deriving)\s+(?:(via|stock|newtype|anyclass)\s+)?`: a standalone
    /// deriving clause, with groups around the indentation, `deriving` and
    /// the strategy.
    pub(in crate::haskell) fn deriving_head(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let after = self.lit(indent, b"deriving")?;
        let blanks = self.space_end(after);
        if blanks == after {
            return None;
        }
        self.capture(1, 0, indent);
        self.capture(2, indent, after);
        let strategy = [&b"via"[..], b"stock", b"newtype", b"anyclass"]
            .iter()
            .find_map(|word| self.lit(blanks, word))
            .filter(|&word| self.space_end(word) > word);
        let Some(word) = strategy else {
            return Some(blanks);
        };
        self.capture(3, blanks, word);
        Some(self.space_end(word))
    }

    /// `(deriving)(?:\s+(stock|newtype|anyclass))?\s*(\()`, with groups around
    /// `deriving`, the strategy and the parenthesis.
    pub(in crate::haskell) fn deriving_paren(&mut self, p: usize) -> Option<usize> {
        let after = self.lit(p, b"deriving")?;
        let paren = |l: &Self, at: usize| {
            let open = l.space_end(at);
            (open < l.lim() && l.at(open) == b'(').then_some(open)
        };
        if let Some((start, word)) = self.strategy(after)
            && let Some(open) = paren(self, word)
        {
            self.capture(1, p, after);
            self.capture(2, start, word);
            self.capture(3, open, open + 1);
            return Some(open + 1);
        }
        let open = paren(self, after)?;
        self.capture(1, p, after);
        self.capture(3, open, open + 1);
        Some(open + 1)
    }

    /// `(deriving)(?:\s+(stock|newtype|anyclass))?\s+([\p{Lu}\p{Lt}]…)(\
    /// s+(via)\s+(.*)$)?`, with groups around `deriving`, the strategy, the
    /// class, and the `via` clause and its type.
    pub(in crate::haskell) fn deriving_class(&mut self, p: usize) -> Option<usize> {
        let after = self.lit(p, b"deriving")?;
        let class = |l: &Self, at: usize| {
            let start = l.space_end(at);
            if start == at {
                return None;
            }
            l.name_from(start, is_title_or_upper)
                .map(|end| (start, end))
        };
        let (strategy, (start, end)) = match self
            .strategy(after)
            .and_then(|(s, w)| Some(((s, w), class(self, w)?)))
        {
            Some((strategy, class)) => (Some(strategy), class),
            None => (None, class(self, after)?),
        };
        self.capture(1, p, after);
        if let Some((from, to)) = strategy {
            self.capture(2, from, to);
        }
        self.capture(3, start, end);
        let via = self.space_end(end);
        if via > end
            && let Some(via_end) = self.lit(via, b"via")
        {
            let rest = self.space_end(via_end);
            if rest > via_end {
                let rest_end = rest.max(self.lim());
                self.capture(4, end, rest_end);
                self.capture(5, via, via_end);
                self.capture(6, rest, rest_end);
                return Some(rest_end);
            }
        }
        Some(end)
    }

    /// `(.*)(?<![OP])(=>|⇒)(?![OP])`: a context, with groups around the
    /// constraints and the arrow.
    ///
    /// The constraints give characters back from the line's end until an
    /// arrow stands alone, so the last such arrow wins.
    pub(in crate::haskell) fn context(&mut self, p: usize) -> Option<usize> {
        if p > self.lim() {
            return None;
        }
        let mut at = self.lim();
        loop {
            if !self.before_is(at, is_op)
                && let Some(end) = self.alone_after(at, &[b"=>", "⇒".as_bytes()])
            {
                self.spend(self.lim() - at);
                self.capture(1, p, at);
                self.capture(2, at, end);
                return Some(end);
            }
            if at <= p {
                self.spend(self.lim() - p);
                return None;
            }
            at = self.char_start_before(at);
        }
    }

    /// `(?<!')\b(?:(where|let|m?do)|(of))\s*(\{)(?!-)`: a layout herald with
    /// an explicit brace, with groups around the word and the brace.
    pub(in crate::haskell) fn layout_herald(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'\'') || self.word_before(p) {
            return None;
        }
        let words: [(&[u8], usize); 5] = [
            (b"where", 1),
            (b"let", 1),
            (b"mdo", 1),
            (b"do", 1),
            (b"of", 2),
        ];
        let (end, group, brace) = words.iter().find_map(|&(word, group)| {
            let end = self.lit(p, word)?;
            let brace = self.space_end(end);
            (brace < self.lim() && self.at(brace) == b'{' && self.at(brace + 1) != b'-')
                .then_some((end, group, brace))
        })?;
        self.capture(group, p, end);
        self.capture(3, brace, brace + 1);
        Some(brace + 1)
    }

    /// `\b(?<!')(?:(where|let|in|default)|(m?
    /// do|if|then|else|case|of|proc|rec))\b(?!')`, with a group around the
    /// word.
    pub(in crate::haskell) fn keyword(&mut self, p: usize) -> Option<usize> {
        let first: [&[u8]; 4] = [b"where", b"let", b"in", b"default"];
        let second: [&[u8]; 9] = [
            b"mdo", b"do", b"if", b"then", b"else", b"case", b"of", b"proc", b"rec",
        ];
        if let Some(end) = first.iter().find_map(|word| self.keyword_at(p, word)) {
            self.capture(1, p, end);
            return Some(end);
        }
        let end = second.iter().find_map(|word| self.keyword_at(p, word))?;
        self.capture(2, p, end);
        Some(end)
    }

    /// `^\s*(infix[lr]?)\s+(.*)`: a fixity declaration, with groups around
    /// the keyword and the operators.
    ///
    /// Giving back `l` or `r` leaves it where blanks must stand.
    pub(in crate::haskell) fn fixity(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let infix = self.lit(indent, b"infix")?;
        let word = if matches!(self.at(infix), b'l' | b'r') && infix < self.lim() {
            infix + 1
        } else {
            infix
        };
        let rest = self.space_end(word);
        if rest == word {
            return None;
        }
        let end = rest.max(self.lim());
        self.capture(1, indent, word);
        self.capture(2, rest, end);
        Some(end)
    }
}
