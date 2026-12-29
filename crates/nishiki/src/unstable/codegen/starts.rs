//! Where a match of a pattern can start: the bytes, and the places in a line.
//!
//! A rule-engine grammar's `Pattern::start` table contains the result for each
//! pattern.
//! The scan then tries a pattern only where a match of it can start.
//!
//! The analysis reads the parser's tree, and over-approximates.
//! A byte or a place it leaves out cannot start a match.
//! It ports `startOf`, `canMatchEmpty` and `takesOneBlank` from
//! `oracle/rule-grammar.ts`, and gives the same answers where that script reads
//! a pattern as the tree does.

mod bytes;
mod reader;

use bytes::{Analysis, Bytes, Reading};
use nishiki_textmate::__internal::regex::{
    ast::{Anchor, Node},
    parse::{Dialect, parse},
};
use reader::Reader;

/// The bytes a back reference can start with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackrefStart {
    /// A quote, `'` or `"`, as in the grammars whose back references close
    /// strings.
    Quote,
    /// Any byte, as in Ruby's, which repeat a heredoc's name or a delimiter.
    Any,
}

/// Where a match of a pattern can start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    /// The bytes a match can start at: byte `b` is bit `b % 64` of word
    /// `b / 64`.
    pub bytes: [u64; 4],
    /// The places in a line where a match can start.
    pub places: Places,
    /// Whether a match can start where no byte follows.
    pub matches_at_end: bool,
    /// Whether a match can start inside a word at a scan's first position,
    /// though not past it.
    pub in_word_first: bool,
}

/// The places in a line where a match can start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places {
    /// Away from the line's start and from words.
    pub away: bool,
    /// At the line's start.
    pub line_start: bool,
    /// Inside a word.
    pub in_word: bool,
}

/// Where a match of `regex` can start.
///
/// A pattern the parser refuses can start anywhere.
#[must_use]
pub fn start(regex: &str, backref: BackrefStart) -> Start {
    let Ok(parsed) = parse(regex, Dialect::Grammar) else {
        return Start {
            bytes: Bytes::ALL.0,
            places: Places {
                away: true,
                line_start: true,
                in_word: true,
            },
            matches_at_end: true,
            in_word_first: false,
        };
    };
    let reader = Reader::new(&parsed.root, regex, backref);
    let found = reader.alternation(&parsed.root);
    let mut bytes = found
        .empty
        .map_or(found.set, |empty| found.set.union(empty));
    if reader.insensitive {
        bytes = folded(bytes);
    }
    let end = Reader {
        reading: Reading::AtEnd,
        ..reader
    }
    .alternation(&parsed.root);
    let strict = Reader {
        reading: Reading::Strict,
        ..reader
    }
    .alternation(&parsed.root);
    let kept = found.kept;
    Start {
        bytes: bytes.0,
        places: Places {
            away: !kept.line_start_only,
            line_start: !kept.off_line_start,
            in_word: !kept.line_start_only && !kept.out_of_words,
        },
        matches_at_end: end.empty.is_some_and(Bytes::is_all),
        in_word_first: kept.out_of_words && !strict.kept.out_of_words && !kept.line_start_only,
    }
}

/// Whether `regex` can match the empty text, so that a `match` with it may
/// not advance.
/// A pattern the parser refuses counts as able to.
#[must_use]
pub fn can_match_empty(regex: &str) -> bool {
    let Ok(parsed) = parse(regex, Dialect::Grammar) else {
        return true;
    };
    Reader::new(&parsed.root, regex, BackrefStart::Any)
        .alternation(&parsed.root)
        .empty
        .is_some()
}

/// Whether some alternative of `regex` takes exactly one blank and then
/// requires a character that is not a blank.
///
/// Such an alternative is one unquantified unit that takes one blank, then a
/// rest whose first byte cannot be a space or a tab.
/// The unit is a single character, such as `\s`, `.` or `[ \t]`.
/// It can also be a group whose alternatives that can start at a blank are
/// each a single character, such as `(?:.|\\.)`.
///
/// A negative lookbehind before the unit is stepped over when no character of
/// its body can match a blank, as in MATLAB's `(?<!\.\.\.).\n`.
///
/// At a blank that follows another blank, such a lookbehind always passes.
/// A body that can match a blank, as in `(?<! )`, could let the pattern fail
/// at the last blank of a run and match at an earlier one.
///
/// Such a pattern can match at the last blank of a run and nowhere before it.
/// A `BlankRuns::ToLast` grammar tries only these patterns there.
#[must_use]
pub fn takes_one_blank(regex: &str, backref: BackrefStart) -> bool {
    let Ok(parsed) = parse(regex, Dialect::Grammar) else {
        return false;
    };
    alternatives(&parsed.root).into_iter().any(|whole| {
        let mut items = whole.as_slice();
        while let Some((
            Node::Lookaround {
                ahead: false,
                negative: true,
                node,
            },
            rest,
        )) = items.split_first()
            && blank_free(node)
        {
            items = rest;
        }
        let Some((first, rest)) = items.split_first() else {
            return false;
        };
        if rest.is_empty() || !takes_one(first, backref) {
            return false;
        }
        let after = items_start(rest, backref);
        let set = after
            .empty
            .map_or(after.set, |empty| after.set.union(empty));
        !after.kept.line_start_only && !set.has(b' ') && !set.has(b'\t')
    })
}

/// Whether `unit` takes one blank, and only one character, where it starts at
/// a blank.
fn takes_one(unit: &Node, backref: BackrefStart) -> bool {
    if single(unit) {
        return blank_start(&[unit], backref);
    }
    let Node::Group { node, index: _ } = unit else {
        return false;
    };
    let mut found = false;
    for alternative in alternatives(node) {
        if !blank_start(&alternative, backref) {
            continue;
        }
        match alternative.as_slice() {
            [only] if single(only) => found = true,
            _ => return false,
        }
    }
    found
}

/// Whether a match of `items` can start at a space or a tab.
fn blank_start(items: &[&Node], backref: BackrefStart) -> bool {
    let found = items_start(items, backref);
    let set = found
        .empty
        .map_or(found.set, |empty| found.set.union(empty));
    set.has(b' ') || set.has(b'\t')
}

/// The analysis of `items` read as one sequence.
fn items_start(items: &[&Node], backref: BackrefStart) -> Analysis {
    let reader = Reader {
        backref,
        reading: Reading::First,
        refs: items.iter().any(|item| repeats_or_calls(item)),
        insensitive: false,
    };
    reader.sequence(items.iter().copied())
}

/// Whether `node` stands for one character: a literal, a class or `.`.
pub(super) fn single(node: &Node) -> bool {
    match node {
        Node::Char(_) | Node::Any { newline: _ } | Node::Class(_) | Node::Folds(_) => true,
        Node::Empty
        | Node::Sequence(_)
        | Node::Alternation(_)
        | Node::Repeat {
            node: _,
            min: _,
            max: _,
            greediness: _,
        }
        | Node::Group { index: _, node: _ }
        | Node::Lookaround {
            ahead: _,
            negative: _,
            node: _,
        }
        | Node::Atomic(_)
        | Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_)
        | Node::Anchor(_) => false,
    }
}

/// The top-level alternatives of `node`, each a sequence of nodes.
///
/// It looks inside a group or a lookahead that spans the whole of `node`.
/// A sequence that starts with an unquantified group of several alternatives
/// reads as each alternative followed by the rest.
/// So `(;|(^|\s)#\s).*$` reads as `;.*$`, `^#\s.*$` and `\s#\s.*$`.
fn alternatives(node: &Node) -> Vec<Vec<&Node>> {
    match node {
        Node::Alternation(branches) => branches.iter().flat_map(alternatives).collect(),
        Node::Group { node, index: _ }
        | Node::Lookaround {
            ahead: true,
            negative: false,
            node,
        } => alternatives(node),
        Node::Sequence(items) => sequence_alternatives(items.iter().collect()),
        Node::Empty => vec![Vec::new()],
        Node::Char(_)
        | Node::Any { newline: _ }
        | Node::Class(_)
        | Node::Folds(_)
        | Node::Repeat {
            node: _,
            min: _,
            max: _,
            greediness: _,
        }
        | Node::Lookaround {
            ahead: _,
            negative: _,
            node: _,
        }
        | Node::Atomic(_)
        | Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_)
        | Node::Anchor(_) => vec![vec![node]],
    }
}

/// The alternatives of the sequence `items`, as [`alternatives`] reads them.
fn sequence_alternatives(items: Vec<&Node>) -> Vec<Vec<&Node>> {
    match items.as_slice() {
        [only] => alternatives(only),
        [Node::Group { node, index: _ }, rest @ ..] => {
            let inner = alternatives(node);
            if inner.len() < 2 {
                return vec![items];
            }
            inner
                .into_iter()
                .flat_map(|mut alternative| {
                    alternative.extend(rest.iter().copied());
                    sequence_alternatives(alternative)
                })
                .collect()
        }
        _ => vec![items],
    }
}

/// Whether no character of `node` can match a space or a tab.
/// A back reference counts as one that can.
fn blank_free(node: &Node) -> bool {
    match node {
        Node::Char(c) => *c != ' ' && *c != '\t',
        Node::Class(class) => !class.matches(' ') && !class.matches('\t'),
        Node::Any { newline: _ } | Node::BackReference(..) | Node::NamedBackReference(..) => false,
        Node::Empty | Node::Anchor(_) | Node::Subroutine(_) | Node::NamedSubroutine(_) => true,
        Node::Sequence(items) | Node::Alternation(items) | Node::Folds(items) => {
            items.iter().all(blank_free)
        }
        Node::Repeat {
            node,
            min: _,
            max: _,
            greediness: _,
        }
        | Node::Group { node, index: _ }
        | Node::Lookaround {
            node,
            ahead: _,
            negative: _,
        }
        | Node::Atomic(node) => blank_free(node),
    }
}

/// Whether `node` repeats a group's text, calls a group, or contains `\G`.
/// A match of such a pattern cannot move to an earlier start unchanged.
pub(super) fn repeats_or_calls(node: &Node) -> bool {
    match node {
        Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_)
        | Node::Anchor(Anchor::LastMatchEnd) => true,
        Node::Empty
        | Node::Char(_)
        | Node::Any { newline: _ }
        | Node::Class(_)
        | Node::Anchor(_) => false,
        Node::Sequence(items) | Node::Alternation(items) | Node::Folds(items) => {
            items.iter().any(repeats_or_calls)
        }
        Node::Repeat {
            node,
            min: _,
            max: _,
            greediness: _,
        }
        | Node::Group { node, index: _ }
        | Node::Lookaround {
            node,
            ahead: _,
            negative: _,
        }
        | Node::Atomic(node) => repeats_or_calls(node),
    }
}

/// `bytes` with each ASCII letter's other case, as `(?i)` reads it.
///
/// Oniguruma also folds the long s (lead byte C5), the sharp s (C3), the st
/// ligatures (EF), the f ligatures (EF) and the Kelvin sign (E2).
fn folded(mut bytes: Bytes) -> Bytes {
    for upper in b'A'..=b'Z' {
        let lower = upper.to_ascii_lowercase();
        if bytes.has(upper) || bytes.has(lower) {
            bytes.add(upper);
            bytes.add(lower);
        }
    }
    if bytes.has(b's') {
        bytes.add(0xc3);
        bytes.add(0xc5);
        bytes.add(0xef);
    }
    if bytes.has(b'f') {
        bytes.add(0xef);
    }
    if bytes.has(b'k') {
        bytes.add(0xe2);
    }
    bytes
}
