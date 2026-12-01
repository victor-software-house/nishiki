//! Feature-gated re-exports of `nishiki-core` internal modules used by
//! subsets of compiled languages.

#[cfg(any(
    feature = "lang-asm",
    feature = "lang-astro",
    feature = "lang-cmake",
    feature = "lang-coffee",
    feature = "lang-common-lisp",
    feature = "lang-hlsl",
    feature = "lang-html",
    feature = "lang-javascript",
    feature = "lang-jsx",
    feature = "lang-objective-c",
    feature = "lang-pascal",
    feature = "lang-postcss",
    feature = "lang-shaderlab",
    feature = "lang-tex",
    feature = "lang-tsx",
    feature = "lang-typescript"
))]
pub(crate) use nishiki_core::__internal::bytes;
#[cfg(any(
    feature = "lang-asm",
    feature = "lang-bat",
    feature = "lang-cmake",
    feature = "lang-common-lisp",
    feature = "lang-css",
    feature = "lang-haskell",
    feature = "lang-hlsl",
    feature = "lang-latex",
    feature = "lang-less",
    feature = "lang-markdown",
    feature = "lang-mermaid",
    feature = "lang-pascal",
    feature = "lang-php",
    feature = "lang-powershell",
    feature = "lang-sql",
    feature = "lang-vb",
    feature = "_php-family"
))]
pub(crate) use nishiki_core::__internal::case_fold;
#[cfg(any(
    feature = "lang-hcl",
    feature = "lang-json",
    feature = "lang-toml",
    feature = "lang-yaml"
))]
pub(crate) use nishiki_core::__internal::emit;
#[cfg(any(feature = "_rule-tables", feature = "lang-c"))]
pub(crate) use nishiki_core::__internal::fnv;
#[cfg(feature = "_space")]
pub(crate) use nishiki_core::__internal::space;
#[cfg(feature = "_utf8")]
pub(crate) use nishiki_core::__internal::utf8;

/// Streaming multi-line document, defaulting to built-in [`crate::Language`]
/// syntaxes.
pub type Document<S = crate::Language> = nishiki_core::Document<S>;

/// Line-by-line highlighter, defaulting to built-in [`crate::Language`]
/// syntaxes.
pub type Highlighter<S = crate::Language> = nishiki_core::Highlighter<S>;
