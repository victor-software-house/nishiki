//! Quantifier emission: single-character loops, lazy repeats, and group stacks.

use nishiki::unstable::regex::{Greediness, Node};
use proc_macro2::{Ident, Literal, TokenStream};
use quote::quote;

use super::super::chars::Chars;
use super::super::exit::{fail, resolve};
use super::super::shape::{Follow, first_of, one_character_set, unique};
use super::{Next, OneCharacter, Path, Refusal, Writer};
use crate::matchers::shape::Turn;

/// The turn counter of a lazy repeat, and the statement that counts a turn.
/// A repeat with no least and no most turns reads no count, so it has none.
fn counter(min: u32, max: Option<u32>) -> (TokenStream, TokenStream) {
    if min == 0 && max.is_none() {
        (TokenStream::new(), TokenStream::new())
    } else {
        (quote!(let mut count = 0u32;), quote!(count += 1;))
    }
}

/// The code of a repeat's bound: `u32::MAX` when it has none.
fn bound(max: Option<u32>) -> TokenStream {
    max.map_or_else(
        || quote!(u32::MAX),
        |max| {
            let max = Literal::u32_unsuffixed(max);
            quote!(#max)
        },
    )
}

impl Writer {
    /// A repeat, written without recursion per turn.
    ///
    /// - One character a turn loops ([`Writer::repeat_one`]).
    /// - An optional node tries it, then what follows.
    /// - A whole group a turn loops over a closure ([`Writer::repeat_group`]).
    ///
    /// A repeated group with a least of one or more whose turn can match empty
    /// has no generated matcher.
    /// The regex engine counts an empty turn toward the least.
    /// The group loop stops at an empty turn and does not count it.
    pub(super) fn repeat(
        &mut self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        greediness: Greediness,
        next: &Next,
        follow: &Follow,
    ) -> Result<TokenStream, Refusal> {
        if let Some(one) = self.one(node) {
            return Ok(self.repeat_one(node, &one, min, max, greediness, next, follow));
        }
        if max == Some(1) && greediness != Greediness::Possessive {
            let (prelude, next) = self.bind(next);
            let next = Next::Call(next);
            let once = self.node(node, &next, follow)?;
            let skip = next.code();
            let tries = match (greediness, min) {
                (_, 1) => once,
                (Greediness::Lazy, _) => self.try_in_order(vec![skip, once]),
                (Greediness::Greedy | Greediness::Possessive, _) => {
                    self.try_in_order(vec![once, skip])
                }
            };
            return Ok(quote!(#prelude #tries));
        }
        if min > 0 && first_of(node).1 {
            return Err(Refusal(
                "a repeated group whose turn can match empty, with a least of one or more"
                    .to_owned(),
            ));
        }
        self.repeat_group(node, min, max, greediness, next, follow)
    }

    /// A repeat of one character a turn.
    ///
    /// - It loops, and gives back one character at a time.
    /// - A greedy one gives back nothing when what follows must read a
    ///   character the body cannot take. At each given-back position the body
    ///   took that character, so what follows fails there.
    /// - Such a `\s*` or `\s+` calls the lexer's `space_end`, which tests ASCII
    ///   by byte and decodes only above it.
    ///
    /// A loop that takes turns spends the bytes it took when it ends, and a
    /// lazy loop spends each turn's bytes as it takes the turn.
    /// Each turn given back spends one step.
    /// A loop that gives back, or tries the continuation first, checks the
    /// budget on each turn, and stops with no match once the budget is spent.
    #[expect(
        clippy::too_many_arguments,
        reason = "the repeat's own fields, then the continuation and its analysis"
    )]
    fn repeat_one(
        &mut self,
        node: &Node,
        one: &OneCharacter,
        min: u32,
        max: Option<u32>,
        greediness: Greediness,
        next: &Next,
        follow: &Follow,
    ) -> TokenStream {
        let OneCharacter {
            arm,
            read,
            width,
            ascii,
        } = one;
        let limit = bound(max);
        let least = Literal::u32_unsuffixed(min);
        let fail = fail();
        let give_back =
            if *ascii { quote!(end -= 1;) } else { quote!(end = prev_boundary(lx, end);) };
        let take = quote! {
            let start = pos;
            let mut end = pos;
            let mut count = 0u32;
            while count < #limit {
                match #read(lx, end) {
                    #arm => {
                        end += #width;
                        count += 1;
                    }
                    Some(_) | None => break,
                }
            }
            lx.spend(end - start);
        };
        let (set, _) = first_of(node);
        let keeps = match greediness {
            Greediness::Possessive => true,
            Greediness::Greedy => follow.shuns(&set),
            Greediness::Lazy => false,
        };
        let space = min <= 1
            && max.is_none()
            && one_character_set(node).is_some_and(|set| set.same(&Chars::space()));
        if keeps && space {
            let code = next.code();
            let short = (min > 0).then(|| quote!(if end == start { #fail; }));
            return quote! {
                let start = pos;
                let end = lx.space_end(pos);
                lx.spend(end - start);
                #short
                let pos = end;
                #code
            };
        }
        if keeps {
            let code = next.code();
            let short = (min > 0).then(|| quote!(if count < #least { #fail; }));
            return quote! {
                #take
                #short
                let pos = end;
                #code
            };
        }
        let (prelude, next) = self.bind(next);
        match greediness {
            Greediness::Greedy | Greediness::Possessive => {
                let short = (min > 0).then(|| quote!(if count < #least { break None; }));
                quote! {
                    #prelude
                    #take
                    loop {
                        if lx.over_budget() {
                            break None;
                        }
                        #short
                        if let matched @ Some(_) = #next(end, caps) {
                            break matched;
                        }
                        if count == #least {
                            break None;
                        }
                        #give_back
                        count -= 1;
                        lx.spend(1);
                    }
                }
            }
            Greediness::Lazy => Self::lazy_one(one, min, max, &prelude, &next),
        }
    }

    /// A lazy repeat of one character a turn: it tries what follows first,
    /// then takes one more character.
    fn lazy_one(
        one: &OneCharacter,
        min: u32,
        max: Option<u32>,
        prelude: &TokenStream,
        next: &Ident,
    ) -> TokenStream {
        let OneCharacter {
            arm, read, width, ..
        } = one;
        let least = Literal::u32_unsuffixed(min);
        let tried = quote! {
            if let matched @ Some(_) = #next(end, caps) {
                break matched;
            }
        };
        let tried = if min == 0 { tried } else { quote!(if count >= #least { #tried }) };
        let at_most = max.map(|max| {
            let max = Literal::u32_unsuffixed(max);
            quote!(if count >= #max { break None; })
        });
        let (counter, tick) = counter(min, max);
        quote! {
            #prelude
            let mut end = pos;
            #counter
            loop {
                if lx.over_budget() {
                    break None;
                }
                #tried
                #at_most
                match #read(lx, end) {
                    #arm => {
                        end += #width;
                        #tick
                        lx.spend(#width);
                    }
                    Some(_) | None => break None,
                }
            }
        }
    }

    /// A repeat of a whole node a turn, over a closure that matches one turn.
    ///
    /// - A possessive repeat keeps each turn's first match.
    /// - Any other repeat keeps each turn's first match only when [`unique`]
    ///   proves no other match of the turn can succeed. A greedy one gives
    ///   turns back from an explicit stack, unless what follows must read a
    ///   character the body cannot start with.
    /// - Otherwise the pattern has no generated matcher.
    fn repeat_group(
        &mut self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        greediness: Greediness,
        next: &Next,
        follow: &Follow,
    ) -> Result<TokenStream, Refusal> {
        let (set, empty) = first_of(node);
        let limit = bound(max);
        let least = Literal::u32_unsuffixed(min);
        let (caps, found) = (self.caps(), self.found());
        let turn = self.name("turn");
        let once = resolve(self.first_match(node)?, None);
        let step = quote!(let #turn = |pos: usize, caps: #caps| -> #found { #once };);
        let take = quote! {
            let (mut end, mut ecaps) = (pos, caps);
            let mut count = 0u32;
            while count < #limit {
                match #turn(end, ecaps) {
                    Some((turn_end, turn_caps)) if turn_end != end => {
                        end = turn_end;
                        ecaps = turn_caps;
                        count += 1;
                    }
                    Some(_) | None => break,
                }
            }
            lx.spend(end - pos);
        };
        let fail = fail();
        let short = (min > 0).then(|| quote!(if count < #least { #fail; }));
        if greediness == Greediness::Possessive {
            self.path = self.path.max_with(Path::Loop);
            let code = next.code();
            return Ok(quote! {
                #step
                #take
                #short
                let (pos, caps) = (end, ecaps);
                #code
            });
        }
        if !follow.always
            && !unique(
                node,
                &follow.after_turn(&set, if empty { Turn::MayBeEmpty } else { Turn::Reads }),
            )
        {
            return Err(Refusal(
                "a repeated group whose turn can match more than one way".to_owned(),
            ));
        }
        let (prelude, next) = self.bind(next);
        Ok(match greediness {
            Greediness::Lazy => {
                self.path = self.path.max_with(Path::Loop);
                let tried = quote! {
                    if let matched @ Some(_) = #next(end, ecaps) {
                        break matched;
                    }
                };
                let tried = if min == 0 { tried } else { quote!(if count >= #least { #tried }) };
                let at_most = max.map(|max| {
                    let max = Literal::u32_unsuffixed(max);
                    quote!(if count >= #max { break None; })
                });
                let (counter, tick) = counter(min, max);
                quote! {
                    #prelude
                    #step
                    let (mut end, mut ecaps) = (pos, caps);
                    #counter
                    loop {
                        if lx.over_budget() {
                            break None;
                        }
                        #tried
                        #at_most
                        match #turn(end, ecaps) {
                            Some((turn_end, turn_caps)) if turn_end != end => {
                                lx.spend(turn_end - end);
                                end = turn_end;
                                ecaps = turn_caps;
                                #tick
                            }
                            Some(_) | None => break None,
                        }
                    }
                }
            }
            Greediness::Greedy | Greediness::Possessive
                if follow.always || (!empty && follow.shuns(&set)) =>
            {
                self.path = self.path.max_with(Path::Loop);
                quote! {
                    #prelude
                    #step
                    #take
                    #short
                    #next(end, ecaps)
                }
            }
            Greediness::Greedy | Greediness::Possessive => {
                self.path = Path::Stack;
                Self::stack_turns(&step, &turn, &caps, min, max, &prelude, &next)
            }
        })
    }

    /// A greedy repeat of a whole node a turn that gives turns back from an
    /// explicit stack.
    fn stack_turns(
        step: &TokenStream,
        turn: &Ident,
        groups: &TokenStream,
        min: u32,
        max: Option<u32>,
        prelude: &TokenStream,
        next: &Ident,
    ) -> TokenStream {
        let limit = bound(max);
        let least = Literal::u32_unsuffixed(min);
        let short = (min > 0).then(|| quote!(if count < #least { break None; }));
        quote! {
            #prelude
            #step
            let mut turns: Vec<(usize, #groups)> = Vec::new();
            let (mut end, mut ecaps) = (pos, caps);
            let mut count = 0u32;
            while count < #limit {
                match #turn(end, ecaps) {
                    Some((turn_end, turn_caps)) if turn_end != end => {
                        turns.push((end, ecaps));
                        end = turn_end;
                        ecaps = turn_caps;
                        count += 1;
                    }
                    Some(_) | None => break,
                }
            }
            lx.spend(end - pos);
            loop {
                if lx.over_budget() {
                    break None;
                }
                #short
                if let matched @ Some(_) = #next(end, ecaps) {
                    break matched;
                }
                match turns.pop() {
                    Some((turn_end, turn_caps)) => {
                        end = turn_end;
                        ecaps = turn_caps;
                        count -= 1;
                        lx.spend(1);
                    }
                    None => break None,
                }
            }
        }
    }
}
