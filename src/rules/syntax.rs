//! A grammar a caller brings to the rule engine, as a [`Syntax`].

use std::marker::PhantomData;
use std::{any, fmt};

use nishiki_core::__internal::context::{CoreScratch, HasCoreScratch};

use crate::arena::Arena;
use crate::highlighter::{DefaultSyntax, SealedSyntax, lex_line};
use crate::limits::LineReport;
use crate::rules::{Grammar, Lexer, Scratch, Text, start};
use crate::scope::TABLES;
use crate::{Highlighter, State, Syntax, Token};

/// Reusable buffers for [`RuleSyntax`]: core scratch counters plus the rule
/// engine's own buffers.
#[derive(Debug)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(
        unreachable_pub,
        reason = "associated Scratch type of RuleSyntax under nishiki_unstable"
    )
)]
pub struct RuleScratch<G: Grammar> {
    core: CoreScratch,
    buffers: Scratch<G>,
}

impl<G: Grammar> Default for RuleScratch<G> {
    fn default() -> Self {
        Self {
            core: CoreScratch::default(),
            buffers: Scratch::default(),
        }
    }
}

impl<G: Grammar> HasCoreScratch for RuleScratch<G> {
    fn core(&self) -> &CoreScratch {
        &self.core
    }

    fn core_mut(&mut self) -> &mut CoreScratch {
        &mut self.core
    }
}

/// The [`Syntax`] of a [`Highlighter`] that runs grammar `G` on the rule
/// engine.
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub struct RuleSyntax<G>(PhantomData<fn() -> G>);

impl<G> Clone for RuleSyntax<G> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<G> Copy for RuleSyntax<G> {}

impl<G> fmt::Debug for RuleSyntax<G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("RuleSyntax")
            .field(&any::type_name::<G>())
            .finish()
    }
}

impl<G: Grammar> Syntax for RuleSyntax<G> {}

impl<G: Grammar> SealedSyntax for RuleSyntax<G> {
    type Lexer = RuleSyntax<G>;
    type Scratch = RuleScratch<G>;

    fn scope_tables(_: RuleSyntax<G>) -> &'static [&'static [&'static str]] {
        &TABLES
    }

    fn start(_: RuleSyntax<G>, arena: &mut Arena, base: u32) -> u32 {
        start::<G>(arena, base)
    }

    fn line(
        highlighter: &mut Highlighter<RuleSyntax<G>>,
        line: &str,
        state: &mut State,
        out: &mut Vec<Token>,
    ) -> LineReport {
        lex_line(highlighter, line, state, out, |_, cx, text, from| {
            if text.text.is_empty() {
                return from;
            }
            let (parts, scratch) = cx.parts();
            Lexer::new(
                parts,
                Text {
                    bytes: text.text.as_bytes(),
                    start: text.start,
                    anchored: text.embedded,
                    anchored_at_root: text.anchored_at_root,
                },
                from,
                &mut scratch.buffers,
            )
            .run()
            .state()
        })
    }
}

impl<G: Grammar> DefaultSyntax for RuleSyntax<G> {
    fn default_lexer() -> RuleSyntax<G> {
        RuleSyntax(PhantomData)
    }
}

#[cfg(test)]
#[cfg(feature = "lang-toml")]
mod tests;
