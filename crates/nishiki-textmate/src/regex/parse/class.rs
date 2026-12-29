//! Bracketed classes, POSIX sets, nested classes, and character ranges.

use super::super::ast::{Class, Member, Polarity, builtin, property_named};
use super::{Parser, Result, err};

impl Parser {
    pub(super) fn class(&mut self) -> Result<Class> {
        let negated = self.eat('^');
        let mut parts = vec![Vec::new()];
        let mut first = true;
        loop {
            let Some(c) = self.peek() else {
                return err("unterminated class");
            };
            if c == ']' && !first {
                self.at += 1;
                break;
            }
            first = false;
            if self.starts("&&") {
                self.at += 2;
                parts.push(Vec::new());
                continue;
            }
            if c == '[' {
                if self.starts("[:") {
                    let save = self.at;
                    self.at += 2;
                    let polarity =
                        if self.eat('^') { Polarity::Negated } else { Polarity::Positive };
                    let start = self.at;
                    while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                        self.at += 1;
                    }
                    let name: String = self
                        .chars
                        .get(start..self.at)
                        .unwrap_or_default()
                        .iter()
                        .collect();
                    if self.starts(":]")
                        && let Some(prop) = property_named(&name)
                    {
                        self.at += 2;
                        if let Some(part) = parts.last_mut() {
                            part.push(Member::Property(prop, polarity));
                        }
                        continue;
                    }
                    self.at = save;
                }
                self.at += 1;
                let nested = self.class()?;
                if let Some(part) = parts.last_mut() {
                    part.push(Member::Nested(nested));
                }
                continue;
            }
            self.at += 1;
            let item = if c == '\\' {
                let Some(e) = self.peek() else {
                    return err("trailing backslash in class");
                };
                self.at += 1;
                match e {
                    'd' => Member::Property(builtin("digit"), Polarity::Positive),
                    'D' => Member::Property(builtin("digit"), Polarity::Negated),
                    'w' => Member::Property(builtin("word"), Polarity::Positive),
                    'W' => Member::Property(builtin("word"), Polarity::Negated),
                    's' => Member::Property(builtin("space"), Polarity::Positive),
                    'S' => Member::Property(builtin("space"), Polarity::Negated),
                    'h' => Member::Property(builtin("xdigit"), Polarity::Positive),
                    'H' => Member::Property(builtin("xdigit"), Polarity::Negated),
                    'p' | 'P' => {
                        let (prop, polarity) = self.property(if e == 'P' {
                            Polarity::Negated
                        } else {
                            Polarity::Positive
                        })?;
                        Member::Property(prop, polarity)
                    }
                    'b' => Member::Range('\u{8}', '\u{8}'),
                    other => {
                        let ch = self.simple_escape(other)?;
                        self.range_from(ch)?
                    }
                }
            } else {
                self.range_from(c)?
            };
            if let Some(part) = parts.last_mut() {
                part.push(item);
            }
        }
        Ok(Class {
            negated,
            unions: parts,
        })
    }

    /// `lo` alone, or `lo-hi` when a range follows.
    fn range_from(&mut self, lo: char) -> Result<Member> {
        if self.peek() == Some('-')
            && self
                .chars
                .get(self.at + 1)
                .is_some_and(|&c| c != ']' && c != '[')
        {
            self.at += 1;
            let hi = self.peek().unwrap_or(lo);
            self.at += 1;
            let hi = if hi == '\\' {
                let e = self.peek().unwrap_or('\\');
                self.at += 1;
                self.simple_escape(e)?
            } else {
                hi
            };
            return Ok(Member::Range(lo, hi));
        }
        Ok(Member::Range(lo, lo))
    }
}
