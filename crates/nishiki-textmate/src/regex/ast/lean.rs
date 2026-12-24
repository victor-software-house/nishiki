//! Stripping non-ASCII case-fold alternatives for ASCII-only lines.

use super::Node;

/// `node` for a line with no character beyond ASCII that a fold of more than
/// one character involves.
/// Each alternative a fold adds that matches no ASCII-only text is left out.
/// Returns `None` when no fold has such an alternative.
///
/// Such an alternative needs one of those characters.
/// On that line, the returned tree matches what `node` matches.
/// It does not try `ß`, the ligatures or the combining marks at every place
/// they could start.
///
/// A fold none of whose alternatives matches ASCII text keeps them all.
pub(in super::super) fn lean(node: &Node) -> Option<Node> {
    if !has_wide_folds(node) {
        return None;
    }
    let mut changed = false;
    let lean = strip_wide_folds(node, &mut changed);
    changed.then_some(lean)
}

/// Whether some fold in `node` has both an alternative that matches no
/// ASCII-only text and one that does.
/// The walk copies nothing.
/// A pattern with no such fold, as most are, then compiles without a second
/// tree.
fn has_wide_folds(node: &Node) -> bool {
    match node {
        Node::Folds(alts) => {
            let ascii = alts.iter().filter(|alt| reaches_ascii(alt)).count();
            (ascii != 0 && ascii != alts.len()) || alts.iter().any(has_wide_folds)
        }
        Node::Sequence(nodes) | Node::Alternation(nodes) => nodes.iter().any(has_wide_folds),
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
        | Node::Atomic(inner) => has_wide_folds(inner),
        Node::Empty
        | Node::Char(..)
        | Node::Any { newline: _ }
        | Node::Class(..)
        | Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_)
        | Node::Anchor(_) => false,
    }
}

/// `node` with the fold alternatives that match no text of ASCII alone left
/// out, setting `changed` when it leaves one out.
fn strip_wide_folds(node: &Node, changed: &mut bool) -> Node {
    let strip = |nodes: &[Node], changed: &mut bool| -> Vec<Node> {
        nodes
            .iter()
            .map(|node| strip_wide_folds(node, changed))
            .collect()
    };
    match node {
        Node::Folds(alts) => {
            let ascii: Vec<&Node> = alts.iter().filter(|alt| reaches_ascii(alt)).collect();
            if ascii.is_empty() || ascii.len() == alts.len() {
                return Node::Folds(strip(alts, changed));
            }
            *changed = true;
            let kept: Vec<Node> = ascii
                .into_iter()
                .map(|alt| strip_wide_folds(alt, changed))
                .collect();
            match <[Node; 1]>::try_from(kept) {
                Ok([only]) => only,
                Err(kept) => Node::Folds(kept),
            }
        }
        Node::Sequence(items) => Node::Sequence(strip(items, changed)),
        Node::Alternation(alts) => Node::Alternation(strip(alts, changed)),
        Node::Repeat {
            node: inner,
            min,
            max,
            greediness,
        } => Node::Repeat {
            node: Box::new(strip_wide_folds(inner, changed)),
            min: *min,
            max: *max,
            greediness: *greediness,
        },
        Node::Group { index, node: inner } => Node::Group {
            index: *index,
            node: Box::new(strip_wide_folds(inner, changed)),
        },
        Node::Lookaround {
            ahead,
            negative,
            node: inner,
        } => Node::Lookaround {
            ahead: *ahead,
            negative: *negative,
            node: Box::new(strip_wide_folds(inner, changed)),
        },
        Node::Atomic(inner) => Node::Atomic(Box::new(strip_wide_folds(inner, changed))),
        Node::Empty
        | Node::Char(..)
        | Node::Any { newline: _ }
        | Node::Class(..)
        | Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_)
        | Node::Anchor(_) => node.clone(),
    }
}

/// Whether `node` can match some ASCII-only text.
/// True where that cannot be told, such as inside a lookaround or a call.
fn reaches_ascii(node: &Node) -> bool {
    match node {
        Node::Char(c) => c.is_ascii(),
        Node::Class(class) => (0..128_u8).any(|b| class.matches(char::from(b))),
        Node::Sequence(items) => items.iter().all(reaches_ascii),
        Node::Alternation(alts) | Node::Folds(alts) => alts.iter().any(reaches_ascii),
        Node::Repeat {
            node,
            min,
            max: _,
            greediness: _,
        } => *min == 0 || reaches_ascii(node),
        Node::Group { node, index: _ } | Node::Atomic(node) => reaches_ascii(node),
        Node::Empty
        | Node::Any { newline: _ }
        | Node::Lookaround {
            ahead: _,
            negative: _,
            node: _,
        }
        | Node::BackReference(..)
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_)
        | Node::Anchor(_) => true,
    }
}
