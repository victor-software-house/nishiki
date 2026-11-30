//! The parser: `Oniguruma`'s syntax, as `TextMate` grammars use it, to a tree.
//!
//! [`parse`] is visible to the whole crate, beside the tree it returns
//! ([`super::ast::Node`]).

mod class;
mod escape;
mod group;

use std::collections::HashMap;
use std::{error, fmt, mem, result};

use super::ast::{Anchor, Case, Class, Greediness, Node, insensitive_run, prune_repeated_folds};

/// A pattern that does not compile: what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(all(nishiki_unstable, feature = "_rule-engine")),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub struct Error(
    /// What is wrong with the pattern.
    pub(crate) String,
);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl error::Error for Error {}

type Result<T> = result::Result<T, Error>;

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error(message.into()))
}

/// The error for a group that opens with `(*`: Oniguruma reads it as a
/// callout, such as `(*FAIL)` or `(*COUNT)`, and the engine has none.
pub(super) const CALLOUTS: &str = "callouts are not supported";

/// A parsed pattern.
#[derive(Debug)]
#[cfg_attr(
    not(all(nishiki_unstable, feature = "_rule-engine")),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub struct ParsedPattern {
    /// The tree of the whole pattern.
    pub root: Node,
    /// How many capture groups the pattern has.
    pub groups: usize,
    /// The index of each named group.
    pub names: HashMap<String, usize>,
}

/// Which reading of a pattern applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(all(nishiki_unstable, feature = "_rule-engine")),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub enum Dialect {
    /// Oniguruma's own.
    /// Only the tests read it.
    #[cfg(test)]
    Oniguruma,
    /// A grammar's pattern as Shiki runs it, where `\z` never matches.
    Grammar,
}

/// Parses `pattern` into its tree.
///
/// # Errors
///
/// Returns an [`Error`] when the pattern is not valid in `dialect`, or uses
/// syntax the engine refuses, such as a callout.
#[cfg_attr(
    not(all(nishiki_unstable, feature = "_rule-engine")),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub fn parse(pattern: &str, dialect: Dialect) -> result::Result<ParsedPattern, Error> {
    let mut parser = Parser {
        dialect,
        chars: pattern.chars().collect(),
        at: 0,
        flags: Flags {
            case: Case::Sensitive,
            dotall: false,
            extended: false,
        },
        isolated: false,
        lookbehind: false,
        absent: false,
        groups: 0,
        names: HashMap::new(),
    };
    let mut root = parser.alternation()?;
    if parser.at != parser.chars.len() {
        return err("unbalanced parenthesis");
    }
    prune_repeated_folds(&mut root);
    Ok(ParsedPattern {
        root,
        groups: parser.groups,
        names: parser.names,
    })
}

#[derive(Clone, Copy)]
struct Flags {
    case: Case,
    dotall: bool,
    extended: bool,
}

struct Parser {
    /// How the pattern is read.
    dialect: Dialect,
    chars: Vec<char>,
    at: usize,
    flags: Flags,
    /// Set when the last atom read was `(?i)` or another group of flags only.
    isolated: bool,
    /// Set inside a lookbehind, where `(?i)` folds only one character to one.
    lookbehind: bool,
    /// Set inside an absent operator's body.
    /// Oniguruma reads another absent operator there otherwise.
    absent: bool,
    groups: usize,
    names: HashMap<String, usize>,
}

/// What `atom` reads.
/// A literal character under `(?i)` joins the run of literals around it.
/// Any other node stands alone.
enum Atom {
    Folded(char),
    Node(Node),
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn starts(&self, s: &str) -> bool {
        s.chars()
            .enumerate()
            .all(|(i, c)| self.chars.get(self.at + i) == Some(&c))
    }

    fn alternation(&mut self) -> Result<Node> {
        let mut alts = vec![self.sequence()?];
        while self.eat('|') {
            alts.push(self.sequence()?);
        }
        Ok(if alts.len() == 1 {
            alts.pop().unwrap_or(Node::Empty)
        } else {
            Node::Alternation(alts)
        })
    }

    /// Flags with no colon apply to the end of the enclosing group, across its
    /// alternatives.
    /// For example, `a(?i)b|c` is `a(?i:b|c)`.
    ///
    /// Literal characters under `(?i)` gather into a run.
    /// The run folds as a whole when anything else comes.
    /// A quantified character folds alone.
    fn sequence(&mut self) -> Result<Node> {
        let mut items = Vec::new();
        let mut run = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            if self.flags.extended {
                if c.is_whitespace() {
                    self.at += 1;
                    continue;
                }
                if c == '#' {
                    while let Some(c) = self.peek() {
                        self.at += 1;
                        if c == '\n' {
                            break;
                        }
                    }
                    continue;
                }
            }
            let Some(atom) = self.atom()? else {
                if mem::take(&mut self.isolated) {
                    items.extend(insensitive_run(&mem::take(&mut run), self.lookbehind));
                    items.push(self.alternation()?);
                    break;
                }
                continue;
            };
            match atom {
                Atom::Folded(c) if !self.quantifier_follows() => run.push(c),
                Atom::Folded(c) => {
                    items.extend(insensitive_run(&mem::take(&mut run), self.lookbehind));
                    let single = insensitive_run(&[c], self.lookbehind);
                    let node = match <[Node; 1]>::try_from(single) {
                        Ok([node]) => node,
                        Err(nodes) => Node::Sequence(nodes),
                    };
                    items.push(self.quantified(node)?);
                }
                Atom::Node(node) => {
                    items.extend(insensitive_run(&mem::take(&mut run), self.lookbehind));
                    items.push(self.quantified(node)?);
                }
            }
        }
        items.extend(insensitive_run(&run, self.lookbehind));
        Ok(match items.len() {
            0 => Node::Empty,
            1 => items.pop().unwrap_or(Node::Empty),
            _ => Node::Sequence(items),
        })
    }

    /// `atom` with the quantifiers that follow it.
    ///
    /// Oniguruma reads `{n,m}` with `n > m` as a possessive `{m,n}`.
    /// A `?` after it repeats it again instead of making it lazy.
    /// Its `fetch_interval` in `regparse.c` swaps the bounds, and
    /// `doc/RE` lists the form under possessive quantifiers.
    fn quantified(&mut self, mut atom: Node) -> Result<Node> {
        loop {
            let (min, max) = match self.peek() {
                Some('*') => {
                    self.at += 1;
                    (0, None)
                }
                Some('+') => {
                    self.at += 1;
                    (1, None)
                }
                Some('?') => {
                    self.at += 1;
                    (0, Some(1))
                }
                Some('{') => match self.braces() {
                    Some((low, Some(high))) if high < low => {
                        atom = Node::Repeat {
                            node: Box::new(atom),
                            min: high,
                            max: Some(low),
                            greediness: Greediness::Possessive,
                        };
                        continue;
                    }
                    Some(range) => range,
                    None => return Ok(atom),
                },
                _ => return Ok(atom),
            };
            let greediness = if self.eat('?') {
                Greediness::Lazy
            } else if self.peek() == Some('+') && self.chars[self.at - 1] != '}' {
                self.at += 1;
                Greediness::Possessive
            } else {
                Greediness::Greedy
            };
            atom = Node::Repeat {
                node: Box::new(atom),
                min,
                max,
                greediness,
            };
        }
    }

    /// `{n}`, `{n,}`, `{,m}` and `{n,m}`.
    /// `None` when the brace is a literal.
    fn braces(&mut self) -> Option<(u32, Option<u32>)> {
        let save = self.at;
        self.at += 1;
        let number = |p: &mut Parser| {
            let start = p.at;
            while p.peek().is_some_and(|c| c.is_ascii_digit()) {
                p.at += 1;
            }
            p.chars[start..p.at]
                .iter()
                .collect::<String>()
                .parse::<u32>()
                .ok()
        };
        let low = number(self);
        let range = if self.eat(',') {
            let high = number(self);
            if low.is_none() && high.is_none() {
                None
            } else {
                Some((low.unwrap_or(0), high))
            }
        } else {
            low.map(|n| (n, Some(n)))
        };
        if let Some(range) = range
            && self.eat('}')
        {
            return Some(range);
        }
        self.at = save;
        None
    }

    /// A literal character, as the flags read it.
    /// Under `(?i)`, it joins the run of literals around it.
    /// The run folds as a whole.
    fn char_atom(&self, c: char) -> Atom {
        match self.flags.case {
            Case::Sensitive => Atom::Node(Node::Char(c)),
            Case::Insensitive => Atom::Folded(c),
        }
    }

    /// A bracketed class, as the flags read it.
    fn class_node(&self, class: Class) -> Node {
        match self.flags.case {
            Case::Sensitive => Node::Class(Box::new(class)),
            Case::Insensitive => class.insensitive_node(),
        }
    }

    /// Whether a quantifier comes next.
    /// A quantifier takes only the last character of a literal
    /// run.
    fn quantifier_follows(&mut self) -> bool {
        match self.peek() {
            Some('*' | '+' | '?') => true,
            Some('{') => {
                let save = self.at;
                let found = self.braces().is_some();
                self.at = save;
                found
            }
            _ => false,
        }
    }

    fn atom(&mut self) -> Result<Option<Atom>> {
        let Some(c) = self.peek() else {
            return Ok(None);
        };
        self.at += 1;
        Ok(Some(match c {
            '(' if self.peek() == Some('*') => return err(CALLOUTS),
            '(' => return Ok(self.group()?.map(Atom::Node)),
            '[' => {
                let class = self.class()?;
                Atom::Node(self.class_node(class))
            }
            '.' => Atom::Node(Node::Any {
                newline: self.flags.dotall,
            }),
            '^' => Atom::Node(Node::Anchor(Anchor::LineStart)),
            '$' => Atom::Node(Node::Anchor(Anchor::LineEnd)),
            '\\' => self.escape()?,
            c => self.char_atom(c),
        }))
    }

    fn name_until(&mut self, close: char) -> Result<String> {
        let start = self.at;
        while self.peek().is_some_and(|c| c != close) {
            self.at += 1;
        }
        if self.peek() != Some(close) {
            return err("unterminated group name");
        }
        let name: String = self.chars[start..self.at].iter().collect();
        self.at += 1;
        Ok(name)
    }
}
