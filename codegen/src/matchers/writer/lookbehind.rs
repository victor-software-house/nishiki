//! Fixed-width lookbehind, first-match, and scan-skip emission.

use nishiki::unstable::regex::Node;
use proc_macro2::TokenStream;
use quote::quote;

use super::{Next, Predicate, Refusal, Writer, number};
use crate::matchers::{
    exit::{fail, label},
    shape::{Follow, ScanSkip, one_character_set, scan_skip},
};

/// The most runs a lookbehind may spell out.
const LOOKBEHIND_RUNS: usize = 64;

/// What a lookbehind asserts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Polarity {
    /// `(?<!…)`.
    Negative,
    /// `(?<=…)`.
    Positive,
}

impl Writer {
    /// A lookbehind of fixed runs, each read backwards from the position.
    pub(super) fn lookbehind(
        &mut self,
        node: &Node,
        polarity: Polarity,
        next: &Next,
    ) -> Result<TokenStream, Refusal> {
        self.lookbehind = true;
        let alternatives = self.behind(node)?;
        let mut tests = Vec::new();
        for predicates in &alternatives {
            let label = label(&self.name("behind"));
            let last = predicates.len().saturating_sub(1);
            let steps = predicates
                .iter()
                .rev()
                .enumerate()
                .map(|(index, predicate)| {
                    let arm = predicate.arm(&quote!(_));
                    let advance = if index == last { quote!({}) } else { quote!(back = before) };
                    quote! {
                        if back == 0 {
                            break #label false;
                        }
                        let before = prev_boundary(lx, back);
                        match char_at(lx, before) {
                            #arm => #advance,
                            Some(_) | None => break #label false,
                        }
                    }
                });
            let init =
                if last == 0 { quote!(let back = pos;) } else { quote!(let mut back = pos;) };
            tests.push(quote!(#label: { #init #(#steps)* true }));
        }
        let (code, fail) = (next.code(), fail());
        let fails = if polarity == Polarity::Negative { quote!(behind) } else { quote!(!behind) };
        Ok(quote! {
            let behind = #(#tests)||*;
            if #fails {
                #fail;
            }
            #code
        })
    }

    /// The alternatives of a lookbehind, each a fixed run of one-character
    /// tests.
    fn behind(&mut self, node: &Node) -> Result<Vec<Vec<Predicate>>, Refusal> {
        if let Some(predicate) = self.predicate(node) {
            return Ok(vec![vec![predicate]]);
        }
        match node {
            Node::Empty => Ok(vec![Vec::new()]),
            Node::Alternation(nodes) | Node::Folds(nodes) => {
                let mut all = Vec::new();
                for node in nodes {
                    all.extend(self.behind(node)?);
                }
                Ok(all)
            }
            Node::Sequence(nodes) => {
                let mut runs = vec![Vec::new()];
                for node in nodes {
                    runs = joined(&runs, &self.behind(node)?)?;
                }
                Ok(runs)
            }
            Node::Group { node, index: _ } => self.behind(node),
            Node::Repeat {
                node,
                min,
                max: Some(max),
                greediness: _,
            } if min == max => {
                let one = self.behind(node)?;
                let mut runs = vec![Vec::new()];
                for _ in 0..*min {
                    runs = joined(&runs, &one)?;
                }
                Ok(runs)
            }
            Node::Char(_)
            | Node::Any { newline: _ }
            | Node::Class(_)
            | Node::Repeat {
                node: _,
                min: _,
                max: _,
                greediness: _,
            }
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
            | Node::Anchor(_) => Err(Refusal("a lookbehind of varying width".to_owned())),
        }
    }

    /// The code that gives the first match of `node`, as a lookaround or an
    /// atomic group keeps it.
    pub(super) fn first_match(&mut self, node: &Node) -> Result<TokenStream, Refusal> {
        self.node(
            node,
            &Next::Inline(quote!(Some((pos, caps)))),
            &Follow::always(),
        )
    }

    /// Keeps a failed match's scan skip in `skips` when `root` earns one.
    pub(super) fn skip(&mut self, root: &Node, skips: &TokenStream) -> Option<TokenStream> {
        let ScanSkip { run, reach } = scan_skip(root)?;
        let bound = if (one_character_set(run)?.ascii >> b'\n') & 1 == 1 {
            quote!(lx.s.len() + usize::from(lx.nl))
        } else {
            quote!(lx.s.len())
        };
        let reach = number(reach);
        let pred = match self.predicate(run)? {
            Predicate::Class(name) => quote!(#name),
            Predicate::Is(c) => quote!(|c| c == #c),
            Predicate::Any => quote!(|_| true),
            Predicate::NotNewline => quote!(|c| c != '\n'),
        };
        Some(quote! {
            if !lx.over_budget() && let Some(skip) = Skip::probe(lx, p, #reach, #bound, #pred) {
                #skips = skip;
            }
        })
    }
}

/// Each run of `runs` followed by each run of `tails`.
fn joined(
    runs: &[Vec<Predicate>],
    tails: &[Vec<Predicate>],
) -> Result<Vec<Vec<Predicate>>, Refusal> {
    let joined = runs
        .iter()
        .flat_map(|run| {
            tails.iter().map(move |tail| {
                let mut joined = run.clone();
                joined.extend(tail.iter().cloned());
                joined
            })
        })
        .collect::<Vec<_>>();
    if joined.len() > LOOKBEHIND_RUNS {
        return Err(Refusal("a lookbehind with too many runs".to_owned()));
    }
    Ok(joined)
}
