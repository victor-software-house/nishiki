//! Embedding entry points for a grammar whose rules hand text to another
//! language.

use super::Lexer;
#[cfg(feature = "_halting-embedding")]
use crate::rules::embed::Stop;
use crate::{
    arena::Arena,
    limits::Finished,
    rules::{CarriedState, Embedding, Grammar},
};

/// Where an embedding line enters the rule engine.
#[derive(Clone, Copy, Debug)]
enum Entry {
    /// At the start of the line, where the `while` rules are tried.
    Start,
    /// Where an embedded language halted, where the rule's own patterns are
    /// tried at the cursor before the text goes back to that language.
    Resume,
}

impl<G: Grammar> Lexer<'_, G> {
    /// Lexes the line like [`Lexer::run`], and returns whether it needs the
    /// languages its rules embed ([`Grammar::EMBEDS_ON_DEMAND`]).
    /// The rule's text is lexed as the rule's own.
    /// It needs them where it starts inside a rule that embeds one, or opens
    /// one. The caller then lexes the line again with [`Lexer::run_embedding`].
    #[cfg(any(feature = "lang-elixir", feature = "lang-lua"))]
    pub(crate) fn run_on_demand(mut self) -> (Finished, bool) {
        self.open();
        self.check_while();
        self.tokenize();
        let embeds = self.yielded.is_some();
        (self.finish(), embeds)
    }

    /// Lexes the line like [`Lexer::run`], but stops where the innermost
    /// rule embeds another language and returns where.
    ///
    /// Its count is given back by then.
    /// So the caller lends what the line has left to the embedded language.
    /// Where that language halts, the caller lends the rest to
    /// [`Lexer::resume_embedding`].
    /// Every part of the line spends one budget.
    pub(crate) fn run_embedding(mut self) -> (Finished, Option<Embedding>) {
        let embedding = self.embed(Entry::Start);
        (self.finish(), embedding)
    }

    /// Goes on with the line where an embedded language halted, like
    /// [`Lexer::run_embedding`].
    ///
    /// The rule's own patterns are tried at the cursor first.
    /// The `while` rules, which only the start of a line tries, are not.
    pub(crate) fn resume_embedding(mut self) -> (Finished, Option<Embedding>) {
        let embedding = self.embed(Entry::Resume);
        (self.finish(), embedding)
    }

    /// Fills `starts` with the places from the cursor where one of the
    /// innermost rule's patterns matches, in order.
    /// They are an embedding rule's own patterns
    /// ([`crate::rules::Embeds::embeds_after_own`]).
    /// Each place is the one the loop's search finds from the place before.
    /// So the patterns are tried as the loop would try them there.
    /// Nothing is emitted.
    pub(crate) fn pattern_starts(mut self, starts: &mut Vec<usize>) -> Finished {
        self.open();
        starts.clear();
        while let Some((at, _, _)) = G::scan(&mut self) {
            starts.push(at);
            if at >= self.s.len() {
                break;
            }
            self.pos = self.char_end(at);
        }
        self.finish()
    }

    /// Lexes the line like [`Lexer::run_embedding`], for a grammar that
    /// another language embeds in turn.
    /// A line that halts ([`Lexer::halting`]) says where.
    #[cfg(feature = "_halting-embedding")]
    pub(crate) fn run_embedding_halting(mut self) -> (Finished, Stop) {
        let embedding = self.embed(Entry::Start);
        let stop = self.stop(embedding);
        (self.finish(), stop)
    }

    /// Goes on with the line like [`Lexer::resume_embedding`], for a grammar
    /// that another language embeds in turn.
    /// A line that halts records where.
    #[cfg(feature = "_halting-embedding")]
    pub(crate) fn resume_embedding_halting(mut self) -> (Finished, Stop) {
        let embedding = self.embed(Entry::Resume);
        let stop = self.stop(embedding);
        (self.finish(), stop)
    }

    /// How a halting line stopped: for `embedding`, where it halted, or at
    /// its end.
    #[cfg(feature = "_halting-embedding")]
    fn stop(&self, embedding: Option<Embedding>) -> Stop {
        match (embedding, self.stopped()) {
            (Some(embedding), _) => Stop::Embedding(embedding),
            (None, Some(stopped)) => Stop::Halted(stopped),
            (None, None) => Stop::Line,
        }
    }

    /// The loop of the embedding entry points.
    /// It returns where the innermost rule hands the text to the language it
    /// embeds.
    ///
    /// At one codegen unit, Ruby kept its count only with it inlined.
    #[expect(
        clippy::inline_always,
        reason = "the halting entry points are a second call site"
    )]
    #[inline(always)]
    fn embed(&mut self, entry: Entry) -> Option<Embedding> {
        self.embedding = true;
        self.open();
        match entry {
            Entry::Start => self.check_while(),
            Entry::Resume => self.host = true,
        }
        self.note_embedding();
        if !G::EMBEDS
            && !self.host
            && let CarriedState::Embed(language) = G::rule_carried_state(self.top().rule)
        {
            self.yield_to(language);
        } else {
            self.tokenize();
        }
        self.yielded.map(|(at, language, anchored)| {
            let top = self.top();
            Embedding {
                at,
                anchored,
                language,
                state: top.carried,
                base: top.resolved.content,
                parent: self
                    .frames
                    .len()
                    .checked_sub(2)
                    .and_then(|i| self.frames.get(i))
                    .map_or(0, |frame| frame.carried),
            }
        })
    }
}

/// The state `state` with its innermost rule's carried value replaced by
/// `carried`.
///
/// The carried value can be the state of the language the rule embeds after a
/// line.
/// The result is `None` when the node limit keeps the new state from being
/// made.
pub(crate) fn with_carried(arena: &mut Arena, state: u32, carried: u32) -> Option<u32> {
    let frame = arena.frame(state);
    arena.push(frame.parent, frame.rule, carried, frame.stack)
}
