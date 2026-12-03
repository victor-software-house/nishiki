//! Scope selectors: the expressions that say where a grammar's injections
//! apply.
//! An example: `L:(meta.script.svelte | meta.style.svelte) - (meta source)`.
//!
//! A selector contains these parts:
//!
//! - scope paths, such as `a b`;
//! - groups in parentheses;
//! - `|` or `,` between alternatives;
//! - `-` before an operand it excludes.
//!
//! The path `a b` matches a stack that contains a scope named `a`.
//! Further in, the stack must hold a scope named `b`.
//!
//! A selector name matches a scope name equal to it.
//! It also matches a scope name that starts with it followed by a dot.
//!
//! A `L:` or `R:` in front orders the injection against the grammar's own
//! rules when both match at the same place.
//! `L:` puts the injection first, and `R:` puts it after.

/// A condition on a stack of scope names.
#[derive(Debug)]
pub(crate) enum Expr {
    /// The names in order, anywhere in the stack.
    Path(Vec<String>),
    /// None of the expression.
    Not(Box<Self>),
    /// All of the expressions.
    And(Vec<Self>),
    /// Any of the expressions.
    Or(Vec<Self>),
}

/// One selector of an injection, with its priority: -1 for `L:`, 1 for `R:`
/// and 0 for neither.
#[derive(Debug)]
pub(crate) struct Matcher {
    pub(crate) priority: i8,
    pub(crate) expr: Expr,
}

impl Expr {
    /// Whether `scopes`, outermost first, satisfy the expression.
    pub(crate) fn matches(&self, scopes: &[&str]) -> bool {
        match self {
            Self::Path(names) => {
                let mut from = 0;
                names.iter().all(|name| {
                    let found = scopes
                        .iter()
                        .skip(from)
                        .position(|scope| names_match(scope, name));
                    found.is_some_and(|at| {
                        from += at + 1;
                        true
                    })
                })
            }
            Self::Not(inner) => !inner.matches(scopes),
            Self::And(all) => all.iter().all(|e| e.matches(scopes)),
            Self::Or(any) => any.iter().any(|e| e.matches(scopes)),
        }
    }
}

/// Whether the scope `scope` is the name `name` or one inside it.
fn names_match(scope: &str, name: &str) -> bool {
    scope == name
        || scope
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('.'))
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Name(String),
    Prefix(i8),
    Comma,
    Bar,
    Minus,
    Open,
    Close,
}

fn is_name_start(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '+' | '*')
}

fn tokens(source: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ',' => out.push(Token::Comma),
            '|' => out.push(Token::Bar),
            '-' => out.push(Token::Minus),
            '(' => out.push(Token::Open),
            ')' => out.push(Token::Close),
            'L' | 'R' if chars.peek() == Some(&':') => {
                chars.next();
                out.push(Token::Prefix(if c == 'L' { -1 } else { 1 }));
            }
            c if is_name_start(c) => {
                let mut name = String::from(c);
                while let Some(&next) = chars.peek() {
                    if is_name_start(next) || next == '-' {
                        name.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                out.push(Token::Name(name));
            }
            _ => {}
        }
    }
    out
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn operand(&mut self) -> Option<Expr> {
        match self.peek()? {
            Token::Minus => {
                self.at += 1;
                self.operand().map(|e| Expr::Not(Box::new(e)))
            }
            Token::Open => {
                self.at += 1;
                let inner = self.alternatives();
                if self.peek() == Some(&Token::Close) {
                    self.at += 1;
                }
                inner
            }
            Token::Name(_) => {
                let mut names = Vec::new();
                while let Some(Token::Name(name)) = self.peek() {
                    names.push(name.clone());
                    self.at += 1;
                }
                Some(Expr::Path(names))
            }
            Token::Prefix(_) | Token::Comma | Token::Bar | Token::Close => None,
        }
    }

    fn conjunction(&mut self) -> Option<Expr> {
        let mut all = Vec::new();
        while let Some(operand) = self.operand() {
            all.push(operand);
        }
        match all.len() {
            0 => None,
            1 => all.pop(),
            _ => Some(Expr::And(all)),
        }
    }

    /// The conjunctions between `|` or `,`, inside parentheses.
    fn alternatives(&mut self) -> Option<Expr> {
        let mut any = Vec::new();
        while let Some(conjunction) = self.conjunction() {
            any.push(conjunction);
            if matches!(self.peek(), Some(Token::Bar | Token::Comma)) {
                while matches!(self.peek(), Some(Token::Bar | Token::Comma)) {
                    self.at += 1;
                }
            } else {
                break;
            }
        }
        match any.len() {
            0 => None,
            1 => any.pop(),
            _ => Some(Expr::Or(any)),
        }
    }
}

/// The selectors of an expression, separated by commas at the top level.
pub(crate) fn parse(source: &str) -> Vec<Matcher> {
    let mut parser = Parser {
        tokens: tokens(source),
        at: 0,
    };
    let mut out = Vec::new();
    while parser.peek().is_some() {
        let priority = match parser.peek() {
            Some(Token::Prefix(priority)) => {
                let priority = *priority;
                parser.at += 1;
                priority
            }
            _ => 0,
        };
        if let Some(expr) = parser.conjunction() {
            out.push(Matcher { priority, expr });
        }
        if parser.peek() == Some(&Token::Comma) {
            parser.at += 1;
        } else {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests;
