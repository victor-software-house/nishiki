//! The languages nishiki highlights: one table of rows, from which the
//! `Language` enum and every function that has an arm per language are
//! generated.
//!
//! Past fifty languages, LLVM treats each arm of a dispatch as a cold call
//! site, with an inline threshold of 45.
//! A language's entry wrapper costs more than that, so it would become a
//! call once its arm turned cold.
//!
//! Each arm of [`Language::start`] and [`Language::lex_embedded`] therefore
//! calls a nested function of its own, whose one caller is that arm.
//! Inside the nested function, the wrapper sits on a warm path.
//!
//! LLVM then decides it as it did at fewer languages.
//! The nested function itself may stay a call.
//! Each arm then costs at most one call, whatever the number of languages.

mod syntax;
#[macro_use]
mod macros;
#[macro_use]
mod rows_s_z;
#[macro_use]
mod rows_l_r;
#[macro_use]
mod rows_g_l;
#[macro_use]
mod rows_a_g;

use nishiki_core::__internal::context::Context as CoreContext;
#[cfg(all(feature = "_textmate", feature = "_hand-lexers"))]
use nishiki_core::__internal::hand_off::HandOffCall;
#[cfg(feature = "_textmate")]
use nishiki_core::HandOffTarget;
#[cfg(all(feature = "_textmate", feature = "_hand-lexers"))]
use nishiki_core::SyntaxIdentity;
pub use syntax::ParseLanguageError;

use crate::arena::Arena;
#[cfg(feature = "lang-json")]
use crate::json::Dialect as JsonDialect;
use crate::limits::Finished;
#[cfg(all(feature = "_textmate", feature = "_hand-lexers"))]
use crate::scope::TABLES;
use crate::scratch::Scratches;
#[cfg(any(
    feature = "lang-typescript",
    feature = "lang-javascript",
    feature = "lang-jsx",
    feature = "lang-tsx"
))]
use crate::typescript::Dialect as TypeScriptDialect;

/// Every language's [`Language::index`] is its position in [`Language::ALL`].
#[cfg(feature = "lang-markdown")]
const _: () = {
    let mut rest = Language::ALL;
    let mut i = 0;
    while let [language, tail @ ..] = rest {
        assert!(language.index() == i, "Language::ALL is out of order");
        i += 1;
        rest = tail;
    }
};

rows_a_g!();

impl Language {
    /// The language Shiki identifies by `name`, its id or one of its aliases,
    /// such as `"rust"` or `"rs"`; ASCII case is ignored.
    ///
    /// ```
    /// use nishiki_langs::Language;
    ///
    /// # #[cfg(all(feature = "lang-rust", feature = "lang-markdown"))]
    /// # {
    /// assert_eq!(Language::from_name("RS"), Some(Language::Rust));
    /// assert_eq!(Language::from_name("MD"), Some(Language::Markdown));
    /// # }
    /// assert_eq!(Language::from_name("cobol"), None);
    /// ```
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|language| {
            language
                .names()
                .iter()
                .any(|known| known.eq_ignore_ascii_case(name))
        })
    }

    /// Whether the language can end the rule that embeds it within a line.
    /// The language's grammar has a root `match` that can match an empty text
    /// without advancing.
    /// vscode-textmate then pops the innermost rule, the one that embeds the
    /// language ([`StopReason::PopHost`]).
    /// Less is the one: `(;)|(?=[)}])`.
    ///
    /// Markdown calls it for a fence's language.
    /// The engine for loaded grammars calls it for a hand-off's language.
    /// Both then lex through [`Language::lex_until`], so the language can
    /// report the pop.
    ///
    /// `codegen/src/fence_stops.rs`, run by `mise run codegen -- --check`,
    /// recomputes the list from the committed grammars that Markdown's fences
    /// include. It fails when the list differs, which keeps it true.
    /// It is one comparison instead of a `match`, so no row's flag reaches the
    /// lowering of Markdown's `step`.
    #[cfg(any(
        feature = "lang-markdown",
        all(feature = "_textmate", feature = "_hand-lexers")
    ))]
    pub(crate) const fn pops_host(self) -> bool {
        #[cfg(feature = "lang-less")]
        {
            matches!(self, Self::Less)
        }
        #[cfg(not(feature = "lang-less"))]
        {
            let _ = self;
            false
        }
    }
}

/// Per-line lexing context parameterized by the compiled languages' scratch.
pub(crate) type Context<'a> = CoreContext<'a, Scratches>;

#[cfg(any(
    feature = "_rule-engine",
    feature = "lang-shell",
    feature = "lang-html",
    feature = "lang-xml",
    feature = "lang-blade"
))]
pub(crate) use nishiki_core::__internal::context::Halts;
#[cfg(any(feature = "_rule-engine", feature = "lang-markdown"))]
pub(crate) use nishiki_core::__internal::context::NO_HALTS;
#[cfg(any(
    feature = "_rule-engine",
    feature = "lang-markdown",
    feature = "lang-shell"
))]
pub(crate) use nishiki_core::__internal::context::Parts;
#[cfg(feature = "_embedding")]
pub(crate) use nishiki_core::__internal::context::Places;
#[cfg(feature = "_rule-tables")]
pub(crate) use nishiki_core::__internal::context::RootStart;
#[cfg(any(
    feature = "_rule-engine",
    feature = "lang-html",
    feature = "lang-xml",
    feature = "lang-markdown",
    all(
        test,
        any(
            feature = "lang-json",
            feature = "lang-less",
            feature = "lang-postcss",
            feature = "lang-yaml"
        )
    )
))]
pub(crate) use nishiki_core::__internal::context::StopReason;
#[cfg(any(
    feature = "_embedding",
    feature = "lang-vue",
    feature = "lang-markdown"
))]
pub(crate) use nishiki_core::__internal::context::cut_tokens;
#[cfg(any(feature = "lang-html", feature = "lang-xml"))]
pub(crate) use nishiki_core::__internal::context::halt_before;
pub(crate) use nishiki_core::__internal::context::{Halt, Line, Stopped};
