//! Matchers: words.

mod functions;
mod keywords;
mod modifiers;
mod nested;
mod properties;
mod stdlib_protocols;
mod stdlib_structs;

use super::super::engine::Lexer;
use crate::classes::is_letter;
use crate::rules::Chars;

impl Lexer<'_> {
    /// `\b` and then one of `list`, as the whole word.
    /// `list` is sorted.
    /// Every word of a list is a run of word characters.
    /// The word that ends at a `\b` is therefore the whole run.
    fn listed(&self, p: usize, list: &[&[u8]]) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        self.listed_run(p, list)
    }

    /// One of `list` as the whole run of word characters at `p`, where the
    /// character before `p` is already known not to be one.
    fn listed_run(&self, p: usize, list: &[&[u8]]) -> Option<usize> {
        let end = self.word_end(p);
        list.binary_search(&self.text(p, end))
            .is_ok()
            .then_some(end)
    }

    /// `(?=\s*[...])`, where `opens` lists the accepted bytes.
    fn ahead_open(&self, i: usize, opens: &[u8]) -> bool {
        opens.contains(&self.at(self.space_end(i)))
    }

    /// `` `?[_\p{L}] `` at `i`, after the blanks the caller skipped.
    fn ahead_ident(&self, i: usize) -> bool {
        let start = i + usize::from(self.at(i) == b'`');
        self.char_at(start)
            .is_some_and(|(c, _)| c == '_' || is_letter(c))
    }
}
