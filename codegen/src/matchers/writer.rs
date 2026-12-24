//! Writes the matcher of one pattern from its parsed tree.
//!
//! The code passes the match on in continuation style.
//! Each node's code ends by running what follows it, from `pos` and `caps`.
//! `caps` contains two slots per recorded group: its start and its end.

mod lookbehind;
mod nodes;
mod repeat;

use nishiki::unstable::regex::{Anchor, Dialect, parse};
use proc_macro2::{Group, Ident, Literal, Span, TokenStream, TokenTree};
use quote::{format_ident, quote};
use syn::LitInt;

use super::chars::Chars;
use super::exit::resolve;
use super::patterns::BeginBackref;
use super::shape::{
    back_reference_groups, drop_covered_arms, group_body, keep_read_groups, leading_anchor,
};
use crate::format;

/// Options that shape a generated matcher for its host grammar.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Options {
    /// Whether the host grammar sets `Grammar::MARKS_FIRST_LINE`, enabling
    /// `\A`.
    pub(super) first_line: bool,
    /// The begin-rule capture group this end pattern repeats, when it does.
    pub(super) backref: Option<BeginBackref>,
}

/// Why a pattern has no generated matcher.
#[derive(Debug)]
pub(super) struct Refusal(pub(super) String);

/// The most tokens the body of a matcher with no loop and no lookbehind may
/// hold and still be offered to the language's `matcher` inline.
///
/// - One read of a byte takes about 40 tokens. So the bound covers a test of
///   one or two literal bytes, such as `//`.
/// - Every other matcher stays out of line. Its registers then never widen the
///   matcher's frame.
/// - A lookbehind's code gave Lua's `matcher` a frame when inlined.
const SMALL_BODY: usize = 100;

/// The test on one character that a node takes.
#[derive(Clone)]
enum Predicate {
    /// The character `c`.
    Is(char),
    /// Any character.
    Any,
    /// Any character but a line feed.
    NotNewline,
    /// A character the module-level function of this name takes.
    Class(Ident),
}

impl Predicate {
    /// The pattern of a `char_at` read that this test takes.
    /// A test that no pattern spells adds a guard.
    /// `width` names the bound width, or `_` for none.
    fn arm(&self, width: &TokenStream) -> TokenStream {
        match self {
            Predicate::Is(c) => {
                let c = Literal::character(*c);
                quote!(Some((#c, #width)))
            }
            Predicate::Any => quote!(Some((_, #width))),
            Predicate::NotNewline => quote!(Some((character, #width)) if character != '\n'),
            Predicate::Class(name) => quote!(Some((character, #width)) if #name(character)),
        }
    }
}

/// How the code reads one character at a position.
struct OneCharacter {
    /// The match arm's pattern, with its test on what was read.
    arm: TokenStream,
    /// The call that reads at `pos`: `byte_at` or `char_at`.
    read: Ident,
    /// The bytes the character takes: `1` or `w`.
    width: TokenStream,
    /// Whether every character the node takes is ASCII, so one byte wide.
    ascii: bool,
}

/// What a node passes the match on to.
#[derive(Clone)]
enum Next {
    /// Code that reads `pos` and `caps` and evaluates to the result.
    Inline(TokenStream),
    /// A closure that takes `pos` and `caps`.
    Call(Ident),
}

impl Next {
    /// The code that runs the rest of the match from `pos` and `caps`.
    fn code(&self) -> TokenStream {
        match self {
            Next::Inline(code) => code.clone(),
            Next::Call(name) => quote!(#name(pos, caps)),
        }
    }
}

/// How a pattern's code takes its repeats of whole groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Path {
    /// No such repeat: the code backtracks as the regex engine does.
    Exact,
    /// Each turn keeps its first match, which the analysis proves exact.
    Loop,
    /// Turns are given back from an explicit stack.
    Stack,
}

impl Path {
    /// The costlier of this path and `other`.
    fn max_with(self, other: Path) -> Path {
        match (self, other) {
            (Path::Stack, _) | (_, Path::Stack) => Path::Stack,
            (Path::Loop, _) | (_, Path::Loop) => Path::Loop,
            (Path::Exact, Path::Exact) => Path::Exact,
        }
    }
}

/// A class function: a test on one character, written at module level.
pub(super) struct ClassFunction {
    /// The function's name.
    pub(super) name: Ident,
    /// The characters it takes.
    pub(super) chars: Chars,
}

/// The writer of one pattern's matcher.
struct Writer {
    /// The width of the groups array: two slots per group, the match included.
    width: usize,
    /// The counter that names locals, closures and class functions.
    fresh: usize,
    /// Class functions, written at module level.
    classes: Vec<ClassFunction>,
    /// The pattern's function, which names its class functions.
    function: Ident,
    /// The most costly way the pattern takes a repeat of a whole group.
    path: Path,
    /// Whether the pattern contains a lookbehind.
    lookbehind: bool,
    /// The groups a back-reference may read: each takes exactly one
    /// character.
    one_character: Vec<usize>,
    /// The groups around the node being written.
    open: Vec<usize>,
    /// Whether `\A` tests `lx.first_line` (for grammars with
    /// `MARKS_FIRST_LINE`).
    first_line: bool,
    /// The begin-rule capture group this end pattern repeats, when it does.
    backref: Option<BeginBackref>,
}

/// A whole number as an unsuffixed literal.
fn number(n: usize) -> Literal {
    Literal::usize_unsuffixed(n)
}

/// `value` in hexadecimal, padded to `digits` digits, then `suffix`.
/// An underscore separates each group of four digits, counted from the right.
pub(super) fn hex(value: u128, digits: usize, suffix: &str) -> Literal {
    let grouped = format::fmt_hex_grouped(value, digits);
    LitInt::new(&format!("{grouped}{suffix}"), Span::call_site()).token()
}

/// Why a pattern with a text anchor, such as `\A` (without `MARKS_FIRST_LINE`)
/// or `\z`, has no matcher.
fn text_anchor() -> Refusal {
    Refusal("a text anchor, such as `\\A`, which the line's lexer cannot test".to_owned())
}

/// How `\A` is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextStart {
    /// `\A` reads the lexer's `first_line`.
    Tested,
    /// The grammar does not mark its first line, so `\A` is an error.
    Refused,
}

/// The test of `anchor` at `pos`, on the lexer `lx`.
///
/// # Errors
///
/// [`text_anchor`] for `\z`, and for `\A` with [`TextStart::Refused`].
pub(super) fn anchor_test(
    anchor: Anchor,
    lx: &Ident,
    pos: &Ident,
    text_start: TextStart,
) -> Result<TokenStream, Refusal> {
    Ok(match anchor {
        Anchor::LineStart => quote!(#pos == 0),
        Anchor::LineEnd | Anchor::TextEndOrFinalNewline => {
            quote!(#pos == #lx.s.len() || (#lx.nl && #pos == #lx.s.len() + 1))
        }
        Anchor::TextStart if text_start == TextStart::Tested => quote!(#pos == 0 && #lx.first_line),
        Anchor::TextStart | Anchor::TextEnd => return Err(text_anchor()),
        Anchor::LastMatchEnd => quote!(#lx.g && #pos == #lx.pos),
        Anchor::WordBoundary => quote!(#lx.boundary(#pos)),
        Anchor::NotWordBoundary => quote!(!#lx.boundary(#pos)),
    })
}

/// The test that `anchor` does not hold at `pos`.
///
/// # Errors
///
/// [`text_anchor`] for `\z`, and for `\A` with [`TextStart::Refused`].
fn anchor_fails(anchor: Anchor, text_start: TextStart) -> Result<TokenStream, Refusal> {
    Ok(match anchor {
        Anchor::LineStart => quote!(pos != 0),
        Anchor::LineEnd | Anchor::TextEndOrFinalNewline => {
            quote!(pos != lx.s.len() && (!lx.nl || pos != lx.s.len() + 1))
        }
        Anchor::TextStart if text_start == TextStart::Tested => quote!(pos != 0 || !lx.first_line),
        Anchor::TextStart | Anchor::TextEnd => return Err(text_anchor()),
        Anchor::LastMatchEnd => quote!(!lx.g || pos != lx.pos),
        Anchor::WordBoundary => quote!(!lx.boundary(pos)),
        Anchor::NotWordBoundary => quote!(lx.boundary(pos)),
    })
}

/// The pattern of the bytes an ASCII mask takes, such as `b'0'..=b'9' | b'_'`.
/// An empty mask takes no byte, so it has none.
fn byte_pattern(ascii: u128) -> Option<TokenStream> {
    let mut runs: Vec<(u8, u8)> = Vec::new();
    for code in 0..0x80_u8 {
        if (ascii >> code) & 1 == 1 {
            match runs.last_mut() {
                Some(run) if run.1 + 1 == code => run.1 = code,
                _ => runs.push((code, code)),
            }
        }
    }
    let arms = runs.iter().map(|&(first, last)| {
        let low = Literal::byte_character(first);
        if first == last {
            quote!(#low)
        } else {
            let high = Literal::byte_character(last);
            quote!(#low..=#high)
        }
    });
    (!runs.is_empty()).then(|| quote!(#(#arms)|*))
}

/// Whether `stream` names `name` anywhere, counting into its groups.
fn mentions(stream: &TokenStream, name: &Ident) -> bool {
    stream.clone().into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == *name,
        TokenTree::Group(group) => mentions(&group.stream(), name),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// The stems of the numbered locals the writer binds.
const BINDINGS: [&str; 4] = ["group_start", "rest", "taken_at", "turn"];

/// `stream` with the number of each numbered local padded to `digits` digits.
///
/// clippy's `similar_names` passes names that differ only in their digits.
/// It flags two that differ by one inserted digit, such as `rest1` and
/// `rest13`.
fn padded(stream: TokenStream, digits: usize) -> TokenStream {
    stream
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Ident(ident) => {
                let text = ident.to_string();
                let number = BINDINGS.iter().find_map(|stem| {
                    text.strip_prefix(stem)
                        .filter(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
                        .map(|rest| (stem, rest))
                });
                match number {
                    Some((stem, number)) => {
                        TokenTree::Ident(format_ident!("{stem}{number:0>digits$}"))
                    }
                    None => TokenTree::Ident(ident),
                }
            }
            TokenTree::Group(group) => {
                let mut padded_group =
                    Group::new(group.delimiter(), padded(group.stream(), digits));
                padded_group.set_span(group.span());
                TokenTree::Group(padded_group)
            }
            TokenTree::Punct(_) | TokenTree::Literal(_) => tree,
        })
        .collect()
}

/// How many tokens `stream` contains, counting into its groups.
fn tokens(stream: &TokenStream) -> usize {
    stream
        .clone()
        .into_iter()
        .map(|tree| match tree {
            TokenTree::Group(group) => 1 + tokens(&group.stream()),
            TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => 1,
        })
        .sum()
}

/// One pattern's generated code.
pub(super) struct Matcher {
    /// The pattern's functions.
    pub(super) tokens: TokenStream,
    /// The class functions the pattern's functions call.
    pub(super) classes: Vec<ClassFunction>,
    /// Whether the pattern keeps a scan skip in the field named after its
    /// function.
    pub(super) skips: bool,
    /// The position anchor every match starts with, which the dispatch tests
    /// before the call.
    pub(super) leading: Option<Anchor>,
}

/// Writes the matcher of `regex` as the function `function`, or says why it
/// has none.
///
/// `reads` contains the groups the lexer reads after a match.
/// The matcher records them, and the groups a back-reference reads.
///
/// `skips` is the path from a matcher's lexer to the pattern's field of the
/// language's `Skips`, such as `lx.x.kv`, when the language keeps scan skips.
///
/// When the pattern earns a [`super::shape::ScanSkip`], the matcher keeps its
/// last failure in that field.
/// It keeps a failure only when the run is longer than `k + 1` bytes.
/// A shorter run contains no start the skip could pass.
pub(super) fn matcher(
    regex: &str,
    function: &Ident,
    reads: &[usize],
    skips: Option<&TokenStream>,
    options: Options,
) -> Result<Matcher, Refusal> {
    let mut parsed = parse(regex, Dialect::Grammar).map_err(|error| Refusal(error.to_string()))?;
    let leading = leading_anchor(&parsed.root);
    let mut referenced = Vec::new();
    back_reference_groups(&parsed.root, &mut referenced);
    if let Some(backref) = options.backref {
        referenced.retain(|&group| group != backref.group());
    }
    let one_character = referenced
        .iter()
        .copied()
        .filter(|&group| {
            group_body(&parsed.root, group).is_some_and(|body| body.width() == (1, Some(1)))
        })
        .collect::<Vec<_>>();
    let tracked = reads.iter().copied().chain(referenced).collect::<Vec<_>>();
    keep_read_groups(&mut parsed.root, &tracked);
    drop_covered_arms(&mut parsed.root);
    let last = tracked
        .iter()
        .copied()
        .filter(|&group| group <= parsed.groups)
        .max()
        .unwrap_or(0);
    let mut writer = Writer {
        width: 2 * (last + 1),
        fresh: 0,
        classes: Vec::new(),
        function: function.clone(),
        path: Path::Exact,
        lookbehind: false,
        one_character,
        open: Vec::new(),
        first_line: options.first_line,
        backref: options.backref,
    };
    let body = resolve(writer.first_match(&parsed.root)?, None);
    let skip = skips.and_then(|skips| writer.skip(&parsed.root, skips));
    let (found_type, caps) = (writer.found(), number(writer.width));
    let found_function = format_ident!("{function}_found");
    let found = quote! {
        #[inline(always)]
        fn #found_function(lx: &Lexer<'_>, p: usize) -> #found_type {
            let pos = p;
            let caps = [usize::MAX; #caps];
            #body
        }
    };
    let skipping = skip.is_some();
    let function_item = if let (Some(skip), Some(skips)) = (skip, skips) {
        quote! {
            #[inline(never)]
            fn #function(lx: &mut Lexer<'_>, p: usize) -> Option<usize> {
                if #skips.covers(lx, p) {
                    return None;
                }
                if let Some(found) = #found_function(lx, p) {
                    return record(lx, Some(found));
                }
                #skip
                None
            }
        }
    } else {
        let small = writer.path == Path::Exact && !writer.lookbehind && tokens(&body) <= SMALL_BODY;
        let inline = if small { quote!(#[inline]) } else { quote!(#[inline(never)]) };
        quote! {
            #inline
            fn #function(lx: &mut Lexer<'_>, p: usize) -> Option<usize> {
                let found = #found_function(lx, p);
                record(lx, found)
            }
        }
    };
    let items = quote!(#found #function_item);
    let digits = writer.fresh.to_string().len();
    Ok(Matcher {
        classes: writer
            .classes
            .into_iter()
            .filter(|class| mentions(&items, &class.name))
            .collect(),
        tokens: padded(items, digits),
        skips: skipping,
        leading,
    })
}
