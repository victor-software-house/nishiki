//! The start tables of the rule-engine grammars, from
//! `nishiki::unstable::codegen::starts`.
//!
//! Compares each `src/<language>/grammar.rs`'s `Pattern::start` table against
//! what `nishiki::unstable::codegen::starts` computes from the flattened rules.

#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use nishiki::unstable::codegen::starts::{BackrefStart, Start, start, takes_one_blank};
use syn::{Expr, ImplItem, Item, Lit, Member, Pat, Stmt};

use crate::{catalog, error::Error};

/// The grammars whose back references start at any byte.
/// The others start at a quote.
const ANY_BACKREF: [&str; 23] = [
    "blade", "cue", "elixir", "gdscript", "haml", "hack", "haskell", "jinja", "json5", "latex",
    "lua", "nix", "nushell", "perl", "php", "postcss", "proto", "r", "ruby", "sass", "tex", "vb",
    "zig",
];

/// A pattern's start as its grammar's table contains it.
#[derive(Debug, PartialEq, Eq)]
struct Row {
    /// The bytes, four words.
    bytes: [u64; 4],
    /// The places, by name.
    places: BTreeSet<String>,
    /// Whether a match can start where no byte follows.
    matches_at_end: bool,
}

impl From<Start> for Row {
    fn from(start: Start) -> Self {
        let places = [
            (start.places.away, "Away"),
            (start.places.line_start, "LineStart"),
            (start.places.in_word, "InWord"),
        ]
        .into_iter()
        .filter(|&(holds, _)| holds)
        .map(|(_, name)| name.to_owned())
        .collect();
        Self {
            bytes: start.bytes,
            places,
            matches_at_end: start.matches_at_end,
        }
    }
}

/// The starts `nishiki::unstable::codegen::starts` computes for one grammar.
#[derive(Debug)]
struct Computed {
    /// Each pattern's start, by id.
    starts: BTreeMap<String, Start>,
    /// Whether some pattern is tried inside a word at a scan's first position.
    words_at_start: bool,
    /// The patterns that take one blank, then a character that is not a
    /// blank.
    one_blank: BTreeSet<String>,
}

impl Computed {
    /// The starts of the patterns flattened for `language`.
    fn read(root: &Path, language: &str) -> Result<Self, Error> {
        let backref = if ANY_BACKREF.contains(&language) {
            BackrefStart::Any
        } else {
            BackrefStart::Quote
        };
        let mut computed = Self {
            starts: BTreeMap::new(),
            words_at_start: false,
            one_blank: BTreeSet::new(),
        };
        let tables = catalog::tables_of(root, language)?;
        for pattern in tables.patterns {
            let computed_start = start(&pattern.regex, backref);
            computed.words_at_start |= computed_start.in_word_first;
            if takes_one_blank(&pattern.regex, backref) {
                computed.one_blank.insert(pattern.id.clone());
            }
            computed.starts.insert(pattern.id, computed_start);
        }
        Ok(computed)
    }
}

/// Each start that differs from its grammar's table, one line each.
pub(crate) fn differences(root: &Path, languages: &BTreeSet<String>) -> Result<Vec<String>, Error> {
    let mut found = Vec::new();
    for language in languages {
        let computed = Computed::read(root, language)?;
        let table = Table::read(root, language)?;
        for (id, start) in &computed.starts {
            let ours = Row::from(*start);
            match table.rows.get(id) {
                Some(row) if *row == ours => {}
                Some(row) => found.push(format!(
                    "{language} {id}: the table holds {row:?}, codegen {ours:?}"
                )),
                None => found.push(format!("{language} {id}: no row in the table")),
            }
        }
        if computed.words_at_start != table.words_at_start {
            found.push(format!(
                "{language}: WORDS_AT_START is {}, codegen {}",
                table.words_at_start, computed.words_at_start
            ));
        }
        if let Some(listed) = table.one_blank
            && listed != computed.one_blank
        {
            found.push(format!(
                "{language}: takes_one_blank lists {:?} more and {:?} fewer than codegen",
                listed.difference(&computed.one_blank).collect::<Vec<_>>(),
                computed.one_blank.difference(&listed).collect::<Vec<_>>(),
            ));
        }
    }
    Ok(found)
}

/// What a grammar's `grammar.rs` contains of its starts.
#[derive(Debug)]
struct Table {
    /// Each pattern's row, by id.
    rows: BTreeMap<String, Row>,
    /// `Pattern::WORDS_AT_START`.
    words_at_start: bool,
    /// The patterns `Pattern::takes_one_blank` lists, when the grammar has it.
    one_blank: Option<BTreeSet<String>>,
}

impl Table {
    /// The table in `src/<language>/grammar.rs`.
    fn read(root: &Path, language: &str) -> Result<Self, Error> {
        let path = root
            .join("crates/nishiki-langs/src")
            .join(language)
            .join("grammar.rs");
        let shape = |detail: &'static str| Error::FactShape {
            path: path.display().to_string(),
            detail,
        };
        let text = fs::read_to_string(&path).map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        let file = syn::parse_file(&text).map_err(|source| Error::Syn {
            context: path.display().to_string(),
            source,
        })?;
        let mut table = Self {
            rows: BTreeMap::new(),
            words_at_start: false,
            one_blank: None,
        };
        let items = file.items.iter().filter_map(|item| {
            if let Item::Impl(block) = item { Some(block.items.iter()) } else { None }
        });
        for item in items.flatten() {
            if let ImplItem::Fn(function) = item
                && function.sig.ident == "start"
            {
                table.rows = rows(&function.block).ok_or_else(|| shape("an unread start"))?;
            } else if let ImplItem::Fn(function) = item
                && function.sig.ident == "takes_one_blank"
            {
                table.one_blank = Some(listed(&function.block));
            } else if let ImplItem::Const(constant) = item
                && constant.ident == "WORDS_AT_START"
                && let Some(value) = boolean(&constant.expr)
            {
                table.words_at_start = value;
            }
        }
        Ok(table)
    }
}

/// The rows of `Pattern::start`, whose body ends in `match self`.
fn rows(block: &syn::Block) -> Option<BTreeMap<String, Row>> {
    let Some(Stmt::Expr(Expr::Match(arms), None)) = block.stmts.last() else {
        return None;
    };
    let mut rows = BTreeMap::new();
    for arm in &arms.arms {
        let mut body = arm.body.as_ref();
        if let Expr::Block(block) = body
            && let Some(Stmt::Expr(tail, None)) = block.block.stmts.last()
        {
            body = tail;
        }
        let Expr::Struct(body) = body else {
            return None;
        };
        let field = |name: &str| {
            body.fields.iter().find_map(|field| {
                if let Member::Named(ident) = &field.member
                    && ident == name
                {
                    Some(&field.expr)
                } else {
                    None
                }
            })
        };
        let Expr::Array(words) = field("bytes")? else {
            return None;
        };
        let words = words
            .elems
            .iter()
            .map(|word| {
                if let Expr::Lit(syn::ExprLit {
                    lit: Lit::Int(int),
                    attrs: _,
                }) = word
                {
                    int.base10_parse::<u64>().ok()
                } else {
                    None
                }
            })
            .collect::<Option<Vec<_>>>()?;
        let bytes = <[u64; 4]>::try_from(words).ok()?;
        let places = places(field("places")?)?;
        let matches_at_end = boolean(field("matches_at_end")?)?;
        for id in alternatives(&arm.pat) {
            rows.insert(
                id,
                Row {
                    bytes,
                    places: places.clone(),
                    matches_at_end,
                },
            );
        }
    }
    Some(rows)
}

/// The places a `PlaceSet::of(&[Place::Away, …])` call names, such as `Away`.
fn places(expr: &Expr) -> Option<BTreeSet<String>> {
    let Expr::Call(call) = expr else {
        return None;
    };
    let array = call.args.first().and_then(|arg| {
        if let Expr::Reference(reference) = arg
            && let Expr::Array(array) = reference.expr.as_ref()
        {
            Some(array)
        } else {
            None
        }
    })?;
    array
        .elems
        .iter()
        .map(|place| {
            let Expr::Path(path) = place else {
                return None;
            };
            path.path
                .segments
                .last()
                .map(|segment| segment.ident.to_string())
        })
        .collect()
}

/// The variant names an arm's pattern lists, such as `A` in `Pattern::A`.
fn alternatives(pat: &Pat) -> Vec<String> {
    if let Pat::Or(or) = pat {
        return or.cases.iter().flat_map(alternatives).collect();
    }
    let Pat::Path(path) = pat else {
        return Vec::new();
    };
    path.path
        .segments
        .last()
        .map(|segment| segment.ident.to_string())
        .into_iter()
        .collect()
}

/// The variants a `matches!(self, A | B)` body lists.
fn listed(block: &syn::Block) -> BTreeSet<String> {
    let last = block.stmts.last();
    let text = if let Some(Stmt::Macro(call)) = last {
        call.mac.tokens.to_string()
    } else if let Some(Stmt::Expr(Expr::Macro(call), None)) = last {
        call.mac.tokens.to_string()
    } else {
        String::new()
    };
    text.split("Self ::")
        .skip(1)
        .chain(text.split("Pattern ::").skip(1))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

/// The value of a `true` or `false` literal.
fn boolean(expr: &Expr) -> Option<bool> {
    if let Expr::Lit(syn::ExprLit {
        lit: Lit::Bool(value),
        attrs: _,
    }) = expr
    {
        Some(value.value)
    } else {
        None
    }
}
