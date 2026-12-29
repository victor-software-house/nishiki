//! The patterns of a grammar, named and ordered as the language's `Pattern`
//! enum names and orders them.
//!
//! `codegen/src/catalog.rs` writes that enum.
//! This walk follows its rules:
//!
//! - a repository entry's pattern takes the entry's key, in Pascal case;
//! - any other pattern takes its parent's name, `At` and its index;
//! - a begin rule's end takes the begin's name and `End`;
//! - `$self` names the top-level patterns from `Root`;
//! - a name already taken is not walked again.

use nishiki::unstable::grammar::{RuleId, UnlinkedCapture, UnlinkedRule};

use crate::{error::Error, source::Source};

/// How an end pattern's back-reference reads the text a begin pattern captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BeginBackref {
    /// Group `usize` of this rule's own begin match (`Lexer::begin_text`).
    Own(usize),
    /// Group `usize` of the enclosing rule's begin match
    /// (`Lexer::parent_begin_text`).
    Parent(usize),
}

impl BeginBackref {
    /// The group number of the begin pattern that the end pattern repeats.
    pub(super) fn group(self) -> usize {
        match self {
            BeginBackref::Own(group) | BeginBackref::Parent(group) => group,
        }
    }
}

/// A synthetic wrapper rule for an outside include inside a begin/end rule,
/// matching the table generator's rule layout (such as Lua's `source.c` inside
/// `ffi.cdef`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Embed {
    /// The included scope name, such as `"source.c"`.
    pub(super) include: &'static str,
    /// The synthetic wrapper rule's end regex, such as `"(?=]\\2])"`.
    pub(super) end: &'static str,
}

/// One pattern of a grammar.
#[derive(Debug)]
pub(super) struct Pattern {
    /// Its variant of the language's `Pattern` enum, such as `CommentsAt1End`.
    pub(super) name: String,
    /// Its regular expression.
    pub(super) regex: &'static str,
    /// The groups the lexer reads after a match: each capture with scopes,
    /// plus any begin group carried to the rule's end pattern.
    pub(super) reads: Vec<usize>,
    /// The begin-rule capture group this end pattern repeats, when it does.
    pub(super) backref: Option<BeginBackref>,
}

/// Each pattern of `source`, in the enum's order.
pub(super) fn patterns(source: Source, embeds: &'static [Embed]) -> Result<Vec<Pattern>, Error> {
    let mut walk = Walk {
        source,
        embeds,
        found: Vec::new(),
    };
    walk.list(source.patterns(), "Root", None)?;
    Ok(walk.found)
}

/// A walk over a grammar's patterns.
struct Walk {
    /// The grammar.
    source: Source,
    /// Outside includes rewritten as synthetic `\G`..`end` wrapper rules.
    embeds: &'static [Embed],
    /// The patterns named so far, in order.
    found: Vec<Pattern>,
}

impl Walk {
    /// Names the patterns of `ids`, the list of the rule named `parent`.
    fn list(
        &mut self,
        ids: &[RuleId],
        parent: &str,
        parent_backref: Option<usize>,
    ) -> Result<(), Error> {
        for (index, &id) in ids.iter().enumerate() {
            let rule = self.source.rule(id)?;
            match rule.include.as_deref() {
                Some("$self" | "$base") => self.list(self.source.patterns(), "Root", None)?,
                Some(include) if include == self.source.scope() => {
                    self.list(self.source.patterns(), "Root", None)?;
                }
                Some(include) => {
                    if let Some(embed) = self.embeds.iter().find(|embed| embed.include == include) {
                        self.embed(&format!("{parent}At{index}"), embed, parent_backref)?;
                        continue;
                    }
                    let key = include
                        .strip_prefix('#')
                        .ok_or_else(|| Error::GrammarShape {
                            language: self.source.name.to_owned(),
                            subject: include.to_owned(),
                            detail: "outside include",
                        })?;
                    self.rule(self.source.entry(key)?, &pascal(key), parent_backref)?;
                }
                None => self.rule(rule, &format!("{parent}At{index}"), parent_backref)?,
            }
        }
        Ok(())
    }

    /// Names a synthetic wrapper rule for an outside include
    /// (`\G`..`embed.end`).
    fn embed(
        &mut self,
        name: &str,
        embed: &Embed,
        parent_backref: Option<usize>,
    ) -> Result<(), Error> {
        if self.has(name, r"\G")? {
            return Ok(());
        }
        let backref = match back_references(embed.end).as_slice() {
            [] => None,
            [group] if parent_backref == Some(*group) => Some(BeginBackref::Parent(*group)),
            [_] => {
                return Err(self.shape(
                    name,
                    "has an embedded end whose back-reference does not match its parent begin",
                ));
            }
            _ => {
                return Err(self.shape(
                    name,
                    "has an embedded end that repeats more than one begin group",
                ));
            }
        };
        self.add(name, r"\G", None, None, None)?;
        self.add(&format!("{name}End"), embed.end, None, None, backref)
    }

    /// Names `rule` as `name`, or the patterns it holds.
    /// A scope of the rule that contains `$N` is an error.
    fn rule(
        &mut self,
        rule: &'static UnlinkedRule,
        name: &str,
        parent_backref: Option<usize>,
    ) -> Result<(), Error> {
        if rule
            .name
            .iter()
            .chain(rule.content_name.iter())
            .any(|scope| scope.contains('$'))
        {
            Err(self.shape(name, "has a scope that reads a group"))
        } else if let Some(regex) = rule.matched.as_deref() {
            self.add(name, regex, rule.captures.as_deref(), None, None)
        } else if let Some(begin) = rule.begin.as_deref() {
            let end = rule.end.as_deref().ok_or_else(|| Error::GrammarShape {
                language: self.source.name.to_owned(),
                subject: name.to_owned(),
                detail: "has a begin and no end",
            })?;
            if self.has(name, begin)? {
                return Ok(());
            }
            let end_backrefs = back_references(end);
            if end_backrefs.len() > 1 {
                return Err(self.shape(name, "has an end that repeats more than one begin group"));
            }
            let carried = end_backrefs.first().copied();
            let captures = rule.captures.as_deref();
            self.add(
                name,
                begin,
                rule.begin_captures.as_deref().or(captures),
                carried,
                None,
            )?;
            self.add(
                &format!("{name}End"),
                end,
                rule.end_captures.as_deref().or(captures),
                None,
                carried.map(BeginBackref::Own),
            )?;
            self.list(&rule.patterns, name, carried)
        } else if rule.patterns.is_empty() {
            Err(Error::GrammarShape {
                language: self.source.name.to_owned(),
                subject: name.to_owned(),
                detail: "is an empty rule",
            })
        } else {
            self.list(&rule.patterns, name, parent_backref)
        }
    }

    /// The error that the pattern `name` has a shape the writer does not cover.
    fn shape(&self, name: &str, what: &'static str) -> Error {
        Error::GrammarShape {
            language: self.source.name.to_owned(),
            subject: name.to_owned(),
            detail: what,
        }
    }

    /// Whether a pattern named `name` was found, with the regex `regex`.
    /// The same name on another regex is an error.
    fn has(&self, name: &str, regex: &str) -> Result<bool, Error> {
        match self.found.iter().find(|pattern| pattern.name == name) {
            None => Ok(false),
            Some(pattern) if pattern.regex == regex => Ok(true),
            Some(_) => Err(Error::GrammarShape {
                language: self.source.name.to_owned(),
                subject: name.to_owned(),
                detail: "names two patterns",
            }),
        }
    }

    /// Adds the pattern `name`, unless it was found already.
    ///
    /// The writer covers patterns whose lexer reads only the captures with
    /// scopes and any carried begin group.
    /// A capture with patterns of its own, or with a scope that contains `$N`,
    /// is an error.
    fn add(
        &mut self,
        name: &str,
        regex: &'static str,
        captures: Option<&[UnlinkedCapture]>,
        carried: Option<usize>,
        backref: Option<BeginBackref>,
    ) -> Result<(), Error> {
        if self.has(name, regex)? {
            return Ok(());
        }
        let mut reads = Vec::new();
        for capture in captures.unwrap_or_default() {
            let rule = self.source.rule(capture.rule)?;
            if !rule.patterns.is_empty() {
                return Err(self.shape(name, "has a capture with patterns"));
            }
            if rule.name.iter().any(|scope| scope.contains('$')) {
                return Err(self.shape(name, "has a scope that reads a group"));
            }
            if let Some(index) = capture.index.filter(|&index| index > 0)
                && !rule.name.is_empty()
                && !reads.contains(&index)
            {
                reads.push(index);
            }
        }
        if let Some(group) = carried
            && !reads.contains(&group)
        {
            reads.push(group);
        }
        reads.sort_unstable();
        self.found.push(Pattern {
            name: name.to_owned(),
            regex,
            reads,
            backref,
        });
        Ok(())
    }
}

/// The distinct back-reference group numbers (`\1`..`\9`) in `regex`, sorted.
fn back_references(regex: &str) -> Vec<usize> {
    let bytes = regex.as_bytes();
    let mut index = 0;
    let mut groups = Vec::new();
    while let Some(&byte) = bytes.get(index) {
        if byte == b'\\' {
            if let Some(&next) = bytes.get(index + 1)
                && (b'1'..=b'9').contains(&next)
            {
                let group = usize::from(next - b'0');
                if !groups.contains(&group) {
                    groups.push(group);
                }
            }
            index += 2;
        } else {
            index += 1;
        }
    }
    groups.sort_unstable();
    groups
}

/// `key` in Pascal case: each piece between `-`, `_` and `.` capitalised.
fn pascal(key: &str) -> String {
    key.split(['-', '_', '.'])
        .map(|piece| {
            let mut chars = piece.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect()
}
