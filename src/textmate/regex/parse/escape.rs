//! Backslash escapes, Unicode property escapes, back-references, and
//! subroutine calls.

use super::super::ast::{
    Anchor, Class, Greediness, Member, Node, Polarity, Property, builtin, property_named,
};
use super::{Atom, Dialect, Parser, Result, err};

impl Parser {
    /// In a grammar's pattern, as Shiki runs it, `\z` never matches.
    /// It does not match even after a line's newline.
    /// A rule that ends at `\z` therefore stays open from line to line.
    ///
    /// A property escape outside brackets keeps its case under `(?i)`, as in
    /// Oniguruma.
    /// For example, `(?i)\p{Lu}` refuses `a`.
    /// `(?i)[\p{Lu}]` takes it.
    pub(super) fn escape(&mut self) -> Result<Atom> {
        let Some(c) = self.peek() else {
            return err("trailing backslash");
        };
        self.at += 1;
        let case = self.flags.case;
        let prop_class = |prop: Property, polarity: Polarity| {
            Node::Class(Box::new(Class {
                negated: false,
                unions: vec![vec![Member::Property(prop, polarity)]],
            }))
        };
        Ok(Atom::Node(match c {
            'd' => prop_class(builtin("digit"), Polarity::Positive),
            'D' => prop_class(builtin("digit"), Polarity::Negated),
            'w' => prop_class(builtin("word"), Polarity::Positive),
            'W' => prop_class(builtin("word"), Polarity::Negated),
            's' => prop_class(builtin("space"), Polarity::Positive),
            'S' => prop_class(builtin("space"), Polarity::Negated),
            'h' => prop_class(builtin("xdigit"), Polarity::Positive),
            'H' => prop_class(builtin("xdigit"), Polarity::Negated),
            'N' => Node::Any { newline: false },
            'O' => Node::Any { newline: true },
            'R' => line_break(),
            'X' => Node::Atomic(Box::new(Node::Sequence(vec![
                Node::Any { newline: true },
                Node::Repeat {
                    node: Box::new(prop_class(builtin("m"), Polarity::Positive)),
                    min: 0,
                    max: None,
                    greediness: Greediness::Greedy,
                },
            ]))),
            'b' => Node::Anchor(Anchor::WordBoundary),
            'B' => Node::Anchor(Anchor::NotWordBoundary),
            'A' => Node::Anchor(Anchor::TextStart),
            'z' if self.dialect == Dialect::Grammar => Node::Lookaround {
                ahead: true,
                negative: true,
                node: Box::new(Node::Empty),
            },
            'z' => Node::Anchor(Anchor::TextEnd),
            'Z' => Node::Anchor(Anchor::TextEndOrFinalNewline),
            'G' => Node::Anchor(Anchor::LastMatchEnd),
            'p' | 'P' => {
                let (prop, polarity) = self.property(if c == 'P' {
                    Polarity::Negated
                } else {
                    Polarity::Positive
                })?;
                prop_class(prop, polarity)
            }
            'k' => {
                let close = match self.peek() {
                    Some('<') => '>',
                    Some('\'') => '\'',
                    _ => return err("bad \\k"),
                };
                self.at += 1;
                let name = self.name_until(close)?;
                match name.parse::<usize>() {
                    Ok(n) => Node::BackReference(n, case),
                    Err(_) => Node::NamedBackReference(name, case),
                }
            }
            'g' => {
                let close = match self.peek() {
                    Some('<') => '>',
                    Some('\'') => '\'',
                    _ => return err("bad \\g"),
                };
                self.at += 1;
                let name = self.name_until(close)?;
                match name.parse::<usize>() {
                    Ok(n) => Node::Subroutine(n),
                    Err(_) => Node::NamedSubroutine(name),
                }
            }
            '1'..='9' => Node::BackReference(
                c.to_digit(10)
                    .map_or(0, |d| usize::try_from(d).unwrap_or(0)),
                case,
            ),
            _ => {
                let c = self.simple_escape(c)?;
                return Ok(self.char_atom(c));
            }
        }))
    }

    /// The character an escape such as `\n` or `\x41` stands for.
    pub(super) fn simple_escape(&mut self, c: char) -> Result<char> {
        Ok(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'f' => '\u{c}',
            'v' => '\u{b}',
            'e' => '\u{1b}',
            'a' => '\u{7}',
            '0' => '\0',
            'x' => self.hex_escape()?,
            'u' => self.unicode_escape()?,
            other => other,
        })
    }

    /// `\x{H…}`, or `\xHH` with one or two digits.
    fn hex_escape(&mut self) -> Result<char> {
        let braced = self.eat('{');
        let start = self.at;
        let limit = if braced { usize::MAX } else { 2 };
        while self.at - start < limit && self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
            self.at += 1;
        }
        let text: String = self.chars[start..self.at].iter().collect();
        if braced && !self.eat('}') {
            return err("unterminated \\x{");
        }
        u32::from_str_radix(&text, 16)
            .ok()
            .and_then(char::from_u32)
            .map_or_else(|| err("bad hex escape"), Ok)
    }

    /// `\uHHHH`: exactly four hex digits.
    ///
    /// Oniguruma refuses the pattern when fewer follow.
    /// Its `fetch_token` in `regparse.c` reads at least four and at most four.
    /// A `\u` that ends the pattern is a literal `u` there.
    fn unicode_escape(&mut self) -> Result<char> {
        if self.at == self.chars.len() {
            return Ok('u');
        }
        let end = self.at + 4;
        let Some(digits) = self
            .chars
            .get(self.at..end)
            .filter(|digits| digits.iter().all(char::is_ascii_hexdigit))
        else {
            return err("\\u takes four hex digits");
        };
        let text: String = digits.iter().collect();
        self.at = end;
        u32::from_str_radix(&text, 16)
            .ok()
            .and_then(char::from_u32)
            .map_or_else(|| err("bad hex escape"), Ok)
    }

    pub(super) fn property(&mut self, polarity: Polarity) -> Result<(Property, Polarity)> {
        if !self.eat('{') {
            return err("bad \\p");
        }
        let polarity = if self.eat('^') {
            polarity.inverse()
        } else {
            polarity
        };
        let name = self.name_until('}')?;
        match property_named(&name) {
            Some(prop) => Ok((prop, polarity)),
            None => err(format!("unknown property {name}")),
        }
    }
}

/// `\R`: a line ending, `\r\n` or any one character that ends a line.
fn line_break() -> Node {
    let separator = |code: u32| char::from_u32(code).unwrap_or('\n');
    Node::Atomic(Box::new(Node::Alternation(vec![
        Node::Sequence(vec![Node::Char('\r'), Node::Char('\n')]),
        Node::Class(Box::new(Class {
            negated: false,
            unions: vec![vec![
                Member::Range('\n', '\r'),
                Member::Range(separator(0x85), separator(0x85)),
                Member::Range(separator(0x2028), separator(0x2029)),
            ]],
        })),
    ])))
}
