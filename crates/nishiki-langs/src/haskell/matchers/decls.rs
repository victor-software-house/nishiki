//! Declarations: modules, imports, classes, instances, data and type
//! declarations, foreign functions, deriving clauses and records.

mod clauses;
mod constructors;
mod foreign;

use super::super::engine::Lexer;
use super::{is_op, is_var_start};
use crate::classes::is_title_or_upper;
use crate::haskell::matchers::Least;
use crate::rules::Chars;

/// The quote that a type's `where` must not touch on either side:
/// `(?<!'')where\b(?!'')`.
const TWO_QUOTES: &[u8] = b"''";

/// What stops the run of a declaration's head.
#[derive(Clone, Copy)]
struct Stop {
    /// The words that stop it, as `\b(?<!')word\b(?!')`.
    words: &'static [&'static [u8]],
    /// Whether `::` and `∷` stop it as `=` does.
    colons: bool,
}

/// The operators an export takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operator {
    /// One that starts with `:`.
    Constructor,
    /// Any operator.
    Any,
}

/// The form of a data declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DataForm {
    /// `where` must end the head.
    Gadt,
    /// The head ends anywhere.
    Plain,
}

impl Lexer<'_> {
    /// `(\b(?<!')(module)|^(signature))\b((?!'))`, with groups around the
    /// word.
    pub(super) fn module_head(&mut self, p: usize) -> Option<usize> {
        if let Some(end) = self.keyword_at(p, b"module") {
            self.capture(2, p, end);
            return Some(end);
        }
        if p != 0 {
            return None;
        }
        let end = self.lit(0, b"signature")?;
        if self.word_at(end).is_some() || self.at(end) == b'\'' {
            return None;
        }
        self.capture(3, 0, end);
        Some(end)
    }

    /// `(?<conid>[\p{Lu}\p{Lt}]['_\p{Ll}\p{Lu}\p{Lt}\d]*(\.\g<conid>)?)`: a
    /// module name, one or more constructors joined by dots.
    ///
    /// A dot that no constructor follows is given back.
    pub(super) fn module_name(&self, p: usize) -> Option<usize> {
        let mut end = self.name_from(p, is_title_or_upper)?;
        while self.at(end) == b'.'
            && let Some(next) = self.name_from(end + 1, is_title_or_upper)
        {
            end = next;
        }
        Some(end)
    }

    /// `([\p{Lu}\p{Lt}]['_\p{Ll}\p{Lu}\p{Lt}\d]*)|(\()\s*(:[OP]+)\s*(\))`,
    /// or with `[OP]+` alone for [`Operator::Any`]: the name or operator that
    /// ends an exported pattern or type.
    pub(super) fn constructor_or_operator(
        &mut self,
        p: usize,
        operator: Operator,
    ) -> Option<usize> {
        if let Some(end) = self.name_from(p, is_title_or_upper) {
            self.capture(1, p, end);
            return Some(end);
        }
        let found = self.paren_op(p, |l, i| {
            if operator == Operator::Constructor {
                l.colon_ops(i, Least::One)
            } else {
                l.ops(i, Least::One)
            }
        })?;
        Some(self.capture_paren([2, 3, 4], p, found))
    }

    /// `(?<!')\b[_\p{Ll}]['_\p{Ll}\p{Lu}\p{Lt}\d]*`: a variable.
    pub(super) fn variable(&self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'\'') || self.word_before(p) {
            return None;
        }
        self.name_from(p, is_var_start)
    }

    /// `(?<!')\b[\p{Lu}\p{Lt}]['_\p{Ll}\p{Lu}\p{Lt}\d]*`: a constructor.
    pub(super) fn constructor(&self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'\'') || self.word_before(p) {
            return None;
        }
        self.name_from(p, is_title_or_upper)
    }

    /// `^(\s*)(word)\b((?!'))`: a declaration that starts a line, with groups
    /// around its indentation and its word.
    pub(super) fn declaration_head(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let end = self.lit(indent, word)?;
        if self.word_at(end).is_some() || self.at(end) == b'\'' {
            return None;
        }
        self.capture(1, 0, indent);
        self.capture(2, indent, end);
        Some(end)
    }

    /// `(qualified|as|hiding)`, with group 1 around the first word that
    /// matches.
    pub(super) fn import_word(&mut self, p: usize) -> Option<usize> {
        let end = [&b"qualified"[..], b"as", b"hiding"]
            .iter()
            .find_map(|word| self.lit(p, word))?;
        self.capture(1, p, end);
        Some(end)
    }

    /// Whether the run of a declaration's head stops at `i`:
    /// `(?<![OP])(?:=|--+)(?![OP])|\b(?<!')(?:where|deriving)\b(?!')|\{-`,
    /// with the words and the colons of `stop`.
    ///
    /// Giving a dash back leaves a dash after the rest, an operator character.
    fn head_stops(&self, i: usize, stop: Stop) -> bool {
        if self.starts(i, b"{-") {
            return true;
        }
        if stop
            .words
            .iter()
            .any(|word| self.keyword_at(i, word).is_some())
        {
            return true;
        }
        if self.before_is(i, is_op) {
            return false;
        }
        let dashes = self.skip(i, |b| b == b'-');
        if dashes - i >= 2 {
            return !self.here_is(dashes, is_op);
        }
        let symbols: &[&[u8]] =
            if stop.colons { &[b"=", b"::", "∷".as_bytes()] } else { &[b"="] };
        self.alone_after(i, symbols).is_some()
    }

    /// The end of `(?:(?!STOP).)*` from `i`: the first place the head stops,
    /// or the line's end.
    fn head_end(&self, i: usize, stop: Stop) -> usize {
        let mut at = i;
        while at < self.lim() && !self.head_stops(at, stop) {
            at = self.char_end(at);
        }
        self.spend(at - i);
        at
    }

    /// `(?=\b(?<!'')where\b(?!''))` at `i`.
    fn type_where_ahead(&self, i: usize) -> bool {
        if self.word_before(i) || (i >= 2 && self.text(i - 2, i) == TWO_QUOTES) {
            return false;
        }
        self.lit(i, b"where")
            .is_some_and(|end| self.word_at(end).is_none() && !self.starts(end, TWO_QUOTES))
    }

    /// The end of a data declaration's head from `i`, and whether it holds.
    ///
    /// For a GADT the head must end before `where`.
    /// The run then gives characters back from the place it stops until
    /// `where` stands there.
    fn data_head_end(&self, i: usize, form: DataForm) -> Option<usize> {
        let stop = Stop {
            words: &[b"where", b"deriving"],
            colons: false,
        };
        let mut end = self.head_end(i, stop);
        if form == DataForm::Plain {
            return Some(end);
        }
        loop {
            if self.type_where_ahead(end) {
                return Some(end);
            }
            if end <= i {
                return None;
            }
            end = self.char_start_before(end);
        }
    }

    /// `^(\s*)(data|newtype)(?:\s+(family|instance))?\s+(((?!STOP).)*)` for
    /// the word `word`, with groups around the indentation, the word, the
    /// optional `family` or `instance`, and the head.
    /// For a GADT, only `instance` may follow, and the head ends where
    /// `(?=\b(?<!'')where\b(?!''))` holds.
    ///
    /// The path through `instance` is tried first.
    /// When it fails, the head starts at the word after the blanks.
    pub(super) fn data_head(&mut self, p: usize, word: &[u8], form: DataForm) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let after = self.lit(indent, word)?;
        let blanks = self.space_end(after);
        if blanks == after {
            return None;
        }
        let keywords: &[&[u8]] =
            if form == DataForm::Gadt { &[b"instance"] } else { &[b"family", b"instance"] };
        if let Some(keyword) = keywords
            .iter()
            .find_map(|keyword| self.lit(blanks, keyword))
        {
            let head = self.space_end(keyword);
            if head > keyword
                && let Some(end) = self.data_head_end(head, form)
            {
                self.capture(1, 0, indent);
                self.capture(2, indent, after);
                self.capture(3, blanks, keyword);
                self.capture(4, head, end);
                return Some(end);
            }
        }
        let end = self.data_head_end(blanks, form)?;
        self.capture(1, 0, indent);
        self.capture(2, indent, after);
        self.capture(4, blanks, end);
        Some(end)
    }

    /// `^(\s*)(type)\s+(family)\b(?!')(((?!STOP).)*)`, with groups around the
    /// indentation, `type`, `family` and the head.
    pub(super) fn type_family_head(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let after = self.lit(indent, b"type")?;
        let blanks = self.space_end(after);
        if blanks == after {
            return None;
        }
        let family = self.lit(blanks, b"family")?;
        if self.word_at(family).is_some() || self.at(family) == b'\'' {
            return None;
        }
        let end = self.head_end(
            family,
            Stop {
                words: &[b"where"],
                colons: false,
            },
        );
        self.capture(1, 0, indent);
        self.capture(2, indent, after);
        self.capture(3, blanks, family);
        self.capture(4, family, end);
        Some(end)
    }

    /// `^(\s*)(type)(?:\s+(instance))?\s+(((?!STOP).)*)`, where `::` and `∷`
    /// stop the head as `=` does and no word does, with groups around the
    /// indentation, `type`, the optional `instance` and the head.
    pub(super) fn type_head(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let stop = Stop {
            words: &[],
            colons: true,
        };
        let indent = self.space_end(0);
        let after = self.lit(indent, b"type")?;
        let blanks = self.space_end(after);
        if blanks == after {
            return None;
        }
        self.capture(1, 0, indent);
        self.capture(2, indent, after);
        if let Some(instance) = self.lit(blanks, b"instance") {
            let head = self.space_end(instance);
            if head > instance {
                let end = self.head_end(head, stop);
                self.capture(3, blanks, instance);
                self.capture(4, head, end);
                return Some(end);
            }
        }
        let end = self.head_end(blanks, stop);
        self.capture(4, blanks, end);
        Some(end)
    }

    /// `\s+(::|∷)(?![OP])` at `i`: the blanks and the colons after them.
    fn spaced_colons(&self, i: usize) -> Option<(usize, usize)> {
        let blanks = self.space_end(i);
        if blanks == i {
            return None;
        }
        let end = self.alone_after(blanks, &[b"::", "∷".as_bytes()])?;
        Some((blanks, end))
    }

    /// `^(\s*)(pattern)\s+(.*?)\s+(::|∷)(?![OP])`: a pattern synonym's
    /// signature, with groups around the indentation, `pattern`, the names
    /// and the colons.
    ///
    /// The names grow one character at a time until blanks and colons follow.
    /// When none do, the first blanks give one back, which leaves the names
    /// empty when colons follow them.
    pub(super) fn pattern_signature(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let after = self.lit(indent, b"pattern")?;
        let names = self.space_end(after);
        if names == after {
            return None;
        }
        let mut at = names;
        let found = loop {
            if let Some((colons, end)) = self.spaced_colons(at) {
                break Some((at, colons, end));
            }
            if at >= self.lim() {
                break None;
            }
            at = self.char_end(at);
        };
        self.spend(at - names);
        let (names_end, colons, end) = match found {
            Some(found) => found,
            None if names - after >= 2 => {
                let end = self.alone_after(names, &[b"::", "∷".as_bytes()])?;
                (names - 1, names, end)
            }
            None => return None,
        };
        let names_start = names_end.min(names);
        self.capture(1, 0, indent);
        self.capture(2, indent, after);
        self.capture(3, names_start, names_end);
        self.capture(4, colons, end);
        Some(end)
    }

    /// `^\s*(pattern)\b(?!')`: a pattern synonym, with group 1 around
    /// `pattern`.
    pub(super) fn pattern_head(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let end = self.lit(indent, b"pattern")?;
        if self.word_at(end).is_some() || self.at(end) == b'\'' {
            return None;
        }
        self.capture(1, indent, end);
        Some(end)
    }

    /// `^(\s*)(type)\s+(role)\b(?!')`: a role annotation, with groups around
    /// the indentation, `type` and `role`.
    pub(super) fn role_head(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        let after = self.lit(indent, b"type")?;
        let blanks = self.space_end(after);
        if blanks == after {
            return None;
        }
        let end = self.lit(blanks, b"role")?;
        if self.word_at(end).is_some() || self.at(end) == b'\'' {
            return None;
        }
        self.capture(1, 0, indent);
        self.capture(2, indent, after);
        self.capture(3, blanks, end);
        Some(end)
    }
}
