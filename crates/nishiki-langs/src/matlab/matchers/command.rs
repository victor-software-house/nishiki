//! Matchers for MATLAB command-dual syntax (`hold on`, `clear all`, etc.).

use super::super::engine::Lexer;
use super::{ByteSet, table};
use crate::rules::Chars;

/// The bytes, besides `\s`, that are no one-character first token of a
/// command's arguments: the quotes and the operators.
const NOT_ARGUMENT: ByteSet = table(b"\"%&'()*+,-./:;<=>@\\^{|~");
/// The bytes of `[]\&)*,/:->@\\^|}]`, which may follow an operator's blanks
/// in the arguments' first shape.
const CLOSERS: ByteSet = table(b"]&)*,/:;<=>@\\^|}");

/// How a command's arguments end.
#[derive(Clone, Copy, Debug)]
enum Tail {
    /// At a comment that starts at this byte.
    Comment(usize),
    /// At the end of the line.
    Line,
}

/// What an operator of the command syntax's arguments needs after it.
#[derive(Clone, Copy, Debug)]
enum Then {
    /// Nothing more.
    Any,
    /// `(?=[^x])`: a character that is not `x`.
    Other(u8),
    /// `(?!x)`: no `x`, or nothing at all.
    Not(u8),
}

/// The operators that can start a command's arguments, in the order the
/// grammar's alternation tries them, before its single-character ones.
const COMMAND_OPERATORS: &[(&[u8], Then)] = &[
    (b".^", Then::Any),
    (b".*", Then::Any),
    (b"./", Then::Any),
    (b".\\", Then::Any),
    (b".'", Then::Any),
    (b".(", Then::Any),
    (b"&&", Then::Any),
    (b"==", Then::Any),
    (b"||", Then::Any),
    (b"&", Then::Other(b'&')),
    (b"|", Then::Other(b'|')),
    (b"~=", Then::Any),
    (b"<=", Then::Any),
    (b">=", Then::Any),
    (b"~", Then::Not(b'=')),
    (b"<", Then::Not(b'=')),
    (b">", Then::Not(b'=')),
];

impl Lexer<'_> {
    /// `CommandDual`: `^\s*((name)\s+(arguments))(%.*)?$`, a call in command
    /// syntax such as `hold on`, recording the call as group 1, its name as
    /// group 2 and a trailing comment as group 28.
    ///
    /// The name is a whole run of word characters that [`command_name`]
    /// accepts.
    /// The arguments start right after the blanks, because an earlier start
    /// would be a blank, which no argument shape takes.
    pub(super) fn command_dual(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.blanks(0);
        let name = self.word_end(start);
        if name == start || !command_name(self.text(start, name)) {
            return None;
        }
        let args = self.space_end(name);
        if args == name || args >= self.lim() {
            return None;
        }
        let tail = match self.first_argument(args) {
            Some(first) => self.next_percent(first).map_or(Tail::Line, Tail::Comment),
            None => self.dotted_arguments(args)?,
        };
        self.capture(2, start, name);
        if let Tail::Comment(percent) = tail {
            self.capture(1, start, percent);
            self.capture(28, percent, self.lim());
            return Some(self.lim());
        }
        let end = self.line_end_with_feed();
        self.capture(1, start, end);
        Some(end)
    }

    /// The first `%` from `i`, where the comment of a command starts.
    fn next_percent(&self, i: usize) -> Option<usize> {
        let at = self.skip(i, |b| b != b'%');
        (at < self.lim()).then_some(at)
    }

    /// The first token of the arguments' first shape, at `a`.
    /// The token is a character that is no operator, a quote, or an operator
    /// with what may follow it.
    ///
    /// It can also be a `.` with a character that keeps it from a field or an
    /// operator.
    /// Where the token ends; the rest of the line up to a `%` follows it.
    fn first_argument(&self, a: usize) -> Option<usize> {
        let b = self.at(a);
        if b == b'\'' || b == b'"' {
            return Some(a);
        }
        if self.space_at(a) == 0 && !NOT_ARGUMENT.contains(b) {
            return Some(self.char_end(a));
        }
        if let Some(end) = self.operator_argument(a) {
            return Some(end);
        }
        if b == b'.' && a + 1 < self.lim() {
            let next = self.at(a + 1);
            let excluded = b"'(*/\\^";
            if !excluded.contains(&next) && !next.is_ascii_alphabetic() && self.space_at(a + 1) == 0
            {
                return Some(self.char_end(a + 1));
            }
        }
        None
    }

    /// An operator at `a` and what must follow it in the arguments' first
    /// shape: where they end.
    fn operator_argument(&self, a: usize) -> Option<usize> {
        for &(op, then) in COMMAND_OPERATORS {
            let end = self.lit(a, op).filter(|&end| match then {
                Then::Any => true,
                Then::Other(byte) => self.avail(end) && self.at(end) != byte,
                Then::Not(byte) => self.at(end) != byte || end >= self.lim(),
            });
            if let Some(end) = end
                && let Some(follow) = self.after_operator(end)
            {
                return Some(follow);
            }
        }
        if matches!(
            self.at(a),
            b'-' | b'*' | b'+' | b'/' | b':' | b'@' | b'\\' | b'^'
        ) && a < self.lim()
        {
            return self.after_operator(a + 1);
        }
        None
    }

    /// What follows an operator in the arguments' first shape:
    /// `\S|\s*(?=%)|\s+$|\s+([]\&)*,/:->@\\^|}]|(\.(?:[^.\d]|\.[^.])))`.
    /// Where it ends.
    fn after_operator(&self, i: usize) -> Option<usize> {
        if i < self.lim() && self.space_at(i) == 0 {
            return Some(self.char_end(i));
        }
        let blanks = self.space_end(i);
        if blanks < self.lim() && self.at(blanks) == b'%' {
            return Some(blanks);
        }
        if blanks == i {
            return None;
        }
        if self.at_eol(blanks) {
            return Some(blanks);
        }
        if blanks < self.lim() && CLOSERS.contains(self.at(blanks)) {
            return Some(blanks + 1);
        }
        if self.at(blanks) == b'.' && blanks < self.lim() {
            let next = blanks + 1;
            if next <= self.lim()
                && self.at(next) != b'.'
                && self.digit_end(next) == next
                && self.avail(next)
            {
                return Some(self.char_end(next).max(next + 1));
            }
            if self.at(next) == b'.'
                && next < self.lim()
                && self.avail(next + 1)
                && self.at(next + 1) != b'.'
            {
                return Some(self.char_end(next + 1).max(next + 2));
            }
        }
        None
    }

    /// The arguments' second shape at `a`: `(\.(?=\s)|\.[A-Za-z]|(?=\{))`
    /// then `([^"%'(=]|==|'[^']*'|"[^"]*"|\(|…)*(\.\.\.[^%]*)?((?=%)|$)`.
    /// The repetition takes every character but a lone quote, `%` and a lone
    /// `=`.
    /// Where it stops short of the end, it gives back characters until a
    /// `...` can start, whose `[^%]*` runs on.
    /// Returns how the line ends after the arguments.
    fn dotted_arguments(&self, a: usize) -> Option<Tail> {
        let mut i = match self.at(a) {
            b'.' if self.space_at(a + 1) > 0 => a + 1,
            b'.' if a + 1 < self.lim() && self.at(a + 1).is_ascii_alphabetic() => a + 2,
            b'{' if a < self.lim() => a,
            _ => return None,
        };
        let mut dots = None;
        let stop = loop {
            if self.starts(i, b"...") {
                dots = Some(i);
            }
            if i >= self.lim() {
                break if self.line_feed_at(i) { i + 1 } else { i };
            }
            match self.at(i) {
                b'=' if self.at(i + 1) == b'=' && i + 1 < self.lim() => i += 2,
                b'%' | b'=' => break i,
                quote @ (b'\'' | b'"') => {
                    let close = self.skip(i + 1, |b| b != quote);
                    if close >= self.lim() {
                        break i;
                    }
                    i = close + 1;
                }
                _ => i = self.char_end(i),
            }
        };
        self.spend(stop - a);
        if self.at_eol(stop) {
            return Some(Tail::Line);
        }
        if self.at(stop) == b'%' && stop < self.lim() {
            return Some(Tail::Comment(stop));
        }
        let from = dots?;
        Some(self.next_percent(from).map_or(Tail::Line, Tail::Comment))
    }
}

/// What a spelled letter of an excluded name lets the next character be,
/// besides the letter that continues the spelling.
#[derive(Clone, Copy, Debug)]
enum Next {
    /// An ASCII word character, but none of these.
    Word(&'static [u8]),
    /// An ASCII letter, but none of these.
    Letter(&'static [u8]),
    /// Any word character.
    Any,
}

/// The names the command syntax never starts with.
const NOT_COMMANDS: &[&[u8]] = &[
    b"ans", b"eps", b"i", b"inf", b"Inf", b"j", b"NaN", b"nan", b"nargin", b"nargout", b"pi",
];

/// The grammar spells the names of [`NOT_COMMANDS`] out letter by letter.
/// For each prefix it spells: the letters that continue a spelling, and what
/// else the next character may be.
/// `narg` rules out `p` too, and `nargou` takes letters only, as the
/// grammar's classes do.
const SPELLED: &[(&[u8], &[u8], Next)] = &[
    (b"a", b"n", Next::Word(b"n")),
    (b"an", b"s", Next::Word(b"s")),
    (b"e", b"p", Next::Word(b"p")),
    (b"ep", b"s", Next::Word(b"s")),
    (b"i", b"n", Next::Word(b"n")),
    (b"in", b"f", Next::Word(b"f")),
    (b"I", b"n", Next::Word(b"n")),
    (b"In", b"f", Next::Word(b"f")),
    (b"j", b"", Next::Any),
    (b"N", b"a", Next::Word(b"a")),
    (b"Na", b"N", Next::Word(b"N")),
    (b"n", b"a", Next::Word(b"a")),
    (b"na", b"nr", Next::Word(b"nr")),
    (b"nar", b"g", Next::Word(b"g")),
    (b"narg", b"io", Next::Word(b"iop")),
    (b"nargi", b"n", Next::Word(b"n")),
    (b"nargo", b"u", Next::Word(b"u")),
    (b"nargou", b"t", Next::Letter(b"t")),
    (b"p", b"i", Next::Word(b"i")),
];

/// Whether `word`, a whole run of word characters, is a name the command
/// syntax takes: an ASCII letter first, and none of [`NOT_COMMANDS`].
/// Along a spelled prefix of [`SPELLED`], the next character must continue
/// the spelling or be one its class allows.
/// Past a whole excluded name, any word characters may follow.
fn command_name(word: &[u8]) -> bool {
    if !word.first().is_some_and(u8::is_ascii_alphabetic) || NOT_COMMANDS.contains(&word) {
        return false;
    }
    let mut k = 1;
    loop {
        let prefix = word.get(..k).unwrap_or_default();
        let Some(&(_, continues, next)) = SPELLED.iter().find(|(spelled, ..)| *spelled == prefix)
        else {
            return true;
        };
        let Some(&c) = word.get(k) else {
            return true;
        };
        if continues.contains(&c) {
            k += 1;
            continue;
        }
        return match next {
            Next::Word(not) => (c == b'_' || c.is_ascii_alphanumeric()) && !not.contains(&c),
            Next::Letter(not) => c.is_ascii_alphabetic() && !not.contains(&c),
            Next::Any => true,
        };
    }
}
