//! Parenthesized groups, inline flags, lookarounds, and the absent operator.

use std::mem;

use super::super::ast::{Case, Greediness, Node};
use super::{Parser, Result, err};

impl Parser {
    /// The absent operator `(?~X)`, after its `(?`, read as [`absent`]
    /// describes.
    ///
    /// Its other forms, which start `(?~|`, are refused.
    /// So is the operator inside a lookbehind or inside another absent
    /// operator's body, where Oniguruma gives other answers.
    /// For example, Oniguruma's `^(?~a(?~b))` takes all of `bad cab`: the body
    /// never matches.
    fn absent_operator(&mut self) -> Result<Node> {
        if self.chars.get(self.at + 1) == Some(&'|') {
            return err("unsupported absent expression");
        }
        if self.lookbehind {
            return err("absent operator in a lookbehind");
        }
        if self.absent {
            return err("absent operator in another's body");
        }
        self.at += 1;
        self.absent = true;
        let inner = self.alternation();
        self.absent = false;
        let inner = inner?;
        self.expect_close()?;
        Ok(absent(inner))
    }

    /// Flags with no colon, such as `(?i)`, stay on until the
    /// enclosing group ends.
    pub(super) fn group(&mut self) -> Result<Option<Node>> {
        let outer = self.flags;
        let node = if self.eat('?') {
            match self.peek() {
                Some(':') => {
                    self.at += 1;
                    self.close_group(None)?
                }
                Some('=' | '!') => {
                    let negative = self.peek() == Some('!');
                    self.at += 1;
                    let inner = self.alternation()?;
                    self.expect_close()?;
                    Node::Lookaround {
                        ahead: true,
                        negative,
                        node: Box::new(inner),
                    }
                }
                Some('>') => {
                    self.at += 1;
                    let inner = self.alternation()?;
                    self.expect_close()?;
                    Node::Atomic(Box::new(inner))
                }
                Some('~') => self.absent_operator()?,
                Some('#') => {
                    while self.peek().is_some_and(|c| c != ')') {
                        self.at += 1;
                    }
                    self.expect_close()?;
                    return Ok(None);
                }
                Some('<') if matches!(self.chars.get(self.at + 1), Some('=' | '!')) => {
                    let negative = self.chars[self.at + 1] == '!';
                    self.at += 2;
                    let outer_lookbehind = mem::replace(&mut self.lookbehind, true);
                    let inner = self.alternation();
                    self.lookbehind = outer_lookbehind;
                    let inner = inner?;
                    self.expect_close()?;
                    Node::Lookaround {
                        ahead: false,
                        negative,
                        node: Box::new(inner),
                    }
                }
                Some('<' | '\'') => {
                    let close = if self.peek() == Some('<') { '>' } else { '\'' };
                    self.at += 1;
                    let name = self.name_until(close)?;
                    self.groups += 1;
                    let index = self.groups;
                    self.names.insert(name, index);
                    self.close_group(Some(index))?
                }
                Some(c) if c == '-' || c.is_ascii_alphabetic() => {
                    let mut on = true;
                    let mut flags = self.flags;
                    loop {
                        match self.peek() {
                            Some('-') => on = false,
                            Some('i') => {
                                flags.case = if on {
                                    Case::Insensitive
                                } else {
                                    Case::Sensitive
                                };
                            }
                            Some('m') => flags.dotall = on,
                            Some('x') => flags.extended = on,
                            Some('a' | 'u' | 'd' | 'l') => {}
                            Some(':') => {
                                self.at += 1;
                                self.flags = flags;
                                let node = self.close_group(None)?;
                                self.flags = outer;
                                return Ok(Some(node));
                            }
                            Some(')') => {
                                self.at += 1;
                                self.flags = flags;
                                self.isolated = true;
                                return Ok(None);
                            }
                            _ => return err("unknown group flag"),
                        }
                        self.at += 1;
                    }
                }
                _ => return err("unsupported group syntax"),
            }
        } else {
            self.groups += 1;
            let index = self.groups;
            self.close_group(Some(index))?
        };
        self.flags = outer;
        Ok(Some(node))
    }

    fn expect_close(&mut self) -> Result<()> {
        if self.eat(')') {
            Ok(())
        } else {
            err("unterminated group")
        }
    }

    fn close_group(&mut self, index: Option<usize>) -> Result<Node> {
        let inner = self.alternation()?;
        self.expect_close()?;
        Ok(Node::Group {
            index,
            node: Box::new(inner),
        })
    }
}

/// The absent operator `(?~X)`, read as `(?:(?!X)\O)*`.
///
/// It takes characters, newlines too, while `X` does not match where the next
/// one starts.
/// A match of `X` that starts inside the range ends it, even when that match
/// runs past the range's end.
/// The loop is greedy and gives characters back on backtracking.
///
/// Oniguruma documents the operator as the longest string with no match of
/// `X` inside it.
/// Its answers follow this reading instead.
///
/// On 2026-11-10, Shiki 4.6.0's Oniguruma gave the same spans for both forms
/// on 124,800 random cases.
/// They put 26 bodies in 16 surrounding patterns, none of them nested.
/// `tests/engine/absent/` contains its answers for the regex tests.
fn absent(body: Node) -> Node {
    Node::Repeat {
        node: Box::new(Node::Sequence(vec![
            Node::Lookaround {
                ahead: true,
                negative: true,
                node: Box::new(body),
            },
            Node::Any { newline: true },
        ])),
        min: 0,
        max: None,
        greediness: Greediness::Greedy,
    }
}
