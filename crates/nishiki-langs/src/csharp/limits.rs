//! Stack-buffer sizing for C# matchers.
//! Configurable recursion and segment bounds live on
//! [`Limits`](nishiki_core::Limits).

/// Inline stack capacity for dotted names in a base-class constructor call
/// before spilling to a heap vector when `Limits::max_qualified_segments`
/// permits more.
pub(super) const MAX_CALL_NAMES: usize = 32;

/// Keeps dotted-call start offsets on the stack up to [`MAX_CALL_NAMES`],
/// spilling to a `Vec` only when a caller raised or disabled
/// `Limits::max_qualified_segments`.
pub(super) struct CallEnds {
    stack: [usize; MAX_CALL_NAMES + 1],
    spilled: Vec<usize>,
    count: usize,
}

impl CallEnds {
    pub(super) fn new(start: usize) -> Self {
        Self {
            stack: [start; MAX_CALL_NAMES + 1],
            spilled: Vec::new(),
            count: 0,
        }
    }

    pub(super) fn count(&self) -> usize {
        self.count
    }

    pub(super) fn push(&mut self, offset: usize) {
        self.count += 1;
        if let Some(slot) = self.stack.get_mut(self.count) {
            *slot = offset;
        } else {
            if self.spilled.is_empty() {
                self.spilled.extend_from_slice(&self.stack);
            }
            self.spilled.push(offset);
        }
    }

    pub(super) fn as_slice(&self) -> &[usize] {
        if self.spilled.is_empty() {
            self.stack.get(..=self.count).unwrap_or(&self.stack)
        } else {
            &self.spilled
        }
    }
}
