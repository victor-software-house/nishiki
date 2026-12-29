//! Core AST node emission: characters, sequences, alternations, groups, and
//! back-references.

use std::collections::HashSet;

use nishiki::unstable::regex::{Anchor, Case, Class, Node};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::{format_ident, quote};

use super::{
    ClassFunction, Next, OneCharacter, Predicate, Refusal, Writer, anchor_fails, byte_pattern,
    number,
};
use crate::matchers::{
    chars::Chars,
    exit::{bind_or_fail, exit, fail, has_exit, has_statements, label, resolve},
    patterns::BeginBackref,
    shape::{Follow, first_byte},
    word_anchor::{WordAnchor, WordTest, word_test},
    writer::{TextStart, lookbehind::Polarity},
};

/// The fewest distinct first bytes for which an alternation dispatches on
/// the byte at its start.
/// With fewer, its arms fail at their first byte as fast as the dispatch.
const DISPATCH_BYTES: usize = 3;

/// The arms of an alternation that are tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arms {
    /// Only the arms that start with the byte at the position.
    ByFirstByte,
    /// Every arm.
    InOrder,
}

impl Writer {
    /// A fresh name that starts with `stem`.
    pub(super) fn name(&mut self, stem: &str) -> Ident {
        self.fresh += 1;
        format_ident!("{stem}{}", self.fresh)
    }

    /// The type of the result a matcher's code gives.
    pub(super) fn found(&self) -> TokenStream {
        let width = number(self.width);
        quote!(Found<#width>)
    }

    /// The type of the groups array.
    pub(super) fn caps(&self) -> TokenStream {
        let width = number(self.width);
        quote!([usize; #width])
    }

    /// The continuation as a closure, when it is code that would be copied,
    /// and the closure's name.
    pub(super) fn bind(&mut self, next: &Next) -> (TokenStream, Ident) {
        match next {
            Next::Call(name) => (TokenStream::new(), name.clone()),
            Next::Inline(code) => {
                let name = self.name("rest");
                let (caps, found) = (self.caps(), self.found());
                let code = resolve(code.clone(), None);
                (
                    quote!(let #name = |pos: usize, caps: #caps| -> #found { #code };),
                    name,
                )
            }
        }
    }

    /// The test on one character, for a node that takes exactly one.
    pub(super) fn predicate(&mut self, node: &Node) -> Option<Predicate> {
        match node {
            Node::Char(c) => Some(Predicate::Is(*c)),
            Node::Any { newline: true } => Some(Predicate::Any),
            Node::Any { newline: false } => Some(Predicate::NotNewline),
            Node::Class(class) => Some(Predicate::Class(self.class(class))),
            Node::Group { index: None, node } => self.predicate(node),
            Node::Empty
            | Node::Sequence(_)
            | Node::Alternation(_)
            | Node::Folds(_)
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
            | Node::Anchor(_) => None,
        }
    }

    /// The ASCII mask of a node that takes exactly one character and only
    /// ASCII ones.
    /// A byte from 0x80 up never matches such a node, and starts no ASCII
    /// character, so the byte decides alone.
    fn ascii_only(node: &Node) -> Option<u128> {
        match node {
            Node::Char(c) if c.is_ascii() => Some(1 << u32::from(*c)),
            Node::Class(class) => {
                let chars = Chars::of_class(class);
                chars.wide.is_empty().then_some(chars.ascii)
            }
            Node::Group { index: None, node } => Self::ascii_only(node),
            Node::Empty
            | Node::Char(_)
            | Node::Any { newline: _ }
            | Node::Sequence(_)
            | Node::Alternation(_)
            | Node::Folds(_)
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
            | Node::Anchor(_) => None,
        }
    }

    /// How one character of `node` is read at a position.
    /// A node that takes some ASCII characters and no other reads a byte.
    /// Any other decodes a character.
    pub(super) fn one(&mut self, node: &Node) -> Option<OneCharacter> {
        if let Some(bytes) = Self::ascii_only(node).and_then(byte_pattern) {
            return Some(OneCharacter {
                arm: quote!(Some(#bytes)),
                read: format_ident!("byte_at"),
                width: quote!(1),
                ascii: true,
            });
        }
        let predicate = self.predicate(node)?;
        Some(OneCharacter {
            arm: predicate.arm(&quote!(width)),
            read: format_ident!("char_at"),
            width: quote!(width),
            ascii: false,
        })
    }

    /// A class as a module-level function, and that function's name.
    fn class(&mut self, class: &Class) -> Ident {
        let name = self.name("class");
        let name = format_ident!("{}_{name}", self.function);
        self.classes.push(ClassFunction {
            name: name.clone(),
            chars: Chars::of_class(class),
        });
        name
    }

    /// The code that matches `node` at `pos` and then runs `next`.
    /// `follow` describes `next` for the analysis.
    ///
    /// The code is a run of statements and a last expression, flat in the
    /// block it lands in.
    /// Where the node fails, the code leaves its context with no match
    /// ([`fail`]).
    pub(super) fn node(
        &mut self,
        node: &Node,
        next: &Next,
        follow: &Follow,
    ) -> Result<TokenStream, Refusal> {
        if let Some(OneCharacter {
            arm,
            read,
            width,
            ascii: _,
        }) = self.one(node)
        {
            let (code, fail) = (next.code(), fail());
            return Ok(quote! {
                let pos = match #read(lx, pos) {
                    #arm => pos + #width,
                    Some(_) | None => #fail,
                };
                #code
            });
        }
        match node {
            Node::Empty => Ok(next.code()),
            Node::Sequence(nodes) => self.sequence(nodes, next, follow),
            Node::Alternation(nodes) => self.alternation(nodes, Arms::ByFirstByte, next, follow),
            Node::Folds(nodes) => self.alternation(nodes, Arms::InOrder, next, follow),
            Node::Group { index: None, node } => self.node(node, next, follow),
            Node::Group {
                index: Some(group),
                node,
            } => self.group(*group, node, next, follow),
            Node::Repeat {
                node,
                min,
                max,
                greediness,
            } => self.repeat(node, *min, *max, *greediness, next, follow),
            Node::Lookaround {
                ahead: true,
                negative,
                node,
            } => {
                let inner = self.first_match(node)?;
                let looked = self.attempt(inner);
                let (code, fail) = (next.code(), fail());
                Ok(if *negative {
                    quote! {
                        let looked = #looked;
                        if looked.is_some() {
                            #fail;
                        }
                        #code
                    }
                } else {
                    let bind = bind_or_fail(&quote!((_, caps)), &format_ident!("looked"));
                    quote! {
                        let looked = #looked;
                        #bind
                        #code
                    }
                })
            }
            Node::Lookaround {
                ahead: false,
                negative,
                node,
            } => self.lookbehind(
                node,
                if *negative { Polarity::Negative } else { Polarity::Positive },
                next,
            ),
            Node::Atomic(node) => {
                let inner = self.first_match(node)?;
                let looked = self.attempt(inner);
                let code = next.code();
                let bind = bind_or_fail(&quote!((pos, caps)), &format_ident!("looked"));
                Ok(quote! {
                    let looked = #looked;
                    #bind
                    #code
                })
            }
            Node::Anchor(anchor) => {
                let fails = anchor_fails(
                    *anchor,
                    if self.first_line { TextStart::Tested } else { TextStart::Refused },
                )?;
                let (code, fail) = (next.code(), fail());
                Ok(quote! {
                    if #fails {
                        #fail;
                    }
                    #code
                })
            }
            Node::BackReference(group, case) => self.back_reference_node(*group, *case, next),
            Node::NamedBackReference(..) => Err(Refusal("a back-reference".to_owned())),
            Node::Subroutine(_) | Node::NamedSubroutine(_) => {
                Err(Refusal("a subexpression call".to_owned()))
            }
            Node::Char(_) | Node::Any { newline: _ } | Node::Class(_) => {
                Err(Refusal("a one-character node with no read".to_owned()))
            }
        }
    }

    /// `code` as an expression whose exits stay inside it.
    ///
    /// Code that can fail runs in a labelled block, and fails out of that
    /// block.
    /// Code with no exit stays as it is, in braces when it contains statements.
    fn attempt(&mut self, code: TokenStream) -> TokenStream {
        if has_exit(&code) {
            let label = label(&self.name("attempt"));
            let code = resolve(code, Some(&label));
            quote!(#label: { #code })
        } else if has_statements(&code) {
            quote!({ #code })
        } else {
            code
        }
    }

    /// The code that tries `arms` in order and keeps the first that matches.
    ///
    /// Each arm but the last runs as an [`attempt`](Writer::attempt).
    /// When it matches, the code leaves its context with the arm's match.
    /// The last arm runs in the context itself.
    pub(super) fn try_in_order(&mut self, arms: Vec<TokenStream>) -> TokenStream {
        let mut arms = arms;
        let Some(last) = arms.pop() else {
            return fail();
        };
        let mut code = TokenStream::new();
        let leave = exit(&quote!(found));
        for arm in arms {
            let attempt = self.attempt(arm);
            code.extend(quote! {
                let found = #attempt;
                if found.is_some() {
                    #leave;
                }
            });
        }
        code.extend(last);
        code
    }

    /// A sequence, written from its last node back.
    /// A word boundary with one side settled tests only the other side.
    fn sequence(
        &mut self,
        nodes: &[Node],
        next: &Next,
        follow: &Follow,
    ) -> Result<TokenStream, Refusal> {
        let mut code = next.clone();
        for (i, node) in nodes.iter().enumerate().rev() {
            let after = follow.after(nodes.get(i + 1..).unwrap_or(&[]));
            let one_sided = match node {
                Node::Anchor(anchor @ (Anchor::WordBoundary | Anchor::NotWordBoundary)) => {
                    word_test(
                        if *anchor == Anchor::WordBoundary {
                            WordAnchor::Boundary
                        } else {
                            WordAnchor::Inside
                        },
                        nodes.get(..i).unwrap_or(&[]),
                        &after,
                    )
                }
                Node::Anchor(_)
                | Node::Empty
                | Node::Char(_)
                | Node::Any { newline: _ }
                | Node::Class(_)
                | Node::Sequence(_)
                | Node::Alternation(_)
                | Node::Folds(_)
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
                | Node::NamedSubroutine(_) => None,
            };
            code = Next::Inline(match one_sided {
                Some(WordTest::WordAt) => {
                    let rest = code.code();
                    let bind = bind_or_fail(&quote!(_), &format_ident!("word"));
                    quote! {
                        let word = lx.word_at(pos);
                        #bind
                        #rest
                    }
                }
                Some(
                    test @ (WordTest::NoWordAt | WordTest::NoWordBefore | WordTest::WordBefore),
                ) => {
                    let fails = match test {
                        WordTest::NoWordAt => quote!(lx.word_at(pos).is_some()),
                        WordTest::NoWordBefore => quote!(lx.word_before(pos)),
                        WordTest::WordBefore => quote!(!lx.word_before(pos)),
                        WordTest::WordAt => quote!(lx.word_at(pos).is_none()),
                    };
                    let (rest, fail) = (code.code(), fail());
                    quote! {
                        if #fails {
                            #fail;
                        }
                        #rest
                    }
                }
                None => self.node(node, &code, &after)?,
            });
        }
        Ok(code.code())
    }

    /// An alternation, or a set of folds, with its arms tried in order.
    /// An alternation whose arms each start with a literal byte reads that
    /// byte once and tries only the arms that start with it.
    fn alternation(
        &mut self,
        nodes: &[Node],
        choice: Arms,
        next: &Next,
        follow: &Follow,
    ) -> Result<TokenStream, Refusal> {
        let (prelude, next) = self.bind(next);
        let next = Next::Call(next);
        let mut arms = Vec::new();
        for node in nodes {
            arms.push(self.node(node, &next, follow)?);
        }
        let firsts = if choice == Arms::ByFirstByte {
            nodes.iter().map(first_byte).collect::<Option<Vec<_>>>()
        } else {
            None
        };
        let code = match firsts {
            Some(firsts) if firsts.iter().collect::<HashSet<_>>().len() >= DISPATCH_BYTES => {
                let mut buckets: Vec<(u8, Vec<TokenStream>)> = Vec::new();
                for (byte, arm) in firsts.into_iter().zip(arms) {
                    match buckets.iter_mut().find(|(first, _)| *first == byte) {
                        Some((_, bucket)) => bucket.push(arm),
                        None => buckets.push((byte, vec![arm])),
                    }
                }
                let mut cases = Vec::new();
                for (byte, bucket) in buckets {
                    let byte = Literal::byte_character(byte);
                    let tries = self.try_in_order(bucket);
                    cases.push(quote!(Some(#byte) => { #tries }));
                }
                quote! {
                    match byte_at(lx, pos) {
                        #(#cases)*
                        Some(_) | None => None,
                    }
                }
            }
            _ => self.try_in_order(arms),
        };
        Ok(quote!(#prelude #code))
    }

    /// A capturing group: it notes its start, and its end before `next`.
    fn group(
        &mut self,
        group: usize,
        node: &Node,
        next: &Next,
        follow: &Follow,
    ) -> Result<TokenStream, Refusal> {
        let start = self.name("group_start");
        let (low, high) = (number(2 * group), number(2 * group + 1));
        let code = next.code();
        let after = Next::Inline(quote! {
            let caps = {
                let mut caps = caps;
                caps[#low] = #start;
                caps[#high] = pos;
                caps
            };
            #code
        });
        self.open.push(group);
        let inner = self.node(node, &after, follow);
        self.open.pop();
        let inner = inner?;
        Ok(quote! {
            let #start = pos;
            #inner
        })
    }

    /// A back-reference node: either a begin-group back-reference carried on
    /// the frame stack, or a local one-character back-reference.
    fn back_reference_node(
        &mut self,
        group: usize,
        case: Case,
        next: &Next,
    ) -> Result<TokenStream, Refusal> {
        if case == Case::Sensitive {
            if let Some(backref) = self.backref
                && backref.group() == group
            {
                return Ok(Self::begin_back_reference(backref, next));
            }
            if self.one_character.contains(&group) && !self.open.contains(&group) {
                return Ok(self.back_reference(group, next));
            }
        }
        Err(Refusal("a back-reference".to_owned()))
    }

    /// A back-reference to a begin pattern's carried text (`lx.begin_text()` or
    /// `lx.parent_begin_text()`).
    fn begin_back_reference(backref: BeginBackref, next: &Next) -> TokenStream {
        let reader = match backref {
            BeginBackref::Own(_) => format_ident!("begin_text"),
            BeginBackref::Parent(_) => format_ident!("parent_begin_text"),
        };
        let bind = bind_or_fail(&quote!(pos), &format_ident!("matched"));
        let code = next.code();
        quote! {
            let matched = match_bytes(lx, pos, lx.#reader().as_bytes());
            #bind
            #code
        }
    }

    /// A back-reference to a group that took exactly one character.
    fn back_reference(&mut self, group: usize, next: &Next) -> TokenStream {
        let start = self.name("taken_at");
        let low = number(2 * group);
        let (code, fail) = (next.code(), fail());
        quote! {
            let #start = caps[#low];
            if #start == usize::MAX {
                #fail;
            }
            let pos = match (char_at(lx, #start), char_at(lx, pos)) {
                (Some((taken, width)), Some((here, _))) if taken == here => pos + width,
                _ => #fail,
            };
            #code
        }
    }
}
