//! DDL statements, functions, qualified table names, keywords and numbers.

use super::LONGEST;
use crate::classes::{digit_width, word_width};
use crate::sql::engine::{Hit, Lexer};
use crate::sql::scope::S;
use crate::sql::words::{FUNCTIONS, GLOBALS, KEYWORDS};

/// First-letter index ranges into a sorted lowercase ASCII slice.
#[expect(
    clippy::as_conversions,
    reason = "u8 subtraction to usize is lossless and usize::from is not const"
)]
const fn keyword_buckets() -> [(usize, usize); 26] {
    let mut ranges = [(0, 0); 26];
    let mut i = 0;
    while i < KEYWORDS.len() {
        let b = KEYWORDS[i].as_bytes()[0];
        if b.is_ascii_lowercase() {
            let slot = (b - b'a') as usize;
            if ranges[slot].1 == 0 {
                ranges[slot].0 = i;
            }
            ranges[slot].1 = i + 1;
        }
        i += 1;
    }
    ranges
}

/// First-letter index ranges into [`FUNCTIONS`].
#[expect(
    clippy::as_conversions,
    reason = "u8 subtraction to usize is lossless and usize::from is not const"
)]
const fn function_buckets() -> [(usize, usize); 26] {
    let mut ranges = [(0, 0); 26];
    let mut i = 0;
    while i < FUNCTIONS.len() {
        let b = FUNCTIONS[i].0.as_bytes()[0];
        if b.is_ascii_lowercase() {
            let slot = (b - b'a') as usize;
            if ranges[slot].1 == 0 {
                ranges[slot].0 = i;
            }
            ranges[slot].1 = i + 1;
        }
        i += 1;
    }
    ranges
}

const KW_BUCKETS: [(usize, usize); 26] = keyword_buckets();
const FN_BUCKETS: [(usize, usize); 26] = function_buckets();

#[inline]
fn lookup_function(word: &[u8]) -> Option<S> {
    let &first = word.first()?;
    if !first.is_ascii_lowercase() {
        return None;
    }
    let (lo, hi) = FN_BUCKETS[usize::from(first - b'a')];
    let bucket = &FUNCTIONS[lo..hi];
    let index = bucket
        .binary_search_by(|(name, _)| name.as_bytes().cmp(word))
        .ok()?;
    Some(bucket[index].1)
}

/// The white space after an object type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpaceAfter {
    /// It must follow, and the second end is after it.
    Required,
    /// Both ends are the type's.
    Ignored,
}

impl Lexer<'_> {
    /// `\b\d+\b`
    #[inline]
    pub(super) fn number(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) || digit_width(self.s, p) == 0 {
            return None;
        }
        let end = self.digits(p);
        self.bnd(end).then(|| Hit::new(p, end))
    }

    /// The alternatives of `alts` that fit at `p`, in the order a regular
    /// expression tries them.
    /// Each gives where the type ends and the end of the white space after it.
    /// For [`SpaceAfter::Ignored`], that second end is the match's end.
    /// An optional prefix is tried before the alternative without it.
    fn object_types<'a>(
        &'a self,
        p: usize,
        alts: &'a [Alt],
        space: SpaceAfter,
    ) -> impl Iterator<Item = (usize, usize)> + 'a {
        alts.iter().flat_map(move |alt| {
            let with = alt
                .prefix
                .and_then(|prefix| self.lit(p, prefix))
                .and_then(|end| self.spaces1(end))
                .and_then(|at| self.lit(at, alt.words));
            [with, self.lit(p, alt.words)]
                .into_iter()
                .flatten()
                .filter_map(move |end| {
                    if space == SpaceAfter::Required {
                        self.spaces1(end).map(|after| (end, after))
                    } else {
                        Some((end, end))
                    }
                })
        })
    }

    /// The first alternative of `alts` at `p` that fits.
    #[inline]
    fn object_type(&self, p: usize, alts: &[Alt], space: SpaceAfter) -> Option<(usize, usize)> {
        self.object_types(p, alts, space).next()
    }

    /// The create statement: `create`, an optional `or replace`, an object
    /// type, and a name that a quote may enclose.
    ///
    /// The optional `or replace` is taken when it fits.
    /// It is given back when nothing after it fits.
    /// Each type is given back the same way when no name follows it.
    #[inline]
    pub(super) fn create(&self, p: usize) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let word = self.spaces(0);
        let created = self.lit(word, "create")?;
        let replaced = self
            .spaces1(created)
            .and_then(|at| self.lit(at, "or"))
            .and_then(|at| self.spaces1(at))
            .and_then(|at| self.lit(at, "replace"));
        let (phrase, type_start, type_end, name, name_end, end) = [replaced, Some(created)]
            .into_iter()
            .flatten()
            .find_map(|phrase| {
                let start = self.spaces1(phrase)?;
                self.object_types(start, CREATE_TYPES, SpaceAfter::Required)
                    .find_map(|(type_end, after)| {
                        let (quote, name) = match self.at(after) {
                            q @ (b'\'' | b'"' | b'`') if after < self.lim() => (Some(q), after + 1),
                            _ => (None, after),
                        };
                        let name_end = self.word_run(name);
                        if name_end == name {
                            return None;
                        }
                        let end = match quote {
                            Some(q) if name_end < self.lim() && self.s[name_end] == q => {
                                name_end + 1
                            }
                            Some(_) => return None,
                            None => name_end,
                        };
                        Some((phrase, start, type_end, name, name_end, end))
                    })
            })?;
        Some(
            Hit::new(0, end)
                .capture(0, word, phrase, S::KwCreate)
                .capture(1, type_start, type_end, S::KwOther)
                .capture(2, name, name_end, S::EntityFunction),
        )
    }

    /// `^\s*(drop)\s+(aggregate|...)`
    #[inline]
    pub(super) fn drop_object(&self, p: usize) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let word = self.spaces(0);
        let dropped = self.lit(word, "drop")?;
        let start = self.spaces1(dropped)?;
        let (end, _) = self.object_type(start, DROP_TYPES, SpaceAfter::Ignored)?;
        Some(
            Hit::new(0, end)
                .capture(0, word, dropped, S::KwCreate)
                .capture(1, start, end, S::KwOther),
        )
    }

    /// `\s*(drop)\s+(table)\s+(\w+)(\s+cascade)?\b`.
    /// It has no `^`.
    /// It starts where the white space before `drop` does.
    #[inline]
    pub(super) fn drop_table(&self, p: usize) -> Option<Hit> {
        let starts_run = p == 0 || p == self.pos || !self.after_space(p);
        let space = self.space_w(p) > 0;
        if (space && !starts_run) || (!space && !matches!(self.at(p), b'd' | b'D')) {
            return None;
        }
        let word = self.spaces(p);
        let dropped = self.lit(word, "drop")?;
        let table = self.spaces1(dropped)?;
        let table_end = self.lit(table, "table")?;
        let name = self.spaces1(table_end)?;
        let name_end = self.word_run(name);
        if name_end == name {
            return None;
        }
        let cascade = self
            .spaces1(name_end)
            .and_then(|at| self.lit(at, "cascade"))
            .filter(|&end| self.bnd(end));
        let end = cascade.unwrap_or(name_end);
        let mut hit = Hit::new(p, end)
            .capture(0, word, dropped, S::KwCreate)
            .capture(1, table, table_end, S::KwTable)
            .capture(2, name, name_end, S::EntityFunction);
        if let Some(cascade_end) = cascade {
            hit = hit.capture(3, name_end, cascade_end, S::KwCascade);
        }
        Some(hit)
    }

    /// `^\s*(alter)\s+(aggregate|...)\s+)`
    #[inline]
    pub(super) fn alter(&self, p: usize) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let word = self.spaces(0);
        let altered = self.lit(word, "alter")?;
        let start = self.spaces1(altered)?;
        let (end, after) = self.object_type(start, ALTER_TYPES, SpaceAfter::Required)?;
        Some(
            Hit::new(0, after)
                .capture(0, word, altered, S::KwCreate)
                .capture(1, start, end, S::KwTable),
        )
    }

    /// `^\s*(comment\s+on\s+(table|...))\s+`
    #[inline]
    pub(in super::super) fn comment_on(&self, p: usize) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let word = self.spaces(0);
        let start = self
            .lit(word, "comment")
            .and_then(|at| self.spaces1(at))
            .and_then(|at| self.lit(at, "on"))
            .and_then(|at| self.spaces1(at))?;
        let (_, after) = self.object_type(start, COMMENT_TYPES, SpaceAfter::Required)?;
        Some(Hit::new(0, after))
    }

    /// `\b(name)\b\s*\(` for a function, or `(?<!@)@@\b(name)\b\s*\(`.
    #[inline]
    pub(super) fn function(&self, p: usize) -> Option<Hit> {
        let global = self.at(p) == b'@' && p < self.lim();
        let start = if global {
            if (p > 0 && self.s[p - 1] == b'@') || self.at(p + 1) != b'@' || p + 1 >= self.lim() {
                return None;
            }
            p + 2
        } else if self.word_start(p) {
            p
        } else {
            return None;
        };
        if word_width(self.s, start) == 0 {
            return None;
        }
        let end = self.word_run(start);
        let paren = self.spaces(end);
        if self.at(paren) != b'(' || paren >= self.lim() {
            return None;
        }
        let mut buf = [0; LONGEST];
        let word = self.lower(start, end, &mut buf)?;
        let scope = if global {
            GLOBALS
                .binary_search_by(|name| name.as_bytes().cmp(word))
                .ok()
                .map(|_| S::FnGlobalvar)
        } else {
            lookup_function(word)
        }?;
        Some(Hit::new(p, paren + 1).capture(0, start, end, scope))
    }

    /// Non-global [`Self::function`] using the already-lowered `word` covering
    /// `p..end`.
    #[inline]
    pub(in super::super) fn function_word(&self, p: usize, end: usize, word: &[u8]) -> Option<Hit> {
        let paren = self.spaces(end);
        if self.at(paren) != b'(' || paren >= self.lim() {
            return None;
        }
        let scope = lookup_function(word)?;
        Some(Hit::new(p, paren + 1).capture(0, p, end, scope))
    }

    /// `(\w+?)\.(\w+)`
    #[inline]
    pub(super) fn db_table(&self, p: usize) -> Option<Hit> {
        if word_width(self.s, p) == 0 || !(p == self.pos || self.word_start(p)) {
            return None;
        }
        let database = self.word_run(p);
        self.db_table_from(p, database)
    }

    /// [`Self::db_table`] once `database = self.word_run(p)` is known.
    #[inline]
    pub(in super::super) fn db_table_from(&self, p: usize, database: usize) -> Option<Hit> {
        if self.at(database) != b'.'
            || database >= self.lim()
            || word_width(self.s, database + 1) == 0
        {
            return None;
        }
        let table = self.word_run(database + 1);
        Some(
            Hit::new(p, table)
                .capture(0, p, database, S::DatabaseName)
                .capture(1, database + 1, table, S::TableName),
        )
    }

    /// The keywords of the rule that closes the grammar's word rules.
    ///
    /// `priority` matches with the space after it, when a word follows that
    /// space.
    #[inline]
    pub(super) fn keyword(&self, p: usize) -> Option<Hit> {
        if !self.word_start(p) {
            return None;
        }
        let end = self.word_run(p);
        let mut buf = [0; LONGEST];
        let word = self.lower(p, end, &mut buf)?;
        self.keyword_lowered(p, end, word)
    }

    /// [`Self::keyword`] using the already-lowered `word` covering `p..end`.
    #[inline]
    pub(in super::super) fn keyword_lowered(
        &self,
        p: usize,
        end: usize,
        word: &[u8],
    ) -> Option<Hit> {
        let &first = word.first()?;
        if !first.is_ascii_lowercase() {
            return None;
        }
        let (lo, hi) = KW_BUCKETS[usize::from(first - b'a')];
        if KEYWORDS[lo..hi]
            .binary_search_by(|name| name.as_bytes().cmp(word))
            .is_ok()
        {
            return Some(Hit::new(p, self.create_group(word, end)));
        }
        if word == b"priority"
            && self.at(end) == b' '
            && end < self.lim()
            && word_width(self.s, end + 1) > 0
        {
            return Some(Hit::new(p, end + 1));
        }
        None
    }

    /// The end of `create` with the group the grammar writes with a literal
    /// backslash: `\s+or\s+alter`, a backslash and `s`s, `or`, a backslash
    /// and `s`s, `alter`, and a boundary.
    fn create_group(&self, word: &[u8], end: usize) -> usize {
        if word != b"create" {
            return end;
        }
        let skip = |at: usize| -> Option<usize> {
            (at < self.lim() && self.s[at] == b'\\').then_some(())?;
            let mut i = at + 1;
            let from = i;
            while i < self.lim() && self.s[i].eq_ignore_ascii_case(&b's') {
                i += 1;
            }
            (i > from).then_some(i)
        };
        skip(end)
            .and_then(|at| self.lit(at, "or"))
            .and_then(skip)
            .and_then(|at| self.lit(at, "alter"))
            .filter(|&at| self.bnd(at))
            .unwrap_or(end)
    }
}

/// An alternative of an object type: its words, with the single space the
/// grammar writes between them, and the prefix the grammar makes optional.
struct Alt {
    prefix: Option<&'static str>,
    words: &'static str,
}

const fn alt(words: &'static str) -> Alt {
    Alt {
        prefix: None,
        words,
    }
}

const CREATE_TYPES: &[Alt] = &[
    alt("aggregate"),
    alt("conversion"),
    alt("database"),
    alt("domain"),
    alt("function"),
    alt("group"),
    Alt {
        prefix: Some("unique"),
        words: "index",
    },
    alt("language"),
    alt("operator class"),
    alt("operator"),
    alt("rule"),
    alt("schema"),
    alt("sequence"),
    alt("table"),
    alt("tablespace"),
    alt("trigger"),
    alt("type"),
    alt("user"),
    alt("view"),
];

const DROP_TYPES: &[Alt] = &[
    alt("aggregate"),
    alt("conversion"),
    alt("database"),
    alt("domain"),
    alt("function"),
    alt("group"),
    alt("index"),
    alt("language"),
    alt("operator class"),
    alt("operator"),
    alt("rule"),
    alt("schema"),
    alt("sequence"),
    alt("table"),
    alt("tablespace"),
    alt("trigger"),
    alt("type"),
    alt("user"),
    alt("view"),
];

const ALTER_TYPES: &[Alt] = &[
    alt("aggregate"),
    alt("conversion"),
    alt("database"),
    alt("domain"),
    alt("function"),
    alt("group"),
    alt("index"),
    alt("language"),
    alt("operator class"),
    alt("operator"),
    alt("procedure"),
    alt("proc"),
    alt("rule"),
    alt("schema"),
    alt("sequence"),
    alt("table"),
    alt("tablespace"),
    alt("trigger"),
    alt("type"),
    alt("user"),
    alt("view"),
];

const COMMENT_TYPES: &[Alt] = &[
    alt("table"),
    alt("column"),
    alt("aggregate"),
    alt("constraint"),
    alt("database"),
    alt("domain"),
    alt("function"),
    alt("index"),
    alt("operator"),
    alt("rule"),
    alt("schema"),
    alt("sequence"),
    alt("trigger"),
    alt("type"),
    alt("view"),
];
