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
    let mut prev_end = 0_usize;
    let mut current: Option<(usize, usize, Stack, K)> = None;
    for &token in tokens {
        let start = prev_end;
        let end = token.end().min(line.len());
        prev_end = end.max(start);
        if end <= start || line.get(start..end).is_none() {
            continue;
        }
        let stack = token.stack();
        let key = resolve(ctx, stack);
        match current {
            Some((cur_start, cur_end, cur_stack, cur_key))
                if cur_key == key && start == cur_end =>
            {
                current = Some((cur_start, end, cur_stack, cur_key));
            }
            Some((cur_start, cur_end, cur_stack, cur_key)) => {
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
                    );
                }
                current = Some((start, end, stack, key));
            }
            None => {
                current = Some((start, end, stack, key));
            }
        }
    }
    if let Some((cur_start, cur_end, cur_stack, cur_key)) = current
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

impl<'a, K, F> CoalescedRuns<'a, K, F>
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
mod tests {
    use nishiki_core::{RuleScope, Theme, ThemeRule, ThemeSource};

    use super::*;
    use crate::{StackCache, StyleKey};

    #[test]
    fn merges_adjacent_equal_styles_and_skips_empty_tokens() {
        let line = "let x = 1 + 2;";
        let tokens = [
            Token::from_parts(3, Stack::from_raw(1)),
            Token::from_parts(3, Stack::from_raw(2)), // zero-width
            Token::from_parts(4, Stack::from_raw(3)),
            Token::from_parts(5, Stack::from_raw(4)),
            Token::from_parts(8, Stack::from_raw(5)),
            Token::from_parts(14, Stack::from_raw(6)),
        ];
        // Stacks 1, 3, 4 map to key 10; stacks 5, 6 map to key 20.
        let runs: Vec<_> =
            coalesce_runs(
                line,
                &tokens,
                |stack| {
                    if stack.raw() <= 4 { 10_u8 } else { 20_u8 }
                },
            )
            .collect();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].text, "let x");
        assert_eq!(runs[0].start, 0);
        assert_eq!(runs[0].end, 5);
        assert_eq!(runs[0].key, 10);
        assert_eq!(runs[0].first_stack, Stack::from_raw(1));
        assert_eq!(runs[1].text, " = 1 + 2;");
        assert_eq!(runs[1].start, 5);
        assert_eq!(runs[1].end, 14);
        assert_eq!(runs[1].key, 20);
        assert_eq!(runs[1].first_stack, Stack::from_raw(5));
    }

    #[test]
    fn preserves_distinct_css_variable_runs_with_same_fallback_hex() {
        let theme = Theme::new(ThemeSource::new().with_rules(vec![
            ThemeRule::new()
                .with_scope(RuleScope::Selectors("keyword".into()))
                .with_foreground("var(--tok-keyword)"),
            ThemeRule::new()
                .with_scope(RuleScope::Selectors("string".into()))
                .with_foreground("var(--tok-string)"),
        ]));
        let kw_key = StyleKey::from_style(theme.style(["keyword"]));
        let str_key = StyleKey::from_style(theme.style(["string"]));
        let tokens = [
            Token::from_parts(3, Stack::from_raw(1)),
            Token::from_parts(8, Stack::from_raw(2)),
        ];
        let runs: Vec<_> = coalesce_runs("let\"str\"", &tokens, |stack| {
            if stack.raw() == 1 { kw_key } else { str_key }
        })
        .collect();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].text, "let");
        assert_eq!(runs[1].text, "\"str\"");
    }

    #[test]
    fn warm_multiline_pass_with_stack_cache_allocates_zero_bytes() {
        let theme = Theme::new(ThemeSource::new().with_rules(vec![
            ThemeRule::new()
                .with_scope(RuleScope::Selectors("keyword".into()))
                .with_foreground("#ff00aa"),
            ThemeRule::new()
                .with_scope(RuleScope::Selectors("string".into()))
                .with_foreground("#00ffaa"),
        ]));
        let kw = StyleKey::from_style(theme.style(["keyword"]));
        let string = StyleKey::from_style(theme.style(["string"]));
        let plain = StyleKey::from_style(theme.defaults());
        let lines = [
            (
                "fn main() {",
                [
                    Token::from_parts(2, Stack::from_raw(1)),
                    Token::from_parts(11, Stack::from_raw(0)),
                ],
            ),
            (
                "    \"hello\"",
                [
                    Token::from_parts(4, Stack::from_raw(0)),
                    Token::from_parts(11, Stack::from_raw(2)),
                ],
            ),
        ];

        let mut cache = StackCache::<StyleKey>::new();
        cache.prepare(1, &theme, None);
        let mut out = String::with_capacity(256);

        let render_doc = |cache: &mut StackCache<StyleKey>, out: &mut String| {
            out.clear();
            for (line, tokens) in &lines {
                for_each_run(
                    line,
                    tokens,
                    cache,
                    |cache, stack| {
                        let (key, _) = cache.get_or_insert_with(stack, |s, buf| {
                            let (k, tag) = match s.raw() {
                                1 => (kw, "<span class=\"kw\">"),
                                2 => (string, "<span class=\"str\">"),
                                _ => (plain, "<span>"),
                            };
                            buf.push_str(tag);
                            k
                        });
                        key
                    },
                    |cache, run| {
                        let tag = cache.cached_slice(run.first_stack).unwrap_or_default();
                        out.push_str(tag);
                        out.push_str(run.text);
                        out.push_str("</span>");
                    },
                );
                out.push('\n');
            }
        };

        // Cold pass warms the cache and output buffer.
        render_doc(&mut cache, &mut out);
        assert!(out.contains("<span class=\"kw\">fn</span>"));

        // Warm second pass performs zero allocations.
        let allocs = nishiki_alloc_count::measure(|| {
            render_doc(&mut cache, &mut out);
        });
        assert_eq!(allocs.allocations, 0);
        assert_eq!(allocs.bytes, 0);
    }
}
