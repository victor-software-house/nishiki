//! Reusable per-highlighter buffers, open rule frames, and lookup caches for
//! the rule engine.

#[cfg(feature = "_embedding")]
use std::mem;

use super::Lexer;
#[cfg(feature = "_embedding")]
use crate::rules::{Embedding, Embeds};
#[cfg(feature = "_embedding")]
use crate::{Language, Token};
use crate::{
    arena::Frame as ArenaFrame,
    rules::{Grammar, Span},
};

/// Interned scope stacks and arena state resolved for an open rule frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct FrameResolved {
    /// Interned scope stack of the rule's begin and end.
    pub(super) name: u32,
    /// Interned scope stack of the rule's content.
    pub(super) content: u32,
    /// The interned state with this rule on top. A rule that a limit kept
    /// out of the arena has its parent's.
    pub(super) state: u32,
}

/// An open rule.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame<G: Grammar> {
    pub(super) rule: G::Rule,
    /// Where the rule opened in this line; `None` for a rule that an earlier
    /// line opened.
    pub(super) enter: Option<usize>,
    /// The `\G` position when the rule opened.
    pub(super) anchor: Option<usize>,
    pub(super) resolved: FrameResolved,
    /// What the rule carries: the interned text its end pattern repeats.
    pub(super) carried: u32,
    /// The index of the next frame above with a `while` pattern.
    /// It is 0 when there is none, and the root's names the first.
    /// Only a grammar with [`Grammar::WHILES`] links them, at the end of a
    /// line. An index fits in a `u32`, because frames outnumber arena states
    /// only by the few kept or shared ones.
    pub(super) next_while: u32,
}

/// A cached `path`: the stack `node` that a list makes on `base`.
///
/// The slot comes from the list's key ([`Keyed`](crate::scope::Keyed)), not its
/// address.
/// A change to another language's tables then cannot move it, and the entry
/// contains the address of the list's key.
/// Every list is a static with its own key, so that address names one list.
/// A thin reference keeps the entry at 16 bytes.
#[derive(Clone, Copy, Debug)]
pub(super) struct PathEntry {
    pub(super) base: u32,
    pub(super) node: u32,
    pub(super) key: &'static u16,
}

/// A cached `push_frame`: what opening `code` with `carried` on `parent`,
/// whose text has the stack `scopes`, made. A rule opened inside a lexed-again
/// capture has its parent's state but not its parent's stack, so both key it.
#[derive(Clone, Copy, Debug)]
pub(super) struct PushEntry {
    pub(super) parent: u32,
    pub(super) scopes: u32,
    pub(super) code: u16,
    pub(super) carried: u32,
    pub(super) resolved: FrameResolved,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<Option<PathEntry>>() == 16,
    "Option<PathEntry> must stay 16 bytes via niche optimization"
);
pub(super) const PUSH_ENTRIES: usize = 256;

/// Two things that happen while a line is lexed.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flags {
    /// A node limit kept something from being made since the flag was last
    /// cleared.
    pub(super) failed: bool,
    /// A rule closed without advancing, which keeps its begin scopes for the
    /// rest of the line.
    /// The next line takes the rule over with its content scopes put back.
    pub(super) kept: bool,
    /// A node limit denied a rule its own state, so it shares its parent's.
    /// Only then do two open rules share a state at the end of a line.
    /// The frames that [`super::Lexer::retokenise`] adds are gone by then.
    pub(super) shared: bool,
}

/// What a highlighter keeps from line to line.
///
/// Lexing a line then allocates nothing once it has grown, and the hot
/// lookups of the arena are not repeated.
/// It belongs to one arena: every id it contains names a node that arena made
/// and never removes.
#[derive(Debug)]
pub(crate) struct Scratch<G: Grammar> {
    pub(super) frames: Vec<Frame<G>>,
    pub(super) spans: Vec<Span<G>>,
    /// The spans being emitted that later spans of their match lie inside:
    /// where each ends and its stack, the innermost last.
    pub(super) open_spans: Vec<(usize, u32)>,
    /// The capture groups of the last match, kept clear between lines.
    pub(super) captures: Vec<Option<(usize, usize)>>,
    /// The capture groups of the matches whose nested groups are being
    /// lexed, one after another, the outermost first.
    pub(super) saved_captures: Vec<Option<(usize, usize)>>,
    pub(super) chain: Vec<(u32, ArenaFrame)>,
    /// The text of a scope name made from source text.
    pub(super) name: String,
    /// The state the last line ended in and the open rules of it.
    /// The next line starts from them when it continues that state.
    ///
    /// The two frame buffers trade places at such a line.
    /// So a line that starts afresh takes the larger one, and lexing a
    /// document again allocates nothing.
    pub(super) resume: Option<u32>,
    pub(super) resume_frames: Vec<Frame<G>>,
    pub(super) paths: Vec<Option<PathEntry>>,
    pub(super) pushes: Vec<Option<PushEntry>>,
    pub(super) empty_frame: Frame<G>,
    /// What the matchers kept from the last line ([`Grammar::Kept`]).
    pub(super) kept: G::Kept,
}

/// A line's capture groups that another language lexes again, and the
/// buffer their tokens go through.
/// The lexer notes each group as it emits the group's placeholder token.
/// The engine lexes them where the line hands control back.
/// Only a grammar that defers groups keeps one ([`Grammar::deferred`]).
#[cfg(feature = "_embedding")]
#[derive(Debug, Default)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub struct Deferrals {
    /// The groups, in the order their placeholders went out.
    pub(crate) groups: Vec<Deferred>,
    /// The tokens a group's language emits, before they take its
    /// placeholder's place.
    pub(crate) tokens: Vec<Token>,
}

/// State of an embedding rule opened inside a retokenised capture group,
/// settled through [`hand_over`](crate::rules::hand_over) after the outer
/// pass finishes.
#[cfg(feature = "_embedding")]
#[derive(Clone, Copy, Debug)]
pub(crate) struct DeferredEmbed {
    pub(crate) state: u32,
    pub(crate) embedding: Embedding,
}

/// A capture group that `language` lexes again.
/// `token` is the index of its placeholder token in the output.
/// Its text is `from..to`, on the stack `base`.
#[cfg(feature = "_embedding")]
#[derive(Debug)]
pub(crate) struct Deferred {
    pub(crate) language: Language,
    pub(crate) token: usize,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) base: u32,
    pub(crate) embedded: Option<DeferredEmbed>,
}

/// Saved resume state and frames taken from a [`Scratch`] across a nested
/// `hand_over` pass.
#[cfg(feature = "_embedding")]
#[derive(Debug)]
pub(crate) struct SavedResume<G: Grammar> {
    state: Option<u32>,
    frames: Vec<Frame<G>>,
}

impl<G: Grammar> Scratch<G> {
    /// The deferred capture groups the last run left, for a grammar that
    /// keeps them ([`Grammar::deferred_kept`]).
    #[cfg(feature = "_embedding")]
    pub(crate) fn deferred(&mut self) -> Option<&mut Option<Box<Deferrals>>> {
        G::deferred_kept(&mut self.kept)
    }

    /// The buffer for an embedding rule's parent begin text, for a
    /// grammar that keeps one ([`Embeds::parent_text`]).
    #[cfg(feature = "_embedding")]
    pub(crate) fn parent_text(&mut self) -> Option<&mut Vec<u8>>
    where
        G: Embeds,
    {
        G::parent_text(&mut self.kept)
    }

    /// Moves the frames kept for `from` to `to`, a state that differs from it
    /// only in the top frame's carried value, which becomes `carried`.
    /// Where the node limit kept `to` out of the arena, `to` is `from` with
    /// its old carried value, and the frames stay as they are.
    #[cfg(feature = "_embedding")]
    pub(crate) fn move_resume(&mut self, from: u32, to: u32, carried: u32) {
        if from != to
            && self.resume == Some(from)
            && let Some(top) = self.resume_frames.last_mut()
            && top.resolved.state == from
        {
            top.resolved.state = to;
            top.carried = carried;
            self.resume = Some(to);
        }
    }

    /// Drops the frames kept for the next line.
    /// That line then opens its rules from its state.
    #[cfg(feature = "_embedding")]
    pub(crate) fn forget_resume(&mut self) {
        self.resume = None;
    }

    /// Takes the outer line's saved resume state and frames so a nested
    /// `hand_over` pass cannot overwrite them.
    #[cfg(feature = "_embedding")]
    #[cold]
    pub(crate) fn take_resume(&mut self) -> SavedResume<G> {
        SavedResume {
            state: self.resume.take(),
            frames: mem::take(&mut self.resume_frames),
        }
    }

    /// Restores the resume state and frames saved by [`Self::take_resume`].
    #[cfg(feature = "_embedding")]
    #[cold]
    pub(crate) fn restore_resume(&mut self, saved: SavedResume<G>) {
        self.resume = saved.state;
        self.resume_frames = saved.frames;
    }

    /// Clears where the kept frames opened, at the end of a line that handed
    /// its text to an embedded language.
    /// The next line's frames opened on an earlier line.
    #[cfg(feature = "_embedding")]
    #[cold]
    pub(crate) fn forget_enters(&mut self) {
        for frame in &mut self.resume_frames {
            frame.enter = None;
        }
    }

    /// Sets what the next line's matchers start from ([`Grammar::Kept`]).
    /// Batch's matchers find there whether a Markdown fence embeds it.
    #[cfg(feature = "lang-bat")]
    pub(crate) fn set_kept(&mut self, kept: G::Kept) {
        self.kept = kept;
    }
}

impl<G: Grammar> Default for Scratch<G> {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            spans: Vec::new(),
            open_spans: Vec::new(),
            captures: Vec::new(),
            saved_captures: Vec::new(),
            chain: Vec::new(),
            name: String::new(),
            resume: None,
            resume_frames: Vec::new(),
            paths: Vec::new(),
            pushes: Vec::new(),
            empty_frame: Lexer::<G>::EMPTY_FRAME,
            kept: G::Kept::default(),
        }
    }
}
