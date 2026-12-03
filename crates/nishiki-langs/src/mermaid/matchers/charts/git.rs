//! Matchers for Mermaid Git graph diagrams.

use super::super::super::engine::Lexer;
use crate::classes::{is_digit, is_space, is_word};
use crate::rules::Chars;

/// The value of a Git graph option.
#[derive(Clone, Copy, Debug)]
pub(in crate::mermaid) enum GitValue {
    /// `"[^\n"]*"`.
    Quoted,
    /// `NORMAL|REVERSE|HIGHLIGHT`.
    Type,
    /// `"[!#-(*-/:-?\\^\w\s]*"`.
    Tag,
    /// `\d+`.
    Order,
}

/// `NORMAL|REVERSE|HIGHLIGHT`.
const COMMIT_TYPES: &[&[u8]] = &[b"NORMAL", b"REVERSE", b"HIGHLIGHT"];

/// `[!#-(*-/:-?\\^\w]`: a word on an axis, or with `\s` the text of a tag.
pub(super) fn is_tag_word(c: char) -> bool {
    matches!(c, '!' | '#'..='(' | '*'..='/' | ':'..='?' | '\\' | '^') || is_word(c)
}

/// `[!#-(*-/:-?\\^\w\s]`.
fn is_tag(c: char) -> bool {
    is_tag_word(c) || is_space(c)
}

impl Lexer<'_> {
    /// `(?i)^\s*(commit)`.
    pub(in crate::mermaid) fn git_command(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let end = self.ci(start, b"commit")?;
        self.capture(1, start, end);
        Some(end)
    }

    /// The end of a Git value of the form `value` at `p`.
    pub(super) fn git_value(&self, p: usize, value: GitValue) -> Option<usize> {
        let quoted = |class: fn(char) -> bool| {
            if self.at(p) != b'"' {
                return None;
            }
            let close = self.class_run(p + 1, class);
            (self.at(close) == b'"' && close < self.lim()).then_some(close + 1)
        };
        match value {
            GitValue::Quoted => quoted(|c| c != '\n' && c != '"'),
            GitValue::Tag => quoted(is_tag),
            GitValue::Type => self.ci_first(p, COMMIT_TYPES),
            GitValue::Order => self.class_run1(p, is_digit),
        }
    }

    /// `(?i)\s*(NAME)(:)\s?(VALUE)` at `p`, with groups from `group`: a Git
    /// option.
    /// Giving back `\s?` leaves a space where no value starts.
    fn git_pair(&mut self, group: usize, p: usize, name: &[u8], value: GitValue) -> Option<usize> {
        let name_end = self.ci(p, name)?;
        let colon = self.lit(name_end, b":")?;
        let start = self.ws01(colon);
        let end = self.git_value(start, value)?;
        self.capture(group, p, name_end);
        self.capture(group + 1, name_end, colon);
        self.capture(group + 2, start, end);
        Some(end)
    }

    /// `(?i)\s*(NAME)(:)\s?(VALUE)`: an option of a commit.
    pub(in crate::mermaid) fn git_option(
        &mut self,
        p: usize,
        name: &[u8],
        value: GitValue,
    ) -> Option<usize> {
        let start = self.ws(p);
        self.git_pair(1, start, name, value)
    }

    /// `(?i)^\s*(checkout)\s*([^"\s]*)`.
    pub(in crate::mermaid) fn checkout(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word = self.ci(start, b"checkout")?;
        let name = self.ws(word);
        let end = self.class_run(name, |c| c != '"' && !is_space(c));
        self.capture(1, start, word);
        self.capture(2, name, end);
        Some(end)
    }

    /// `(?i)^\s*(WORD)\s*([^"\s]*)\s*(?:(OPTION)(:)\s?(VALUE))?`: a branch
    /// with its order, or a merge with its tag.
    pub(in crate::mermaid) fn branch_or_merge(
        &mut self,
        p: usize,
        word: &[u8],
        option: &[u8],
        value: GitValue,
    ) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word_end = self.ci(start, word)?;
        let name = self.ws(word_end);
        let name_end = self.class_run(name, |c| c != '"' && !is_space(c));
        self.capture(1, start, word_end);
        self.capture(2, name, name_end);
        let rest = self.ws(name_end);
        Some(self.git_pair(3, rest, option, value).unwrap_or(rest))
    }

    /// `(?i)^\s*(cherry-pick)\s+(id)(:)\s*("[^\n"]*")`.
    pub(in crate::mermaid) fn cherry_pick(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word = self.ci(start, b"cherry-pick")?;
        let id = self.ws1(word)?;
        let id_end = self.ci(id, b"id")?;
        let colon = self.lit(id_end, b":")?;
        let text = self.ws(colon);
        let end = self.git_value(text, GitValue::Quoted)?;
        for (group, from, to) in [
            (1, start, word),
            (2, id, id_end),
            (3, id_end, colon),
            (4, text, end),
        ] {
            self.capture(group, from, to);
        }
        Some(end)
    }
}
