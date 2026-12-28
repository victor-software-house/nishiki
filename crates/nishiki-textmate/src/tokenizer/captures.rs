//! Capture-group scoping, retokenization, and dynamic template expansion.
//!
//! Covers back-reference expansion in `end` and `while` patterns, `$` scope
//! name expansion, scope lookup, and nested capture rules.

use std::mem;

use nishiki_core::__internal::scope::Scope;
use nishiki_core::Limit;

use super::frames::{Frame, NEW};
use super::hand_off::Part;
use super::step::Entry;
use super::{DocStart, GroupSpans, Handing, Tokenizer, Whole};
use crate::table::{Capture, DYNAMIC_NAME, NONE};

/// Hard stack-safety ceiling on nested capture retokenization on a single line.
///
/// Every oracle fixture lexes the same under this bound, and a hostile line
/// under [`Limits::unlimited`](nishiki_core::Limits::unlimited) still cannot
/// overflow the thread stack.
pub(super) const MAX_NESTED_CAPTURES: usize = 256;

/// Writes `text` into `out` escaped as vscode-textmate's
/// `escapeRegExpCharacters` escapes it: `-\{}*+?|^$.,[]()#` and every
/// character JavaScript's `\s` matches.
fn push_escaped_backref(out: &mut String, text: &str) {
    for g in text.chars() {
        if "-\\{}*+?|^$.,[]()#".contains(g) || js_space(g) {
            out.push('\\');
        }
        out.push(g);
    }
}

/// The ASCII digits `text` starts with, and the text after them.
fn leading_digits(text: &str) -> (&str, &str) {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    text.split_at_checked(digits).unwrap_or(("", text))
}

/// Replaces every `\group` back-reference in `source` with `text`, escaped as
/// vscode-textmate's `escapeRegExpCharacters` escapes it.
///
/// Back-references to other group numbers stay as written.
#[must_use]
pub fn fill_begin_backref(source: &str, group: usize, text: &str) -> String {
    let mut out = String::with_capacity(source.len() + text.len());
    let mut rest = source;
    while let Some((before, after)) = rest.split_once('\\') {
        out.push_str(before);
        let (digits, tail) = leading_digits(after);
        if digits.is_empty() {
            out.push('\\');
            rest = after;
            continue;
        }
        if digits.parse::<usize>().ok() == Some(group) {
            push_escaped_backref(&mut out, text);
        } else {
            out.push('\\');
            out.push_str(digits);
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// Writes `source` into `out` with each back-reference replaced by the
/// escaped text of its group, reusing `out`'s buffer.
///
/// It reads references as vscode-textmate's `resolveBackReferences` does,
/// with `/\\(\d+)/g`:
///
/// - a reference is a `\` and every digit after it, so `\10` names group 10 and
///   `\0` the whole match;
/// - every `\` can start one, so in `\\1` the second `\` and the `1` are a
///   reference;
/// - a group that took no part, or that the begin lacks, writes nothing.
///
/// The text is escaped as vscode-textmate's `escapeRegExpCharacters`
/// escapes it: `-\{}*+?|^$.,[]()#` and every character JavaScript's `\s`
/// matches.
pub(super) fn fill_backrefs(source: &str, text: &[u8], caps: &GroupSpans, out: &mut String) {
    out.clear();
    let mut rest = source;
    while let Some((before, after)) = rest.split_once('\\') {
        out.push_str(before);
        let (digits, tail) = leading_digits(after);
        if digits.is_empty() {
            out.push('\\');
            rest = after;
            continue;
        }
        let group = digits
            .parse::<usize>()
            .ok()
            .and_then(|d| caps.get(d).copied().flatten())
            .and_then(|(s, e)| text.get(s..e))
            .unwrap_or_default();
        push_escaped_backref(out, &String::from_utf8_lossy(group));
        rest = tail;
    }
    out.push_str(rest);
}

/// Whether JavaScript's `\s` matches `c`: its white space and line
/// terminators.
const fn js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// Writes what a `$` in a scope name stands for into `out`: `$1` the text of
/// group 1, `${1:/downcase}` and `${1:/upcase}` that text in one case.
/// Returns what follows the form in `rest`, the text after the `$`, or `None`,
/// writing nothing, when the `$` starts no such form.
///
/// A form whose group the pattern does not have is no such form.
/// It stays as written, as in vscode-textmate.
/// Objective-C++'s `keyword.control.namespace.$2.objcpp` names a group 2 that
/// its end pattern lacks.
/// A group that took no part in the match writes nothing.
///
/// Leading dots of a group's text are dropped, since they would make an invalid
/// scope name. Case is changed a character at a time, which differs from
/// Shiki's only for a final capital sigma.
fn dollar<'n>(rest: &'n str, text: &[u8], caps: &GroupSpans, out: &mut String) -> Option<&'n str> {
    let group = |digits: &str| {
        let slot = caps.get(digits.parse::<usize>().ok()?)?;
        Some(slot.and_then(|(s, e)| text.get(s..e).map(String::from_utf8_lossy)))
    };
    if let Some(body) = rest.strip_prefix('{') {
        let (form, tail) = body.split_once('}')?;
        let (digits, case) = form.split_once(":/")?;
        let found = group(digits)?;
        let found = found.as_deref().unwrap_or_default().trim_start_matches('.');
        match case {
            "downcase" => out.extend(found.chars().flat_map(char::to_lowercase)),
            "upcase" => out.extend(found.chars().flat_map(char::to_uppercase)),
            _ => return None,
        }
        return Some(tail);
    }
    let (digits, tail) = leading_digits(rest);
    if digits.is_empty() {
        return None;
    }
    let found = group(digits)?;
    out.push_str(found.as_deref().unwrap_or_default().trim_start_matches('.'));
    Some(tail)
}

/// Writes the scope name `name` into `out` with its `$` forms replaced by the
/// text of the groups, reusing `out`'s buffer.
pub(super) fn fill_name(name: &str, text: &[u8], caps: &GroupSpans, out: &mut String) {
    out.clear();
    let mut rest = name;
    while let Some((before, after)) = rest.split_once('$') {
        out.push_str(before);
        rest = dollar(after, text, caps, out).unwrap_or_else(|| {
            out.push('$');
            after
        });
    }
    out.push_str(rest);
}

impl Tokenizer<'_> {
    /// The scope of the grammar's name `index`.
    fn scope(&mut self, index: usize) -> Option<Scope> {
        if let Some(Some(scope)) = self.s.current.scopes.get(index) {
            return Some(*scope);
        }
        let scope = self.arena.named_scope(self.grammar.names.get(index)?);
        if scope.is_none() {
            self.report.record(Limit::Nodes);
        }
        if let Some(slot) = self.s.current.scopes.get_mut(index) {
            *slot = scope;
        }
        scope
    }

    fn push_scope(&mut self, base: u32, scope: Option<Scope>) -> u32 {
        let Some(scope) = scope else { return base };
        self.arena.child(base, scope).unwrap_or_else(|| {
            self.report.record(Limit::Nodes);
            base
        })
    }

    /// `base` with the scopes `names` name on top, built from `caps` where a
    /// name refers to a capture.
    ///
    /// A filled name splits into scopes at spaces only, as vscode-textmate's
    /// `split(/ /g)` does.
    /// A tab that a capture brings in stays inside its scope.
    /// The shell grammar's quoted `<<-` heredoc end names its tab-indented
    /// delimiter.
    pub(super) fn push_names(&mut self, base: u32, names: &[u16], caps: &GroupSpans) -> u32 {
        let mut stack = base;
        for &reference in names {
            let index = usize::from(reference & !DYNAMIC_NAME);
            if reference & DYNAMIC_NAME == 0 {
                let scope = self.scope(index);
                stack = self.push_scope(stack, scope);
                continue;
            }
            let Some(name) = self.grammar.names.get(index) else {
                continue;
            };
            let mut filled = mem::take(&mut self.s.name);
            fill_name(name, &self.s.text, caps, &mut filled);
            for piece in filled.split(' ').filter(|piece| !piece.is_empty()) {
                let scope = self.arena.named_scope(piece);
                stack = self.push_scope(stack, scope);
            }
            self.s.name = filled;
        }
        stack
    }

    /// Gives each capture group its scopes, and hands its text to the rules
    /// it names. `index` is the frame whose scopes the groups sit inside.
    ///
    /// Handing text to rules opens a frame for them, and those rules' captures
    /// can do the same.
    /// The depth limit and `max_type_depth` bound how deep it goes.
    /// Past either, the group's text gets the group's scopes only.
    ///
    /// The frame goes on top of `frames`, and `frames` get back their length
    /// after the group. A capture's rule has no end, so nothing below it is
    /// closed.
    ///
    /// A capture runs the handing loop only when its rule can reach a
    /// hand-off, as [`Grammar::handing_captures`] lists. Every other capture
    /// runs the plain loop, which costs less per step.
    ///
    /// [`Grammar::handing_captures`]: crate::table::Grammar::handing_captures
    pub(super) fn handle_captures(
        &mut self,
        captures: &'static [Capture],
        caps: &GroupSpans,
        frames: &mut Vec<Frame>,
        index: usize,
        end: usize,
    ) {
        if captures.is_empty() {
            return;
        }
        let Some(base) = frames.get(index).map(|frame| frame.content) else {
            return;
        };
        let max_end = caps.first().copied().flatten().map_or(0, |c| c.1);
        let mut local = self.s.locals.pop().unwrap_or_default();
        local.clear();
        for capture in captures {
            let Some(Some((s, e))) = caps.get(capture.index).copied() else {
                continue;
            };
            if s == e {
                continue;
            }
            if s > max_end {
                break;
            }
            while let Some(&(stack, until)) = local.last() {
                if until <= s {
                    self.produce(stack, until);
                    local.pop();
                } else {
                    break;
                }
            }
            let inside = local.last().map_or(base, |&(stack, _)| stack);
            self.produce(inside, s);
            if capture.retokenize != NONE {
                let named = self.push_names(base, capture.name, caps);
                if self.limits.depth_reached(frames.len()) || self.nested >= MAX_NESTED_CAPTURES {
                    self.report.record(Limit::Depth);
                    self.produce(named, e);
                    continue;
                }
                let content = self.push_names(named, capture.content_name, caps);
                let depth = frames.len();
                self.nested += 1;
                frames.push(Frame {
                    rule: capture.retokenize,
                    state: NEW,
                    enter: s,
                    anchor: usize::MAX,
                    eol: false,
                    end: 0,
                    name: named,
                    content,
                });
                let first =
                    if self.last == 0 && s == 0 { DocStart::Open } else { DocStart::Passed };
                if self.hand.is_some()
                    && self
                        .grammar
                        .handing_captures
                        .binary_search(&capture.retokenize)
                        .is_ok()
                {
                    self.tokenize_string(
                        e.min(end),
                        first,
                        s,
                        frames,
                        Entry::Capture,
                        Handing { halts: None },
                    );
                    self.s.part = Part::Fresh;
                } else {
                    self.tokenize_string(e.min(end), first, s, frames, Entry::Capture, Whole);
                }
                self.nested -= 1;
                frames.truncate(depth);
                continue;
            }
            if !capture.name.is_empty() {
                let stack = self.push_names(inside, capture.name, caps);
                local.push((stack, e));
            }
        }
        while let Some((stack, until)) = local.pop() {
            self.produce(stack, until);
        }
        self.s.locals.push(local);
    }
}
