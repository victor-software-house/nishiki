//! Zero-allocation ASCII case-insensitive binary search over sorted static
//! language, alias, and file-type tables.

use nishiki_core::SyntaxIdentity;

use crate::shiki_table::{ALIASES, LANGUAGES};

/// Maximum length of a stack-folded ASCII key (language id, alias, filename,
/// or extension).
pub(crate) const MAX_KEY_LEN: usize = 64;

/// Extra aliases beyond `shiki`'s `bundledLanguagesInfo` (for modelines,
/// shebangs, and common shorthand names).
pub(crate) const EXTRA_ALIASES: &[(&str, &str)] = &[
    ("assembly", "asm"),
    ("batch", "bat"),
    ("c-sharp", "csharp"),
    ("c_sharp", "csharp"),
    ("cc", "cpp"),
    ("conf", "ini"),
    ("cplusplus", "cpp"),
    ("cxx", "cpp"),
    ("dosbatch", "bat"),
    ("elisp", "emacs-lisp"),
    ("fishshell", "fish"),
    ("go-template", "go-template"),
    ("gohtml", "go-template"),
    ("golang", "go"),
    ("gotmpl", "go-template"),
    ("hcl2", "hcl"),
    ("htm", "html"),
    ("javascriptreact", "jsx"),
    ("jinja-html", "jinja"),
    ("jinja2", "jinja"),
    ("jq", "jq"),
    ("js-jsx", "jsx"),
    ("json5", "json5"),
    ("jsonlines", "jsonl"),
    ("ksh", "shellscript"),
    ("markdown", "markdown"),
    ("ndjson", "jsonl"),
    ("nodejs", "javascript"),
    ("objc", "objective-c"),
    ("objcpp", "objective-cpp"),
    ("objectivec", "objective-c"),
    ("objectivecpp", "objective-cpp"),
    ("pcss", "postcss"),
    ("posh", "powershell"),
    ("protobuf", "proto"),
    ("pwsh", "powershell"),
    ("py3", "python"),
    ("python2", "python"),
    ("python3", "python"),
    ("rego", "rego"),
    ("rhtml", "erb"),
    ("sass", "sass"),
    ("scss", "scss"),
    ("sh", "shellscript"),
    ("shell-script", "shellscript"),
    ("shellscript", "shellscript"),
    ("tf", "terraform"),
    ("ts-tsx", "tsx"),
    ("typescriptreact", "tsx"),
    ("vbnet", "vb"),
    ("xhtml", "html"),
];

/// Trims and ASCII-lowercases `key` into stack buffer `buf`.
#[inline]
fn fold_key<'a>(key: &str, buf: &'a mut [u8; MAX_KEY_LEN]) -> Option<&'a str> {
    let trimmed = key.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_KEY_LEN {
        return None;
    }
    for (dst, &byte) in buf.iter_mut().zip(trimmed.as_bytes()) {
        *dst = byte.to_ascii_lowercase();
    }
    str::from_utf8(buf.get(..trimmed.len())?).ok()
}

/// Binary-searches a sorted `(key, value)` slice for `folded` and returns its
/// value.
#[inline]
fn binary_lookup(table: &[(&'static str, &'static str)], folded: &str) -> Option<&'static str> {
    let idx = table
        .binary_search_by_key(&folded, |&(entry, _)| entry)
        .ok()?;
    table.get(idx).map(|&(_, value)| value)
}

/// Binary-searches a sorted `&[(&str, &str)]` table case-insensitively without
/// allocating.
#[inline]
pub(crate) fn find_ci<'a>(table: &'a [(&'static str, &'static str)], key: &str) -> Option<&'a str> {
    let mut buf = [0_u8; MAX_KEY_LEN];
    let folded = fold_key(key, &mut buf)?;
    binary_lookup(table, folded)
}

/// Resolves `name` to its canonical Shiki language id without allocating.
#[inline]
pub(crate) fn canonical_id(name: &str) -> Option<&'static str> {
    let mut buf = [0_u8; MAX_KEY_LEN];
    let folded = fold_key(name, &mut buf)?;
    if let Ok(idx) = LANGUAGES.binary_search_by_key(&folded, |&(id, _)| id) {
        return LANGUAGES.get(idx).map(|&(id, _)| id);
    }
    binary_lookup(ALIASES, folded).or_else(|| binary_lookup(EXTRA_ALIASES, folded))
}

/// Returns the root `TextMate` scope for a canonical Shiki language id.
#[inline]
pub(crate) fn scope_of(canonical: &str) -> Option<&'static str> {
    let idx = LANGUAGES
        .binary_search_by_key(&canonical, |&(id, _)| id)
        .ok()?;
    let &(_, scope) = LANGUAGES.get(idx)?;
    (!scope.is_empty()).then_some(scope)
}

/// Returns a function-free [`SyntaxIdentity`] for `name`.
#[inline]
pub(crate) fn identity_of(name: &str) -> Option<SyntaxIdentity> {
    let id = canonical_id(name)?;
    let grammar_scope = scope_of(id).unwrap_or("");
    Some(SyntaxIdentity {
        id,
        grammar_scope,
        halts: false,
        pops_host: false,
        reads_scopes: &[],
    })
}

/// Returns `true` when `canonical` matches any id or alias in `allowed`.
#[inline]
pub(crate) fn is_allowed(canonical: &str, allowed: &[&str]) -> bool {
    allowed.iter().any(|&entry| {
        entry.eq_ignore_ascii_case(canonical)
            || canonical_id(entry).is_some_and(|id| id == canonical)
    })
}
