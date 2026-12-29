//! Scan-skip detection for backtracking runs in generated matchers.

use nishiki::unstable::regex::{Anchor, Greediness, Node};

use super::{Reach, ScanSkip, one_character_set, reach, visit_children};
use crate::matchers::chars::Chars;

/// The character a run repeats, when `node` starts with a run that gives
/// back.
/// The run is a repeat of one character or class with no upper bound,
/// greedy or lazy.
/// It is `node` itself, or first inside the groups and sequences of `node`,
/// never inside an atomic group.
fn leading_run(node: &Node) -> Option<&Node> {
    match node {
        Node::Repeat {
            node,
            max: None,
            greediness: Greediness::Greedy | Greediness::Lazy,
            min: _,
        } => one_character_set(node).map(|_| &**node),
        Node::Group { node, index: _ } => leading_run(node),
        Node::Sequence(nodes) => nodes.first().and_then(leading_run),
        Node::Repeat {
            node: _,
            min: _,
            max: _,
            greediness: _,
        }
        | Node::Empty
        | Node::Char(_)
        | Node::Any { newline: _ }
        | Node::Class(_)
        | Node::Alternation(_)
        | Node::Folds(_)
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
        | Node::Anchor(_) => None,
    }
}

/// Whether a try's result depends only on the text and the start.
/// `\G` reads where the search began.
/// A back-reference reads a group, and a call can run one.
fn reads_only_the_text(node: &Node) -> bool {
    if matches!(
        node,
        Node::Anchor(Anchor::LastMatchEnd | Anchor::TextStart | Anchor::TextEnd)
            | Node::BackReference(..)
            | Node::NamedBackReference(..)
            | Node::Subroutine(_)
            | Node::NamedSubroutine(_)
    ) {
        return false;
    }
    let mut ok = true;
    visit_children(node, &mut |child| {
        if ok && !reads_only_the_text(child) {
            ok = false;
        }
    });
    ok
}

/// The scan skip `root` earns, under the conditions of the
/// `field-pattern-fixes` design, section 3.1.
///
/// The pattern is a sequence `P R S`:
///
/// - `R` is a run that gives back, found by [`leading_run`] in one item.
/// - `P` is the items before it, and matches empty.
/// - [`reach`] accepts `P` and bounds `k`.
/// - [`reads_only_the_text`] holds for the whole pattern.
///
/// Of several such items, the last is `R`, so `P` takes the earlier runs.
///
/// A run of `\s` characters earns no skip.
/// The scan already passes the later blanks of a run of spaces and tabs.
/// Measured on Protocol Buffers, four such skips cost 65,000 instructions
/// and saved none.
pub(in crate::matchers) fn scan_skip(root: &Node) -> Option<ScanSkip<'_>> {
    let Node::Sequence(nodes) = root else {
        return None;
    };
    if !reads_only_the_text(root) {
        return None;
    }
    let space = Chars::space();
    nodes.iter().enumerate().rev().find_map(|(index, node)| {
        let run = leading_run(node)?;
        let set = one_character_set(run)?;
        if set.within(&space) {
            return None;
        }
        let prefix = nodes
            .get(..index)?
            .iter()
            .try_fold(Reach::EMPTY, |sofar, node| {
                Some(sofar.then(reach(node, &set)?))
            })?;
        prefix.empty.then_some(ScanSkip {
            run,
            reach: prefix.begins,
        })
    })
}
