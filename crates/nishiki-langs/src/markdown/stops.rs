//! Where emphasis's look-ahead stops, kept per line.
//!
//! Bold and italic look ahead from their opening delimiter.
//! The look-ahead steps over units: tags, code spans, escapes, links and
//! single characters.
//! It stops where a closing delimiter could follow, or at the end of the text.
//!
//! Look-aheads from different openers reach the same positions, and from a
//! shared position they stop at the same place.
//! The memo keeps, for each position a long look-ahead passed, where it
//! stopped.
//! A later look-ahead that reaches such a position jumps to the stop.
//! Each position is then walked once per emphasis `Opener` on the line.

/// The steps a look-ahead takes before it uses the memo.
/// Most look-aheads stop sooner and never touch it.
/// Past this many steps, every position is walked at most once.
/// Near the line's end, a look-ahead takes fewer steps than this, and that
/// shortfall is a fixed term per line, below this number squared.
///
/// Each opener can take this many plain steps.
/// The default work budget gives the three bytes of an opener `*a ` 192 steps.
/// 128 fits under that and measured faster on the Markdown fixtures than 64.
/// At 256, a long line of `*a ` runs out of work.
pub(crate) const PLAIN_STEPS: usize = 128;

/// The delimiter that opens an emphasis, and whether it is bold or italic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opener {
    BoldStar,
    BoldUnderscore,
    ItalicStar,
    ItalicUnderscore,
}

/// What one step of a look-ahead did.
pub(crate) enum Step {
    /// It moved on to this position.
    Next(usize),
    /// It stopped where it was.
    Stop,
    /// The line ran out of work.
    GiveUp,
}

/// The memo of where look-aheads stop.
///
/// It lives in the box of [`Runs`](super::runs::Runs), which the first long
/// look-ahead allocates.
/// The runs' per-line reset forgets it too.
/// A line therefore pays one test for both.
#[derive(Debug, Default)]
pub(crate) struct Stops {
    /// The line's address and length, and the end of its text.
    text: Option<(usize, usize, usize)>,
    /// Bumped whenever `text` changes.
    /// Old entries therefore need no clearing.
    generation: u32,
    /// For each `Opener`, for each position, the generation and the stop.
    memo: [Vec<(u32, usize)>; 4],
    /// The positions the current look-ahead passed.
    path: Vec<usize>,
}

impl Stops {
    /// Forgets the stops of the last line.
    pub(crate) fn forget(&mut self) {
        self.text = None;
    }

    /// Where a long look-ahead that `step` takes stops, from `start`.
    /// The caller takes the first steps itself, [`PLAIN_STEPS`] of them on
    /// the lexer's path.
    /// `text` is the line's address and length, and the end of its text.
    /// None means the line ran out of work.
    pub(crate) fn walk(
        &mut self,
        text: (usize, usize, usize),
        opener: Opener,
        start: usize,
        mut step: impl FnMut(usize) -> Step,
    ) -> Option<usize> {
        if self.text != Some(text) {
            self.text = Some(text);
            self.generation = self.generation.wrapping_add(1);
            if self.generation == 0 {
                self.generation = 1;
                for memo in &mut self.memo {
                    memo.clear();
                }
            }
        }
        let generation = self.generation;
        let Self {
            memo,
            path,
            text: _,
            generation: _,
        } = self;
        let [bold_star, bold_under, italic_star, italic_under] = memo;
        let memo = match opener {
            Opener::BoldStar => bold_star,
            Opener::BoldUnderscore => bold_under,
            Opener::ItalicStar => italic_star,
            Opener::ItalicUnderscore => italic_under,
        };
        path.clear();
        let mut q = start;
        let found = loop {
            if let Some(&(seen, stop)) = memo.get(q)
                && seen == generation
            {
                break Some(stop);
            }
            path.push(q);
            match step(q) {
                Step::Next(next) => q = next,
                Step::Stop => break Some(q),
                Step::GiveUp => break None,
            }
        };
        if let Some(stop) = found {
            for &at in path.iter() {
                if memo.len() <= at {
                    memo.resize(at + 1, (0, 0));
                }
                if let Some(slot) = memo.get_mut(at) {
                    *slot = (generation, stop);
                }
            }
        }
        found
    }
}
