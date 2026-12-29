//! The keyword rules of the grammar that take several words, or a type's
//! size.
//! Each is a regular expression of alternatives that start with a word and
//! end at a word boundary.
//! The first word picks the alternative.

use super::engine::{Hit, Lexer};
use super::matchers::LONGEST;
use super::scope::S;
use crate::classes::digit_width;

/// The two numbers of `(\d+,\d+)` as their starts and ends, and the end of the
/// parentheses.
type Pair = ((usize, usize), (usize, usize), usize);

/// A list of end positions, in the order a regular expression tries them.
struct Ends {
    ends: [usize; 5],
    len: usize,
}

impl Ends {
    fn new() -> Self {
        Self {
            ends: [0; 5],
            len: 0,
        }
    }

    fn push(&mut self, end: Option<usize>) {
        if let (Some(end), Some(slot)) = (end, self.ends.get_mut(self.len)) {
            *slot = end;
            self.len += 1;
        }
    }

    fn all(&self) -> &[usize] {
        self.ends.get(..self.len).unwrap_or(&self.ends)
    }
}

impl Lexer<'_> {
    /// The end of one white space character at `i`: the grammar's `\s`.
    fn one_space(&self, i: usize) -> Option<usize> {
        Some(i + self.space_w(i)).filter(|&end| end > i)
    }

    /// The word `word` after one white space character at `i`.
    fn space_then(&self, i: usize, word: &str) -> Option<usize> {
        self.one_space(i).and_then(|at| self.lit(at, word))
    }

    /// The word `word` after white space at `i`: `\s+word`.
    fn spaces_then(&self, i: usize, word: &str) -> Option<usize> {
        self.spaces1(i).and_then(|at| self.lit(at, word))
    }

    /// `\((\d+)\)` at `i`: where the digits start and end, and the end.
    fn paren_digits(&self, i: usize) -> Option<(usize, usize, usize)> {
        if self.at(i) != b'(' || i >= self.lim() {
            return None;
        }
        let end = self.digits(i + 1);
        (end > i + 1 && self.at(end) == b')' && end < self.lim()).then_some((i + 1, end, end + 1))
    }

    /// `\((\d+),(\d+)\)` at `i`: the two numbers and the end.
    fn paren_pair(&self, i: usize) -> Option<Pair> {
        if self.at(i) != b'(' || i >= self.lim() {
            return None;
        }
        let first = self.digits(i + 1);
        if first == i + 1 || self.at(first) != b',' || first >= self.lim() {
            return None;
        }
        let second = self.digits(first + 1);
        (second > first + 1 && self.at(second) == b')' && second < self.lim()).then_some((
            (i + 1, first),
            (first + 1, second),
            second + 1,
        ))
    }

    /// `\s(with|without)\stime\szone\b` at `i`: the end.
    fn time_zone(&self, i: usize) -> Option<usize> {
        let at = self.one_space(i)?;
        [self.lit(at, "with"), self.lit(at, "without")]
            .into_iter()
            .flatten()
            .find_map(|end| {
                let end = self.space_then(end, "time")?;
                let end = self.space_then(end, "zone")?;
                self.bnd(end).then_some(end)
            })
    }

    /// The type rule: six alternatives, each starting with its words.
    ///
    /// The checks try the six alternatives in this order:
    /// - `\b(bigint|...|double\sprecision|...)\b`;
    /// - the sized types, through `sized_type`;
    /// - `\b(char|number|varchar\d?)\b(?:\((\d+)\))?`;
    /// - `\b(numeric|decimal)\b(?:\((\d+),(\d+)\))?`;
    /// - the time and the timestamp alternatives, both through `time_type`.
    #[inline]
    pub(super) fn types(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        let e = self.word_run(p);
        let mut buf = [0; LONGEST];
        self.lower(p, e, &mut buf).map_or_else(
            || self.types_non_ascii_varchar(p, e),
            |word| self.types_word(p, e, word),
        )
    }

    /// Fallback for `varchar<unicode digit>` when [`Self::lower`] returns
    /// `None` because of a non-ASCII digit.
    #[cold]
    #[inline(never)]
    pub(super) fn types_non_ascii_varchar(&self, p: usize, e: usize) -> Option<Hit> {
        if let Some(after) = self.lit(p, "varchar")
            && (after == e
                || (digit_width(self.s, after) > 0 && e == after + digit_width(self.s, after)))
        {
            return Some(match self.paren_digits(e) {
                Some((from, to, end)) => Hit::new(p, end).capture(0, p, e, S::StorageType).capture(
                    1,
                    from,
                    to,
                    S::Numeric,
                ),
                None => Hit::new(p, e).capture(0, p, e, S::StorageType),
            });
        }
        None
    }

    /// [`Self::types`] given the already-lowered `word` covering `p..e`.
    #[inline]
    pub(super) fn types_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let named = Hit::new(p, e).capture(0, p, e, S::StorageType);
        match word {
            b"bigint" | b"bigserial" | b"bit" | b"boolean" | b"box" | b"bytea" | b"cidr"
            | b"circle" | b"date" | b"inet" | b"int" | b"integer" | b"line" | b"lseg"
            | b"macaddr" | b"money" | b"oid" | b"path" | b"point" | b"polygon" | b"real"
            | b"serial" | b"smallint" | b"sysdate" | b"text" => Some(named),
            b"double" => self
                .space_then(e, "precision")
                .filter(|&end| self.bnd(end))
                .map(|end| Hit::new(p, end).capture(0, p, end, S::StorageType)),
            b"character" | b"var" | b"tinyint" | b"float" | b"interval" => {
                self.sized_type_word(p, e, word)
            }
            b"char" | b"number" | b"varchar" => {
                Some(match self.paren_digits(e) {
                    Some((from, to, end)) => Hit::new(p, end)
                        .capture(0, p, e, S::StorageType)
                        .capture(1, from, to, S::Numeric),
                    None => named,
                })
            }
            [b'v', b'a', b'r', b'c', b'h', b'a', b'r', d] if d.is_ascii_digit() => {
                Some(match self.paren_digits(e) {
                    Some((from, to, end)) => Hit::new(p, end)
                        .capture(0, p, e, S::StorageType)
                        .capture(1, from, to, S::Numeric),
                    None => named,
                })
            }
            b"numeric" | b"decimal" => Some(match self.paren_pair(e) {
                Some((first, second, end)) => Hit::new(p, end)
                    .capture(0, p, e, S::StorageType)
                    .capture(1, first.0, first.1, S::Numeric)
                    .capture(2, second.0, second.1, S::Numeric),
                None => named,
            }),
            b"time" | b"times" | b"timestamp" | b"timestamps" | b"timestamptz" => {
                self.time_type_word(p, e, word)
            }
            _ => None,
        }
    }

    /// `\b(bit\svarying|character\s(?:varying)?|tinyint|var\
    /// schar|float|interval)\((\d+)\)`
    fn sized_type_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let mut names = Ends::new();
        match word {
            b"character" => {
                let at = self.one_space(e)?;
                names.push(self.lit(at, "varying"));
                names.push(Some(at));
            }
            b"var" => names.push(self.space_then(e, "char")),
            b"tinyint" | b"float" | b"interval" => names.push(Some(e)),
            _ => {}
        }
        names.all().iter().find_map(|&name| {
            let (from, to, end) = self.paren_digits(name)?;
            Some(
                Hit::new(p, end)
                    .capture(0, p, name, S::StorageType)
                    .capture(1, from, to, S::Numeric),
            )
        })
    }

    /// The time and timestamp alternatives: an optional size, and an optional
    /// time zone clause.
    fn time_type_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let (word_end, suffix) = match word {
            b"time" | b"times" | b"timestamp" => (e, None),
            b"timestamps" | b"timestamptz" => {
                let stamp = self.lit(p, "timestamp").unwrap_or(p);
                (stamp, Some((stamp, e)))
            }
            _ => return None,
        };
        let mut hit = Hit::new(p, e).capture(0, p, word_end, S::StorageType);
        if let Some((from, to)) = suffix {
            hit = hit.capture(1, from, to, S::StorageType);
        }
        let mut end = e;
        if let Some((from, to, after)) = self.paren_digits(e) {
            hit = hit.capture(2, from, to, S::Numeric);
            end = after;
        }
        if let Some(after) = self.time_zone(end) {
            hit = hit.capture(3, end, after, S::StorageType);
            end = after;
        }
        hit.end = end;
        Some(hit)
    }

    /// `\b((?:primary|foreign)\s+key|references|on\s+(delete|update)(\
    /// s+cascade)?|nocheck|check|constraint|collate|default)\b`
    #[inline]
    pub(super) fn modifier(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        let e = self.word_run(p);
        let mut buf = [0; LONGEST];
        let word = self.lower(p, e, &mut buf)?;
        self.modifier_word(p, e, word)
    }

    #[inline]
    pub(super) fn modifier_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let end = match word {
            b"primary" | b"foreign" => self.spaces_then(e, "key"),
            b"on" => {
                let action = self
                    .spaces1(e)
                    .and_then(|at| self.lit(at, "delete").or_else(|| self.lit(at, "update")));
                let mut ends = Ends::new();
                ends.push(action.and_then(|end| self.spaces_then(end, "cascade")));
                ends.push(action);
                self.first_bounded(&ends)
            }
            b"references" | b"nocheck" | b"check" | b"constraint" | b"collate" | b"default" => {
                Some(e)
            }
            _ => None,
        }?;
        self.bnd(end).then(|| Hit::new(p, end))
    }

    /// The first of `ends` that a word boundary follows.
    fn first_bounded(&self, ends: &Ends) -> Option<usize> {
        ends.all().iter().copied().find(|&end| self.bnd(end))
    }

    /// The query keywords: `select(\s+(all|distinct))?`, `group\s+by`, the
    /// joins and the rest.
    #[inline]
    pub(super) fn dml(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        let e = self.word_run(p);
        let mut buf = [0; LONGEST];
        let word = self.lower(p, e, &mut buf)?;
        self.dml_word(p, e, word)
    }

    #[inline]
    pub(super) fn dml_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let mut ends = Ends::new();
        match word {
            b"select" => {
                ends.push(
                    self.spaces_then(e, "all")
                        .or_else(|| self.spaces_then(e, "distinct")),
                );
                ends.push(Some(e));
            }
            b"insert" => {
                let at = self.spaces1(e)?;
                ends.push(
                    self.lit(at, "ignore")
                        .and_then(|end| self.spaces_then(end, "into")),
                );
                ends.push(self.lit(at, "into"));
            }
            b"update" | b"delete" | b"from" | b"set" | b"where" | b"or" | b"like" | b"and"
            | b"having" | b"limit" | b"join" | b"straight_join" => ends.push(Some(e)),
            b"group" | b"order" => ends.push(self.spaces_then(e, "by")),
            b"union" => {
                ends.push(self.spaces_then(e, "all"));
                ends.push(Some(e));
            }
            b"cross" | b"inner" => ends.push(self.spaces_then(e, "join")),
            b"left" | b"right" | b"full" => self.outer_join(e, &mut ends),
            b"natural" => {
                ends.push(
                    self.spaces_then(e, "inner")
                        .and_then(|end| self.spaces_then(end, "join")),
                );
                let side = self.spaces1(e).and_then(|at| {
                    ["left", "right", "full"]
                        .iter()
                        .find_map(|word| self.lit(at, word))
                });
                if let Some(side) = side {
                    self.outer_join(side, &mut ends);
                }
                ends.push(self.spaces_then(e, "join"));
            }
            _ => return None,
        }
        self.first_bounded(&ends).map(|end| Hit::new(p, end))
    }

    /// `(\s+outer)?\s+join` after `left`, `right` or `full`.
    fn outer_join(&self, side: usize, ends: &mut Ends) {
        ends.push(
            self.spaces_then(side, "outer")
                .and_then(|end| self.spaces_then(end, "join")),
        );
        ends.push(self.spaces_then(side, "join"));
    }

    /// `\b(on|off|((is\s+)?not\s+)?null)\b`
    #[inline]
    pub(super) fn ddl(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        let e = self.word_run(p);
        let mut buf = [0; LONGEST];
        let word = self.lower(p, e, &mut buf)?;
        self.ddl_word(p, e, word)
    }

    #[inline]
    pub(super) fn ddl_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let end = match word {
            b"on" | b"off" | b"null" => Some(e),
            b"not" => self.spaces_then(e, "null"),
            b"is" => self
                .spaces_then(e, "not")
                .and_then(|end| self.spaces_then(end, "null")),
            _ => None,
        }?;
        self.bnd(end).then(|| Hit::new(p, end))
    }

    /// `\b(begin(\s+work)?|start\s+transaction|commit(\s+work)?|rollback(\
    /// s+work)?)\b`
    #[inline]
    pub(super) fn luw(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        let e = self.word_run(p);
        let mut buf = [0; LONGEST];
        let word = self.lower(p, e, &mut buf)?;
        self.luw_word(p, e, word)
    }

    #[inline]
    pub(super) fn luw_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let mut ends = Ends::new();
        match word {
            b"start" => ends.push(self.spaces_then(e, "transaction")),
            b"begin" | b"commit" | b"rollback" => {
                ends.push(self.spaces_then(e, "work"));
                ends.push(Some(e));
            }
            _ => return None,
        }
        self.first_bounded(&ends).map(|end| Hit::new(p, end))
    }

    /// `\b(grant(\swith\sgrant\soption)?|revoke)\b`
    #[inline]
    pub(super) fn authorization(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        let e = self.word_run(p);
        let mut buf = [0; LONGEST];
        let word = self.lower(p, e, &mut buf)?;
        self.authorization_word(p, e, word)
    }

    #[inline]
    pub(super) fn authorization_word(&self, p: usize, e: usize, word: &[u8]) -> Option<Hit> {
        let mut ends = Ends::new();
        match word {
            b"grant" => {
                ends.push(
                    self.space_then(e, "with")
                        .and_then(|end| self.space_then(end, "grant"))
                        .and_then(|end| self.space_then(end, "option")),
                );
                ends.push(Some(e));
            }
            b"revoke" => ends.push(Some(e)),
            _ => return None,
        }
        self.first_bounded(&ends).map(|end| Hit::new(p, end))
    }
}
