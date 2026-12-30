//! Git Commit Message, with the scopes of the `git-commit` grammar that Shiki
//! bundles.
//!
//! The grammar has three regions, all anchored at column 0:
//! - an embedded diff starting at `diff --git` that runs to end of input and
//!   delegates to the compiled `diff` lexer;
//! - a message region starting on any non-`#` line whose first line is scoped
//!   as a subject with 50- and 72-character length warnings;
//! - a metadata region of `#` comment lines with status highlights on `#\t`
//!   entries.
//!
//! An empty line leaves the state unchanged, matching Shiki.

mod scope;

use memchr::memchr;
use nishiki_core::Stack;
pub(crate) use scope::NAMES;
use scope::S;

use crate::{
    Token,
    arena::{Arena, ROOT},
    diff,
    language::{Context, Line},
    limits::{Finished, Limit, Steps},
    tag,
};

/// The high byte that marks a frame as one of the git-commit lexer's.
const TAG: u16 = tag::GIT_COMMIT;

/// The maximum Unicode scalar values in a normal subject line.
const SUBJECT_SOFT_LIMIT: usize = 50;

/// The extra Unicode scalar values before the hard limit (50 + 22 = 72).
const SUBJECT_WARN_EXTRA: usize = 22;

/// Open contexts of the git-commit grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    /// Document root (`text.git-commit`, or the fence's base stack).
    Root,
    /// `meta.scope.message.git-commit`, entered on a non-`#` line.
    Message,
    /// `meta.scope.metadata.git-commit` with
    /// `comment.line.number-sign.git-commit`.
    Metadata,
    /// `meta.embedded.diff.git-commit` carrying the embedded `diff` lexer's
    /// state.
    EmbeddedDiff,
}

impl Rule {
    /// Frame code with this lexer's tag in the high byte.
    const fn code(self) -> u16 {
        let low = match self {
            Self::Root => 0,
            Self::Message => 1,
            Self::Metadata => 2,
            Self::EmbeddedDiff => 3,
        };
        TAG | low
    }

    /// Decodes a frame's rule code back into a `Rule`.
    const fn decode(code: u16) -> Self {
        match code & 0x00ff {
            1 => Self::Message,
            2 => Self::Metadata,
            3 => Self::EmbeddedDiff,
            _ => Self::Root,
        }
    }
}

/// The state at the start of a git-commit document whose scopes sit on `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    let stack = arena.child(base, S::Source.scope()).unwrap_or(base);
    arena
        .push(ROOT, Rule::Root.code(), 0, stack)
        .unwrap_or(ROOT)
}

/// The state at the start of a git-commit fence in Markdown whose scopes sit
/// on `base`, without a root `text.git-commit` scope of its own.
#[cfg(feature = "_start-embedded")]
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    arena.push(ROOT, Rule::Root.code(), 0, base).unwrap_or(ROOT)
}

/// Lexes `line` from `state` under the crate's one lexer contract.
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    let (bytes, start) = (line.text.as_bytes(), line.start);
    if bytes.len() <= start {
        return Finished::unspent(state);
    }

    let frame = cx.arena.frame(state);
    let rule = Rule::decode(frame.rule);

    match (rule, start) {
        (Rule::EmbeddedDiff, _) => {
            lex_embedded_diff(cx, line, state, frame.parent, frame.stack, frame.carried)
        }
        // All three region begin/end patterns are anchored with `^`.
        // When a Markdown container indents the fence, `^` never matches.
        (_, s) if s > 0 => {
            emit_span(cx, frame.stack, bytes.len());
            Finished::unspent(state)
        }
        (Rule::Root, 0) => lex_at_root(cx, state, line),
        (Rule::Message, 0) => {
            if bytes.starts_with(b"#") {
                enter_metadata(cx, frame.parent, bytes)
            } else {
                emit_span(cx, frame.stack, bytes.len());
                Finished::unspent(state)
            }
        }
        (Rule::Metadata, 0) => {
            if bytes.starts_with(b"#") {
                lex_metadata(cx, frame.stack, bytes);
                Finished::unspent(state)
            } else {
                lex_at_root(cx, frame.parent, line)
            }
        }
        _ => {
            emit_span(cx, frame.stack, bytes.len());
            Finished::unspent(state)
        }
    }
}

/// Dispatches a column-0 line from `Rule::Root`.
fn lex_at_root(cx: &mut Context<'_>, root_state: u32, line: Line<'_>) -> Finished {
    let bytes = line.text.as_bytes();
    if bytes.starts_with(b"diff --git") {
        enter_embedded_diff(cx, root_state, line)
    } else if bytes.starts_with(b"#") {
        enter_metadata(cx, root_state, bytes)
    } else {
        enter_message(cx, root_state, line.text)
    }
}

/// Enters `meta.embedded.diff.git-commit` and lexes `line` with `diff::lex`.
fn enter_embedded_diff(cx: &mut Context<'_>, root_state: u32, line: Line<'_>) -> Finished {
    let root_stack = cx.arena.frame(root_state).stack;
    if cx.limits.depth_reached(0) {
        cx.report.record(Limit::Depth);
        emit_span(cx, root_stack, line.text.len());
        return Finished::unspent(root_state);
    }
    let embed_stack = cx
        .arena
        .path(root_stack, [S::EmbeddedDiff.scope()], cx.report);
    let diff_state = diff::start(cx.arena, embed_stack);
    let embed_frame = push_frame(
        cx,
        root_state,
        Rule::EmbeddedDiff,
        diff_state,
        embed_stack,
        root_state,
    );
    lex_embedded_diff(cx, line, embed_frame, root_state, embed_stack, diff_state)
}

/// Delegates `line` to `diff::lex`, accounting for its spent steps.
fn lex_embedded_diff(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    parent: u32,
    stack: u32,
    diff_state: u32,
) -> Finished {
    let len = line.text.len().saturating_sub(line.start);
    let steps = Steps::new(cx.limits, len);
    let diff_done = diff::lex(cx, line, diff_state);
    let next_diff = steps.take_back(diff_done);
    let next_state = if next_diff == diff_state {
        state
    } else {
        push_frame(cx, parent, Rule::EmbeddedDiff, next_diff, stack, state)
    };
    steps.finish(next_state)
}

/// Enters `meta.scope.message.git-commit` and lexes its subject line.
fn enter_message(cx: &mut Context<'_>, root_state: u32, text: &str) -> Finished {
    let root_stack = cx.arena.frame(root_state).stack;
    if cx.limits.depth_reached(0) {
        cx.report.record(Limit::Depth);
        emit_span(cx, root_stack, text.len());
        return Finished::unspent(root_state);
    }
    let msg_stack = cx.arena.path(root_stack, [S::Message.scope()], cx.report);
    let msg_frame = push_frame(cx, root_state, Rule::Message, 0, msg_stack, root_state);
    lex_subject(cx, msg_stack, text);
    Finished::unspent(msg_frame)
}

/// Lexes `\G.{0,50}(.{0,22}(.*))$` on the first line of a message block.
fn lex_subject(cx: &mut Context<'_>, msg_stack: u32, text: &str) {
    let mut chars = text.char_indices();
    let split_50 = chars
        .nth(SUBJECT_SOFT_LIMIT)
        .map_or(text.len(), |(idx, _)| idx);
    let split_72 = if split_50 < text.len() {
        chars
            .nth(SUBJECT_WARN_EXTRA - 1)
            .map_or(text.len(), |(idx, _)| idx)
    } else {
        text.len()
    };

    let subject_stack = cx.arena.path(msg_stack, [S::Subject.scope()], cx.report);
    emit_span(cx, subject_stack, split_50);

    if split_50 < split_72 {
        let warn_stack =
            cx.arena
                .path(subject_stack, [S::LineTooLongDeprecated.scope()], cx.report);
        emit_span(cx, warn_stack, split_72);
    }

    if split_72 < text.len() {
        let illegal_stack = cx.arena.path(
            subject_stack,
            [
                S::LineTooLongDeprecated.scope(),
                S::LineTooLongIllegal.scope(),
            ],
            cx.report,
        );
        emit_span(cx, illegal_stack, text.len());
    }
}

/// Enters `meta.scope.metadata.git-commit` and lexes one `#` comment line.
fn enter_metadata(cx: &mut Context<'_>, root_state: u32, bytes: &[u8]) -> Finished {
    let root_stack = cx.arena.frame(root_state).stack;
    if cx.limits.depth_reached(0) {
        cx.report.record(Limit::Depth);
        emit_span(cx, root_stack, bytes.len());
        return Finished::unspent(root_state);
    }
    let meta_stack = cx.arena.path(
        root_stack,
        [S::Metadata.scope(), S::Comment.scope()],
        cx.report,
    );
    let meta_frame = push_frame(cx, root_state, Rule::Metadata, 0, meta_stack, root_state);
    lex_metadata(cx, meta_stack, bytes);
    Finished::unspent(meta_frame)
}

enum MetadataLine {
    Scoped(S),
    FileEntry { colon_abs: usize },
    Plain,
}

fn classify_metadata_line(rest: &[u8]) -> MetadataLine {
    match rest {
        _ if rest.starts_with(b"modified:") || rest.starts_with(b"renamed:") => {
            MetadataLine::Scoped(S::Changed)
        }
        _ if rest.starts_with(b"new file:") => MetadataLine::Scoped(S::Inserted),
        _ if rest.starts_with(b"deleted") => MetadataLine::Scoped(S::Deleted),
        _ => memchr(b':', rest)
            .filter(|&colon| colon > 0)
            .map_or(MetadataLine::Plain, |colon| MetadataLine::FileEntry {
                colon_abs: 2 + colon,
            }),
    }
}

/// Lexes a single `#` comment line inside `meta.scope.metadata.git-commit`.
fn lex_metadata(cx: &mut Context<'_>, meta_stack: u32, bytes: &[u8]) {
    let Some(rest) = bytes.strip_prefix(b"#\t") else {
        emit_span(cx, meta_stack, bytes.len());
        return;
    };

    match classify_metadata_line(rest) {
        MetadataLine::Scoped(leaf) => {
            emit_span(cx, meta_stack, 2);
            let stack = cx.arena.path(meta_stack, [leaf.scope()], cx.report);
            emit_span(cx, stack, bytes.len());
        }
        MetadataLine::FileEntry { colon_abs } => {
            let after_colon = colon_abs + 1;
            let spaces = bytes
                .get(after_colon..)
                .map_or(0, |tail| tail.iter().take_while(|&&b| b == b' ').count());
            let value_start = after_colon + spaces;

            emit_span(cx, meta_stack, 2);
            let key_stack = cx.arena.path(meta_stack, [S::FileType.scope()], cx.report);
            emit_span(cx, key_stack, colon_abs);
            emit_span(cx, meta_stack, value_start);
            if value_start < bytes.len() {
                let val_stack = cx.arena.path(meta_stack, [S::FileName.scope()], cx.report);
                emit_span(cx, val_stack, bytes.len());
            }
        }
        MetadataLine::Plain => emit_span(cx, meta_stack, bytes.len()),
    }
}

/// Pushes a frame onto the arena, recording `Limit::Nodes` on overflow.
fn push_frame(
    cx: &mut Context<'_>,
    parent: u32,
    rule: Rule,
    carried: u32,
    stack: u32,
    fallback: u32,
) -> u32 {
    cx.arena
        .push(parent, rule.code(), carried, stack)
        .unwrap_or_else(|| {
            cx.report.record(Limit::Nodes);
            fallback
        })
}

/// Appends one token ending at `end` with `stack`.
#[inline]
fn emit_span(cx: &mut Context<'_>, stack: u32, end: usize) {
    cx.out.push(Token::from_parts(end, Stack::from_raw(stack)));
}

#[cfg(test)]
mod tests;
