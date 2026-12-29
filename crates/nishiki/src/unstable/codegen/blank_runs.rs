//! How a pattern reads a run of wide spaces.
//!
//! A wide space is a character above ASCII that `\s` matches.
//!
//! The scan of a grammar on `BlankRuns::Skip` passes a run of spaces and tabs
//! in one step.
//! The scan can pass a run that also contains wide spaces when every pattern
//! treats a wide space as it treats a space.
//! Then each pattern reads the run as it reads a run of spaces and tabs.
//!
//! The scan passes a run of one repeated wide space in one step too.
//! That fails for a pattern whose lookbehind can pass after a wide space and
//! whose match can start at one.
//! [`looks_behind_at_a_wide_space`] finds such a pattern.

use std::{collections::HashMap, iter, sync::LazyLock};

use nishiki_core::__internal::classes::is_space;
use nishiki_textmate::__internal::regex::{
    ast::{Anchor, Node},
    parse::{Dialect, parse},
};

use super::starts::{BackrefStart, start};

/// The space and the wide spaces.
/// A pattern must match all of them or none of them.
static ALIKE: LazyLock<Vec<char>> = LazyLock::new(|| {
    iter::once(' ')
        .chain(('\u{80}'..=char::MAX).filter(|&c| is_space(c)))
        .collect()
});

/// Whether every match of `regex` that starts inside a run of spaces, tabs
/// and wide spaces treats each wide space of the run as a space.
///
/// The walk follows a match from such a start while it may still be inside
/// the run.
/// Each character it can read there must match the space and every wide
/// space, or none of them.
///
/// - A lookbehind can read back into the run from anywhere, so the same applies
///   for every character inside one.
/// - A back reference passes only when it repeats a group of its own pattern
///   that closed before it and contains no space and no wide space.
/// - In a pattern that repeats its begin's text, an end or a while, `\N`
///   repeats the begin's text, so it fails.
/// - A call passes only once the match has left the run, outside a lookbehind.
/// - A pattern nishiki's parser refuses fails.
///
/// Whether a pattern's back-references repeat the owning `begin` match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeginBackref {
    /// Back-references refer to groups inside this pattern.
    Own,
    /// Back-references repeat captures from the `begin` pattern
    /// (`end`/`while`).
    RepeatsBegin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunPos {
    Inside,
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CheckMode {
    Relaxed,
    Strict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BehindScope {
    Outside,
    Inside,
}

/// Returns whether `regex` treats wide Unicode spaces the same as ASCII spaces
/// when matching a leading blank run.
#[must_use]
pub fn treats_wide_spaces_as_spaces(regex: &str, begin_backref: BeginBackref) -> bool {
    let Ok(parsed) = parse(regex, Dialect::Grammar) else {
        return false;
    };
    let mut walk = Walk {
        groups: vec![Group::default(); parsed.groups + 1],
        names: &parsed.names,
        begin_backref,
    };
    walk.node(&parsed.root, RunPos::Inside, CheckMode::Relaxed)
        .is_ok()
}

/// A capture group, as the walk has met it so far.
#[derive(Clone, Copy, Debug, Default)]
struct Group {
    /// Whether the walk has entered the group.
    open: bool,
    /// Whether the walk has left the group.
    closed: bool,
    /// Whether the group can hold a space or a wide space.
    alike: bool,
}

/// A pattern that can match a wide space where it fails on a space, or that
/// the walk cannot prove matches both alike.
#[derive(Debug)]
struct Unproven;

/// The walk over one pattern's tree.
#[derive(Debug)]
struct Walk<'p> {
    /// Each capture group, by its number from 1.
    groups: Vec<Group>,
    /// The number of each named group.
    names: &'p HashMap<String, usize>,
    /// Whether `\N` repeats the begin's text.
    begin_backref: BeginBackref,
}

impl Walk<'_> {
    /// Walks `node` from a position inside or outside the run.
    /// Returns whether the match may still be inside the run after it.
    /// `CheckMode::Strict` applies inside a lookbehind, whose characters can
    /// read the run from anywhere in the match.
    fn node(&mut self, node: &Node, run: RunPos, mode: CheckMode) -> Result<RunPos, Unproven> {
        match node {
            Node::Empty | Node::Anchor(_) => Ok(run),
            Node::Char(c) => self.character(|x| x == *c, run, mode),
            Node::Any { newline: _ } => self.character(|_| true, run, mode),
            Node::Class(class) => self.character(|x| class.matches(x), run, mode),
            Node::Sequence(items) => items
                .iter()
                .try_fold(run, |stays, item| self.node(item, stays, mode)),
            Node::Alternation(alternatives) | Node::Folds(alternatives) => {
                alternatives.iter().try_fold(RunPos::Outside, |stays, alt| {
                    let next = self.node(alt, run, mode)?;
                    Ok(if next == RunPos::Inside || stays == RunPos::Inside {
                        RunPos::Inside
                    } else {
                        RunPos::Outside
                    })
                })
            }
            Node::Repeat {
                node,
                min,
                max: _,
                greediness: _,
            } => {
                let stays = self.node(node, run, mode)?;
                Ok(if *min == 0 { run } else { stays })
            }
            Node::Group { index, node } => {
                if let Some(group) = index.and_then(|index| self.groups.get_mut(index)) {
                    group.open = true;
                }
                let stays = self.node(node, run, mode)?;
                if let Some(group) = index.and_then(|index| self.groups.get_mut(index)) {
                    group.closed = true;
                }
                Ok(stays)
            }
            Node::Lookaround {
                ahead,
                node,
                negative: _,
            } => {
                let next_mode = if *ahead { mode } else { CheckMode::Strict };
                self.node(node, run, next_mode)?;
                Ok(run)
            }
            Node::Atomic(node) => self.node(node, run, mode),
            Node::BackReference(index, _) if self.names.is_empty() => self.reference(*index, run),
            Node::BackReference(..) => Err(Unproven),
            Node::NamedBackReference(name, _) => {
                let index = *self.names.get(name).ok_or(Unproven)?;
                self.reference(index, run)
            }
            Node::Subroutine(_) | Node::NamedSubroutine(_) => {
                if run == RunPos::Inside || mode == CheckMode::Strict {
                    return Err(Unproven);
                }
                self.mark_open_alike();
                Ok(RunPos::Outside)
            }
        }
    }

    /// One character of the match, whose set `member` tests.
    fn character(
        &mut self,
        member: impl Fn(char) -> bool,
        run: RunPos,
        mode: CheckMode,
    ) -> Result<RunPos, Unproven> {
        let taken = ALIKE.iter().filter(|&&c| member(c)).count();
        if taken > 0 {
            self.mark_open_alike();
        }
        if run == RunPos::Outside && mode == CheckMode::Relaxed {
            return Ok(RunPos::Outside);
        }
        if taken != 0 && taken != ALIKE.len() {
            return Err(Unproven);
        }
        Ok(if run == RunPos::Inside && (taken > 0 || member('\t')) {
            RunPos::Inside
        } else {
            RunPos::Outside
        })
    }

    /// A back reference to group `index`.
    /// It repeats text that contains no space and no wide space only when its
    /// group closed before it and can hold neither.
    /// Then the repeated text matches a run of spaces where it matches a
    /// mixed run.
    fn reference(&self, index: usize, run: RunPos) -> Result<RunPos, Unproven> {
        match self.groups.get(index) {
            Some(group)
                if self.begin_backref == BeginBackref::Own && group.closed && !group.alike =>
            {
                Ok(run)
            }
            Some(_) | None => Err(Unproven),
        }
    }

    /// Marks each group the walk is inside as one that can hold a space or a
    /// wide space.
    fn mark_open_alike(&mut self) {
        for group in &mut self.groups {
            if group.open && !group.closed {
                group.alike = true;
            }
        }
    }
}

/// Whether `regex` has a lookbehind that can pass after a wide space, and a
/// start that can be one.
///
/// Such a pattern can match at a later wide space of a run and not at its
/// first, where another character stands behind.
/// The scan then tries each wide space of the run.
///
/// - A lookbehind passes after a wide space when its body can read one, or when
///   it is negative.
/// - `\B` contains between two wide spaces, so it counts as such a lookbehind.
/// - A start can be a wide space when the match can start at a byte that leads
///   one ([`super::starts::start`]).
/// - A pattern nishiki's parser refuses counts.
#[must_use]
pub fn looks_behind_at_a_wide_space(regex: &str) -> bool {
    let Ok(parsed) = parse(regex, Dialect::Grammar) else {
        return true;
    };
    let bytes = start(regex, BackrefStart::Any).bytes;
    let starts_at_one = ALIKE.iter().filter(|&&c| c != ' ').any(|c| {
        let mut utf8 = [0; 4];
        let Some(&lead) = c.encode_utf8(&mut utf8).as_bytes().first() else {
            return false;
        };
        bytes
            .get(usize::from(lead / 64))
            .is_some_and(|&word| (word >> (lead % 64)) & 1 == 1)
    });
    starts_at_one && looks_behind(&parsed.root, BehindScope::Outside)
}

/// Whether `node` contains a lookbehind that can pass after a wide space.
/// `BehindScope::Inside` marks a positive lookbehind's body.
fn looks_behind(node: &Node, scope: BehindScope) -> bool {
    match node {
        Node::Empty => false,
        Node::Anchor(anchor) => matches!(anchor, Anchor::NotWordBoundary),
        Node::Char(c) => scope == BehindScope::Inside && reads_a_wide_space(|x| x == *c),
        Node::Class(class) => {
            scope == BehindScope::Inside && reads_a_wide_space(|x| class.matches(x))
        }
        Node::Sequence(items) | Node::Alternation(items) | Node::Folds(items) => {
            items.iter().any(|item| looks_behind(item, scope))
        }
        Node::Repeat {
            node,
            min: _,
            max: _,
            greediness: _,
        }
        | Node::Group { node, index: _ }
        | Node::Atomic(node) => looks_behind(node, scope),
        Node::Lookaround {
            ahead,
            negative,
            node,
        } => {
            let next = if *ahead { scope } else { BehindScope::Inside };
            (!*ahead && *negative) || looks_behind(node, next)
        }
        Node::Any { newline: _ }
        | Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_) => scope == BehindScope::Inside,
    }
}

/// Whether a character set, which `member` tests, contains a wide space.
fn reads_a_wide_space(member: impl Fn(char) -> bool) -> bool {
    ALIKE.iter().any(|&c| c != ' ' && member(c))
}
