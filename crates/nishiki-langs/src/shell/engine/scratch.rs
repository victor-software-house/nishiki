//! Reusable per-highlighter buffers and lookahead caches for the shell engine.

use std::cell::Cell;

use super::{Frame, Span};
use crate::arena;

/// The answer to a search that scanned ahead for a position.
/// It is kept so that the next search of the same text, from a later
/// position, does not scan again.
#[derive(Clone, Copy, Debug)]
pub(super) struct Find {
    /// Where the search started.
    pub(super) from: usize,
    /// The text the search ran over: its end and whether a line feed follows.
    pub(super) lim: usize,
    pub(super) nl: bool,
    pub(super) answer: Option<usize>,
    pub(super) valid: bool,
}

/// The searches with a lazy `.+?` that scan ahead.
/// Each is answered from the last search with the same test; see
/// [`Lexer::find_from`](super::Lexer::find_from).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Lazy {
    /// The word of a `case`, up to `in`.
    CaseWord,
    /// The variable of a `for`, up to white space and `in`.
    ForVariable,
    /// The index of an array element, up to `]=`.
    ArrayIndex,
}

/// The last search of each [`Lazy`] variant.
#[derive(Debug)]
pub(super) struct Finds {
    case_word: Cell<Find>,
    for_variable: Cell<Find>,
    array_index: Cell<Find>,
}

impl Finds {
    pub(super) fn new() -> Self {
        Self {
            case_word: Cell::new(Find::NONE),
            for_variable: Cell::new(Find::NONE),
            array_index: Cell::new(Find::NONE),
        }
    }

    pub(super) fn of(&self, lazy: Lazy) -> &Cell<Find> {
        match lazy {
            Lazy::CaseWord => &self.case_word,
            Lazy::ForVariable => &self.for_variable,
            Lazy::ArrayIndex => &self.array_index,
        }
    }
}

impl Find {
    const NONE: Self = Self {
        from: 0,
        lim: 0,
        nl: false,
        answer: None,
        valid: false,
    };
}

/// A run of function-name characters: where it starts and ends, and the end
/// of the text it was found in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NameRun {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) lim: usize,
}

/// An answer of [`Lexer::name_run`](super::Lexer::name_run): where it was
/// asked, the end of the text, and the answer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NameAnswer {
    pub(crate) at: usize,
    pub(crate) lim: usize,
    pub(crate) end: Option<usize>,
}

/// Two things that happen while a line is lexed.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flags {
    /// A node limit kept something from being made since the flag was last
    /// cleared.
    pub(super) failed: bool,
    /// A rule closed without advancing.
    /// It keeps its begin scopes for the rest of the line.
    /// The next line takes the rule over with its content scopes put back.
    pub(super) kept: bool,
    /// A node limit denied a rule its own state.
    /// The rule then shares its parent's.
    /// Only then do two open rules share a state at the end of a line.
    /// The frames that [`Lexer::retokenise`](super::Lexer::retokenise) adds
    /// are gone by then.
    pub(super) shared: bool,
}

/// A cached `path`: the stack `node` that a list makes on `base`.
/// The entry contains the address of the list's key.
/// Every list is a static with its own key, so that address names one list.
#[derive(Clone, Copy, Debug)]
pub(super) struct PathEntry {
    pub(super) base: u32,
    pub(super) node: u32,
    pub(super) key: &'static u16,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<Option<PathEntry>>() == 16,
    "Option<PathEntry> must stay 16 bytes via niche optimization"
);

/// The interned scope and state ids of an open rule frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct FrameIds {
    /// Interned scope stack of the rule's begin and end.
    pub(super) name: u32,
    /// Interned scope stack of the rule's content.
    pub(super) content: u32,
    /// The interned state with this rule on top.
    /// A rule that a limit kept out of the arena has its parent's.
    pub(super) state: u32,
}

/// A cached `push_frame`: what opening `code` with `carried` on `parent`
/// made, where the text has the stack `scopes`.
/// A rule opened inside a lexed-again capture has its parent's state but not
/// its parent's stack.
/// Both therefore key it.
#[derive(Clone, Copy, Debug)]
pub(super) struct PushEntry {
    pub(super) parent: u32,
    pub(super) scopes: u32,
    pub(super) code: u16,
    pub(super) carried: u32,
    pub(super) ids: FrameIds,
}

pub(super) const PUSH_ENTRIES: usize = 256;

/// Odd multipliers that spread the parts of a cache key over the slots
/// before they are combined.
/// They are the high bits of the golden ratio (`0x9e3779b9`) and of a
/// `MurmurHash3` finaliser constant (`0x85ebca6b`), and a small prime.
/// Any odd constants keep the caches correct.
/// These only make collisions rarer.
pub(super) const MIX_STATE: usize = 0x9e37;
pub(super) const MIX_SCOPES: usize = 0x85eb;
pub(super) const MIX_CODE: usize = 31;

/// What a highlighter keeps from line to line.
/// Lexing a line then allocates nothing once it has grown, and the hot
/// lookups of the arena are not repeated.
/// It belongs to one arena.
/// Every id it contains names a node that arena made and never removes.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    pub(super) frames: Vec<Frame>,
    pub(super) spans: Vec<Span>,
    pub(super) chain: Vec<(u32, arena::Frame)>,
    pub(super) ends: Vec<usize>,
    pub(super) name: String,
    /// The state the last line ended in, when `frames` still contains its open
    /// rules.
    /// The next line starts from those rules when it continues that state.
    pub(super) resume: Option<u32>,
    /// The path and push caches, filled when the first line is lexed.
    /// A highlighter for another language never pays for them.
    pub(super) paths: Vec<Option<PathEntry>>,
    pub(super) pushes: Vec<Option<PushEntry>>,
}
