//! Where the image rule's title scans stop, kept per line.
//!
//! An image's title runs from its opening byte to the first closing byte
//! that the final parenthesis follows.
//! The scan for that byte also stops at a newline or at the end of the text.
//!
//! Scans from different titles that share a closing byte reach the same
//! stops.
//! The first stop at or after a position is also the first stop at or after
//! every later position up to it.
//!
//! The memo keeps, for each closing byte, the span the last scan crossed.
//! A later scan that reaches that span jumps to its stop.
//! A line of `![a](` repeated then reads each byte once, not once per image.

/// The byte that closes an image's title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shut {
    /// `)`, after a title opened by `(`.
    Paren,
    /// `"`.
    Double,
    /// `'`.
    Single,
}

impl Shut {
    const fn index(self) -> usize {
        match self {
            Self::Paren => 0,
            Self::Double => 1,
            Self::Single => 2,
        }
    }
}

/// The memo of where title scans stop.
///
/// It lives in the box of [`Runs`](super::runs::Runs).
/// The runs' per-line reset forgets it too.
#[derive(Debug, Default)]
pub(crate) struct Titles {
    /// The line's address and length, and the end of its text.
    text: Option<(usize, usize, usize)>,
    /// For each closing byte, the last span a scan crossed: its start and its
    /// stop.
    /// Every position in the span has that stop as its first stop.
    spans: [Option<(usize, usize)>; 3],
}

impl Titles {
    /// Forgets the spans of the last line.
    pub(crate) fn forget(&mut self) {
        self.text = None;
    }

    /// The first position at or after `from` where `is_stop` holds, and how
    /// many positions this call stepped past.
    /// `text` is the line's address and length, and the end of its text.
    /// `is_stop` must hold at the end of the text.
    pub(crate) fn stop(
        &mut self,
        text: (usize, usize, usize),
        shut: Shut,
        from: usize,
        mut is_stop: impl FnMut(usize) -> bool,
    ) -> (usize, usize) {
        if self.text != Some(text) {
            self.text = Some(text);
            self.spans = [None; 3];
        }
        let slot = &mut self.spans[shut.index()];
        let mut i = from;
        let (start, stop) = loop {
            if let Some((start, stop)) = *slot
                && start <= i
                && i <= stop
            {
                break (start.min(from), stop);
            }
            if is_stop(i) {
                break (from, i);
            }
            i += 1;
        };
        *slot = Some((start, stop));
        (stop, i - from)
    }
}

#[cfg(test)]
mod tests;
