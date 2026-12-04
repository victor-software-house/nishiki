//! The `Named` test grammar used by the dynamic-name and embedding tests.

#[cfg(feature = "_embedding")]
use super::super::Deferrals;
use super::super::Lexer;
#[cfg(any(
    feature = "_embedding",
    feature = "lang-rust",
    feature = "lang-javascript",
    feature = "lang-html",
))]
use crate::Language;
#[cfg(all(feature = "_embedding", feature = "lang-rust"))]
use crate::arena::Arena;
use crate::rules::{Act, Captures, CarriedState, Grammar, NameCase, ScopeName};
use crate::scope::{Keyed, Scope, Scopes, scopes};

/// A grammar whose names repeat text of the line.
///
/// - A word is named `word.<the word>.test` (`$0`).
/// - `!` and `?` are named after themselves as group 1, with a group 2 past the
///   match and a group 3 after it.
/// - `<<ab` opens a quote named `quote.ab.q after.test` that the next `ab`
///   closes.
/// - `>>` opens a rule that embeds Rust from an entry
///   ([`Grammar::embed_start`]), and takes the line feed when it ends the line.
/// - `%%` opens a rule that embeds JavaScript, which halts before it lexes
///   anything, and then names a `!` only where `\G` holds.
/// - `##` opens a rule that embeds HTML and lists the mark of `!` and `?` after
///   it ([`crate::rules::Embeds::embeds_after_own`]). A quote takes `##` too.
/// - `@@` starts a capture group that runs to the next blank, which JavaScript
///   lexes again ([`Grammar::defers_nested`]).
///
/// The end halt of the rules that embed records the begin text of the
/// embedding rule's parent ([`crate::rules::embed::EndText::ParentBeginText`]).
#[derive(Clone, Copy, Debug)]
pub(super) struct Named;

/// The one of [`Named`]'s capture groups that JavaScript lexes again.
#[derive(Clone, Copy, Debug)]
pub(super) enum Lexed {
    Script,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rule {
    Root,
    Quote,
    Inner,
    Held,
    Mixed,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Mark {
    Word,
    Look,
    Open,
    Close,
    Embed,
    Hold,
    Mix,
    Anchored,
    Call,
}

/// The entry [`Rule::Inner`] embeds Rust from: Rust's own start for an
/// embedded body, under another function, so a test can tell it apart.
#[cfg(all(feature = "_embedding", feature = "lang-rust"))]
pub(super) fn inner_start(arena: &mut Arena, base: u32) -> u32 {
    Language::Rust.start_embedded(arena, base)
}

/// What [`Rule::Inner`] carries: Rust, or nothing in a build without Rust.
fn inner_state() -> CarriedState {
    #[cfg(feature = "lang-rust")]
    let carried = CarriedState::Embed(Language::Rust);
    #[cfg(not(feature = "lang-rust"))]
    let carried = CarriedState::None;
    carried
}

/// What [`Rule::Held`] carries: JavaScript, or nothing in a build
/// without it.
fn held_state() -> CarriedState {
    #[cfg(feature = "lang-javascript")]
    let carried = CarriedState::Embed(Language::JavaScript);
    #[cfg(not(feature = "lang-javascript"))]
    let carried = CarriedState::None;
    carried
}

/// What [`Rule::Mixed`] carries: HTML, or nothing in a build without it.
fn mixed_state() -> CarriedState {
    #[cfg(feature = "lang-html")]
    let carried = CarriedState::Embed(Language::Html);
    #[cfg(not(feature = "lang-html"))]
    let carried = CarriedState::None;
    carried
}

/// What [`Named`] keeps from line to line: the deferred capture groups,
/// and the buffer for its end halt's parent begin text.
#[cfg(feature = "_embedding")]
#[derive(Debug, Default)]
pub(super) struct NamedKept {
    pub(super) deferrals: Option<Box<Deferrals>>,
    pub(super) parent_text: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Name {
    Fixed(Scope),
    Group(&'static str, u8, &'static str),
}

impl Name {
    /// The code that keys a list of names: a fixed scope's, or none for a
    /// name a capture group spells, and such a name is never cached.
    const fn code(self) -> u16 {
        match self {
            Self::Fixed(scope) => scope.code(),
            Self::Group(..) => u16::MAX,
        }
    }

    /// The empty list of names.
    const NO_SCOPES: Scopes<Self> = &Keyed::new([], []);
}

pub(super) const AFTER: Scope = Scope::dynamic(1);

impl Grammar for Named {
    type Scope = Name;

    const NO_SCOPES: Scopes<Name> = Name::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Mark;

    type Nested = Lexed;

    #[cfg(feature = "_embedding")]
    type Extra = NamedKept;

    #[cfg(not(feature = "_embedding"))]
    type Extra = ();

    #[cfg(feature = "_embedding")]
    type Kept = NamedKept;

    #[cfg(not(feature = "_embedding"))]
    type Kept = ();

    const NAME: &'static str = "named";

    const ROOT: Rule = Rule::Root;

    const GROUPS: usize = 4;

    const SOURCE: Scope = AFTER;

    fn scope(scope: Name) -> ScopeName {
        match scope {
            Name::Fixed(scope) => ScopeName::Fixed(scope),
            Name::Group(prefix, group, suffix) => ScopeName::Capture {
                prefix,
                group,
                suffix,
            },
        }
    }

    #[cfg(feature = "_embedding")]
    fn extra(kept: Self::Kept) -> Self::Extra {
        kept
    }

    #[cfg(feature = "_embedding")]
    fn keep(extra: Self::Extra) -> Self::Kept {
        extra
    }

    fn rule_code(rule: Rule) -> u16 {
        match rule {
            Rule::Root => 0,
            Rule::Quote => 1,
            Rule::Inner => 2,
            Rule::Held => 3,
            Rule::Mixed => 4,
        }
    }

    fn rule_from_code(code: u16) -> Rule {
        match code {
            1 => Rule::Quote,
            2 => Rule::Inner,
            3 => Rule::Held,
            4 => Rule::Mixed,
            _ => Rule::Root,
        }
    }

    fn rule_name(_: Rule) -> Scopes<Name> {
        Name::NO_SCOPES
    }

    fn rule_content(_: Rule) -> Scopes<Name> {
        Name::NO_SCOPES
    }

    fn rule_carried_state(rule: Rule) -> CarriedState {
        match rule {
            Rule::Root => CarriedState::None,
            Rule::Quote => CarriedState::Backref(1),
            Rule::Inner => inner_state(),
            Rule::Held => held_state(),
            Rule::Mixed => mixed_state(),
        }
    }

    fn rule_name_delimiter(rule: Rule) -> Option<&'static str> {
        match rule {
            Rule::Root | Rule::Inner | Rule::Held | Rule::Mixed => None,
            Rule::Quote => Some("quote."),
        }
    }

    fn rule_name_suffix(rule: Rule) -> &'static str {
        match rule {
            Rule::Root | Rule::Inner | Rule::Held | Rule::Mixed => "",
            Rule::Quote => ".q",
        }
    }

    fn rule_name_after(rule: Rule) -> Scopes<Name> {
        match rule {
            Rule::Root | Rule::Inner | Rule::Held | Rule::Mixed => Name::NO_SCOPES,
            Rule::Quote => scopes![Name::Fixed(AFTER)],
        }
    }

    #[cfg(all(feature = "_embedding", feature = "lang-rust"))]
    fn embed_start(rule: Rule) -> Option<fn(&mut Arena, u32) -> u32> {
        match rule {
            Rule::Inner => Some(inner_start),
            Rule::Root | Rule::Quote | Rule::Held | Rule::Mixed => None,
        }
    }

    fn pattern_act(pattern: Mark) -> Act<Self> {
        match pattern {
            Mark::Word => Act::Match(scopes![Name::Group("word.", 0, ".test")]),
            Mark::Look | Mark::Call => Act::Match(Name::NO_SCOPES),
            Mark::Open => Act::Begin(Rule::Quote),
            Mark::Embed => Act::Begin(Rule::Inner),
            Mark::Hold => Act::Begin(Rule::Held),
            Mark::Mix => Act::Begin(Rule::Mixed),
            Mark::Anchored => Act::Match(scopes![Name::Fixed(AFTER)]),
            Mark::Close => Act::End,
        }
    }

    fn pattern_captures(pattern: Mark) -> Captures<Self> {
        match pattern {
            Mark::Look => (
                &[
                    (1, scopes![Name::Group("mark.", 1, "")]),
                    (2, scopes![Name::Fixed(AFTER)]),
                    (3, scopes![Name::Fixed(AFTER)]),
                ],
                &[],
            ),
            Mark::Call => (&[], &[(1, Lexed::Script)]),
            Mark::Word
            | Mark::Open
            | Mark::Close
            | Mark::Embed
            | Mark::Hold
            | Mark::Mix
            | Mark::Anchored => (&[], &[]),
        }
    }

    fn scan(lexer: &mut Lexer<'_, Self>) -> Option<(usize, Mark, usize)> {
        let patterns: &[Mark] = match lexer.top_rule() {
            Rule::Root => &[
                Mark::Open,
                Mark::Embed,
                Mark::Hold,
                Mark::Mix,
                Mark::Call,
                Mark::Look,
                Mark::Word,
            ],
            Rule::Quote => &[Mark::Close, Mark::Mix, Mark::Word],
            Rule::Inner => &[],
            Rule::Held => &[Mark::Anchored],
            Rule::Mixed => &[Mark::Look],
        };
        for p in lexer.pos..lexer.lim() {
            for &pattern in patterns {
                if let Some(end) = lexer.try_pattern(pattern, p) {
                    return Some((p, pattern, end));
                }
            }
        }
        None
    }

    fn matcher(lexer: &mut Lexer<'_, Self>, pattern: Mark, p: usize) -> Option<usize> {
        match pattern {
            Mark::Word => {
                let end = lexer.skip(p, |b| b.is_ascii_alphabetic() || !b.is_ascii());
                (end > p).then_some(end)
            }
            Mark::Look => {
                if !matches!(lexer.at(p), b'!' | b'?') {
                    return None;
                }
                lexer.capture(1, p, p + 1);
                lexer.capture(2, p + 2, p + 3);
                lexer.capture(3, p, p + 1);
                Some(p + 1)
            }
            Mark::Open => {
                if !lexer.starts(p, b"<<") {
                    return None;
                }
                let end = lexer.skip(p + 2, |b| b.is_ascii_alphabetic());
                lexer.capture(1, p + 2, end);
                Some(end)
            }
            Mark::Close => lexer.begin_text_at(p).map(|width| p + width),
            Mark::Embed => lexer
                .starts(p, b">>")
                .then(|| p + 2 + usize::from(p + 2 == lexer.lim())),
            Mark::Hold => lexer.starts(p, b"%%").then_some(p + 2),
            Mark::Mix => lexer.starts(p, b"##").then_some(p + 2),
            Mark::Anchored => (lexer.at_g(p) && lexer.at(p) == b'!').then_some(p + 1),
            Mark::Call => {
                if !lexer.starts(p, b"@@") {
                    return None;
                }
                let end = lexer.skip(p + 2, |b| b != b' ');
                lexer.capture(1, p + 2, end);
                Some(end)
            }
        }
    }

    /// A group of [`Lexed::Script`] is deferred, so this runs only in a
    /// build without the embedding engine.
    fn tokenize_nested(lexer: &mut Lexer<'_, Self>, nested: Lexed, _: usize, to: usize, base: u32) {
        match nested {
            Lexed::Script => lexer.emit(to, base),
        }
    }

    #[cfg(feature = "_embedding")]
    const DEFERS_NESTED: bool = true;

    #[cfg(feature = "_embedding")]
    fn defers_nested(nested: Lexed) -> Option<Language> {
        match nested {
            #[cfg(feature = "lang-javascript")]
            Lexed::Script => Some(Language::JavaScript),
            #[cfg(not(feature = "lang-javascript"))]
            Lexed::Script => None,
        }
    }

    #[cfg(feature = "_embedding")]
    fn deferred(extra: &mut Self::Extra) -> Option<&mut Option<Box<Deferrals>>> {
        Some(&mut extra.deferrals)
    }

    #[cfg(feature = "_embedding")]
    fn deferred_kept(kept: &mut Self::Kept) -> Option<&mut Option<Box<Deferrals>>> {
        Some(&mut kept.deferrals)
    }

    /// A word's name lowers its text, as `${0:/downcase}` would.
    fn dyn_name_case(prefix: &'static str) -> NameCase {
        if prefix == "word." { NameCase::Lowered } else { NameCase::AsWritten }
    }
}
