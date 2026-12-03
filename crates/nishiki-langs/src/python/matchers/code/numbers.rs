//! Numeric literals: floats, decimal, radix, legacy long and invalid names.

use crate::python::engine::Lexer;
use crate::rules::Chars;

impl Lexer<'_> {
    /// `[0-9](?:_?[0-9])*` at `i`: where it ends.
    fn digits(&self, i: usize) -> Option<usize> {
        if !self.at(i).is_ascii_digit() || i >= self.lim() {
            return None;
        }
        let mut k = i + 1;
        loop {
            if self.at(k).is_ascii_digit() && k < self.lim() {
                k += 1;
            } else if self.at(k) == b'_' && self.at(k + 1).is_ascii_digit() && k + 1 < self.lim() {
                k += 2;
            } else {
                self.spend(k - i);
                return Some(k);
            }
        }
    }

    /// `[Ee][-+]?[0-9](?:_?[0-9])*` at `i`: where it ends.
    fn exponent(&self, i: usize) -> Option<usize> {
        if !matches!(self.at(i), b'E' | b'e') || i >= self.lim() {
            return None;
        }
        let sign = usize::from(matches!(self.at(i + 1), b'-' | b'+'));
        self.digits(i + 1 + sign)
    }

    /// The match of `number-float`:
    /// `(?<!\w)(?:(?:\.D|D\.D|D\.)(?:E)?|DE)([Jj])?\b`.
    ///
    /// The alternatives are tried in the grammar's order.
    /// Each tries its exponent and imaginary suffix present before absent.
    /// The last, `DE`, is digits and then an exponent, which is not optional.
    pub(super) fn number_float(&mut self, p: usize) -> Option<usize> {
        if self.word_before(p) {
            return None;
        }
        let mut bases = [None; 4];
        bases[0] = (self.at(p) == b'.' && p < self.lim())
            .then(|| self.digits(p + 1))
            .flatten();
        bases[1] = self.digits(p).and_then(|e| {
            (self.at(e) == b'.' && e < self.lim())
                .then(|| self.digits(e + 1))
                .flatten()
        });
        bases[2] = self
            .digits(p)
            .and_then(|e| (self.at(e) == b'.' && e < self.lim()).then_some(e + 1));
        let tail = |me: &Self, base: usize| -> Option<(usize, Option<(usize, usize)>)> {
            let with_exponent = me.exponent(base);
            for e in [with_exponent, Some(base)].into_iter().flatten() {
                if matches!(me.at(e), b'J' | b'j') && e < me.lim() && me.boundary(e + 1) {
                    return Some((e + 1, Some((e, e + 1))));
                }
                if me.boundary(e) {
                    return Some((e, None));
                }
            }
            None
        };
        for base in bases.into_iter().take(3).flatten() {
            if let Some((end, j)) = tail(self, base) {
                if let Some((from, to)) = j {
                    self.capture(1, from, to);
                }
                return Some(end);
            }
        }
        let e = self.digits(p).and_then(|e| self.exponent(e))?;
        if matches!(self.at(e), b'J' | b'j') && e < self.lim() && self.boundary(e + 1) {
            self.capture(1, e, e + 1);
            return Some(e + 1);
        }
        self.boundary(e).then_some(e)
    }

    /// The match of `number-dec`.
    ///
    /// The branches match, in order:
    /// - `[1-9](?:_?[0-9])*`;
    /// - `0+`;
    /// - `[0-9](?:_?[0-9])*([Jj])`;
    /// - `0([0-9]+)(?![.Ee])`.
    pub(super) fn number_dec(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || self.word_before(p) {
            return None;
        }
        let b = self.at(p);
        if matches!(b, b'1'..=b'9') && p < self.lim() {
            let end = self.digits(p)?;
            if self.boundary(end) {
                return Some(end);
            }
        }
        if b == b'0' && p < self.lim() {
            let end = self.skip(p, |c| c == b'0');
            if self.boundary(end) {
                return Some(end);
            }
        }
        if let Some(end) = self.digits(p)
            && matches!(self.at(end), b'J' | b'j')
            && end < self.lim()
            && self.boundary(end + 1)
        {
            self.capture(1, end, end + 1);
            return Some(end + 1);
        }
        if b == b'0' && p < self.lim() {
            let end = self.skip(p + 1, |c| c.is_ascii_digit());
            if end > p + 1 && !matches!(self.at(end), b'.' | b'E' | b'e') && self.boundary(end) {
                self.capture(2, p + 1, end);
                return Some(end);
            }
        }
        None
    }

    /// `(?<![.\w])(0[Xx])(_?\h)+\b` and its octal and binary kin: `letters`
    /// are the two cases of the radix letter and `digit` the digit class.
    pub(super) fn number_radix(
        &mut self,
        p: usize,
        letters: &[u8],
        digit: fn(u8) -> bool,
    ) -> Option<usize> {
        if self.prev_is(p, b'.') || self.word_before(p) {
            return None;
        }
        if self.at(p) != b'0' || !letters.contains(&self.at(p + 1)) || p + 1 >= self.lim() {
            return None;
        }
        let mut k = p + 2;
        let mut any = false;
        loop {
            if digit(self.at(k)) && k < self.lim() {
                k += 1;
            } else if self.at(k) == b'_' && digit(self.at(k + 1)) && k + 1 < self.lim() {
                k += 2;
            } else {
                break;
            }
            any = true;
        }
        self.spend(k - p);
        if !any || !self.boundary(k) {
            return None;
        }
        self.capture(1, p, p + 2);
        Some(k)
    }

    /// The match `(?<![.\w])([1-9][0-9]*|0)([Ll])\b`.
    pub(super) fn number_long(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'.') || self.word_before(p) || p >= self.lim() {
            return None;
        }
        let digits_end = match self.at(p) {
            b'1'..=b'9' => self.skip(p + 1, |c| c.is_ascii_digit()),
            b'0' => p + 1,
            _ => return None,
        };
        if matches!(self.at(digits_end), b'L' | b'l')
            && digits_end < self.lim()
            && self.boundary(digits_end + 1)
        {
            self.capture(2, digits_end, digits_end + 1);
            return Some(digits_end + 1);
        }
        None
    }

    /// The match `\b[0-9]+\w+`: a number that runs into letters.
    /// `[0-9]+` gives digits back to `\w+`.
    /// A word of two digits or more therefore matches.
    pub(super) fn number_name(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) || !self.at(p).is_ascii_digit() || p >= self.lim() {
            return None;
        }
        let end = self.word_end(p);
        (end - p >= 2).then_some(end)
    }
}
