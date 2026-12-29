//! The [`Grammar`] trait and the types its methods return and accept.
//!
//! Each language on the rule engine implements [`Grammar`] for its rules,
//! patterns, scopes and matchers.

use std::fmt::Debug;

#[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
use super::BlankRuns;
#[cfg(feature = "_embedding")]
use super::Deferrals;
use super::Lexer;
#[cfg(feature = "_embedding")]
use crate::arena::Arena;
use crate::{
    Language,
    scope::{Scope, Scopes},
};

/// One language's grammar: its rules and patterns, by type, and the
/// hand-written matchers that decide where each pattern matches.
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub trait Grammar: Sized + Copy + Debug + 'static {
    /// A scope name of the grammar.
    type Scope: Copy + Debug + 'static;
    /// The empty list of the grammar's scopes.
    const NO_SCOPES: Scopes<Self::Scope>;
    /// A rule of the grammar that can be open at the end of a line.
    type Rule: Copy + Debug + PartialEq + 'static;
    /// One regular expression of the grammar.
    type Pattern: Copy + Debug + 'static;
    /// What a capture group contains that the grammar tokenizes with patterns
    /// of its own.
    type Nested: Copy + Debug + 'static;
    /// What the language's matchers remember about the line being lexed.
    type Extra: Default;
    /// What the matchers keep from one line to the next, such as a buffer
    /// whose capacity is worth keeping. The highlighter's scratch contains it,
    /// so it is `Send` and `Sync` as the highlighter is.
    type Kept: Default + Debug + Send + Sync;

    /// The language's name, for diagnostics.
    const NAME: &'static str;
    /// The rule that is open at the start of a document.
    const ROOT: Self::Rule;
    /// One more than the highest capture group a pattern of the grammar
    /// records. The groups are cleared before a pattern is tried after one
    /// that recorded some, so a grammar with few keeps that cheap.
    const GROUPS: usize = 12;
    /// Whether a begin match that takes the line feed leaves `\G` at the
    /// start of the next line, as vscode-textmate does.
    const CAPTURED_EOL: bool = false;
    /// Whether a pattern of the grammar reads `\A`, so that the state at the
    /// start of a document marks its first line.
    const MARKS_FIRST_LINE: bool = false;
    /// The scope that names a whole document, such as `source.python`.
    const SOURCE: Scope;
    /// Whether a matcher's span can lie inside one it recorded before for
    /// the same match.
    /// Such a span takes that span's scopes too, as nested capture groups do.
    /// Off, every span sits directly under the match.
    const NESTED_SPANS: bool = false;
    /// The longest begin text that the name of a rule with a delimiter
    /// repeats. A longer one leaves the delimiter out of the name.
    /// The begin pattern takes it in another group than the one the name
    /// reads.
    /// C++'s raw strings do this with a delimiter of more than 16 bytes.
    const LONGEST_NAMED_DELIMITER: usize = usize::MAX;
    /// Whether this grammar's matchers record language-specific limit hits
    /// through [`Lexer::record_limit`].
    const TRACKS_LIMIT_HITS: bool = false;

    /// The scope in the crate's shared numbering, or the name it makes
    /// from a capture group's text.
    fn scope(scope: Self::Scope) -> ScopeName;
    /// The matchers' memory for a line, given what the last line kept.
    fn extra(kept: Self::Kept) -> Self::Extra {
        drop(kept);
        Self::Extra::default()
    }
    /// What a line's memory leaves for the next line.
    fn keep(extra: Self::Extra) -> Self::Kept {
        drop(extra);
        Self::Kept::default()
    }
    /// The rule as a frame stores it.
    fn rule_code(rule: Self::Rule) -> u16;
    /// The rule a frame's code names; [`Grammar::ROOT`] for a code that is
    /// not the language's.
    fn rule_from_code(code: u16) -> Self::Rule;
    /// The scopes of a rule's begin and end text and everything between.
    fn rule_name(rule: Self::Rule) -> Scopes<Self::Scope>;
    /// The scopes of what lies between a rule's begin and end text.
    fn rule_content(rule: Self::Rule) -> Scopes<Self::Scope>;
    /// The `while` pattern of a rule that has one: the rule stays open on a
    /// later line only when the pattern matches at its start.
    fn rule_while(_rule: Self::Rule) -> Option<Self::Pattern> {
        None
    }
    /// Whether a rule of the grammar has a `while` pattern
    /// ([`Grammar::rule_while`]).
    /// The engine then keeps the indices of the open ones between lines.
    /// A line that continues the last tries only those frames, and without the
    /// flag it visits every frame.
    /// The flag only saves work: the tokens are the same either way.
    const WHILES: bool = false;
    /// What the scan does with the rest of a space and tab run where no
    /// pattern matched at its first byte ([`BlankRuns`]).
    #[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
    const BLANK_RUNS: BlankRuns = BlankRuns::Skip;
    /// Whether `pattern` takes exactly one blank and then requires a character
    /// that is not a blank.
    /// A [`BlankRuns::ToLast`] grammar tries these patterns at the last blank
    /// of a run.
    /// Its generator writes them from `oracle/rule-grammar.ts`'s
    /// `takesOneBlank`.
    #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
    fn takes_one_blank(_pattern: Self::Pattern) -> bool {
        false
    }
    /// Whether the loop checks each step if the innermost rule embeds another
    /// language ([`CarriedState::Embed`]). Embedding rules hand off the line
    /// when opened, without this test. It serves grammars returning to such a
    /// rule mid-line. Ruby needs it: an interpolation can close in a heredoc,
    /// and an escape resumes it.
    const EMBEDS: bool = false;
    /// Whether the grammar lexes each line without its embedded languages first
    /// (`lex_on_demand`). Such a grammar has no per-step test.
    /// A line that starts inside a rule that embeds is noted where the rules
    /// are opened from the state, not on every line.
    #[cfg(feature = "_embedding")]
    const EMBEDS_ON_DEMAND: bool = false;
    /// What a rule carries from line to line.
    fn rule_carried_state(_rule: Self::Rule) -> CarriedState {
        CarriedState::None
    }
    /// The prefix of a content scope that ends in the rule's begin text,
    /// for a rule whose content scope is named by it.
    fn rule_content_delimiter(_rule: Self::Rule) -> Option<&'static str> {
        None
    }
    /// The prefix of a name scope that ends in the rule's begin text.
    ///
    /// It is for a rule whose name repeats the begin capture group it carries.
    /// Its [`Grammar::rule_name`] then leaves that scope out.
    /// The next line rebuilds the name from the begin text, as it has no
    /// groups.
    fn rule_name_delimiter(_rule: Self::Rule) -> Option<&'static str> {
        None
    }
    /// The text after the begin text in that name scope, such as `.svelte`
    /// in `meta.lang.$3.svelte`; none by default.
    fn rule_name_suffix(_rule: Self::Rule) -> &'static str {
        ""
    }
    /// The name scopes that come after that name scope, such as
    /// `meta.special.start.svelte` in
    /// `meta.special.$3.svelte meta.special.start.svelte`; none by default.
    /// Only a rule with a [`Grammar::rule_name_delimiter`] reads them.
    fn rule_name_after(_rule: Self::Rule) -> Scopes<Self::Scope> {
        Self::NO_SCOPES
    }
    /// Where a rule that embeds a language ([`CarriedState::Embed`]) starts it.
    ///
    /// It is the function that gives the language's state at one of its
    /// grammar's rules other than the root.
    /// An `include` of `source.ts#object-literal` does this.
    /// None, the default, starts the language at its root.
    #[cfg(feature = "_embedding")]
    fn embed_start(_rule: Self::Rule) -> Option<fn(&mut Arena, u32) -> u32> {
        None
    }
    /// What `pattern` does when it matches.
    fn pattern_act(pattern: Self::Pattern) -> Act<Self>;
    /// The scopes of the capture groups of `pattern`, and the groups the
    /// grammar tokenizes with patterns of their own.
    fn pattern_captures(pattern: Self::Pattern) -> Captures<Self>;
    /// Both answers about `pattern` that the engine needs for each match; a
    /// grammar whose table contains them together answers with one lookup.
    fn pattern_definition(pattern: Self::Pattern) -> (Act<Self>, Captures<Self>) {
        (Self::pattern_act(pattern), Self::pattern_captures(pattern))
    }
    /// The first pattern of the innermost rule that matches at or after the
    /// cursor, with where its match starts and ends. At the first place where
    /// `Lexer::root_halts` contains it calls `Lexer::halt_here` and returns
    /// `None`. A language that keeps the candidate tables of `Tabled` calls
    /// `table_scan`.
    fn scan(lexer: &mut Lexer<'_, Self>) -> Option<(usize, Self::Pattern, usize)>;
    /// Whether `pattern` matches at `p`, and where it ends.
    fn matcher(lexer: &mut Lexer<'_, Self>, pattern: Self::Pattern, p: usize) -> Option<usize>;
    /// Emits the tokens of the capture group text `from..to` that sits under
    /// the stack `base`, and leaves the cursor at `to`.
    fn tokenize_nested(
        lexer: &mut Lexer<'_, Self>,
        nested: Self::Nested,
        from: usize,
        to: usize,
        base: u32,
    );
    /// Whether some rules open on another stack than the innermost rule's
    /// text ([`Grammar::begin_stack`]).
    const BEGIN_STACKS: bool = false;

    /// The stack `rule` opens on, when it is not the innermost rule's text.
    ///
    /// Svelte's template body, injected into the Markdown of an `@component`
    /// comment, opens on the stack Markdown reached.
    /// Read where a rule opens and where the frames are rebuilt from a state,
    /// so both name it alike.
    /// Read only where [`Grammar::BEGIN_STACKS`] holds.
    fn begin_stack(_lexer: &Lexer<'_, Self>, _rule: Self::Rule) -> Option<u32> {
        None
    }

    /// Whether the grammar keeps a fact about its open rules in its
    /// [`Grammar::Extra`], for the next line to read before it lexes.
    /// The fact is redone only where the open rules changed, as the links of
    /// the `while` rules are.
    const WATCHES_FRAMES: bool = false;

    /// Redoes the fact after the open rules came from the line's state, not
    /// from the frames the last line kept.
    /// Read only where [`Grammar::WATCHES_FRAMES`] holds.
    fn frames_opened(_lexer: &mut Lexer<'_, Self>) {}

    /// Updates the fact at the end of a line whose frames the next line
    /// keeps.
    /// The frames from `low` up opened on this line; any above those still
    /// open closed.
    /// Read only where [`Grammar::WATCHES_FRAMES`] holds.
    fn frames_settled(_lexer: &mut Lexer<'_, Self>, _low: usize) {}

    /// Whether the halts of the language that embeds the grammar can hold
    /// below its root, through `Halt::deep`.
    /// Blade's injection applies inside the PHP (Hypertext Preprocessor) code
    /// of an echo at every depth, even inside a string.
    ///
    /// A grammar that sets it keeps in its [`Grammar::Extra`] whether an open
    /// rule shuts the deep halt out.
    /// It also sets [`Grammar::WATCHES_FRAMES`] to redo that fact where the
    /// open rules come from the line's state.
    const DEPTH_HALTS: bool = false;

    /// Updates the fact after a rule opened.
    /// Read only where [`Grammar::DEPTH_HALTS`] holds.
    fn frame_pushed(_lexer: &mut Lexer<'_, Self>) {}

    /// Updates the fact after rules closed.
    /// Read only where [`Grammar::DEPTH_HALTS`] holds.
    fn frames_popped(_lexer: &mut Lexer<'_, Self>) {}

    /// Whether the deep halt contains with the rules open now: no open rule
    /// shuts it out.
    /// Read only where [`Grammar::DEPTH_HALTS`] holds.
    #[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
    fn deep_halts_open(_lexer: &Lexer<'_, Self>) -> bool {
        false
    }

    /// Whether another language lexes some capture groups of the grammar
    /// again, as `TextMate` does for a group whose patterns include another
    /// grammar ([`Grammar::defers_nested`]).
    /// Only a grammar that embeds languages (`Embeds`) sets it.
    #[cfg(feature = "_embedding")]
    const DEFERS_NESTED: bool = false;
    /// The language that lexes the `nested` capture groups again, if one
    /// does.
    /// The engine then emits such a group as one placeholder token and
    /// defers it.
    /// Where the line hands control back, `Embeds::lex_nested` lexes it in
    /// place of the placeholder.
    /// It is read only where [`Grammar::DEFERS_NESTED`] is set.
    #[cfg(feature = "_embedding")]
    fn defers_nested(_nested: Self::Nested) -> Option<Language> {
        None
    }
    /// Where the line being lexed notes its deferred capture groups, in the
    /// matchers' memory ([`Grammar::Extra`]).
    /// A grammar with [`Grammar::DEFERS_NESTED`] keeps the slot there and in
    /// [`Grammar::Kept`], which [`Grammar::extra`] and [`Grammar::keep`]
    /// pass between them.
    /// Every other grammar keeps none, so its scratch carries nothing of it.
    #[cfg(feature = "_embedding")]
    fn deferred(_extra: &mut Self::Extra) -> Option<&mut Option<Box<Deferrals>>> {
        None
    }
    /// The same slot after the run, in what the line keeps
    /// ([`Grammar::Kept`]), where the engine lexes the groups.
    #[cfg(feature = "_embedding")]
    fn deferred_kept(_kept: &mut Self::Kept) -> Option<&mut Option<Box<Deferrals>>> {
        None
    }
    /// Whether the scan asks [`Grammar::next_place`] where to go on after a
    /// place where no pattern matched.
    /// Off, it goes on at the next character.
    #[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
    const SKIPS_PLACES: bool = false;
    /// Where the scan goes on after no pattern matched at `p`, which contains a
    /// byte of the text, when [`Grammar::SKIPS_PLACES`] is on.
    /// The grammar skips only places where it is certain no pattern matches.
    #[cfg(any(nishiki_unstable, feature = "_rule-tables"))]
    fn next_place(lexer: &Lexer<'_, Self>, p: usize) -> usize {
        lexer.char_end(p)
    }
    /// Whether no pattern of `rule` can match in `text`, so that lexing a
    /// span again with it can be skipped.
    fn skip_retok(_rule: Self::Rule, _text: &[u8]) -> bool {
        false
    }
    /// How a `DynName` or a [`ScopeName::Capture`] with `prefix` spells
    /// the text it reads: as written, unless the grammar lowers it, as CSS's
    /// units do with `${2:/downcase}`. Asked only where a dynamic name is
    /// built, so that `Span` stays its size.
    #[must_use]
    fn dyn_name_case(_prefix: &'static str) -> NameCase {
        NameCase::AsWritten
    }
}

/// The scopes of a pattern's capture groups by group number, and the groups
/// that the grammar tokenizes with patterns of their own.
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub type Captures<G> = (
    &'static [(u8, Scopes<<G as Grammar>::Scope>)],
    &'static [(u8, <G as Grammar>::Nested)],
);

/// What a rule carries from line to line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub enum CarriedState {
    /// Nothing.
    None,
    /// The text of a begin capture group, which the end pattern repeats.
    Backref(u8),
    /// The state of `Language`, whose grammar the rule's patterns include.
    ///
    /// A rule that embeds another language keeps that language's state.
    /// The lexer hands the text to it (see `Lexer::run_embedding`).
    Embed(Language),
}

/// A 16-byte `CarriedState`, with a start function in it, cost Ruby 0.3% at one
/// codegen unit.
const _: () = assert!(
    size_of::<CarriedState>() <= 2,
    "CarriedState must stay at most 2 bytes"
);

/// A scope whose name ends in text of the line, such as the digits of `2>`:
/// the scope is `prefix`, the text `start..end` spelled as
/// [`Grammar::dyn_name_case`] sets, and `suffix`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DynName {
    pub(crate) prefix: &'static str,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) suffix: &'static str,
}

/// How a scope name spells the text it is built from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub enum NameCase {
    /// As the line writes it, as `$1` does.
    AsWritten,
    /// Lowered, as `${1:/downcase}` does with JavaScript's `toLowerCase`:
    /// the Kelvin sign is `k`, but `ſ` and the ligatures stay.
    /// The text lowers into the name's buffer one character at a time, with
    /// no allocation.
    /// Only a text with a `Σ` goes through `str::to_lowercase`, which gives
    /// a final sigma `ς` as JavaScript does and allocates.
    Lowered,
}

/// What a scope of a grammar names.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub enum ScopeName {
    /// A scope of the crate's shared numbering.
    Fixed(Scope),
    /// A scope whose name repeats the text of a capture group of the match,
    /// as `storage.type.$1.cpp` does: `prefix`, the text of group `group`
    /// and `suffix`.
    #[cfg(any(test, nishiki_unstable, feature = "_capture-names"))]
    Capture {
        /// The name's text before the group's.
        prefix: &'static str,
        /// The number of the capture group whose text the name repeats.
        group: u8,
        /// The name's text after the group's.
        suffix: &'static str,
    },
}

/// A run of a match that carries scopes of its own, or is lexed again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span<G: Grammar> {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) scopes: Scopes<G::Scope>,
    /// One more scope, after `scopes`, chosen when the matcher ran.
    pub(crate) single: Option<G::Scope>,
    pub(crate) dynamic: Option<DynName>,
    pub(crate) retok: Option<G::Rule>,
}

/// What a matching pattern does.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub enum Act<G: Grammar> {
    /// Names the text and opens nothing.
    Match(Scopes<G::Scope>),
    /// Opens a rule.
    Begin(G::Rule),
    /// Closes the innermost rule.
    End,
}

impl<G: Grammar> Act<G> {
    /// The same act for `H`, a dialect of `G` with its rules and scopes, such
    /// as the CoffeeScript that Svelte embeds.
    #[cfg(feature = "lang-coffee")]
    pub(crate) fn dialect<H: Grammar<Rule = G::Rule, Scope = G::Scope>>(self) -> Act<H> {
        match self {
            Self::Match(name) => Act::Match(name),
            Self::Begin(rule) => Act::Begin(rule),
            Self::End => Act::End,
        }
    }
}
