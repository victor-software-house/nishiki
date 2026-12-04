//! Adjacent same-style token coalescing iterator.
//!
//! `TextMate` grammars frequently emit consecutive punctuation, whitespace, and
//! identifier tokens that resolve to the same theme style. Merging those runs
//! before emitting HTML markup or ANSI escape sequences cuts output size and
//! span count with zero heap allocations.

use std::fmt;
use std::iter::FusedIterator;

use nishiki_core::{Stack, Token};

/// A contiguous byte range of a source line whose tokens share one resolved
/// style key `K`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Run<'a, K> {
    /// Text covered by the merged tokens.
    pub text: &'a str,
    /// Inclusive byte start offset in the source line.
    pub start: usize,
    /// Exclusive byte end offset in the source line.
    pub end: usize,
    /// Shared style key for every token merged into this run.
    pub key: K,
    /// Scope stack of the first token in the merged run.
    pub first_stack: Stack,
}

/// Iterator that merges adjacent non-empty tokens sharing an equal resolved
/// style key `K`.
///
/// Constructed by [`coalesce_runs`]. Allocates nothing on the heap.
pub struct CoalescedRuns<'a, K, F> {
    line: &'a str,
    tokens: &'a [Token],
    resolve: F,
    cursor: usize,
    prev_end: usize,
    pending: Option<(usize, usize, Stack, K)>,
}

impl<K: fmt::Debug, F> fmt::Debug for CoalescedRuns<'_, K, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CoalescedRuns")
            .field(
                "remaining_tokens",
                &self.tokens.len().saturating_sub(self.cursor),
            )
            .field("prev_end", &self.prev_end)
            .field("pending", &self.pending)
            .finish()
    }
}

/// Merges adjacent non-empty tokens of `line` whose `resolve(ctx, stack)` keys
/// compare equal, invoking `visit(ctx, run)` on each merged [`Run`].
///
/// Unlike [`coalesce_runs`], threading `ctx` sequentially through `resolve`
/// and `visit` avoids keeping a simultaneous mutable borrow on a
/// [`StackCache`](crate::StackCache) across the loop body.
pub fn for_each_run<'a, C, K, R, V>(
    line: &'a str,
    tokens: &'a [Token],
    ctx: &mut C,
    mut resolve: R,
    mut visit: V,
) where
    K: Copy + Eq,
    R: FnMut(&mut C, Stack) -> K,
    V: FnMut(&mut C, Run<'a, K>),
{
    for_each_run_with_payload(
        line,
        tokens,
        ctx,
        |ctx, stack| (resolve(ctx, stack), ()),
        |ctx, run, ()| visit(ctx, run),
    );
}

/// Like [`for_each_run`], carrying a cached payload from the first token of
/// each merged run directly into `visit` so callers avoid a second lookup.
#[inline]
pub(crate) fn for_each_run_with_payload<'a, C, K, P, R, V>(
    line: &'a str,
    tokens: &'a [Token],
    ctx: &mut C,
    mut resolve: R,
    mut visit: V,
) where
    K: Copy + Eq,
    P: Copy,
    R: FnMut(&mut C, Stack) -> (K, P),
    V: FnMut(&mut C, Run<'a, K>, P),
{
    let mut prev_end = 0_usize;
    let mut current: Option<(usize, usize, Stack, K, P)> = None;
    for &token in tokens {
        let start = prev_end;
        let end = token.end().min(line.len());
        prev_end = end.max(start);
        if end <= start || line.get(start..end).is_none() {
            continue;
        }
        let stack = token.stack();
        let (key, payload) = resolve(ctx, stack);
        match current {
            Some((cur_start, cur_end, cur_stack, cur_key, cur_payload))
                if cur_key == key && start == cur_end =>
            {
                current = Some((cur_start, end, cur_stack, cur_key, cur_payload));
            }
            Some((cur_start, cur_end, cur_stack, cur_key, cur_payload)) => {
                if let Some(text) = line.get(cur_start..cur_end) {
                    visit(
                        ctx,
                        Run {
                            text,
                            start: cur_start,
                            end: cur_end,
                            key: cur_key,
                            first_stack: cur_stack,
                        },
                        cur_payload,
                    );
                }
                current = Some((start, end, stack, key, payload));
            }
            None => {
                current = Some((start, end, stack, key, payload));
            }
        }
    }
    if let Some((cur_start, cur_end, cur_stack, cur_key, cur_payload)) = current
        && let Some(text) = line.get(cur_start..cur_end)
    {
        visit(
            ctx,
            Run {
                text,
                start: cur_start,
                end: cur_end,
                key: cur_key,
                first_stack: cur_stack,
            },
            cur_payload,
        );
    }
}

/// Returns an iterator that merges adjacent non-empty tokens of `line` whose
/// `resolve(token.stack())` keys compare equal.
///
/// Zero-width tokens are skipped without splitting equal runs on either side.
/// Offsets outside `line` or off UTF-8 boundaries are skipped safely without
/// panicking.
#[inline]
#[must_use]
pub fn coalesce_runs<'a, K, F>(
    line: &'a str,
    tokens: &'a [Token],
    resolve: F,
) -> CoalescedRuns<'a, K, F>
where
    K: Copy + Eq,
    F: FnMut(Stack) -> K,
{
    CoalescedRuns {
        line,
        tokens,
        resolve,
        cursor: 0,
        prev_end: 0,
        pending: None,
    }
}

impl<K, F> CoalescedRuns<'_, K, F>
where
    K: Copy + Eq,
    F: FnMut(Stack) -> K,
{
    fn next_non_empty(&mut self) -> Option<(usize, usize, Stack, K)> {
        while let Some(&token) = self.tokens.get(self.cursor) {
            self.cursor += 1;
            let start = self.prev_end;
            let end = token.end().min(self.line.len());
            self.prev_end = end.max(start);
            if end <= start || self.line.get(start..end).is_none() {
                continue;
            }
            let stack = token.stack();
            let key = (self.resolve)(stack);
            return Some((start, end, stack, key));
        }
        None
    }
}

impl<'a, K, F> Iterator for CoalescedRuns<'a, K, F>
where
    K: Copy + Eq,
    F: FnMut(Stack) -> K,
{
    type Item = Run<'a, K>;

    fn next(&mut self) -> Option<Self::Item> {
        let (start, mut end, first_stack, key) = match self.pending.take() {
            Some(item) => item,
            None => self.next_non_empty()?,
        };
        while let Some((next_start, next_end, next_stack, next_key)) = self.next_non_empty() {
            if next_key == key && next_start == end {
                end = next_end;
            } else {
                self.pending = Some((next_start, next_end, next_stack, next_key));
                break;
            }
        }
        let text = self.line.get(start..end)?;
        Some(Run {
            text,
            start,
            end,
            key,
            first_stack,
        })
    }
}

impl<K, F> FusedIterator for CoalescedRuns<'_, K, F>
where
    K: Copy + Eq,
    F: FnMut(Stack) -> K,
{
}

#[cfg(test)]
mod tests;
