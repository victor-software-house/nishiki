//! C++ on the shared rule engine ([`rules`]): the grammar's types and
//! what its matchers remember about a line.

use std::cell::Cell;

use memchr::memchr;

use super::few::Few;
use super::grammar::{Nested, Pattern, Rule, Sc};
use super::limits::MAX_ENDS;
use super::matchers::{NEEDS, RAW_DELIMITER, RAW_DELIMITER_MAX};
use super::scope::S;
use crate::bytes;
use crate::limits::Limit;
use crate::rules::{self, Act, Captures, CarriedState, Grammar, ScopeName, table_scan};
use crate::scope::{Scope, Scopes};

/// The C++ lexer for one line.
pub(crate) type Lexer<'a> = rules::Lexer<'a, Cpp>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<Cpp>;

/// The `cpp` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cpp;

/// Sentinel stored in `Extra::needs` when a need is absent past `from`.
const NEED_NONE: usize = usize::MAX;

/// What the C++ matchers remember about a line.
pub(crate) struct Extra {
    /// The last run of white space found: where it starts, where it ends, and
    /// the text length and line feed it was found with.
    /// A search from inside the run ends where the run does.
    pub(super) blank_run: Cell<(usize, usize, usize, bool)>,
    /// How many of the matchers that loop by calling themselves are active.
    pub(super) loops: Cell<u32>,
    /// How many capture groups are being lexed again around this point.
    nested: u32,
    /// Text length that `needs_valid` and `needs` belong to.
    needs_len: Cell<usize>,
    /// Bitmask of valid slots in `needs` for `needs_len`.
    needs_valid: Cell<u32>,
    /// For each text of [`NEEDS`], `(from, found)` where `found == NEED_NONE`
    /// means the text does not occur at or after `from`.
    ///
    /// It answers every later search of a text that long, from a place up
    /// to that one.
    /// A capture group lexed again sees a shorter text and clears
    /// `needs_valid`.
    needs: [Cell<(usize, usize)>; NEEDS.len()],
}

impl Default for Extra {
    fn default() -> Self {
        Self {
            blank_run: Cell::new((usize::MAX, 0, 0, false)),
            loops: Cell::new(0),
            nested: 0,
            needs_len: Cell::new(usize::MAX),
            needs_valid: Cell::new(0),
            needs: [const { Cell::new((0, NEED_NONE)) }; NEEDS.len()],
        }
    }
}

/// Finds the first occurrence of `needle` in `haystack` by scanning for its
/// rarest byte `needle[anchor]` with [`memchr`] before verifying the match.
#[inline]
fn find_bytes(haystack: &[u8], needle: &[u8], anchor: usize) -> Option<usize> {
    let len = needle.len();
    if len == 1 {
        return memchr(needle[0], haystack);
    }
    if haystack.len() < len {
        return None;
    }
    let anchor_byte = needle[anchor];
    let limit = haystack.len() - (len - 1 - anchor);
    let mut offset = anchor;
    if len == 2 {
        let other_idx = 1 - anchor;
        let other_byte = needle[other_idx];
        while offset < limit {
            let rel = memchr(anchor_byte, &haystack[offset..limit])?;
            let start = offset + rel - anchor;
            if haystack[start + other_idx] == other_byte {
                return Some(start);
            }
            offset = offset + rel + 1;
        }
        return None;
    }
    while offset < limit {
        let rel = memchr(anchor_byte, &haystack[offset..limit])?;
        let start = offset + rel - anchor;
        if bytes::same(&haystack[start..start + len], needle) {
            return Some(start);
        }
        offset = offset + rel + 1;
    }
    None
}

impl Lexer<'_> {
    /// The first place at or after `p` where the text `NEEDS[need]` lies.
    fn next_need(&self, need: usize, p: usize) -> Option<usize> {
        let len = self.s.len();
        let bit = 1_u32 << need;
        let valid = if self.x.needs_len.get() == len {
            self.x.needs_valid.get()
        } else {
            self.x.needs_len.set(len);
            self.x.needs_valid.set(0);
            0
        };
        let cell = &self.x.needs[need];
        if valid & bit != 0 {
            let (from, found) = cell.get();
            if from <= p && (found == NEED_NONE || found >= p) {
                return (found != NEED_NONE).then_some(found);
            }
        }
        let rest = self.s.get(p..).unwrap_or(&[]);
        let (needle, anchor) = NEEDS[need];
        let at = find_bytes(rest, needle, anchor);
        self.spend(at.unwrap_or(rest.len()));
        let found = at.map(|q| p + q);
        cell.set((p, found.unwrap_or(NEED_NONE)));
        self.x.needs_valid.set(valid | bit);
        found
    }

    /// Whether the text `NEEDS[need]` lies inside the text at `p` or after
    /// it: a cheap test that an expression which always contains it can
    /// match.
    #[inline]
    pub(crate) fn has_ahead(&self, need: usize, p: usize) -> bool {
        self.next_need(need, p).is_some()
    }

    /// The first [`MAX_ENDS`] places at or after `from` where the text
    /// `NEEDS[need]` lies.
    pub(crate) fn occurrences(&self, need: usize, from: usize) -> Few<usize, MAX_ENDS> {
        let text = NEEDS[need].0;
        let configured = self.limits().max_qualified_segments;
        let cap = configured.map_or(MAX_ENDS, |max| max.min(MAX_ENDS));
        let mut ends = Few::new();
        let mut at = from;
        while let Some(q) = self.next_need(need, at) {
            if q + text.len() > self.s.len() {
                break;
            }
            if ends.len() >= cap {
                if configured.is_some_and(|max| max <= MAX_ENDS) {
                    self.record_limit(Limit::QualifiedSegments);
                }
                break;
            }
            ends.push(q);
            at = q + 1;
        }
        ends
    }
}

impl Cpp {
    /// The prefix of the name of a rule whose name is a prefix followed by
    /// the text of a begin group.
    /// The raw string is that rule.
    /// Its name ends in its delimiter.
    fn delimited_name(rule: Rule) -> Option<&'static str> {
        match rule.definition().name.list {
            [Sc::Group(prefix, _, "")] => Some(prefix),
            _ => None,
        }
    }
}

impl Grammar for Cpp {
    type Scope = Sc;

    const NO_SCOPES: Scopes<Sc> = Sc::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Pattern;

    type Nested = Nested;

    type Extra = Extra;

    type Kept = ();

    const NAME: &'static str = "C++";

    const ROOT: Rule = Rule::Root;

    const GROUPS: usize = 128;

    const CAPTURED_EOL: bool = true;

    const SOURCE: Scope = S::Source.scope();

    const LONGEST_NAMED_DELIMITER: usize = RAW_DELIMITER_MAX;

    const TRACKS_LIMIT_HITS: bool = true;

    fn scope(scope: Sc) -> ScopeName {
        match scope {
            Sc::S(scope) => ScopeName::Fixed(scope.scope()),
            Sc::Group(prefix, group, suffix) => ScopeName::Capture {
                prefix,
                group,
                suffix,
            },
        }
    }

    fn rule_code(rule: Rule) -> u16 {
        rule.code()
    }

    fn rule_from_code(code: u16) -> Rule {
        Rule::from_code(code)
    }

    fn rule_name(rule: Rule) -> Scopes<Sc> {
        if Self::delimited_name(rule).is_some() {
            Sc::NO_SCOPES
        } else {
            rule.definition().name
        }
    }

    fn rule_content(rule: Rule) -> Scopes<Sc> {
        rule.definition().content
    }

    fn rule_carried_state(rule: Rule) -> CarriedState {
        let delimiter = Self::delimited_name(rule).map(|_| RAW_DELIMITER);
        rule.definition()
            .backref
            .or(delimiter)
            .map_or(CarriedState::None, CarriedState::Backref)
    }

    fn rule_name_delimiter(rule: Rule) -> Option<&'static str> {
        Self::delimited_name(rule)
    }

    fn pattern_act(pattern: Pattern) -> Act<Self> {
        pattern.definition().act
    }

    fn pattern_captures(pattern: Pattern) -> Captures<Self> {
        let definition = pattern.definition();
        (definition.captures, definition.nested)
    }

    fn pattern_definition(pattern: Pattern) -> (Act<Self>, Captures<Self>) {
        let definition = pattern.definition();
        (definition.act, (definition.captures, definition.nested))
    }

    fn scan(lexer: &mut Lexer<'_>) -> Option<(usize, Pattern, usize)> {
        table_scan(lexer)
    }

    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.matcher(pattern.rx(), p)
    }

    /// Lexes the group again with its rule, under the stack the engine
    /// gives and the group's own scopes.
    /// Past `Limits::max_type_depth` groups lexed again around it, the text
    /// keeps the group's scopes alone and the line reports `Limit::TypeDepth`.
    fn tokenize_nested(lexer: &mut Lexer<'_>, nested: Nested, from: usize, to: usize, base: u32) {
        let inner = lexer.path(base, nested.scopes);
        if lexer.nested_capture_reached(usize::try_from(lexer.x.nested).unwrap_or(usize::MAX)) {
            lexer.emit(to, inner);
            return;
        }
        lexer.x.nested += 1;
        lexer.retokenise(nested.rule, from, to, inner);
        lexer.x.nested -= 1;
    }
}
