//! The matchers: for each regular expression of the Git Rebase grammar, the
//! function that decides whether it matches at a position and where.
//! A matcher records the capture groups the grammar names with
//! [`Lexer::capture`]. The engine names them.

use super::{engine::Lexer, grammar::Pattern};
use crate::classes;

/// Commit commands in the alternation order of `patterns[1]` in
/// `git-rebase.json`, longest first where a short alias shares a prefix.
const COMMIT_COMMANDS: &[&[u8]] = &[
    b"pick", b"reword", b"edit", b"squash", b"fixup", b"drop", b"p", b"r", b"e", b"s", b"f", b"d",
];

/// Exec commands in alternation order, longest first.
const EXEC_COMMANDS: &[&[u8]] = &[b"exec", b"x"];

/// Break commands in alternation order, longest first.
const BREAK_COMMANDS: &[&[u8]] = &[b"break", b"b"];

impl Lexer<'_> {
    /// Whether `pattern` matches at byte `p`, returning its end byte.
    pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        match pattern {
            Pattern::RootAt0 => self.match_comment(),
            Pattern::RootAt1 => self.match_commit_command(),
            Pattern::RootAt2 => self.match_exec_command(),
            Pattern::RootAt3 => self.match_break_command(),
        }
    }

    /// Matches the first prefix in `prefixes` at byte `start`, returning its
    /// end byte.
    fn match_prefix(&self, start: usize, prefixes: &[&[u8]]) -> Option<usize> {
        prefixes
            .iter()
            .find(|&&prefix| self.starts(start, prefix))
            .map(|prefix| start + prefix.len())
    }

    /// Matches `^\s*(#).*$\n?`.
    fn match_comment(&mut self) -> Option<usize> {
        let hash = self.skip_spaces(0);
        if !self.starts(hash, b"#") {
            return None;
        }
        self.capture(1, hash, hash + 1);
        let lim = self.lim();
        Some(if self.nl { lim + 1 } else { lim })
    }

    /// Matches `^\s*(pick|p|reword|r|edit|e|squash|s|fixup|f|drop|d)\
    /// s+([0-9a-f]+)\s+(.*)$`.
    fn match_commit_command(&mut self) -> Option<usize> {
        let cmd_start = self.skip_spaces(0);
        let cmd_end = self.match_prefix(cmd_start, COMMIT_COMMANDS)?;
        let ws1_end = self.skip_spaces(cmd_end);
        if ws1_end == cmd_end {
            return None;
        }
        let sha_start = ws1_end;
        let sha_end = self.skip(sha_start, |b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if sha_end == sha_start {
            return None;
        }
        let (msg_start, match_end) = self.match_ws_rest(sha_end)?;
        self.capture(1, cmd_start, cmd_end);
        self.capture(2, sha_start, sha_end);
        self.capture(3, msg_start, match_end);
        Some(match_end)
    }

    /// Matches `^\s*(exec|x)\s+(.*)$`.
    fn match_exec_command(&mut self) -> Option<usize> {
        let cmd_start = self.skip_spaces(0);
        let cmd_end = self.match_prefix(cmd_start, EXEC_COMMANDS)?;
        let (body_start, match_end) = self.match_ws_rest(cmd_end)?;
        self.capture(1, cmd_start, cmd_end);
        self.capture(2, body_start, match_end);
        Some(match_end)
    }

    /// Matches `^\s*(b(?:reak|))\s*$`.
    fn match_break_command(&mut self) -> Option<usize> {
        let cmd_start = self.skip_spaces(0);
        let cmd_end = self.match_prefix(cmd_start, BREAK_COMMANDS)?;
        let ws_end = self.skip_spaces(cmd_end);
        let lim = self.lim();
        if ws_end != lim {
            return None;
        }
        self.capture(1, cmd_start, cmd_end);
        Some(if self.nl { lim + 1 } else { lim })
    }

    /// Matches `\s+(.*)$` starting at `p`, accounting for the trailing line
    /// feed when `self.nl` is set.
    fn match_ws_rest(&self, p: usize) -> Option<(usize, usize)> {
        let ws_end = self.skip_spaces(p);
        let lim = self.lim();
        match (ws_end < lim, ws_end > p, self.nl) {
            (true, true, _) => Some((ws_end, lim)),
            (false, _, true) => Some((lim + 1, lim + 1)),
            (false, true, false) => Some((lim, lim)),
            _ => None,
        }
    }

    /// Skips a run of Unicode `\s` characters starting at `p`.
    fn skip_spaces(&self, p: usize) -> usize {
        let mut i = p;
        while let Some((c, next)) = self.char_at(i) {
            if classes::is_space(c) {
                i = next;
            } else {
                break;
            }
        }
        self.spend(i - p);
        i
    }
}
