//! Embedded-language-aware provisional stability for streamed lines.
//!
//! When an incomplete line is lexed on each delta, trailing tokens whose
//! highlight depends on lookahead can change scope as more bytes arrive.
//! Examples include identifiers before `(` or `::`, unclosed HTML tags, and
//! Markdown fence headers.
//!
//! [`stable_boundary`] walks back past those tails so callers can commit
//! earlier bytes without flicker while keeping final tokens exact.

use crate::Token;
use crate::highlighter::Store;

/// How conservatively [`Freshness::Provisional`](crate::Freshness::Provisional)
/// defers trailing bytes of an incomplete line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Stability {
    /// Defer only the line's last token (`hold-last`).
    Fast,
    /// Walk back past lookahead-sensitive trailing tokens using the active
    /// scope language on the line.
    #[default]
    Balanced,
    /// Like [`Stability::Balanced`], and also defer declaration-modifier
    /// chains in TypeScript and C++ until statement punctuation arrives.
    ZeroFlicker,
}

/// Active language family on a provisional line, derived from token scopes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveLang {
    Markdown,
    Html,
    TypeScript,
    Cpp,
    Other,
}

/// Computes the byte offset up to which a provisional line's tokens are
/// considered stable under `stability`.
///
/// The returned offset is always a valid UTF-8 boundary in `text`, at most
/// `text.len()`, and never past the start of the last token.
#[must_use]
pub(super) fn stable_boundary(
    text: &str,
    tokens: &[Token],
    store: &Store,
    stability: Stability,
) -> usize {
    if text.is_empty() || tokens.is_empty() {
        return 0;
    }
    let last_start = tokens
        .len()
        .checked_sub(2)
        .and_then(|before| tokens.get(before))
        .copied()
        .map_or(0, Token::end);
    if stability == Stability::Fast {
        return last_start;
    }

    let lang = active_lang(tokens, store);
    if lang == ActiveLang::Markdown && is_markdown_fence_header(text) {
        return 0;
    }

    let mut idx = tokens.len() - 1;
    let mut saw_lookahead_tail = true;
    while idx > 0 {
        let prev_idx = idx - 1;
        let prev_start = token_start(tokens, prev_idx);
        let prev_end = tokens[prev_idx].end();
        let prev_text = text.get(prev_start..prev_end).unwrap_or_default();
        if prev_text.is_empty() {
            idx = prev_idx;
            continue;
        }
        if is_string_or_comment_body(tokens[prev_idx], prev_text, store) {
            break;
        }
        if is_horizontal_blank(prev_text) {
            idx = prev_idx;
            continue;
        }
        if saw_lookahead_tail && should_walk_back(prev_text, lang, stability) {
            idx = prev_idx;
            continue;
        }
        if is_combinable_operator_prefix(prev_text) {
            idx = prev_idx;
            saw_lookahead_tail = true;
            continue;
        }
        break;
    }

    let mut stable = token_start(tokens, idx).min(last_start);
    if matches!(lang, ActiveLang::Html | ActiveLang::TypeScript)
        && let Some(tag_open) = unclosed_tag_open(text, lang)
    {
        stable = stable.min(tag_open);
    }
    if lang == ActiveLang::Markdown
        && let Some(opener) = unclosed_markdown_inline(text)
    {
        stable = stable.min(opener);
    }
    stable.min(text.len())
}

/// Resolves the innermost embedded language scope on the line's last token.
fn active_lang(tokens: &[Token], store: &Store) -> ActiveLang {
    let Some(last) = tokens.last() else {
        return ActiveLang::Other;
    };
    for scope in store.scopes(last.stack()) {
        if let Some(lang) = classify_root_scope(scope) {
            return lang;
        }
    }
    ActiveLang::Other
}

/// Maps the root scope name of a grammar to its stability family.
fn classify_root_scope(scope: &str) -> Option<ActiveLang> {
    if scope == "text.html.markdown" || scope.starts_with("text.md") {
        return Some(ActiveLang::Markdown);
    }
    if scope.starts_with("text.html.") || scope.starts_with("text.xml") {
        return Some(ActiveLang::Html);
    }
    if scope.starts_with("source.ts")
        || scope.starts_with("source.tsx")
        || scope.starts_with("source.js")
        || scope.starts_with("source.jsx")
    {
        return Some(ActiveLang::TypeScript);
    }
    if scope == "source.cpp"
        || scope == "source.c"
        || scope == "source.objc"
        || scope == "source.objcpp"
    {
        return Some(ActiveLang::Cpp);
    }
    if scope.starts_with("source.") {
        return Some(ActiveLang::Other);
    }
    None
}

/// Start byte of `tokens[index]`.
#[inline]
fn token_start(tokens: &[Token], index: usize) -> usize {
    index
        .checked_sub(1)
        .and_then(|before| tokens.get(before))
        .copied()
        .map_or(0, Token::end)
}

/// Whether `text` consists only of spaces and tabs.
#[inline]
fn is_horizontal_blank(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| matches!(byte, b' ' | b'\t'))
}

/// Whether `token` is interior comment or string text safe to keep committed.
fn is_string_or_comment_body(token: Token, text: &str, store: &Store) -> bool {
    if matches!(
        text.as_bytes().last().copied(),
        Some(b'\\' | b'*' | b'{' | b'$' | b'%')
    ) {
        return false;
    }
    let Some(innermost) = store.scopes(token.stack()).next() else {
        return false;
    };
    innermost.starts_with("comment.") || innermost.starts_with("string.")
}

/// Whether `prev_text` can still change scope based on characters arriving
/// after it.
fn should_walk_back(prev_text: &str, lang: ActiveLang, stability: Stability) -> bool {
    if is_path_or_member_token(prev_text) {
        return true;
    }
    if is_identifier_like(prev_text) {
        return true;
    }
    if is_declaration_introducer(prev_text) {
        return true;
    }
    if stability == Stability::ZeroFlicker
        && matches!(lang, ActiveLang::TypeScript | ActiveLang::Cpp)
        && is_declaration_modifier(prev_text)
    {
        return true;
    }
    false
}

/// Whether `text` is a word, identifier, or numeric literal whose following
/// token can alter its scope (for example calls, paths, or labels).
fn is_identifier_like(text: &str) -> bool {
    let bytes = text.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    let Some(&last) = bytes.last() else {
        return false;
    };
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$');
    is_word(first) && is_word(last)
}

/// Path, member, or lifetime connector tokens that look ahead for the next
/// identifier.
fn is_path_or_member_token(text: &str) -> bool {
    matches!(text, "::" | "." | "?." | "->" | ":" | "&" | "'" | "#")
}

/// Short punctuation prefixes that can merge into a longer operator or comment
/// delimiter when another byte arrives.
fn is_combinable_operator_prefix(text: &str) -> bool {
    matches!(
        text,
        "/" | "*" | "-" | "+" | "<" | ">" | "=" | "!" | "|" | "^" | "%" | "?" | "\\" | "@" | "~"
    )
}

/// Keywords that pair with a following name in two-token grammar rules.
fn is_declaration_introducer(text: &str) -> bool {
    matches!(
        text,
        "fn" | "struct"
            | "enum"
            | "trait"
            | "type"
            | "mod"
            | "const"
            | "extern"
            | "def"
            | "class"
            | "func"
            | "function"
            | "interface"
            | "let"
            | "var"
            | "use"
            | "import"
            | "package"
            | "namespace"
    )
}

/// Declaration modifiers deferred under [`Stability::ZeroFlicker`] in
/// TypeScript and C++.
fn is_declaration_modifier(text: &str) -> bool {
    matches!(
        text,
        "export"
            | "default"
            | "public"
            | "private"
            | "protected"
            | "readonly"
            | "abstract"
            | "static"
            | "async"
            | "declare"
            | "override"
            | "virtual"
            | "inline"
            | "constexpr"
            | "consteval"
            | "constinit"
            | "template"
            | "typename"
            | "friend"
            | "mutable"
            | "volatile"
            | "unsigned"
            | "signed"
            | "short"
            | "long"
    )
}

/// Whether `text` begins a Markdown fenced code block opener (` ``` ` or
/// `~~~`) after up to three leading spaces.
fn is_markdown_fence_header(text: &str) -> bool {
    let bytes = text.as_bytes();
    let spaces = bytes
        .iter()
        .take(3)
        .take_while(|&&byte| byte == b' ')
        .count();
    let rest = bytes.get(spaces..).unwrap_or_default();
    rest.starts_with(b"```") || rest.starts_with(b"~~~")
}

/// Byte offset of an unclosed `<tag...` header at the end of `text`, if any.
fn unclosed_tag_open(text: &str, lang: ActiveLang) -> Option<usize> {
    let bytes = text.as_bytes();
    let lt = memchr::memrchr(b'<', bytes)?;
    if memchr::memchr(b'>', bytes.get(lt + 1..).unwrap_or_default()).is_some() {
        return None;
    }
    let after = bytes.get(lt + 1).copied();
    let looks_like_tag = match after {
        None => lang == ActiveLang::Html,
        Some(byte) => byte.is_ascii_alphabetic() || matches!(byte, b'/' | b'!' | b'?'),
    };
    looks_like_tag.then_some(lt)
}

/// Earliest unclosed inline backtick, link bracket, or emphasis marker in a
/// Markdown prose line.
fn unclosed_markdown_inline(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut earliest: Option<usize> = None;

    // Track backtick code spans first so markers inside closed spans are
    // ignored.
    let mut code_open: Option<(usize, usize)> = None;
    let mut link_open: Option<usize> = None;
    let mut star_open: Option<usize> = None;
    let leading_spaces = bytes
        .iter()
        .take(3)
        .take_while(|&&byte| byte == b' ')
        .count();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'\\' && code_open.is_none() {
            i += 2;
            continue;
        }
        if byte == b'`' {
            let start = i;
            while bytes.get(i) == Some(&b'`') {
                i += 1;
            }
            let width = i - start;
            match code_open {
                Some((_, open_width)) if open_width == width => code_open = None,
                Some(_) => {}
                None => code_open = Some((start, width)),
            }
            continue;
        }
        if code_open.is_some() {
            i += 1;
            continue;
        }
        match byte {
            b'[' if link_open.is_none() => link_open = Some(i),
            b']' if link_open.is_some() => match bytes.get(i + 1) {
                None => {}
                Some(&b'(') => {
                    if let Some(close) =
                        memchr::memchr(b')', bytes.get(i + 2..).unwrap_or_default())
                    {
                        link_open = None;
                        i += 2 + close + 1;
                        continue;
                    }
                }
                Some(_) => link_open = None,
            },
            b'*' => {
                let start = i;
                while bytes.get(i) == Some(&b'*') {
                    i += 1;
                }
                let is_list_bullet =
                    start == leading_spaces && i - start == 1 && bytes.get(i) == Some(&b' ');
                if !is_list_bullet {
                    star_open = star_open.is_none().then_some(start);
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }

    for candidate in [code_open.map(|(at, _)| at), link_open, star_open]
        .into_iter()
        .flatten()
    {
        earliest = Some(earliest.map_or(candidate, |best| best.min(candidate)));
    }
    earliest
}
