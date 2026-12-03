//! Flow sequences, flow mappings and flow pairs.

use super::super::scope::S;
use super::super::state::Rule;
use super::{Lexer, is_flow_indicator};

impl Lexer<'_> {
    pub(super) fn open_flow(&mut self, p: usize) -> usize {
        let seq = self.s[p] == b'[';
        self.gap(p);
        let rule = if seq {
            Rule::FlowSequence
        } else {
            Rule::FlowMapping
        };
        if !self.push(rule, 0) {
            return self.token(p, p + 1, &[]);
        }
        let leaf = if seq {
            S::PunctSeqBegin
        } else {
            S::PunctMapBegin
        };
        self.tok(p + 1, &[leaf]);
        p + 1
    }

    pub(super) fn flow_step(&mut self, p: usize) -> usize {
        let b = self.s[p];
        if self.blank_at(p) > 0 {
            return self.skip_blanks(p);
        }
        match b {
            b'#' if self.comment_at(p) => self.comment(p),
            b'[' | b'{' => self.open_flow(p),
            b']' | b'}' => self.close_flow(p),
            b'?' => {
                if self.top() == Rule::Pair {
                    let bare = self.blank_or_end(p + 1) || is_flow_indicator(self.at(p + 1));
                    return if bare {
                        self.token(p, p + 1, &[])
                    } else {
                        self.plain(p)
                    };
                }
                self.gap(p);
                if self.push(Rule::Explicit, 0) {
                    self.tok(p + 1, &[S::PunctKeyValueBegin]);
                    p + 1
                } else {
                    self.token(p, p + 1, &[])
                }
            }
            b'-' if self.blank_or_end(p + 1) || is_flow_indicator(self.at(p + 1)) => {
                self.token(p, p + 1, &[])
            }
            b'#' | b'|' | b'>' | b'@' | b'`' | b'%' => self.token(p, p + 1, &[]),
            b',' => {
                self.gap(p);
                self.pop_pair_and_explicit();
                let leaf = if self.top() == Rule::FlowMapping {
                    S::PunctMapSep
                } else {
                    S::PunctSeqSep
                };
                self.token(p, p + 1, &[leaf])
            }
            b':' if self.at(p + 1) == 0
                || self.blank_at(p + 1) > 0
                || is_flow_indicator(self.at(p + 1)) =>
            {
                self.pair(p)
            }
            b'&' => self.anchor(p),
            b'!' => self.tag(p),
            b'*' => self.alias(p),
            b'"' | b'\'' => self.quoted(p),
            _ => self.plain(p),
        }
    }

    /// `:` of a flow pair: it opens the pair's value.
    fn pair(&mut self, p: usize) -> usize {
        if self.top() == Rule::Pair {
            return self.token(p, p + 1, &[]);
        }
        self.gap(p);
        self.tok(p + 1, &[S::MetaFlowPair, S::PunctKeyValue]);
        self.push(Rule::Pair, 0);
        p + 1
    }

    /// Closes the open pair and explicit key.
    /// They end where their collection's next entry, or its end, begins.
    fn pop_pair_and_explicit(&mut self) {
        while matches!(self.top(), Rule::Pair | Rule::Explicit) {
            self.em.pop();
        }
    }

    /// `]` or `}`: the end of the flow collection it matches.
    fn close_flow(&mut self, p: usize) -> usize {
        let want = if self.s[p] == b']' {
            Rule::FlowSequence
        } else {
            Rule::FlowMapping
        };
        self.gap(p);
        self.pop_pair_and_explicit();
        if self.top() != want {
            return self.token(p, p + 1, &[]);
        }
        let leaf = if want == Rule::FlowSequence {
            S::PunctSeqEnd
        } else {
            S::PunctMapEnd
        };
        self.tok(p + 1, &[leaf]);
        self.em.pop();
        p + 1
    }
}
