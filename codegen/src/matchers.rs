//! The matchers of a language on the rule engine.
//! Each pattern gets a function that decides whether it matches at a position,
//! and where the match ends.
//!
//! Each is written from the pattern's parsed tree ([`writer`]).
//! [`shape`] contains the analysis that lets a matcher skip giving characters
//! back.
//! [`patterns`] names the patterns as the language's `Pattern` enum does.

mod chars;
mod exit;
mod patterns;
mod shape;
#[cfg(test)]
mod tests;
mod word_anchor;
mod writer;

use std::{collections::BTreeSet, path::Path};

use chars::Chars;
use patterns::{BeginBackref, Embed, patterns};
use proc_macro2::{Ident, Literal, TokenStream, TokenTree};
use quote::{format_ident, quote};
use syn::{Attribute, ImplItem, Item, parse::Parser};
use writer::{ClassFunction, Matcher, Options, Refusal, anchor_test, hex, matcher};

use crate::{File, error::Error, header::header, matchers::writer::TextStart, source::Source};

/// A language whose matchers `codegen/` writes.
#[derive(Clone, Copy)]
struct Spec {
    name: &'static str,
    path: &'static str,
    first_line: bool,
    embeds: &'static [Embed],
}

/// The languages whose matchers `codegen/` writes.
const LANGUAGES: &[Spec] = &[
    Spec {
        name: "proto",
        path: "crates/nishiki-langs/src/proto/matchers.rs",
        first_line: false,
        embeds: &[],
    },
    Spec {
        name: "lua",
        path: "crates/nishiki-langs/src/lua/matchers.rs",
        first_line: true,
        embeds: &[Embed {
            include: "source.c",
            end: r"(?=]\2])",
        }],
    },
];

/// Every matcher file, generated.
pub(crate) fn files(root: &Path) -> Result<Vec<File>, Error> {
    LANGUAGES.iter().map(|&spec| language(root, spec)).collect()
}

/// The runtime items a matcher file may call, from
/// `crate::rules::generated`.
const RUNTIME: [&str; 8] = [
    "Found",
    "Skip",
    "byte_at",
    "char_at",
    "in_ranges",
    "match_bytes",
    "prev_boundary",
    "record",
];

/// The lexer methods that come from the `crate::rules::Chars` trait.
const CHARS: [&str; 4] = ["boundary", "space_end", "word_at", "word_before"];

/// The most lines of code clippy's `too_many_lines` lets a function body hold.
const FUNCTION_LINES: usize = 100;

/// The matcher file of `spec`.
///
/// Every pattern must get a matcher: the dispatch matches on every variant.
/// The language keeps scan skips in its lexer's `x` field.
fn language(root: &Path, spec: Spec) -> Result<File, Error> {
    let Spec {
        name,
        path,
        first_line,
        embeds,
    } = spec;
    let source = Source::load(root, name)?;
    let mut arms = Vec::new();
    let mut items = Vec::new();
    let mut fields = Vec::new();
    let mut tables = Tables::default();
    let mut expressions = Vec::new();
    let mut has_backrefs = false;
    for pattern in patterns(source, embeds)? {
        let field = format_ident!("{}", snake(&pattern.name));
        let function = format_ident!("match_{field}");
        let skips = quote!(lx.x.#field);
        let options = Options {
            first_line,
            backref: pattern.backref,
        };
        let Matcher {
            tokens: code,
            classes,
            skips: skipping,
            leading,
        } = matcher(
            pattern.regex,
            &function,
            &pattern.reads,
            Some(&skips),
            options,
        )
        .map_err(|Refusal(why)| Error::MatcherRefusal {
            language: name.to_owned(),
            pattern: pattern.name.clone(),
            reason: why,
        })?;
        let variant = format_ident!("{}", pattern.name);
        let call = quote!(#function(self, p));
        let call = match leading {
            Some(anchor) => {
                let test = anchor_test(
                    anchor,
                    &format_ident!("self"),
                    &format_ident!("p"),
                    if first_line { TextStart::Tested } else { TextStart::Refused },
                )
                .map_err(|Refusal(why)| Error::MatcherRefusal {
                    language: name.to_owned(),
                    pattern: pattern.name.clone(),
                    reason: why,
                })?;
                quote!(if #test { #call } else { None })
            }
            None => call,
        };
        arms.push(quote!(Pattern::#variant => #call,));
        has_backrefs |= pattern.backref.is_some();
        expressions.push(expression(&variant, &pattern)?);
        if skipping {
            fields.push(quote!(#field: Skip,));
        }
        items.push(code);
        items.extend(classes.iter().map(|class| tables.function(class)));
    }
    let tables = tables.statics();
    let skips = (!fields.is_empty()).then(|| {
        quote! {
            /// Each skipping pattern's last failure on the line.
            #[derive(Debug, Default)]
            pub(crate) struct Skips {
                #(#fields)*
            }
        }
    });
    let body = quote! {
        #skips

        impl Lexer<'_> {
            /// Whether `pattern` matches at `p`, and where its match ends.
            /// It is inlined into the language's `matcher`, so one dispatch
            /// picks the pattern's function.
            #[inline(always)]
            pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
                match pattern {
                    #(#arms)*
                }
            }
        }

        #(#items)*

        #tables
    };
    render_file(
        source,
        path,
        &body,
        &expressions,
        if has_backrefs { Backreferences::Used } else { Backreferences::Unused },
    )
}

/// Whether the tests need back-references.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backreferences {
    /// A pattern's end reads its begin's groups.
    Used,
    /// None does.
    Unused,
}

/// Formats a generated matcher module into a [`File`] with `too_many_lines`
/// expectations on long functions.
fn render_file(
    source: Source,
    path: &'static str,
    body: &TokenStream,
    expressions: &[TokenStream],
    backrefs: Backreferences,
) -> Result<File, Error> {
    let expressions = expressions_table(expressions);
    let imports = imports(body);
    let test_imports = if backrefs == Backreferences::Used {
        quote! {
            #[cfg(test)]
            use crate::test_support::differential::{BeginBackref, Expression};
        }
    } else {
        quote! {
            #[cfg(test)]
            use crate::test_support::differential::Expression;
        }
    };
    let file = quote! {
        #![doc = " The matchers: for each pattern of the grammar, the function that decides"]
        #![doc = " whether it matches at a position and where."]
        #![doc = " Each is written from the pattern's parsed tree."]
        #![expect(
            clippy::inline_always,
            reason = "each test inlines into its matcher, and the dispatch into the grammar's"
        )]

        use super::engine::Lexer;
        use super::grammar::Pattern;
        #imports
        #test_imports

        #body

        #expressions
    };
    let mut syntax = syn::parse2::<syn::File>(file).map_err(|err| Error::Syn {
        context: source.name.to_owned(),
        source: err,
    })?;
    let long = long_functions(&prettyplease::unparse(&syntax));
    if !long.is_empty() {
        expect_long(&mut syntax, &long)?;
    }
    let mut text = header("codegen/src/matchers.rs", &source.path());
    text.push_str(&prettyplease::unparse(&syntax));
    Ok(File {
        path: path.to_owned(),
        text,
    })
}

/// The ranges above ASCII that the file's class functions read, each table
/// written once.
#[derive(Default)]
struct Tables {
    /// Each table's ranges and its name, in the order first used.
    named: Vec<(Vec<(u32, u32)>, Ident)>,
}

impl Tables {
    /// The class function `class`, whose ranges above ASCII come from a table.
    fn function(&mut self, class: &ClassFunction) -> TokenStream {
        let ClassFunction {
            name,
            chars: Chars { ascii, wide },
        } = class;
        let mask = hex(*ascii, 32, "_u128");
        let wide = if wide.is_empty() {
            quote!(in_ranges(&[], c))
        } else {
            let table = self.table(name, wide);
            quote!(in_ranges(&#table, c))
        };
        quote! {
            #[inline]
            fn #name(c: char) -> bool {
                let code = u32::from(c);
                if code < 128 {
                    (#mask >> code) & 1 == 1
                } else {
                    #wide
                }
            }
        }
    }

    /// The name of the table of `wide`, which `function` reads.
    /// A new table is named for its class: `WORD` for `\w`, `SPACE` for `\s`,
    /// and otherwise for the first function that reads it.
    fn table(&mut self, function: &Ident, wide: &[(u32, u32)]) -> Ident {
        if let Some((_, name)) = self.named.iter().find(|(ranges, _)| ranges == wide) {
            return name.clone();
        }
        let class = if wide == Chars::word().wide {
            "WORD".to_owned()
        } else if wide == Chars::space().wide {
            "SPACE".to_owned()
        } else {
            function.to_string().to_uppercase()
        };
        let name = format_ident!("{class}_ABOVE_ASCII");
        self.named.push((wide.to_vec(), name.clone()));
        name
    }

    /// The tables as statics.
    fn statics(&self) -> TokenStream {
        self.named
            .iter()
            .map(|(ranges, name)| {
                let length = Literal::usize_unsuffixed(ranges.len());
                let ranges = ranges.iter().map(|&(first, last)| {
                    let (first, last) =
                        (hex(u128::from(first), 1, ""), hex(u128::from(last), 1, ""));
                    quote!((#first, #last))
                });
                quote! {
                    /// Inclusive ranges of the code points above ASCII that a class takes.
                    static #name: [(u32, u32); #length] = [#(#ranges),*];
                }
            })
            .collect()
    }
}

/// The functions of `text` whose bodies hold more than [`FUNCTION_LINES`]
/// lines of code, as clippy's `too_many_lines` counts them.
///
/// It counts each line that is not blank, from the body's opening brace to
/// its closing one.
/// The written code contains no comments, so no line is a comment alone.
fn long_functions(text: &str) -> BTreeSet<String> {
    let mut long = BTreeSet::new();
    let lines = text.lines().collect::<Vec<_>>();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let Some(signature) = trimmed
            .strip_prefix("fn ")
            .or_else(|| trimmed.strip_prefix("pub(super) fn "))
        else {
            continue;
        };
        let name = signature
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap_or_default();
        let rest = lines.get(index..).unwrap_or_default();
        let Some(open) = rest.iter().position(|line| line.ends_with('{')) else {
            continue;
        };
        let close = format!("{}}}", " ".repeat(indent));
        let Some(end) = rest.iter().position(|line| **line == close) else {
            continue;
        };
        let body = rest.get(open + 1..end).unwrap_or_default();
        if body.iter().filter(|line| !line.trim().is_empty()).count() > FUNCTION_LINES {
            long.insert(name.to_owned());
        }
    }
    long
}

/// Adds to each function of `syntax` named in `long` the expectation of
/// clippy's `too_many_lines`.
fn expect_long(syntax: &mut syn::File, long: &BTreeSet<String>) -> Result<(), Error> {
    let expectation = || {
        Attribute::parse_outer
            .parse2(quote! {
                #[expect(clippy::too_many_lines, reason = "one pattern's matcher, written whole")]
            })
            .map_err(|source| Error::Syn {
                context: "expectation attribute".to_owned(),
                source,
            })
    };
    for item in &mut syntax.items {
        if let Item::Fn(function) = item
            && long.contains(&function.sig.ident.to_string())
        {
            function.attrs.extend(expectation()?);
        } else if let Item::Impl(block) = item {
            for item in &mut block.items {
                if let ImplItem::Fn(function) = item
                    && long.contains(&function.sig.ident.to_string())
                {
                    function.attrs.extend(expectation()?);
                }
            }
        }
    }
    Ok(())
}

/// The `use` items of the runtime names that `body` calls.
fn imports(body: &TokenStream) -> TokenStream {
    let mut names = BTreeSet::new();
    idents(body, &mut names);
    let runtime = RUNTIME
        .iter()
        .filter(|item| names.contains(**item))
        .map(|item| format_ident!("{item}"))
        .collect::<Vec<Ident>>();
    let chars = CHARS.iter().any(|method| names.contains(*method)).then(|| {
        quote!(
            use crate::rules::Chars;
        )
    });
    let runtime =
        (!runtime.is_empty()).then(|| quote!(use crate::rules::generated::{#(#runtime),*};));
    quote!(#chars #runtime)
}

/// Adds the name of each identifier of `stream` to `names`.
fn idents(stream: &TokenStream, names: &mut BTreeSet<String>) {
    for tree in stream.clone() {
        match tree {
            TokenTree::Ident(ident) => {
                names.insert(ident.to_string());
            }
            TokenTree::Group(group) => idents(&group.stream(), names),
            TokenTree::Punct(_) | TokenTree::Literal(_) => {}
        }
    }
}

/// `name` in snake case, such as `comments_at1_end` for `CommentsAt1End`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (index, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if index > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The `EXPRESSIONS` row of `pattern`, the variant `variant`.
fn expression(variant: &Ident, pattern: &patterns::Pattern) -> Result<TokenStream, Error> {
    let pieces = pieces(pattern.regex)?;
    let records = pattern
        .reads
        .iter()
        .map(|&group| Literal::usize_unsuffixed(group));
    let backref = match pattern.backref {
        None => quote!(None),
        Some(BeginBackref::Own(group)) => {
            let group = Literal::usize_unsuffixed(group);
            quote!(Some(BeginBackref::Own(#group)))
        }
        Some(BeginBackref::Parent(group)) => {
            let group = Literal::usize_unsuffixed(group);
            quote!(Some(BeginBackref::Parent(#group)))
        }
    };
    Ok(quote! {
        Expression {
            pattern: Pattern::#variant,
            pieces: &[#(#pieces),*],
            records: &[#(#records),*],
            backref: #backref,
        },
    })
}

/// The test-only `EXPRESSIONS` table of a matcher file, from its rows.
fn expressions_table(rows: &[TokenStream]) -> TokenStream {
    let count = Literal::usize_unsuffixed(rows.len());
    quote! {
        /// Each pattern's expression, in pieces that fit the line width, and
        /// the groups its matcher records.
        /// The tests compare each matcher with the regex engine on the
        /// expression.
        #[cfg(test)]
        pub(super) const EXPRESSIONS: [Expression<Pattern>; #count] = [
            #(#rows)*
        ];
    }
}

/// The most bytes of an expression one piece of [`pieces`] holds.
/// A piece then fits the line width inside the `EXPRESSIONS` table.
const PIECE_BYTES: usize = 60;

/// `regex` cut into raw string literals of at most [`PIECE_BYTES`] bytes,
/// each cut at a character boundary.
/// Joined in order, the pieces give `regex` back.
fn pieces(regex: &str) -> Result<Vec<Literal>, Error> {
    let mut pieces = Vec::new();
    let mut rest = regex;
    while !rest.is_empty() {
        let mut cut = rest.len().min(PIECE_BYTES);
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        let (piece, after) = rest.split_at(cut);
        pieces.push(raw(piece)?);
        rest = after;
    }
    Ok(pieces)
}

/// `text` as a raw string literal, with as many `#` as its quotes need.
fn raw(text: &str) -> Result<Literal, Error> {
    let mut hashes = String::new();
    while text.contains(&format!(r#""{hashes}"#)) {
        hashes.push('#');
    }
    format!(r#"r{hashes}"{text}"{hashes}"#)
        .parse::<Literal>()
        .map_err(|error| Error::MatcherRefusal {
            language: "matchers".to_owned(),
            pattern: text.to_owned(),
            reason: error.to_string(),
        })
}
