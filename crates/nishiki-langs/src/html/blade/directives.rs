//! Blade `@directive` word lists and directive/section boundary matchers.

use super::Blade;
use crate::{classes, utf8};

/// The directives whose `(…)` contains PHP, lowered: `(?i:auth|break|…)`.
pub(super) const ARGS_PHP: [&[u8]; 71] = [
    b"auth",
    b"aware",
    b"break",
    b"can",
    b"canany",
    b"cannot",
    b"case",
    b"checked",
    b"choice",
    b"class",
    b"component",
    b"continue",
    b"dd",
    b"disabled",
    b"dump",
    b"each",
    b"elsecan",
    b"elsecanany",
    b"elsecannot",
    b"elseif",
    b"empty",
    b"env",
    b"error",
    b"extends",
    b"finished",
    b"for",
    b"foreach",
    b"forelse",
    b"guest",
    b"hassection",
    b"if",
    b"include",
    b"includefirst",
    b"includeif",
    b"includeunless",
    b"includewhen",
    b"inject",
    b"isset",
    b"js",
    b"json",
    b"lang",
    b"livewire",
    b"method",
    b"once",
    b"php",
    b"prepend",
    b"prependonce",
    b"production",
    b"props",
    b"push",
    b"pushif",
    b"pushonce",
    b"readonly",
    b"required",
    b"section",
    b"sectionmissing",
    b"selected",
    b"servers",
    b"slack",
    b"slot",
    b"stack",
    b"story",
    b"style",
    b"switch",
    b"task",
    b"unless",
    b"unset",
    b"use",
    b"vite",
    b"while",
    b"yield",
];

/// The directives whose `(…)` is a comment, lowered.
pub(super) const ARGS_COMMENT: [&[u8]; 37] = [
    b"append",
    b"default",
    b"else",
    b"endauth",
    b"endcan",
    b"endcanany",
    b"endcannot",
    b"endcomponent",
    b"endempty",
    b"endenv",
    b"enderror",
    b"endfinished",
    b"endfor",
    b"endforeach",
    b"endforelse",
    b"endguest",
    b"endif",
    b"endisset",
    b"endlang",
    b"endonce",
    b"endprepend",
    b"endprependonce",
    b"endproduction",
    b"endpush",
    b"endpushif",
    b"endpushonce",
    b"endsection",
    b"endslot",
    b"endstory",
    b"endswitch",
    b"endtask",
    b"endunless",
    b"endwhile",
    b"overwrite",
    b"parent",
    b"show",
    b"stop",
];

/// The directives that stand alone, as the grammar spells them.
pub(super) const KEYWORDS: [&[u8]; 15] = [
    b"append",
    b"break",
    b"continue",
    b"csrf",
    b"default",
    b"each",
    b"else",
    b"livewireScripts",
    b"livewireStyles",
    b"overwrite",
    b"parent",
    b"sectionMissing",
    b"show",
    b"stack",
    b"stop",
];

/// The directives that open or close a block, lowered, after an optional `end`.
pub(super) const BLOCKS: [&[u8]; 32] = [
    b"auth",
    b"can",
    b"canany",
    b"cannot",
    b"component",
    b"empty",
    b"env",
    b"error",
    b"finished",
    b"for",
    b"foreach",
    b"forelse",
    b"guest",
    b"if",
    b"isset",
    b"lang",
    b"once",
    b"prepend",
    b"prependonce",
    b"production",
    b"push",
    b"pushif",
    b"pushonce",
    b"section",
    b"session",
    b"slot",
    b"story",
    b"switch",
    b"task",
    b"unless",
    b"verbatim",
    b"while",
];

/// Patterns 6 to 14 at an `@`.
pub(super) fn directive(s: &[u8], p: usize) -> Option<(Blade, usize)> {
    let before = p.checked_sub(1).and_then(|at| s.get(at)).copied();
    if before.is_some_and(is_directive_word) {
        return None;
    }
    let name = p + 1;
    let letters = name
        + s.get(name..)
            .unwrap_or_default()
            .iter()
            .take_while(|b| b.is_ascii_alphabetic())
            .count();
    let word = s.get(name..letters).unwrap_or_default();
    let paren = blanks_end(s, letters);
    let opens = s.get(paren) == Some(&b'(');
    let bounded = !word_at(s, letters);
    let ends_php = word.eq_ignore_ascii_case(b"endphp") || word.eq_ignore_ascii_case(b"endsetup");
    if opens && listed(&ARGS_PHP, word, LetterCase::Folded) {
        Some((Blade::Directive(paren), paren + 1))
    } else if opens && listed(&ARGS_COMMENT, word, LetterCase::Folded) {
        Some((
            Blade::ArgumentsComment {
                paren,
                ends_php: false,
            },
            paren + 1,
        ))
    } else if bounded
        && (listed(&KEYWORDS, word, LetterCase::Exact)
            || listed(&BLOCKS, word, LetterCase::Folded)
            || word
                .strip_prefix(b"end")
                .is_some_and(|rest| listed(&BLOCKS, rest, LetterCase::Folded)))
    {
        Some((Blade::Keyword, letters))
    } else if bounded && (word.eq_ignore_ascii_case(b"php") || word.eq_ignore_ascii_case(b"setup"))
    {
        Some((Blade::PhpSection, letters))
    } else if ends_php && opens {
        Some((
            Blade::ArgumentsComment {
                paren,
                ends_php: true,
            },
            paren + 1,
        ))
    } else if ends_php && bounded {
        Some((Blade::EndPhp, letters))
    } else {
        let mut end = word_run(s, name);
        if end == name {
            return None;
        }
        if s.get(end..end + 3) == Some(b"::w") {
            end = end
                + 2
                + s.get(end + 2..)
                    .unwrap_or_default()
                    .iter()
                    .take_while(|&&b| b == b'w')
                    .count();
        }
        let paren = blanks_end(s, end);
        if s.get(paren) == Some(&b'(') {
            Some((Blade::Custom(paren), paren + 1))
        } else {
            (!word_at(s, end)).then_some((Blade::Function, end))
        }
    }
}

/// `(?<![0-9@-Z_a-z])(?=@(?i:end(?:php|setup))\b)`: the end of an `@php`
/// section, before `@endphp` or `@endsetup`.
pub(super) fn ends_section(s: &[u8], p: usize) -> bool {
    if s.get(p) != Some(&b'@')
        || p.checked_sub(1)
            .and_then(|at| s.get(at))
            .is_some_and(|&b| is_directive_word(b))
    {
        return false;
    }
    let name = p + 1;
    let letters = name
        + s.get(name..)
            .unwrap_or_default()
            .iter()
            .take_while(|b| b.is_ascii_alphabetic())
            .count();
    let word = s.get(name..letters).unwrap_or_default();
    (word.eq_ignore_ascii_case(b"endphp") || word.eq_ignore_ascii_case(b"endsetup"))
        && !word_at(s, letters)
}

/// Whether `b` is a byte of `[0-9@-Z_a-z]`, which may not stand before a
/// directive's `@`.
fn is_directive_word(b: u8) -> bool {
    b.is_ascii_digit() || matches!(b, b'@'..=b'Z' | b'_' | b'a'..=b'z')
}

/// How a word is compared with a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LetterCase {
    /// ASCII case is ignored.
    Folded,
    /// The case must match.
    Exact,
}

/// Whether `word` is in `list`, compared by the rule of `letter_case`.
fn listed(list: &[&[u8]], word: &[u8], letter_case: LetterCase) -> bool {
    !word.is_empty()
        && list.iter().any(|entry| {
            if letter_case == LetterCase::Folded {
                entry.eq_ignore_ascii_case(word)
            } else {
                *entry == word
            }
        })
}

/// The end of the run of spaces and tabs from `p`.
fn blanks_end(s: &[u8], p: usize) -> usize {
    p + s
        .get(p..)
        .unwrap_or_default()
        .iter()
        .take_while(|&&b| b == b' ' || b == b'\t')
        .count()
}

/// Whether a word character, `\w`, starts at `p`.
fn word_at(s: &[u8], p: usize) -> bool {
    utf8::char_at(s, p).is_some_and(|(c, _)| classes::is_word(c))
}

/// The end of the run of word characters, `\w+`, from `p`.
fn word_run(s: &[u8], mut p: usize) -> usize {
    while let Some((c, len)) = utf8::char_at(s, p) {
        if !classes::is_word(c) {
            break;
        }
        p += len;
    }
    p
}
