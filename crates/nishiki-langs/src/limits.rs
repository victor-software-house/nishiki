//! Re-exports of `nishiki-core`'s limit types, gated by the features that
//! reference each item inside this crate.

pub(crate) use nishiki_core::__internal::limits::Finished;
#[cfg(feature = "_language")]
pub(crate) use nishiki_core::__internal::limits::Steps;
#[cfg(feature = "_language")]
pub(crate) use nishiki_core::Limit;
#[cfg(any(
    feature = "_rule-engine",
    feature = "lang-dockerfile",
    feature = "lang-html",
    feature = "lang-ini",
    feature = "lang-javascript",
    feature = "lang-jsx",
    feature = "lang-markdown",
    feature = "lang-rust",
    feature = "lang-shell",
    feature = "lang-tsx",
    feature = "lang-typescript",
    feature = "lang-xml"
))]
pub(crate) use nishiki_core::Limits;
pub(crate) use nishiki_core::LineReport;

/// Whether a match moves the line forward.
#[cfg(any(feature = "_rule-engine", feature = "lang-shell"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Progress {
    /// It ends after the position.
    Advanced,
    /// It ends at the position, so the same match could repeat for ever.
    Stalled,
}

#[cfg(any(feature = "_rule-engine", feature = "lang-shell"))]
impl Progress {
    /// The progress of a match that ends at `end` from the position `pos`.
    #[inline]
    pub(crate) const fn between(pos: usize, end: usize) -> Self {
        if end > pos { Self::Advanced } else { Self::Stalled }
    }
}
