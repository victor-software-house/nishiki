//! Embedding rules: the [`Embeds`] contract and the entry points that run a
//! grammar whose rules hand text to embedded languages.

#[cfg(any(feature = "lang-elixir", feature = "lang-lua"))]
use super::CarriedState;
use super::hand_over::{hand_over, settle_deferred};
use super::{Grammar, Lexer, Scratch, Text};
use crate::arena::Arena;
#[cfg(feature = "_halting-embedding")]
use crate::language::Halts;
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
#[cfg(any(feature = "lang-elixir", feature = "lang-lua"))]
use crate::limits::Steps;
use crate::{Language, scratch};

/// A halt without context.
/// The patterns an embedding rule lists after the embedded grammar are one.
pub(crate) type FnHalt = fn(&[u8], usize) -> bool;

/// What text an embedding rule's end halt reads besides the line
/// ([`Embeds::END_TEXT`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EndText {
    /// The line's bytes only, through [`Halt::holds`].
    Own,
    /// The begin text of the embedding rule's parent too, through
    /// [`Embeds::end_holds`].
    /// HAML's filters read it: their end repeats the indent their begin
    /// read.
    /// The engine copies that text once per hand-over, into the grammar's
    /// buffer ([`Embeds::parent_text`]).
    #[cfg_attr(
        not(any(test, feature = "lang-haml")),
        expect(
            dead_code,
            reason = "only HAML reads its parent carried; the engine's test grammar does too"
        )
    )]
    ParentBeginText,
}

/// How a line whose grammar embeds other languages stopped.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Stop {
    /// At the end of the line.
    Line,
    /// Where and why the line stopped for the grammar that embeds it.
    #[cfg(feature = "_halting-embedding")]
    Halted(Stopped),
    /// Where the innermost rule hands the text to the language it embeds.
    Embedding(Embedding),
}

/// Where a line stopped for an embedded language.
/// It contains the cursor, the language and its state (0 before it lexed
/// anything), and the scope stack the language's text sits on.
/// It also contains the carried value of the embedding rule's parent frame,
/// such as the outer rule's begin text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Embedding {
    pub(crate) at: usize,
    /// Whether `\G` contains at `at`: a match ended there on this line.
    /// At the start of a line that goes on inside the rule, it does not.
    pub(crate) anchored: bool,
    pub(crate) language: Language,
    pub(crate) state: u32,
    pub(crate) base: u32,
    pub(crate) parent: u32,
}

/// A grammar whose rules embed other languages
/// ([`CarriedState::Embed`](super::CarriedState::Embed)).
/// It marks where the embedding rule takes the line back.
pub(crate) trait Embeds: Grammar {
    /// The halt of the embedding rule's end and of the patterns it lists before
    /// the embedded grammar.
    type End: Halt;

    /// Whether another grammar embeds this one with halts
    /// ([`lex_embedding_until`]), resuming after its own embedded language
    /// halts too.
    /// `hand_over` then tests the halts at run time so the grammar keeps one
    /// copy.
    /// A second copy kept `resume_at` and `Lexer::resume_embedding` out of
    /// line.
    /// By default, none does, and the test compiles out.
    const HALTS: bool = false;

    /// Halts for `embedding`.
    /// The first is tried before the embedded patterns at each place.
    /// The second stands for the patterns after the embedded grammar, and is
    /// tried where none of the embedded patterns match.
    /// They may read the begin text of the embedding rule's parent.
    fn embed_halts(embedding: &Embedding, arena: &Arena) -> (Self::End, Option<FnHalt>);

    /// The halts for `embedding` by `rule`, the embedding rule.
    /// A grammar whose embedding rules end differently picks its halts here.
    /// By default, [`Embeds::embed_halts`].
    fn embed_halts_for(
        _rule: Self::Rule,
        embedding: &Embedding,
        arena: &Arena,
    ) -> (Self::End, Option<FnHalt>) {
        Self::embed_halts(embedding, arena)
    }

    /// Whether `rule` lists its own patterns after the language it embeds.
    /// Markdown's `php` fence does: it lists PHP's rules after HTML.
    ///
    /// The embedded language then halts where one of the rule's patterns
    /// starts and none of the language's own patterns match.
    /// That halt takes the place of the second halt of
    /// [`Embeds::embed_halts`].
    /// The engine finds the starts once a line, from where the language
    /// first takes the line, by the search its loop makes.
    /// By default, no rule does.
    fn embeds_after_own(_rule: Self::Rule) -> bool {
        false
    }

    /// What text the end halt reads besides the line ([`EndText`]).
    /// By default, the line's bytes only, and nothing is copied.
    const END_TEXT: EndText = EndText::Own;

    /// Whether `end` contains at `p` of `s`.
    /// `parent_text` is the begin text of the embedding rule's parent.
    /// The engine calls this instead of `end` itself only when
    /// [`Embeds::END_TEXT`] is [`EndText::ParentBeginText`].
    ///
    /// The default body only calls `end.holds`.
    /// A default that called an `#[inline]` function made rustc export it
    /// before (see [`Embeds::lex_embedded_until`]).
    fn end_holds(end: &Self::End, _parent_text: &[u8], s: &[u8], p: usize) -> bool {
        end.holds(s, p)
    }

    /// The buffer for the parent's begin text, in what the matchers
    /// keep from line to line ([`Grammar::Kept`]).
    /// A grammar whose end reads that text ([`EndText::ParentBeginText`])
    /// keeps one there, so
    /// a hand-over allocates nothing once the buffer has room.
    /// Every other grammar keeps none.
    fn parent_text(_kept: &mut Self::Kept) -> Option<&mut Vec<u8>> {
        None
    }

    /// Lexes `line` from `state` in `language`, the language the embedding
    /// rule embeds, when the grammar lexes that language its own way.
    /// `rule` is the embedding rule.
    /// It returns where the language halted, at one of `halts`.
    /// None leaves the line to the language's own
    /// [`crate::Language::lex_until`].
    /// Svelte lexes TypeScript and JavaScript with its `$` prefixes added.
    ///
    /// By default, none, and the body names no function.
    /// A default that called `Language::lex_until`, which is `#[inline]`,
    /// made rustc export the functions that it reaches, such as
    /// `Arena::child`.
    /// Each call to an exported function then went through the GOT.
    fn lex_embedded_until(
        _rule: Self::Rule,
        _language: Language,
        _cx: &mut Context<'_>,
        _line: Line<'_>,
        _state: u32,
        _halts: (&dyn Halt, Option<&dyn Halt>),
    ) -> Option<(Finished, Option<Stopped>)> {
        None
    }

    /// Lexes a deferred capture group with `language`
    /// ([`Grammar::defers_nested`]).
    ///
    /// The group is the text from `line.start` to the end of `line.text`, with
    /// no line feed after it.
    /// `line.text` ends where the group ends.
    /// The group's text sits on the stack `base`.
    /// Its tokens must end inside the group.
    /// None leaves the group as its one placeholder token, as the default
    /// does; its body names no function.
    fn lex_nested(
        _language: Language,
        _cx: &mut Context<'_>,
        _line: Line<'_>,
        _base: u32,
    ) -> Option<Finished> {
        None
    }
}

/// Lexes `line` like [`lex`](super::lex), for grammar `G` whose rules embed
/// other languages ([`CarriedState::Embed`](super::CarriedState::Embed)).
/// The engine stops where the innermost rule embeds a language, and that
/// language lexes the text from there.
///
/// The language stops where the halts from [`Embeds::embed_halts`] hold, and
/// the engine goes on from there.
/// The rule's carried value keeps the embedded language's state, and a language
/// that cannot halt lexes the rest of the line.
pub(crate) fn lex_embedding<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
) -> Finished {
    if line.text.is_empty() {
        return Finished::unspent(state);
    }
    let text = Text {
        bytes: line.text.as_bytes(),
        start: line.start,
        anchored: line.embedded,
        anchored_at_root: line.anchored_at_root,
    };
    let (parts, buffers) = cx.parts();
    let (first, embedding) = Lexer::new(parts, text, state, scratch(buffers)).run_embedding();
    let first = settle_deferred(cx, line, scratch, first);
    match embedding {
        Some(embedding) => hand_over::<G>(cx, line, scratch, None, first, embedding).0,
        None => first,
    }
}

/// Lexes `line` like [`lex_embedding`], for grammar `G` that another grammar
/// embeds in turn.
/// The line also halts where `outer` contains while only `G`'s root rule is
/// open, as in [`lex_until`](super::lex_until), and the second value is where.
/// A line with no text from its start leaves the state as it is.
#[cfg(feature = "_halting-embedding")]
pub(crate) fn lex_embedding_until<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    outer: Halts<'_>,
) -> (Finished, Option<Stopped>) {
    if line.text.len() <= line.start {
        return (Finished::unspent(state), None);
    }
    lex_embedding_through(cx, line, state, scratch, outer)
}

/// Lexes `line` like [`lex_embedding_until`], also from the end of a text
/// that is not empty.
/// There only the line feed is left, where an open rule's end, such as a line
/// comment's `\n`, can still match.
/// Blade's PHP resumes there after a Blade rule that ends the line.
#[cfg(feature = "lang-blade")]
pub(crate) fn lex_embedding_until_resuming<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    outer: Halts<'_>,
) -> (Finished, Option<Stopped>) {
    if line.text.is_empty() || line.text.len() < line.start {
        return (Finished::unspent(state), None);
    }
    lex_embedding_through(cx, line, state, scratch, outer)
}

/// The body of [`lex_embedding_until`], for a line it does not skip.
///
/// LLVM then took `settle_deferred` out of line in CoffeeScript and LaTeX.
/// Both effects were measured at one codegen unit.
#[cfg(feature = "_halting-embedding")]
#[expect(
    clippy::inline_always,
    reason = "with `#[inline]`, LLVM split it from `lex_embedding_until`"
)]
#[inline(always)]
fn lex_embedding_through<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    outer: Halts<'_>,
) -> (Finished, Option<Stopped>) {
    let text = Text {
        bytes: line.text.as_bytes(),
        start: line.start,
        anchored: line.embedded,
        anchored_at_root: line.anchored_at_root,
    };
    let (parts, buffers) = cx.parts();
    let (first, stop) = Lexer::new(parts, text, state, scratch(buffers))
        .halting(&outer)
        .run_embedding_halting();
    let first = settle_deferred(cx, line, scratch, first);
    match stop {
        Stop::Line => (first, None),
        Stop::Halted(stopped) => (first, Some(stopped)),
        Stop::Embedding(embedding) => {
            hand_over::<G>(cx, line, scratch, Some(&outer), first, embedding)
        }
    }
}

/// Lexes `line` like [`lex_embedding`], for grammar `G` without the per-step
/// test ([`Grammar::EMBEDS`]).
/// Most lines need none of the embedded languages.
/// The line is lexed without them first.
/// A line that needs them is lexed again with them.
#[cfg(any(feature = "lang-elixir", feature = "lang-lua"))]
#[inline]
pub(crate) fn lex_on_demand<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
) -> Finished {
    if line.text.is_empty() {
        return Finished::unspent(state);
    }
    let text = Text {
        bytes: line.text.as_bytes(),
        start: line.start,
        anchored: line.embedded,
        anchored_at_root: line.anchored_at_root,
    };
    let first = cx.out.len();
    let (parts, buffers) = cx.parts();
    let (finished, embeds) = Lexer::new(parts, text, state, scratch(buffers)).run_on_demand();
    if embeds {
        if G::DEFERS_NESTED
            && let Some(deferrals) = scratch(cx.scratch)
                .deferred()
                .and_then(|slot| slot.as_mut())
        {
            deferrals.groups.clear();
        }
        return lex_again(cx, line, state, scratch, first, finished);
    }
    settle_deferred(cx, line, scratch, finished)
}

/// Lexes `line` again with [`lex_embedding`].
/// The first pass of [`lex_on_demand`] found that it needs its embedded
/// languages.
///
/// A line that ends inside a rule that embeds drops the frames kept for the
/// next line.
/// That line then opens its rules from the state, which notes the rule.
///
/// Its tokens start at `first` in the output.
/// The second pass gets the work the first pass left.
/// The line spends one budget.
#[cfg(any(feature = "lang-elixir", feature = "lang-lua"))]
#[cold]
fn lex_again<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    first: usize,
    finished: Finished,
) -> Finished {
    cx.out.truncate(first);
    let steps = Steps::from_remaining(cx.limits, cx.work_remaining, line.text.len());
    steps.take_back(finished);
    let mut again = Context::new(
        &mut *cx.scratch,
        &mut *cx.arena,
        cx.limits,
        &mut *cx.out,
        &mut *cx.report,
    )
    .with_first_token(cx.first_token)
    .with_work_remaining(steps.remaining(cx.limits));
    let state = lex_embedding::<G>(&mut again, line, state, scratch);
    let state = steps.take_back(state);
    let rule = G::rule_from_code(cx.arena.frame(state).rule);
    if matches!(G::rule_carried_state(rule), CarriedState::Embed(_)) {
        scratch(cx.scratch).forget_resume();
    }
    steps.finish(state)
}
