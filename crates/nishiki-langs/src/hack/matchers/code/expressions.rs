//! Variables, member and static access, calls, casts, operators and numbers.

use memchr::memchr;

use crate::{
    hack::{
        engine::Lexer,
        matchers::{is_iletter, is_ipath, is_iword, is_name, is_name_start},
    },
    rules::Chars,
};

/// The types of a cast, longer spellings first where one starts another.
const CASTS: [&[u8]; 17] = [
    b"array",
    b"real",
    b"double",
    b"float",
    b"integer",
    b"int",
    b"boolean",
    b"bool",
    b"string",
    b"object",
    b"binary",
    b"unset",
    b"arraykey",
    b"nonnull",
    b"dict",
    b"vec",
    b"keyset",
];

impl Lexer<'_> {
    /// `(?i)(\$+)([_a-z][0-9_a-z]*)(?=\s*\()`.
    pub(in crate::hack) fn invoke_call(&mut self, p: usize) -> Option<usize> {
        let name = self.skip(p, |b| b == b'$');
        if name == p {
            return None;
        }
        let end = self.iname(name)?;
        if !self.ahead_call(end) {
            return None;
        }
        self.capture(1, p, name);
        self.capture(2, name, end);
        Some(end)
    }

    /// `(?i)\s*(?=[$0-9\\_a-z]+(::)…)`: the rest of the lookahead is
    /// optional, so it contains wherever `::` follows the run.
    pub(in crate::hack) fn ahead_static_access(&self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        let end = self.chars_while(at, |c| c == '$' || is_ipath(c));
        (end > at && self.starts(end, b"::")).then_some(at)
    }

    /// `(::)(?:([A-Z_a-z][0-9A-Z_a-z]*)\s*\(|((\$+)NAME)|(NAME))?`.
    pub(in crate::hack) fn static_access(&mut self, p: usize) -> Option<usize> {
        let colons = self.lit(p, b"::")?;
        self.capture(1, p, colons);
        if let Some(name) = self.ident(colons) {
            let open = self.space_end(name);
            if self.at(open) == b'(' && open < self.lim() {
                self.capture(2, colons, name);
                return Some(open + 1);
            }
        }
        let dollars = self.skip(colons, |b| b == b'$');
        if dollars > colons
            && let Some(name) = self.hname(dollars)
        {
            self.capture(3, colons, name);
            self.capture(4, colons, dollars);
            return Some(name);
        }
        if let Some(name) = self.hname(colons) {
            self.capture(5, colons, name);
            return Some(name);
        }
        Some(colons)
    }

    /// A variable with a property or an index:
    ///
    /// ```text
    /// ((\$)(?<name>NAME))(?:(->)(\g<name>)|(\[)(?:(\d+)|((\$)\g<name>)|(\w+))(]))?
    /// ```
    pub(in crate::hack) fn variable(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'$' {
            return None;
        }
        let name = self.hname(p + 1)?;
        self.capture(1, p, name);
        self.capture(2, p, p + 1);
        if let Some(arrow) = self.lit(name, b"->")
            && let Some(member) = self.hname(arrow)
        {
            self.capture(4, name, arrow);
            self.capture(5, arrow, member);
            Some(member)
        } else if self.at(name) == b'[' {
            let index = name + 1;
            let close = |lexer: &Self, end: usize| {
                (lexer.at(end) == b']' && end < lexer.lim()).then_some(end)
            };
            let digits = self.digit_end(index);
            if digits > index
                && let Some(end) = close(self, digits)
            {
                self.capture(6, name, index);
                self.capture(7, index, end);
                self.capture(11, end, end + 1);
                Some(end + 1)
            } else if self.at(index) == b'$'
                && let Some(inner) = self.hname(index + 1)
                && let Some(end) = close(self, inner)
            {
                self.capture(6, name, index);
                self.capture(8, index, end);
                self.capture(9, index, index + 1);
                self.capture(11, end, end + 1);
                Some(end + 1)
            } else {
                let word = self.word_end(index);
                if word > index
                    && let Some(end) = close(self, word)
                {
                    self.capture(6, name, index);
                    self.capture(10, index, end);
                    self.capture(11, end, end + 1);
                    Some(end + 1)
                } else {
                    Some(name)
                }
            }
        } else {
            Some(name)
        }
    }

    /// `((\$\{)(?<name>NAME)(}))`.
    pub(in crate::hack) fn braced_variable(&mut self, p: usize) -> Option<usize> {
        let at = self.lit(p, b"${")?;
        let name = self.hname(at)?;
        if self.at(name) != b'}' {
            return None;
        }
        self.capture(1, p, name + 1);
        self.capture(2, p, at);
        self.capture(4, name, name + 1);
        Some(name + 1)
    }

    /// `(\$+)[A-Z_a-z\x7F-ÿ][0-9A-Z_a-z\x7F-ÿ]*?\b`: the lazy name ends at the
    /// first place where `\b` holds.
    pub(in crate::hack) fn basic_variable(&mut self, p: usize) -> Option<usize> {
        let name = self.skip(p, |b| b == b'$');
        if name == p || !self.char_is(name, is_name_start) {
            return None;
        }
        let mut at = self.char_end(name);
        loop {
            if self.boundary(at) {
                self.capture(1, p, name);
                return Some(at);
            }
            if !self.char_is(at, is_name) {
                return None;
            }
            at = self.char_end(at);
        }
    }

    /// `(\$\{)(?=.*?})`.
    pub(in crate::hack) fn variable_brace_open(&mut self, p: usize) -> Option<usize> {
        let at = self.lit(p, b"${")?;
        memchr(b'}', self.text(at, self.lim()))?;
        self.capture(1, p, at);
        Some(at)
    }

    /// `(array)(\()`.
    pub(in crate::hack) fn array_open(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"array(")?;
        self.capture(1, p, p + 5);
        self.capture(2, p + 5, end);
        Some(end)
    }

    /// `(?i)\s*\(\s*(array|…|keyset)\s*\)`: a cast.
    pub(in crate::hack) fn cast(&mut self, p: usize) -> Option<usize> {
        let open = self.space_end(p);
        if self.at(open) != b'(' {
            return None;
        }
        let at = self.space_end(open + 1);
        for word in CASTS {
            if let Some(end) = self.ilit(at, word) {
                let close = self.space_end(end);
                if self.at(close) == b')' && close < self.lim() {
                    self.capture(1, at, end);
                    return Some(close + 1);
                }
            }
        }
        None
    }

    /// `(->)(\$?\{)`.
    pub(in crate::hack) fn object_brace(&mut self, p: usize) -> Option<usize> {
        let arrow = self.lit(p, b"->")?;
        let open = arrow + usize::from(self.at(arrow) == b'$');
        if self.at(open) != b'{' {
            return None;
        }
        self.capture(1, p, arrow);
        self.capture(2, arrow, open + 1);
        Some(open + 1)
    }

    /// `(->)(?:([A-Z_a-z][0-9A-Z_a-z]*)\s*\(|((\$+)?NAME))?`.
    pub(in crate::hack) fn object_member(&mut self, p: usize) -> Option<usize> {
        let arrow = self.lit(p, b"->")?;
        self.capture(1, p, arrow);
        if let Some(name) = self.ident(arrow) {
            let open = self.space_end(name);
            if self.at(open) == b'(' && open < self.lim() {
                self.capture(2, arrow, name);
                return Some(open + 1);
            }
        }
        let dollars = self.skip(arrow, |b| b == b'$');
        if let Some(name) = self.hname(dollars) {
            self.capture(3, arrow, name);
            if dollars > arrow {
                self.capture(4, arrow, dollars);
            }
            return Some(name);
        }
        Some(arrow)
    }

    /// `(!==?|===?)`.
    pub(in crate::hack) fn equality(&self, p: usize) -> Option<usize> {
        self.first_lit(p, &[b"!==", b"!=", b"===", b"=="])
    }

    /// `(?:|[-%\&*+/^|]|<<|>>)=`.
    pub(in crate::hack) fn assignment(&self, p: usize) -> Option<usize> {
        if self.at(p) == b'=' && p < self.lim() {
            return Some(p + 1);
        }
        if matches!(
            self.at(p),
            b'-' | b'%' | b'&' | b'*' | b'+' | b'/' | b'^' | b'|'
        ) && self.at(p + 1) == b'='
        {
            return Some(p + 2);
        }
        self.first_lit(p, &[b"<<=", b">>="])
    }

    /// `(<=|>=|[<>])`.
    pub(in crate::hack) fn comparison(&self, p: usize) -> Option<usize> {
        self.first_lit(p, &[b"<=", b">=", b"<", b">"])
    }

    /// `(?i)\b(as|is|upcast)\b\s+(?=[$?\\_a-z~])`.
    pub(in crate::hack) fn type_operator(&mut self, p: usize) -> Option<usize> {
        let end = self.iword_in(p, &[b"as", b"is", b"upcast"])?;
        let next = self.space_end(end);
        let ahead =
            matches!(self.at(next), b'$' | b'?' | b'\\' | b'~') || self.char_is(next, is_iletter);
        if next == end || !ahead {
            return None;
        }
        self.capture(1, p, end);
        Some(next)
    }

    /// `(?i)(?=\\?[0-9\\_a-z]+\\[_a-z][0-9_a-z]*\s*\()`: a call of a
    /// namespaced function ahead.
    /// The run `[0-9\\_a-z]+` gives back to its last `\`, after which the
    /// function's name runs to the run's end.
    pub(in crate::hack) fn ahead_qualified_call(&self, p: usize) -> Option<usize> {
        let tries = [p + usize::from(self.at(p) == b'\\'), p];
        tries.into_iter().find_map(|at| {
            let end = self.chars_while(at, is_ipath);
            let slash = (at..end).rev().find(|&i| self.at(i) == b'\\')?;
            (slash > at && self.char_is(slash + 1, is_iletter) && self.ahead_call(end)).then_some(p)
        })
    }

    /// `(?i)(?=[0-9\\_a-z]*[_a-z][0-9_a-z]*\s*\()`: a call ahead.
    /// The name runs to the end of the run, after its last `\`, and starts at
    /// any letter there.
    pub(in crate::hack) fn ahead_user_call(&self, p: usize) -> Option<usize> {
        let end = self.chars_while(p, is_ipath);
        let segment = (p..end)
            .rev()
            .find(|&i| self.at(i) == b'\\')
            .map_or(p, |slash| slash + 1);
        let mut at = segment;
        while at < end {
            if self.char_is(at, is_iletter) {
                return self.ahead_call(end).then_some(p);
            }
            at = self.char_end(at);
        }
        None
    }

    /// `(?i)(\\)?(?=\b[_a-z][0-9_a-z]*\s*\()`.
    pub(in crate::hack) fn call_name(&mut self, p: usize) -> Option<usize> {
        let at = p + usize::from(self.at(p) == b'\\');
        if !self.boundary(at) || !self.char_is(at, is_iletter) {
            return None;
        }
        if !self.ahead_call(self.chars_while(at, is_iword)) {
            return None;
        }
        if at > p {
            self.capture(1, p, at);
        }
        Some(at)
    }

    /// `(?i)\b(isset|unset|e(val|mpty)|list)(?=\s*\()`.
    pub(in crate::hack) fn builtin_call(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        [&b"isset"[..], b"unset", b"eval", b"empty", b"list"]
            .iter()
            .find_map(|word| self.ilit(p, word).filter(|&end| self.ahead_call(end)))
    }

    /// `[Ee][-+]?[0-9]+` at `at`, then `\b`: the exponent's digits give back
    /// until `\b` holds.
    fn exponent_end(&self, at: usize) -> Option<usize> {
        if !matches!(self.at(at), b'E' | b'e') {
            return None;
        }
        let digits = at + 1 + usize::from(matches!(self.at(at + 1), b'-' | b'+'));
        let mut end = self.skip(digits, |b| b.is_ascii_digit());
        while end > digits {
            if self.boundary(end) {
                return Some(end);
            }
            end -= 1;
        }
        None
    }

    /// The end `e` of a number's digits, then an exponent and `\b`, or `\b`
    /// alone.
    fn number_tail(&self, end: usize) -> Option<usize> {
        self.exponent_end(end)
            .or_else(|| self.boundary(end).then_some(end))
    }

    /// A number, as Oniguruma backtracks through
    /// `\b((0([Xx])\h*)|(([0-9]+\.?[0-9]*)|(\.[0-9]+))(([Ee])([-+])?[0-9]+)?)\
    /// b`.
    pub(in crate::hack) fn number(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        if self.at(p) == b'0' && matches!(self.at(p + 1), b'x' | b'X') {
            let mut end = self.skip(p + 2, |b| b.is_ascii_hexdigit());
            loop {
                if self.boundary(end) {
                    return Some(end);
                }
                if end == p + 2 {
                    break;
                }
                end -= 1;
            }
        }
        if self.at(p).is_ascii_digit() {
            let digits = self.skip(p, |b| b.is_ascii_digit());
            if self.at(digits) == b'.' {
                let mut end = self.skip(digits + 1, |b| b.is_ascii_digit());
                loop {
                    if let Some(found) = self.number_tail(end) {
                        return Some(found);
                    }
                    if end == digits + 1 {
                        break;
                    }
                    end -= 1;
                }
            }
            return self.number_tail(digits);
        }
        if self.at(p) == b'.' {
            let mut end = self.skip(p + 1, |b| b.is_ascii_digit());
            while end > p + 1 {
                if let Some(found) = self.number_tail(end) {
                    return Some(found);
                }
                end -= 1;
            }
        }
        None
    }

    /// `(parent|static|self)(?=[^0-9_a-z])`, case as written.
    pub(in crate::hack) fn instantiated_keyword(&self, p: usize) -> Option<usize> {
        [&b"parent"[..], b"static", b"self"]
            .iter()
            .find_map(|word| {
                let end = self.lit(p, word)?;
                let next = self.at(end);
                let blocked = next.is_ascii_digit() || next == b'_' || next.is_ascii_lowercase();
                (self.avail(end) && !(blocked && end < self.lim())).then_some(end)
            })
    }

    /// `(Vector|ImmVector|Set|ImmSet|Map|ImmMap|Pair)\s*(\{)`.
    pub(in crate::hack) fn literal_collection(&mut self, p: usize) -> Option<usize> {
        let words: [&[u8]; 7] = [
            b"Vector",
            b"ImmVector",
            b"Set",
            b"ImmSet",
            b"Map",
            b"ImmMap",
            b"Pair",
        ];
        let end = words.iter().find_map(|word| self.lit(p, word))?;
        let open = self.space_end(end);
        if self.at(open) != b'{' || open >= self.lim() {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, open, open + 1);
        Some(open + 1)
    }
}
