//! Open rule frames, cached scope paths, and dynamic scope names.

use std::{mem, ptr};

use super::{
    Lexer,
    scratch::{Frame, FrameResolved, PUSH_ENTRIES, PathEntry, PushEntry},
};
#[cfg(feature = "lang-scss")]
use crate::scope::Scope;
use crate::{
    limits::Limit,
    rules::{Grammar, NameCase, ScopeName},
    scope::{Scopes, path_slot},
};

/// Where the text of a scope name made at run time comes from.
#[derive(Clone, Copy, Debug)]
pub(super) enum NameSource {
    /// The bytes `start..end` of the line, spelled as `case` sets.
    Line {
        start: usize,
        end: usize,
        case: NameCase,
    },
    /// A string the arena interned, such as a rule's begin text.
    Interned(u32),
    /// The text of a capture group of the match.
    #[cfg(any(test, nishiki_unstable, feature = "_capture-names"))]
    Group(u8),
}

/// The rule that has the begin text in a test.
#[cfg(all(test, feature = "_textmate"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextFrame {
    /// The parent of the innermost rule.
    Parent,
    /// The innermost rule.
    Innermost,
}

impl<G: Grammar> Lexer<'_, G> {
    pub(super) const EMPTY_FRAME: Frame<G> = Frame {
        rule: G::ROOT,
        enter: None,
        anchor: None,
        resolved: FrameResolved {
            name: 0,
            content: 0,
            state: 0,
        },
        carried: 0,
        next_while: 0,
    };

    #[inline]
    fn empty_frame() -> Frame<G> {
        Self::EMPTY_FRAME
    }

    #[inline]
    pub(super) fn top(&self) -> &Frame<G> {
        self.frames.last().unwrap_or(&self.scratch.empty_frame)
    }

    /// The innermost rule.
    pub(crate) fn top_rule(&self) -> G::Rule {
        self.top().rule
    }

    /// The width of the innermost rule's begin text when the line has it at
    /// `p`.
    #[cfg(any(
        test,
        feature = "lang-astro",
        feature = "lang-elixir",
        feature = "lang-gdscript",
        feature = "lang-hack",
        feature = "lang-haskell",
        feature = "lang-latex",
        feature = "lang-nushell",
        feature = "lang-python",
        feature = "lang-ruby",
        feature = "lang-svelte",
        feature = "lang-swift",
        feature = "lang-tex"
    ))]
    pub(crate) fn begin_text_at(&self, p: usize) -> Option<usize> {
        let text = self.parts.arena.string(self.top().carried).as_bytes();
        (!text.is_empty() && self.starts(p, text)).then_some(text.len())
    }

    /// The innermost rule's begin text.
    #[cfg(any(
        test,
        feature = "lang-blade",
        feature = "lang-cmake",
        feature = "lang-cpp",
        feature = "lang-elixir",
        feature = "lang-haml",
        feature = "lang-haskell",
        feature = "lang-kdl",
        feature = "lang-lua",
        feature = "lang-objective-cpp",
        feature = "lang-perl",
        feature = "lang-php",
        feature = "lang-r",
        feature = "lang-ruby",
        feature = "lang-sass"
    ))]
    pub(crate) fn begin_text(&self) -> &str {
        self.parts.arena.string(self.top().carried)
    }

    /// The rules open on the line, innermost first, each with its index for
    /// [`Lexer::begin_text_of`].
    #[cfg(any(
        feature = "lang-svelte",
        feature = "lang-astro",
        feature = "lang-blade"
    ))]
    pub(crate) fn open_rules(&self) -> impl Iterator<Item = (usize, G::Rule)> + '_ {
        self.frames.iter().map(|frame| frame.rule).enumerate().rev()
    }

    /// The begin text of the open rule at `index`, a rule whose carried value
    /// is a begin capture.
    #[cfg(any(feature = "lang-svelte", feature = "lang-astro"))]
    pub(crate) fn begin_text_of(&self, index: usize) -> &str {
        self.frames
            .get(index)
            .map_or("", |frame| self.parts.arena.string(frame.carried))
    }

    /// The begin text of the rule around the innermost one.
    /// An example is the begin capture of an outer rule whose end the innermost
    /// rule waits for.
    #[cfg(any(test, feature = "lang-lua", feature = "lang-haml"))]
    pub(crate) fn parent_begin_text(&self) -> &str {
        self.frames
            .len()
            .checked_sub(2)
            .and_then(|parent| self.frames.get(parent))
            .map_or("", |frame| self.parts.arena.string(frame.carried))
    }

    /// Opens synthetic frames carrying `text` as begin text for matcher
    /// differential tests.
    /// For [`TextFrame::Parent`], pushes an extra child frame so
    /// [`Self::parent_begin_text`] returns `text`.
    #[cfg(all(test, feature = "_textmate"))]
    pub(crate) fn probe_begin_text(&mut self, text: &str, frame: TextFrame) {
        self.open();
        self.frames.truncate(1);
        let carried = self.parts.arena.intern(text).unwrap_or(0);
        self.push_frame(G::ROOT, None, None, carried);
        if frame == TextFrame::Parent {
            self.push_frame(G::ROOT, None, None, 0);
        }
    }

    /// Whether the line has the innermost rule's begin text right before `p`.
    #[cfg(feature = "lang-python")]
    pub(crate) fn begin_text_before(&self, p: usize) -> bool {
        let text = self.parts.arena.string(self.top().carried).as_bytes();
        !text.is_empty() && p >= text.len() && self.text(p - text.len(), p) == text
    }

    /// The rules open above the root.
    pub(super) fn depth(&self) -> usize {
        self.frames.len() - 1
    }

    /// Whether the depth limit keeps another rule from opening.
    pub(crate) fn at_depth_limit(&self) -> bool {
        self.parts.limits.depth_reached(self.depth())
    }

    /// Leaves the text from the cursor up to `next` plain, as the innermost
    /// rule's content, with a token boundary at `start`.
    /// It moves the cursor to `next`.
    /// A language calls it for a rule that the depth limit keeps closed when
    /// it has not skipped the pattern.
    #[cfg(any(feature = "lang-graphql", feature = "lang-make", feature = "lang-sql"))]
    pub(crate) fn skip_plain(&mut self, start: usize, next: usize) {
        let next = next.min(self.s.len());
        let node = self.top().resolved.content;
        self.emit(start, node);
        self.emit(next, node);
        self.pos = self.pos.max(next);
        self.g = self.anchor == Some(self.pos);
    }

    /// Notes that a limit kept a rule from opening.
    pub(crate) fn record_depth(&mut self) {
        self.parts.report.record(Limit::Depth);
    }

    /// The stack `base` with `scopes` on top. A scope the node limit keeps
    /// from being made is left out. The path is cached by its base and the
    /// list's key ([`PathEntry`]).
    pub(crate) fn path(&mut self, base: u32, scopes: Scopes<G::Scope>) -> u32 {
        if scopes.list.is_empty() {
            return base;
        }
        let slot = path_slot(base, scopes.key);
        if let Some(Some(entry)) = self.scratch.paths.get(slot)
            && entry.base == base
            && ptr::eq(entry.key, &raw const scopes.key)
        {
            return entry.node;
        }
        self.path_miss(base, scopes, slot)
    }

    /// A [`path`](Self::path) the cache does not hold: makes the stack, and
    /// caches it in `slot`.
    ///
    /// It does not cache a stack with a scope named from a capture group,
    /// which depends on the match.
    ///
    /// Out of line, so a hit saves no registers for the walk.
    #[inline(never)]
    fn path_miss(&mut self, base: u32, scopes: Scopes<G::Scope>, slot: usize) -> u32 {
        let mut stack = base;
        let mut whole = true;
        #[cfg_attr(
            not(any(test, nishiki_unstable, feature = "_capture-names")),
            expect(
                unused_mut,
                reason = "only a scope named from a capture group clears it"
            )
        )]
        let mut fixed = true;
        for &scope in &scopes.list {
            #[cfg_attr(
                not(any(test, nishiki_unstable, feature = "_capture-names")),
                expect(
                    clippy::infallible_destructuring_match,
                    reason = "only a scope named from a capture group is a second case"
                )
            )]
            let fixed_scope = match G::scope(scope) {
                ScopeName::Fixed(fixed_scope) => fixed_scope,
                #[cfg(any(test, nishiki_unstable, feature = "_capture-names"))]
                ScopeName::Capture {
                    prefix: _,
                    group: _,
                    suffix: _,
                } => {
                    fixed = false;
                    stack = self.path_one(stack, scope);
                    continue;
                }
            };
            let Some(child) = self.parts.arena.child_or_insert(stack, fixed_scope) else {
                self.parts.report.record(Limit::Nodes);
                self.flags.failed = true;
                whole = false;
                break;
            };
            stack = child;
        }
        if whole
            && fixed
            && let Some(entry) = self.scratch.paths.get_mut(slot)
        {
            *entry = Some(PathEntry {
                base,
                node: stack,
                key: &scopes.key,
            });
        }
        stack
    }

    /// The stack `base` with `scope` on top: a scope outside the grammar's
    /// own table, such as CSS's in SCSS, which runs CSS's nested patterns.
    #[cfg(feature = "lang-scss")]
    pub(crate) fn path_fixed(&mut self, base: u32, scope: Scope) -> u32 {
        self.parts.arena.child(base, scope).unwrap_or_else(|| {
            self.parts.report.record(Limit::Nodes);
            self.flags.failed = true;
            base
        })
    }

    /// The stack `base` with one scope on top, which is not cached.
    /// It is the scope of a run-time choice, with no slice of its own to key a
    /// cache.
    pub(crate) fn path_one(&mut self, base: u32, scope: G::Scope) -> u32 {
        match G::scope(scope) {
            ScopeName::Fixed(fixed) => self.parts.arena.child(base, fixed).unwrap_or_else(|| {
                self.parts.report.record(Limit::Nodes);
                self.flags.failed = true;
                base
            }),
            #[cfg(any(test, nishiki_unstable, feature = "_capture-names"))]
            ScopeName::Capture {
                prefix,
                group,
                suffix,
            } => self.dynamic_path(base, prefix, NameSource::Group(group), suffix),
        }
    }

    /// The stack `base` with the scopes `prefix`, the text of `source` and
    /// `suffix` spell out on top. A name with spaces is several scopes, and
    /// leading dots of the text are dropped, as a `TextMate` engine does for
    /// the text of a capture.
    pub(super) fn dynamic_path(
        &mut self,
        base: u32,
        prefix: &'static str,
        source: NameSource,
        suffix: &str,
    ) -> u32 {
        let mut name = mem::take(&mut self.scratch.name);
        name.clear();
        name.push_str(prefix);
        {
            let s = self.s;
            match source {
                NameSource::Line { start, end, case } => {
                    let text = String::from_utf8_lossy(s.get(start..end).unwrap_or_default());
                    push_spelled(&mut name, &text, case);
                }
                NameSource::Interned(id) => {
                    name.push_str(self.parts.arena.string(id).trim_start_matches('.'));
                }
                #[cfg(any(test, nishiki_unstable, feature = "_capture-names"))]
                NameSource::Group(group) => {
                    let text = String::from_utf8_lossy(self.capture_text(group.into()));
                    push_spelled(&mut name, &text, G::dyn_name_case(prefix));
                }
            }
        }
        name.push_str(suffix);
        let mut stack = base;
        for part in name.split(' ') {
            let child = self
                .parts
                .arena
                .named_scope(part)
                .and_then(|scope| self.parts.arena.child(stack, scope));
            let Some(child) = child else {
                self.parts.report.record(Limit::Nodes);
                self.flags.failed = true;
                break;
            };
            stack = child;
        }
        self.scratch.name = name;
        stack
    }

    /// The stack `parent` with the name scopes of `rule`, which carries
    /// `carried`, on top.
    pub(super) fn rule_name_path(&mut self, parent: u32, rule: G::Rule, carried: u32) -> u32 {
        let name = self.path(parent, G::rule_name(rule));
        let Some(prefix) = G::rule_name_delimiter(rule) else {
            return name;
        };
        let source = if self.parts.arena.string(carried).len() > G::LONGEST_NAMED_DELIMITER {
            NameSource::Line {
                start: 0,
                end: 0,
                case: NameCase::AsWritten,
            }
        } else {
            NameSource::Interned(carried)
        };
        let named = self.dynamic_path(name, prefix, source, G::rule_name_suffix(rule));
        self.path(named, G::rule_name_after(rule))
    }

    pub(super) fn push_frame(
        &mut self,
        rule: G::Rule,
        enter: Option<usize>,
        anchor: Option<usize>,
        carried: u32,
    ) {
        self.low = self.low.min(self.frames.len());
        let parent_state = self.top().resolved.state;
        let parent_scopes = if G::BEGIN_STACKS {
            G::begin_stack(self, rule).unwrap_or_else(|| self.top().resolved.content)
        } else {
            self.top().resolved.content
        };
        let code = G::rule_code(rule);
        let slot = (usize::try_from(parent_state)
            .unwrap_or(0)
            .wrapping_mul(0x9e37)
            ^ usize::try_from(parent_scopes)
                .unwrap_or(0)
                .wrapping_mul(0x85eb)
            ^ usize::from(code).wrapping_mul(31)
            ^ usize::try_from(carried).unwrap_or(0))
            % PUSH_ENTRIES;
        if let Some(Some(entry)) = self.scratch.pushes.get(slot).copied()
            && entry.parent == parent_state
            && entry.scopes == parent_scopes
            && entry.code == code
            && entry.carried == carried
        {
            self.frames.push(Frame {
                rule,
                enter,
                anchor,
                resolved: entry.resolved,
                carried,
                next_while: 0,
            });
            if G::DEPTH_HALTS {
                G::frame_pushed(self);
            }
            return;
        }
        self.flags.failed = false;
        let name = self.rule_name_path(parent_scopes, rule, carried);
        let content = match G::rule_content_delimiter(rule) {
            Some(prefix) => self.dynamic_path(name, prefix, NameSource::Interned(carried), ""),
            None => self.path(name, G::rule_content(rule)),
        };
        let state = self
            .parts
            .arena
            .push_or_insert(parent_state, code, carried, content)
            .unwrap_or_else(|| {
                self.parts.report.record(Limit::Nodes);
                self.flags.failed = true;
                self.flags.shared = true;
                parent_state
            });
        let resolved = FrameResolved {
            name,
            content,
            state,
        };
        if !self.flags.failed
            && let Some(entry) = self.scratch.pushes.get_mut(slot)
        {
            *entry = Some(PushEntry {
                parent: parent_state,
                scopes: parent_scopes,
                code,
                carried,
                resolved,
            });
        }
        self.frames.push(Frame {
            rule,
            enter,
            anchor,
            resolved,
            carried,
            next_while: 0,
        });
        if G::DEPTH_HALTS {
            G::frame_pushed(self);
        }
    }

    pub(super) fn pop_frame(&mut self) -> Frame<G> {
        let frame = self.frames.pop().unwrap_or_else(Self::empty_frame);
        if G::DEPTH_HALTS {
            G::frames_popped(self);
        }
        frame
    }
}

/// Pushes `text` onto `name` without its leading dots, following `case`.
/// Inlined, so a grammar that spells every name as written pushes the text
/// directly, as before names could be lowered.
#[inline]
fn push_spelled(name: &mut String, text: &str, case: NameCase) {
    let text = text.trim_start_matches('.');
    match case {
        NameCase::AsWritten => name.push_str(text),
        NameCase::Lowered => push_lowered(name, text),
    }
}

/// Pushes `text` onto `name` lowered, as `${1:/downcase}` does.
///
/// The text lowers one character at a time, with no allocation.
/// A text that contains a `Σ` goes to [`lower_with_final_sigma`].
///
/// This is out of line.
/// Inlined into `emit_match`, the loop raised CSS's count by 0.22% and
/// SCSS's by 0.17% at one codegen unit.
/// All of it was in `emit_match`'s own cost.
#[inline(never)]
fn push_lowered(name: &mut String, text: &str) {
    if text.contains('Σ') {
        lower_with_final_sigma(name, text);
    } else {
        name.extend(text.chars().flat_map(char::to_lowercase));
    }
}

/// Pushes `text` onto `name` lowered as JavaScript's `toLowerCase` does, for a
/// text that contains a `Σ`.
///
/// JavaScript lowers a `Σ` that ends a word to the final sigma `ς`.
/// It lowers every other `Σ` to `σ`.
/// `char::to_lowercase` sees one character at a time, so it gives `σ` for
/// every `Σ`.
///
/// `str::to_lowercase` applies the final-sigma rule.
/// std has no public test for the cased and case-ignorable letters that the
/// rule needs, so the lexer cannot apply it in place.
///
/// This allocates the lowered text.
/// It is cold, so only a text with a `Σ` pays for it.
#[cold]
#[inline(never)]
fn lower_with_final_sigma(name: &mut String, text: &str) {
    name.push_str(&text.to_lowercase());
}
