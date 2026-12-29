//! Candidate search, template injection scans, and root give-back halts.

use memchr::memchr;

use super::{Document, Hit, Lexer, Pattern};
use crate::{
    html::{
        blade, erb,
        state::{self, Injection},
    },
    language::{self, Halt},
    utf8,
};

/// Where HTML, lexed inside a rule of another grammar that includes the
/// grammar's root patterns, gives the line back to that rule.
#[derive(Clone, Copy, Debug)]
pub(crate) enum GiveBack<'a> {
    /// Back at the root after one root-level construct, because the
    /// rule's own patterns compete at every position: a Markdown paragraph
    /// or heading.
    #[cfg(feature = "lang-markdown")]
    AtRoot,
    /// At the root, at the first position after a `>` where no root rule
    /// matches.
    /// There the end `(?<=>)` of the rule that Markdown's emphasis opens at a
    /// tag is tried, after the patterns.
    #[cfg(feature = "lang-markdown")]
    AfterTag,
    /// At the root, where `end` applies before the root's patterns at a place,
    /// or `after` contains where none of them matches.
    /// These are the embedding rule's patterns listed before and after the
    /// grammar (see [`Halt`]), such as the interpolation and escapes of a
    /// Ruby here document.
    Halts(&'a language::Halts<'a>),
}

impl Lexer<'_> {
    /// The position of the next `<` at or after `from`, found once for the
    /// positions in a run.
    pub(super) fn find_lt(&self, from: usize) -> Option<usize> {
        let (searched, found) = self.next_lt.get();
        if searched <= from && found.is_none_or(|at| at >= from) && searched != usize::MAX {
            return found;
        }
        let rest = self.s.get(from..self.lim).unwrap_or(&[]);
        let found = memchr(b'<', rest).map(|at| at + from);
        self.spend(found.map_or(rest.len(), |at| at - from) / 16);
        self.next_lt.set((from, found));
        found
    }

    /// The first place at or after `from` where ERB's injection matches,
    /// found once for the positions in a run.
    fn find_erb(&self, from: usize) -> Option<usize> {
        let (searched, found) = self.next_erb.get();
        if searched <= from && found.is_none_or(|at| at >= from) && searched != usize::MAX {
            return found;
        }
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        let mut found = (from == 0 && erb::at(text, 0).is_some()).then_some(0);
        let mut at = from;
        while found.is_none() {
            let Some(lt) = memchr(b'<', text.get(at..).unwrap_or_default()) else {
                break;
            };
            let lt = lt + at;
            if erb::at(text, lt).is_some() {
                found = Some(lt);
            }
            at = lt + 1;
        }
        self.spend(found.unwrap_or(self.lim).saturating_sub(from) / 16);
        self.next_erb.set((from, found));
        found
    }

    /// The match of ERB's injection at `at`, which [`Lexer::find_erb`] found.
    pub(super) fn erb_hit(&self, at: usize) -> Option<Hit> {
        erb::at(self.s.get(..self.lim).unwrap_or(self.s), at)
            .map(|(erb, end)| Hit::new(Pattern::Erb(erb), at, end))
    }

    /// The first place at or after the position where Blade's injection
    /// matches, found once for the positions in a run, as
    /// [`Lexer::find_erb`] does.
    /// Where `injection` shuts it out, Blade's own rules at a heredoc's root
    /// ([`Lexer::find_blade_heredoc`]).
    /// One call serves both, so the search keeps one arm for Blade.
    #[inline(never)]
    fn find_blade(&self, injection: Injection) -> Option<usize> {
        if injection == Injection::ShutOut {
            return self.find_blade_heredoc();
        }
        let from = self.pos;
        let (searched, found) = self.next_erb.get();
        if searched <= from && found.is_none_or(|at| at >= from) && searched != usize::MAX {
            return found;
        }
        let found = blade::find(self.s.get(..self.lim).unwrap_or(self.s), from);
        self.spend(found.unwrap_or(self.lim).saturating_sub(from) / 16);
        self.next_erb.set((from, found));
        found
    }

    /// The match of Blade's injection at `at`, which [`Lexer::find_blade`]
    /// found, or of Blade's own rules at a heredoc's root.
    #[inline(never)]
    fn blade_hit(&self, at: usize) -> Option<Hit> {
        let text = self.s.get(..self.lim).unwrap_or(self.s);
        let found = if self.blade_heredoc_root() {
            blade::rules_at(text, at)
        } else {
            blade::at(text, at)
        };
        found.map(|(blade, end)| Hit::new(Pattern::blade(blade), at, end))
    }

    /// Whether only the root of a Blade heredoc is open
    /// ([`state::ROOT_BLADE_HEREDOC`]).
    pub(in crate::html) fn blade_heredoc_root(&self) -> bool {
        self.frames.len() == 1
            && self.frames.first().is_some_and(|root| {
                matches!(
                    root.carried,
                    state::ROOT_BLADE_HEREDOC | state::ROOT_BLADE_HEREDOC_SEALED
                )
            })
    }

    /// Where Blade's own rules match next at a heredoc's root, where the
    /// injection does not apply. No other rule of a heredoc tries them.
    /// The place is found once for the searches of a run, as
    /// [`Lexer::find_blade`] does, and kept in `next_lt`.
    /// A heredoc line with many tags then reads the line once, not once a tag.
    #[cold]
    #[inline(never)]
    pub(super) fn find_blade_heredoc(&self) -> Option<usize> {
        if !self.blade_heredoc_root() {
            return None;
        }
        let from = self.pos;
        let (searched, found) = self.next_lt.get();
        if searched <= from && found.is_none_or(|at| at >= from) && searched != usize::MAX {
            return found;
        }
        let found = blade::find_rules(self.s.get(..self.lim).unwrap_or(self.s), from);
        self.spend(found.unwrap_or(self.lim).saturating_sub(from) / 16);
        self.next_lt.set((from, found));
        found
    }

    /// Where the line goes back to the including grammar before `found`, the
    /// root's next match, while only the root is open: see [`GiveBack`].
    pub(super) fn give_back_at(&self, found: Option<&Hit>) -> Option<usize> {
        let give_back = self.give_back?;
        if self.frames.len() != 1 {
            return None;
        }
        match give_back {
            #[cfg(feature = "lang-markdown")]
            GiveBack::AtRoot => None,
            #[cfg(feature = "lang-markdown")]
            GiveBack::AfterTag => self.after_tag(found),
            GiveBack::Halts(&(end, after)) => self.halt_before(found, end, after),
        }
    }

    /// Where the end `(?<=>)` of [`GiveBack::AfterTag`] matches before `found`:
    /// after a `>` at or past the position.
    #[cfg(feature = "lang-markdown")]
    fn after_tag(&self, found: Option<&Hit>) -> Option<usize> {
        let before = found.map_or(self.lim, |hit| hit.start.saturating_sub(1));
        let from = self.pos.max(1) - 1;
        let window = self.s.get(from..before)?;
        let at = memchr(b'>', window);
        self.spend(at.unwrap_or(window.len()) / 16);
        at.map(|at| from + at + 1)
    }

    /// Where [`GiveBack::Halts`] takes the line back before `found`, the root's
    /// next match (see [`halt_before`]).
    fn halt_before(
        &self,
        found: Option<&Hit>,
        end: &dyn Halt,
        after: Option<&dyn Halt>,
    ) -> Option<usize> {
        if self.over_budget() {
            return None;
        }
        let to = found.map_or(self.lim, |hit| hit.start);
        let (halted, scanned) = language::halt_before(self.s, self.pos, to, self.lim, end, after);
        self.spend(scanned);
        halted
    }

    /// The first match from the position.
    /// At each candidate position it tries the innermost rule's end pattern
    /// and then its patterns in order.
    /// The injection is tried where it comes before every one of them, as
    /// [`Injection::precedes`] ranks it.
    pub(super) fn search(&self) -> Option<Hit> {
        let rule = self.top().rule;
        let injection = self.top().injection;
        let end = self.end_pos();
        let inject = match self.document {
            Document::Erb if injection == Injection::ShutOut => None,
            Document::Erb => self.find_erb(self.pos),
            Document::Blade => self.find_blade(injection),
            Document::Html | Document::DerivativeFirst | Document::Derivative
                if self.top().no_inject =>
            {
                None
            }
            Document::Html | Document::DerivativeFirst | Document::Derivative => {
                self.find_lt(self.pos)
            }
            Document::Vue => None,
        };
        let cut = inject.map_or(self.lim, |at| at + 1);
        let mut found = None;
        let mut p = self.pos;
        while p <= end {
            self.spend(1);
            if self.over_budget() {
                return None;
            }
            let Some(candidate) = self.candidate(rule, p, cut) else {
                break;
            };
            if let Some(at) = inject
                && injection.precedes(at, candidate)
            {
                return self.injection(at);
            }
            p = candidate;
            if p > end {
                break;
            }
            if let Some(hit) = self.match_at(rule, p) {
                found = Some(hit);
                break;
            }
            p += utf8::char_len(self.at(p)).min(self.lim.saturating_sub(p).max(1));
        }
        found.or_else(|| inject.and_then(|at| self.injection(at)))
    }

    /// The injection's match at `at`: ERB's in an ERB document, the flagged
    /// `<` otherwise.
    fn injection(&self, at: usize) -> Option<Hit> {
        match self.document {
            Document::Erb => self.erb_hit(at),
            Document::Blade => self.blade_hit(at),
            Document::Html | Document::DerivativeFirst | Document::Derivative => {
                Some(Hit::new(Pattern::Inject, at, at + 1))
            }
            Document::Vue => None,
        }
    }
}
