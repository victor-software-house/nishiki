//! Case-folding orbits, multi-character fold runs, fold tries, and redundant
//! fold pruning under `(?i)`.

use super::super::analysis::{first_bytes, lead_byte};
use super::super::folds::{LARGEST_ORBIT, MULTI, NEXT, UNFOLD};
use super::{Class, Member, Node};

/// The characters `(?i)` takes as one: a character and those its simple case
/// folds join it to, the character itself first.
pub(in super::super) struct Orbit {
    members: [char; LARGEST_ORBIT],
    len: usize,
}

impl Orbit {
    pub(in super::super) fn members(&self) -> &[char] {
        self.members.get(..self.len).unwrap_or(&[])
    }

    pub(super) fn into_members(self) -> impl Iterator<Item = char> {
        self.members.into_iter().take(self.len)
    }
}

/// The orbit of `c`, by following its cycle in the fold table.
pub(in super::super) fn orbit(c: char) -> Orbit {
    let mut orbit = Orbit {
        members: [c; LARGEST_ORBIT],
        len: 1,
    };
    let mut code = u32::from(c);
    while let Ok(at) = NEXT.binary_search_by_key(&code, |&(member, _)| member) {
        let Some(&(_, next)) = NEXT.get(at) else {
            break;
        };
        let Some(member) = char::from_u32(next).filter(|&m| m != c) else {
            break;
        };
        let Some(slot) = orbit.members.get_mut(orbit.len) else {
            break;
        };
        *slot = member;
        orbit.len += 1;
        code = next;
    }
    orbit
}

/// A character as `(?i)` reads it.
/// It is the character itself when nothing folds with it.
/// Otherwise it is the class of its orbit.
fn insensitive_char(c: char) -> Node {
    match orbit(c).members() {
        [_] => Node::Char(c),
        members => members_class(members.iter().copied()),
    }
}

/// The class of exactly these characters.
fn members_class(members: impl Iterator<Item = char>) -> Node {
    Node::Class(Box::new(Class {
        negated: false,
        unions: vec![members.map(|m| Member::Range(m, m)).collect()],
    }))
}

/// The smallest member of `c`'s orbit, the form folds are written in.
fn canonical(c: char) -> char {
    orbit(c).members().iter().copied().min().unwrap_or(c)
}

/// `c`'s fold when it is more than one character, in canonical form.
fn multi_fold(c: char) -> Option<&'static [u32]> {
    MULTI
        .binary_search_by_key(&u32::from(c), |&(member, _)| member)
        .ok()
        .and_then(|at| MULTI.get(at))
        .map(|&(_, fold)| fold)
}

/// The characters whose fold is `fold`, a canonical string.
fn unfold(fold: &[u32]) -> Option<&'static [u32]> {
    UNFOLD
        .binary_search_by(|&(key, _)| key.cmp(fold))
        .ok()
        .and_then(|at| UNFOLD.get(at))
        .map(|&(_, chars)| chars)
}

/// A fold string as `(?i)` reads it: its characters in turn, each in any case.
fn fold_string(fold: &[u32]) -> Node {
    Node::Sequence(
        fold.iter()
            .filter_map(|&code| char::from_u32(code))
            .map(insensitive_char)
            .collect(),
    )
}

/// How `(?i)` folds case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Folds {
    /// A character may fold to several.
    Full,
    /// One character folds to one, as in a lookbehind.
    Simple,
}

/// A run of literal characters as `(?i)` reads it, as Oniguruma does.
///
/// At each place, the run looks at the next three characters, and failing
/// that at the next two.
/// When their simple folds spell the fold of other characters, they also
/// match those characters.
/// The run then goes on after them.
/// For example, `sss` takes `ßs` and refuses `sß`.
///
/// A single character whose fold is longer also matches its fold in any
/// case.
/// For example, `ß` takes `ss`, `SS` and `ſs`.
///
/// In a lookbehind, only the simple folds apply.
/// Oniguruma reads a lookbehind one character at a time.
pub(in super::super) fn insensitive_run(run: &[char], folds: Folds) -> Vec<Node> {
    if folds == Folds::Simple {
        return run.iter().map(|&c| insensitive_char(c)).collect();
    }
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(&c) = run.get(at) {
        let spelled = [3, 2].into_iter().find_map(|len| {
            let slice = run.get(at..at + len)?;
            let key: Vec<u32> = slice.iter().map(|&s| u32::from(canonical(s))).collect();
            unfold(&key).map(|chars| (slice, chars))
        });
        if let Some((slice, chars)) = spelled {
            out.push(Node::Folds(vec![
                Node::Sequence(slice.iter().map(|&s| insensitive_char(s)).collect()),
                members_class(chars.iter().filter_map(|&code| char::from_u32(code))),
            ]));
            at += slice.len();
            continue;
        }
        out.push(multi_fold(c).map_or_else(
            || insensitive_char(c),
            |fold| {
                let mut members: Vec<char> = orbit(c).members().to_vec();
                members.extend(
                    unfold(fold)
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(|&code| char::from_u32(code)),
                );
                members.sort_unstable();
                members.dedup();
                Node::Folds(vec![members_class(members.into_iter()), fold_string(fold)])
            },
        ));
        at += 1;
    }
    out
}

/// A class widened by `(?i)`, tried first, then the fold strings of its
/// members that `keep` accepts, as one trie.
pub(super) fn class_folds(class: Class, keep: impl Fn(&[u32]) -> bool) -> Node {
    let mut strings: Vec<&[u32]> = Vec::new();
    if !class.negated {
        for &(member, fold) in MULTI {
            if char::from_u32(member).is_some_and(|c| class.matches(c))
                && !strings.contains(&fold)
                && keep(fold)
            {
                strings.push(fold);
            }
        }
    }
    if strings.is_empty() {
        return Node::Class(Box::new(class));
    }
    Node::Folds(vec![Node::Class(Box::new(class)), fold_trie(&strings)])
}

/// Leaves out, throughout `node`, the fold strings that a repetition with no
/// upper bound does not need.
///
/// Take such a repetition of a class, alone or after negative lookaheads.
/// A fold string adds nothing there when two conditions hold:
///
/// - the class matches each of the string's characters;
/// - no lookahead can start with one of those characters.
///
/// The repetition then reaches every end the string would, by the class
/// alone and before the string's turn.
/// The lookaheads checked between the string's characters all pass.
/// For example, `(?i)[\w]+` and `(?i)(?:(?!--)[\w])*` match as before.
/// They do not try `ss` at every character they backtrack over.
///
/// A capturing group keeps its strings.
/// Without them, what it captures would differ.
pub(in super::super) fn prune_repeated_folds(node: &mut Node) {
    match node {
        Node::Repeat {
            node: body,
            max: None,
            min: _,
            greediness: _,
        } => {
            prune_loop_body(body);
            prune_repeated_folds(body);
        }
        Node::Repeat {
            node: inner,
            min: _,
            max: _,
            greediness: _,
        }
        | Node::Group {
            node: inner,
            index: _,
        }
        | Node::Lookaround {
            node: inner,
            ahead: _,
            negative: _,
        }
        | Node::Atomic(inner) => prune_repeated_folds(inner),
        Node::Sequence(items) | Node::Alternation(items) | Node::Folds(items) => {
            items.iter_mut().for_each(prune_repeated_folds);
        }
        Node::Empty
        | Node::Char(..)
        | Node::Any { newline: _ }
        | Node::Class(..)
        | Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_)
        | Node::Anchor(_) => {}
    }
}

/// The body of a repetition with no upper bound, with its class's fold
/// strings pruned.
/// They are pruned when the body is that class, alone or after negative
/// lookaheads.
fn prune_loop_body(body: &mut Node) {
    match body {
        Node::Group { index: None, node } => prune_loop_body(node),
        Node::Folds(_) => prune_class_folds(body, &[]),
        Node::Sequence(items) => {
            if let Some((last, looks)) = items.split_last_mut()
                && looks.iter().all(|look| {
                    matches!(
                        look,
                        Node::Lookaround {
                            ahead: true,
                            negative: true,
                            node: _
                        }
                    )
                })
            {
                prune_class_folds(last, looks);
            }
        }
        Node::Empty
        | Node::Char(_)
        | Node::Any { newline: _ }
        | Node::Class(_)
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
        | Node::Anchor(_) => {}
    }
}

/// Leaves out the fold strings of a class that `looks` and the repetition
/// make redundant.
/// Any other node stays as it is.
fn prune_class_folds(node: &mut Node, looks: &[Node]) {
    let Node::Folds(alts) = node else { return };
    let Some(Node::Class(class)) = alts.first() else {
        return;
    };
    let mut starts = [false; 256];
    for look in looks {
        if let Node::Lookaround {
            node: body,
            ahead: _,
            negative: _,
        } = look
            && first_bytes(body, &mut starts)
        {
            return;
        }
    }
    let class = (**class).clone();
    let redundant = |fold: &[u32]| {
        fold.iter().all(|&code| {
            char::from_u32(code).is_some_and(|c| {
                orbit(c).members().iter().all(|&m| {
                    class.matches(m)
                        && !starts
                            .get(usize::from(lead_byte(m)))
                            .copied()
                            .unwrap_or(false)
                })
            })
        })
    };
    let keep: Vec<&[u32]> = MULTI
        .iter()
        .map(|&(_, fold)| fold)
        .filter(|fold| !redundant(fold))
        .collect();
    *node = class_folds(class, |fold| keep.contains(&fold));
}

/// The fold strings as one node that shares their prefixes.
/// Strings that start alike take one branch, in the order the first of them
/// came.
/// The first string that matches is then the one the plain alternation would
/// take.
fn fold_trie(strings: &[&[u32]]) -> Node {
    let mut alts = Vec::new();
    let mut taken = vec![false; strings.len()];
    for (i, string) in strings.iter().enumerate() {
        if taken.get(i).copied().unwrap_or(true) {
            continue;
        }
        let Some((&first, _)) = string.split_first() else {
            alts.push(Node::Empty);
            continue;
        };
        let mut rests = Vec::new();
        for (j, other) in strings.iter().enumerate().skip(i) {
            if let Some((&head, rest)) = other.split_first()
                && head == first
                && let Some(slot) = taken.get_mut(j)
                && !*slot
            {
                *slot = true;
                rests.push(rest);
            }
        }
        let head = char::from_u32(first).map_or(Node::Empty, insensitive_char);
        let tail = fold_trie(&rests);
        alts.push(if matches!(tail, Node::Empty) {
            head
        } else {
            Node::Sequence(vec![head, tail])
        });
    }
    match alts.len() {
        0 => Node::Empty,
        1 => alts.pop().unwrap_or(Node::Empty),
        _ => Node::Folds(alts),
    }
}
