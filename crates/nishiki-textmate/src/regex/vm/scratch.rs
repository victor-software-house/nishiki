//! Reusable search buffers for the regex backtracking VM.

use super::super::program::Program;
use super::{Entry, MAX_CALLS, UNSET};

/// Reusable search buffers; once grown, searches allocate nothing.
#[derive(Debug)]
pub struct Scratch {
    pub(crate) slots: Vec<u32>,
    pub(super) regs: Vec<u32>,
    pub(super) stack: Vec<Entry>,
    pub(super) calls: Vec<(u32, u32)>,
    pub(super) max_calls: usize,
    pub(super) call_limit_hit: bool,
}

impl Default for Scratch {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            regs: Vec::new(),
            stack: Vec::new(),
            calls: Vec::new(),
            max_calls: MAX_CALLS,
            call_limit_hit: false,
        }
    }
}

impl Scratch {
    /// Sets the maximum subroutine call depth for subsequent searches.
    #[inline]
    pub(crate) fn set_max_calls(&mut self, max_calls: usize) {
        self.max_calls = max_calls;
    }

    /// Clears the subroutine-call-limit flag before a search begins.
    #[inline]
    pub(crate) fn clear_call_limit_hit(&mut self) {
        self.call_limit_hit = false;
    }

    /// Whether the most recent search exceeded the subroutine call depth limit.
    #[inline]
    #[must_use]
    pub(crate) fn call_limit_hit(&self) -> bool {
        self.call_limit_hit
    }

    /// How many groups the last pattern run had, the whole match included.
    #[must_use]
    pub fn group_count(&self) -> usize {
        self.slots.len() / 2
    }

    /// The bytes group `index` matched in the last successful search.
    #[must_use]
    pub fn group(&self, index: usize) -> Option<(usize, usize)> {
        let start = *self.slots.get(index * 2)?;
        let end = *self.slots.get(index * 2 + 1)?;
        (start != UNSET && end != UNSET).then(|| {
            (
                usize::try_from(start).unwrap_or(usize::MAX),
                usize::try_from(end).unwrap_or(usize::MAX),
            )
        })
    }

    /// Readies the buffers for a pattern.
    pub(in crate::regex) fn reset(&mut self, program: &Program) {
        self.slots.clear();
        self.slots.resize((program.groups + 1) * 2, UNSET);
        self.regs.clear();
        self.regs.resize(program.regs, UNSET);
        self.stack.clear();
        self.calls.clear();
        self.call_limit_hit = false;
    }

    /// Whether the buffers are as [`Scratch::reset`] leaves them: what an
    /// attempt at one position needs, and what a failed one restores.
    pub(crate) fn is_clear(&self) -> bool {
        self.slots.iter().all(|&slot| slot == UNSET)
            && self.regs.iter().all(|&reg| reg == UNSET)
            && self.stack.is_empty()
            && self.calls.is_empty()
    }
}
