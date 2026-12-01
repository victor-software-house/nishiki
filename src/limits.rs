//! Re-exports of `nishiki-core`'s limit types, gated by the features that
//! reference each item inside this crate.

pub(crate) use nishiki_core::__internal::limits::Finished;
#[cfg(any(
    feature = "_language",
    all(test, feature = "_textmate", feature = "json")
))]
pub(crate) use nishiki_core::__internal::limits::Steps;
#[cfg(any(
    feature = "_language",
    all(test, feature = "_textmate", feature = "json")
))]
pub(crate) use nishiki_core::Limit;
#[cfg(any(
    feature = "_rule-engine",
    all(test, feature = "_textmate", feature = "json"),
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
#[cfg(all(test, feature = "_textmate", feature = "json"))]
pub(crate) use nishiki_core::Work;
