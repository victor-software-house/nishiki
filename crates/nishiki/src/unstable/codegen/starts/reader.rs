//! Pattern AST traversal for computing start byte sets and anchor places.

use std::iter;

use nishiki_textmate::__internal::regex::ast::{Anchor, Class, Member, Node, Polarity};

use super::{
    BackrefStart,
    bytes::{Analysis, Bytes, Kept, Reading},
    repeats_or_calls, single,
};

/// The characters `(?i)` adds to an ASCII letter's class: the long s and the
/// Kelvin sign.
/// [`super::folded`] adds their lead bytes.
const ORBIT_PARTNERS: [char; 2] = ['\u{17f}', '\u{212a}'];

#[derive(Clone, Copy, Debug)]
enum Lookaround {
    PositiveAhead,
    NegativeAhead,
    PositiveBehind,
    NegativeBehind,
}

/// One reading of a pattern's tree.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reader {
    /// The bytes a back reference can start with.
    pub(super) backref: BackrefStart,
    /// Which reading the reader makes.
    pub(super) reading: Reading,
    /// Whether the pattern repeats a group's text, calls a group, or contains
    /// `\G`.
    pub(super) refs: bool,
    /// Whether the pattern turns on `(?i)` anywhere.
    pub(super) insensitive: bool,
}

impl Reader {
    /// The first reading of the pattern `regex`, whose tree is `root`.
    pub(super) fn new(root: &Node, regex: &str, backref: BackrefStart) -> Self {
        Self {
            backref,
            reading: Reading::First,
            refs: repeats_or_calls(root),
            insensitive: regex.contains("(?i"),
        }
    }

    /// The empty path of a back reference or a call.
    fn ref_empty(self) -> Option<Bytes> {
        (self.reading == Reading::AtEnd).then_some(Bytes::ALL)
    }

    /// The alternatives of `node`, each a sequence.
    pub(super) fn alternation(self, node: &Node) -> Analysis {
        let branches = match node {
            Node::Alternation(branches) | Node::Folds(branches) => branches,
            Node::Sequence(items) => return self.sequence(items),
            Node::Empty
            | Node::Char(_)
            | Node::Any { newline: _ }
            | Node::Class(_)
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
            | Node::Anchor(_) => return self.sequence(iter::once(node)),
        };
        let parts: Vec<Analysis> = branches
            .iter()
            .map(|branch| self.alternation(branch))
            .collect();
        let mut out = Analysis::taking(Bytes::NONE);
        for part in &parts {
            out.set = out.set.union(part.set);
            out.empty = match (out.empty, part.empty) {
                (Some(a), Some(b)) => Some(a.union(b)),
                (a, b) => a.or(b),
            };
        }
        out.kept.line_start_only = parts.iter().all(|part| part.kept.line_start_only);
        out.kept.out_of_words = parts.iter().all(|part| part.kept.out_of_words);
        out.kept.off_line_start = parts.iter().all(|part| part.kept.off_line_start);
        out.safe = Some(parts.iter().all(Analysis::safe_in_word));
        out.moves = Some(parts.iter().any(|part| part.moves == Some(true)));
        out
    }

    /// A run of parts.
    ///
    /// Each part counts toward a fact only while the parts before it allow:
    ///
    /// - a lookbehind counts toward `off_line_start` while no part before it
    ///   can consume a byte;
    /// - a `\b` or a lookbehind counts toward `out_of_words` while every part
    ///   before it is safe inside a word.
    ///
    /// A zero-width part ends the move of a match's start back to the word's
    /// start.
    /// A lookaround or an anchor that applies inside the word need not hold at
    /// its start.
    pub(super) fn sequence<'n>(self, items: impl IntoIterator<Item = &'n Node>) -> Analysis {
        let mut out = Analysis::zero_width(Kept::NONE);
        let mut safe = true;
        let mut guarded = false;
        let mut conditioned = false;
        let mut moves = false;
        for item in items {
            let part = self.quantified(item);
            let Some(empty) = out.empty else {
                continue;
            };
            let first = out.set.is_none();
            out.set = out.set.union(part.set);
            out.kept.line_start_only |= part.kept.line_start_only;
            if part.kept.out_of_words && safe {
                out.kept.out_of_words = true;
                guarded = true;
            }
            let safe_here = part.safe_in_word() && !(part.moves == Some(true) && conditioned);
            if !guarded && !safe_here {
                safe = false;
            }
            if !guarded && part.moves == Some(true) && safe_here {
                moves = true;
            }
            if part.set.is_none() || part.conditioned_empty() {
                conditioned = true;
            }
            if part.kept.off_line_start && first {
                out.kept.off_line_start = true;
            }
            out.empty = part.empty.map(|part| empty.intersect(part));
        }
        out.safe = Some(safe);
        out.moves = Some(moves);
        out
    }

    /// A node and the repeats around it.
    ///
    /// A run of a class that contains every ASCII word character can take the
    /// word characters before it too.
    /// A match inside a word can then start at the word's start, with the
    /// same groups unless the pattern repeats one.
    fn quantified(self, node: &Node) -> Analysis {
        let mut inner = node;
        let mut optional = false;
        let mut unbounded = false;
        while let Node::Repeat {
            node,
            min,
            max,
            greediness: _,
        } = inner
        {
            optional |= *min == 0;
            unbounded |= max.is_none();
            inner = node;
        }
        let atom = self.atom(inner);
        let covers = Bytes::ascii_word()
            .intersect(atom.set.complement())
            .is_none();
        let extends =
            self.reading != Reading::Strict && one_char(inner) && unbounded && covers && !self.refs;
        let alone = atom.safe_in_word();
        let safe = Some(extends || alone);
        let moves = Some(if alone { atom.moves == Some(true) } else { extends });
        if optional {
            return Analysis {
                empty: Some(Bytes::ALL),
                safe,
                moves,
                ..Analysis::taking(atom.set)
            };
        }
        Analysis {
            safe,
            moves,
            ..atom
        }
    }

    /// One node, read as a single part of a sequence.
    fn atom(self, node: &Node) -> Analysis {
        match node {
            Node::Empty => self.sequence(iter::empty()),
            Node::Char(c) => Analysis::taking(self.char_bytes(*c)),
            Node::Any { newline: _ } => Analysis::taking(Bytes::of(b'\n').complement()),
            Node::Class(class) => Analysis::taking(self.class_bytes(class)),
            Node::Sequence(_) | Node::Alternation(_) | Node::Folds(_) => self.alternation(node),
            Node::Repeat {
                node: _,
                min: _,
                max: _,
                greediness: _,
            } => self.quantified(node),
            Node::Group { node, index: _ } | Node::Atomic(node) => self.alternation(node),
            Node::Lookaround {
                ahead,
                negative,
                node,
            } => {
                let kind = match (*ahead, *negative) {
                    (true, false) => Lookaround::PositiveAhead,
                    (true, true) => Lookaround::NegativeAhead,
                    (false, true) => Lookaround::NegativeBehind,
                    (false, false) => Lookaround::PositiveBehind,
                };
                self.lookaround(kind, node)
            }
            Node::BackReference(..) => Analysis {
                empty: self.ref_empty(),
                ..Analysis::taking(match self.backref {
                    BackrefStart::Quote => Bytes::of(b'\'').union(Bytes::of(b'"')),
                    BackrefStart::Any => Bytes::ALL,
                })
            },
            Node::NamedBackReference(..) | Node::Subroutine(_) | Node::NamedSubroutine(_) => {
                Analysis {
                    empty: self.ref_empty(),
                    ..Analysis::taking(Bytes::ALL)
                }
            }
            Node::Anchor(anchor) => match anchor {
                Anchor::LineStart => Analysis::zero_width(Kept {
                    line_start_only: true,
                    ..Kept::NONE
                }),
                Anchor::WordBoundary => Analysis::zero_width(Kept {
                    out_of_words: true,
                    ..Kept::NONE
                }),
                Anchor::LastMatchEnd
                | Anchor::LineEnd
                | Anchor::TextStart
                | Anchor::TextEnd
                | Anchor::TextEndOrFinalNewline
                | Anchor::NotWordBoundary => Analysis::zero_width(Kept::NONE),
            },
        }
    }

    /// A lookahead or a lookbehind around `node`.
    ///
    /// A lookahead whose body cannot be empty limits the start to the bytes
    /// its body starts with.
    /// `(?<!\w)` and its kin fail after a word character.
    /// A lookbehind whose body cannot be empty needs a byte before the match,
    /// which the line's start lacks.
    /// Inside a word, a lookbehind of one character with no ASCII word
    /// character also fails.
    fn lookaround(self, kind: Lookaround, node: &Node) -> Analysis {
        match kind {
            Lookaround::PositiveAhead => {
                let body = self.alternation(node);
                Analysis {
                    empty: Some(if body.empty.is_none() { body.set } else { Bytes::ALL }),
                    ..Analysis::zero_width(Kept::NONE)
                }
            }
            Lookaround::NegativeAhead => Analysis::zero_width(Kept::NONE),
            Lookaround::NegativeBehind => Analysis::zero_width(Kept {
                out_of_words: holds_word_class(node),
                ..Kept::NONE
            }),
            Lookaround::PositiveBehind => {
                let body = self.alternation(node);
                let word = !body.set.intersect(Bytes::ascii_word()).is_none();
                Analysis::zero_width(Kept {
                    line_start_only: false,
                    out_of_words: one_char_behind(node) && !word,
                    off_line_start: body.empty.is_none(),
                })
            }
        }
    }

    /// The lead byte of `c`.
    /// Under `(?i)`, a partner of an ASCII letter's orbit adds none here:
    /// [`super::folded`] adds it.
    fn char_bytes(self, c: char) -> Bytes {
        if self.insensitive && ORBIT_PARTNERS.contains(&c) {
            return Bytes::NONE;
        }
        Bytes::of(lead_byte(c))
    }

    /// The bytes a character of `class` can start with.
    ///
    /// These are its ASCII members and the lead bytes of its wider members.
    /// A negated class can hold any character above ASCII.
    fn class_bytes(self, class: &Class) -> Bytes {
        let ascii = Bytes::ascii(class.ascii());
        if class.negated {
            return ascii.union(Bytes::WIDE);
        }
        let wide = class
            .unions
            .iter()
            .map(|union| {
                union
                    .iter()
                    .map(|member| self.member_lead_bytes(member))
                    .fold(Bytes::NONE, Bytes::union)
            })
            .fold(Bytes::WIDE, Bytes::intersect);
        ascii.union(wide)
    }

    /// The lead bytes above ASCII that a character of `member` can start
    /// with.
    ///
    /// A range gives the run from its first lead byte above ASCII to its
    /// last.
    /// A lead byte never falls as the code point rises, so the run covers
    /// every lead byte of the range.
    /// Under `(?i)`, a partner in the orbit adds none: [`super::folded`] adds
    /// it.
    fn member_lead_bytes(self, member: &Member) -> Bytes {
        match member {
            Member::Range(first, last) => {
                if last.is_ascii()
                    || self.insensitive && first == last && ORBIT_PARTNERS.contains(first)
                {
                    return Bytes::NONE;
                }
                let mut bytes = Bytes::NONE;
                for lead in lead_byte((*first).max('\u{80}'))..=lead_byte(*last) {
                    bytes.add(lead);
                }
                bytes
            }
            Member::Property(property, Polarity::Positive) if property.wide() => Bytes::WIDE,
            Member::Property(_, Polarity::Positive) => Bytes::NONE,
            Member::Property(_, Polarity::Negated) => Bytes::WIDE,
            Member::Nested(class) => self.class_bytes(class).intersect(Bytes::WIDE),
        }
    }
}

/// The first byte of `c` in UTF-8.
fn lead_byte(c: char) -> u8 {
    let mut buffer = [0; 4];
    c.encode_utf8(&mut buffer);
    buffer[0]
}

/// Whether `node` stands for one character, perhaps in one group: a literal,
/// a class or `.`.
fn one_char(node: &Node) -> bool {
    let inner = if let Node::Group {
        node: inner,
        index: _,
    } = node
    {
        inner
    } else {
        node
    };
    single(inner)
}

/// Whether the body of a lookbehind is one character or one escape, not `.`.
///
/// An anchor counts only where it cannot hold between two word characters.
/// `\B` and `\G` can, so a match after them can start inside a word.
fn one_char_behind(node: &Node) -> bool {
    match node {
        Node::Char(_) | Node::Class(_) | Node::Folds(_) | Node::BackReference(..) => true,
        Node::Anchor(anchor) => match anchor {
            Anchor::LineStart
            | Anchor::LineEnd
            | Anchor::TextStart
            | Anchor::TextEnd
            | Anchor::TextEndOrFinalNewline
            | Anchor::WordBoundary => true,
            Anchor::LastMatchEnd | Anchor::NotWordBoundary => false,
        },
        Node::Empty
        | Node::Any { newline: _ }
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
        | Node::NamedBackReference(..)
        | Node::Subroutine(_)
        | Node::NamedSubroutine(_) => false,
    }
}

/// Whether `node` is `\w`, or a class that contains `\w` among its members.
///
/// Under `(?i)`, the parser reads such a class as folds.
/// Their first alternative is the class itself.
fn holds_word_class(node: &Node) -> bool {
    match node {
        Node::Class(class) => class.unions.iter().flatten().any(is_word_member),
        Node::Folds(alternatives) => alternatives.first().is_some_and(holds_word_class),
        Node::Empty
        | Node::Char(_)
        | Node::Any { newline: _ }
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

/// Whether `member` is `\w`: a set that contains letters, digits and `_`, and
/// no other ASCII character.
fn is_word_member(member: &Member) -> bool {
    match member {
        Member::Property(property, Polarity::Positive) => {
            let class = Class {
                negated: false,
                unions: vec![vec![Member::Property(*property, Polarity::Positive)]],
            };
            Bytes::ascii(class.ascii()) == Bytes::ascii_word()
        }
        Member::Nested(class) => class.unions.iter().flatten().any(is_word_member),
        Member::Range(..) | Member::Property(_, Polarity::Negated) => false,
    }
}
