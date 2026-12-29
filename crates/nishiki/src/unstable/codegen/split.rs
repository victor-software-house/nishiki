//! A pattern whose scope name contains a group's text, as one pattern for each
//! alternative of that group.
//!
//! The grammar names such a pattern after the text a group matched.
//! `storage.modifier.$1.java` for `\b(extends|super)\b` names group 1.
//! `meta.at-rule.${3:/downcase}.css` names group 3, in lower case.
//!
//! Each alternative becomes its own pattern, with a fixed scope name.
//! Together the patterns match the same text as the one pattern.
//! The patterns take its place, in the group's order.
//!
//! The split ports `expandBackrefs`, `expandDynamic` and the hand-written
//! splits of the `oracle/<language>-grammar.ts` scripts.

use std::iter;

use super::{error::GenerateError, flatten::csharp_split, tables::Split};

/// One pattern of a split: its expression and the word it is named by.
pub(super) struct Variant {
    /// The pattern's expression.
    pub(super) regex: String,
    /// The ASCII letters that start the pattern's alternative, such as
    /// `class` for `class(?!\s+func)`.
    /// It is empty when the alternative starts with no letter.
    pub(super) word: String,
    /// Group number and alternative text to substitute into `$n` /
    /// `${n:/downcase}` scope names, when splitting an alternation.
    pub(super) scope_sub: Option<(usize, String)>,
    /// When `Some`, `(old_group, new_group)` pairs mapping original capture
    /// group indices onto the rewritten regex of an optional-group split
    /// variant (omitting dropped alternatives and the dynamic `$n` group).
    pub(super) capture_remap: Option<Vec<(u8, u8)>>,
    /// When `Some`, shared end-pattern id reused across every begin variant
    /// under [`Split::SharedEnd`].
    pub(super) shared_end_id: Option<String>,
}

/// The expression of each pattern that a match or begin `regex`, named with
/// `names`, becomes, or `None` when no name contains a group's text.
/// A begin passes its `end`, or its `while`.
///
/// A name contains group `n`'s text as `$n` or as `${n:/downcase}`.
/// Group `n` is the `n`th group that captures, as [`group`] counts them.
/// Each of its alternatives at its own level gives one pattern, so
/// `\b(class(?!\s+(?:func|var)\b)|struct)\b` gives two.
///
/// # Errors
///
/// [`GenerateError::Split`], naming `id` and `regex`, when:
///
/// - the names hold several groups, or the expression has no such group;
/// - the group is named, since its name would repeat in each pattern;
/// - `split` is [`Split::DropsGroup`] and a later group captures, since
///   dropping the group would change that group's number;
/// - `split` is [`Split::DropsGroup`] and `end` repeats the group, since the
///   begins of the split hold no such group;
/// - the group contains an inner capturing group, since splitting alternatives
///   can shift later group numbers;
/// - the group contains a bare inline option such as `(?i)`, since splitting
///   changes whether it applies to later alternatives.
pub(super) fn alternatives<'n>(
    regex: &str,
    end: Option<&str>,
    names: impl IntoIterator<Item = &'n str>,
    split: Split,
    id: &str,
) -> Result<Option<Vec<Variant>>, GenerateError> {
    if split == Split::None || (split == Split::SharedEnd && end.is_none()) {
        return Ok(None);
    }
    let refused = || GenerateError::Split {
        id: id.to_owned(),
        regex: regex.to_owned(),
    };
    let mut numbers = names.into_iter().flat_map(references).collect::<Vec<_>>();
    numbers.sort_unstable();
    numbers.dedup();
    let number = match *numbers {
        [] => return Ok(None),
        [number] => number,
        _ => return Err(refused()),
    };
    let (start, close) = group(regex, number).ok_or_else(refused)?;
    let words = regex.get(start + 1..close).ok_or_else(refused)?;
    if split == Split::SharedEnd {
        let expanded = csharp_split::expand_words(words).ok_or_else(refused)?;
        let shared_end = format!("{id}End");
        Ok(Some(
            expanded
                .into_iter()
                .map(|w| Variant {
                    regex: regex.to_owned(),
                    word: w.clone(),
                    scope_sub: Some((number, w)),
                    capture_remap: None,
                    shared_end_id: Some(shared_end.clone()),
                })
                .collect(),
        ))
    } else {
        let inner_capture = group(regex, number + 1).is_some_and(|(open, _)| open < close);
        let drops_conflict = split == Split::DropsGroup
            && (group(regex, number + 1).is_some() || end.is_some_and(|end| repeats(end, number)));
        if words.starts_with('?') || has_inline_flags(words) || inner_capture || drops_conflict {
            return Err(refused());
        }
        let before = regex.get(..start).ok_or_else(refused)?;
        let after = regex.get(close + 1..).ok_or_else(refused)?;
        Ok(Some(
            top_level(words)
                .into_iter()
                .map(|alternative| {
                    let w = word(alternative);
                    let head = alternative.split('(').next().unwrap_or(alternative);
                    let sub_text = if head.is_empty() { w.clone() } else { head.to_owned() };
                    Variant {
                        regex: if matches!(split, Split::KeepsGroup) {
                            format!("{before}({alternative}){after}")
                        } else {
                            format!("{before}{alternative}{after}")
                        },
                        word: w,
                        scope_sub: Some((number, sub_text)),
                        capture_remap: None,
                        shared_end_id: None,
                    }
                })
                .collect(),
        ))
    }
}

/// The expression of each pattern that a match `regex` becomes when only
/// its capture names, `names`, hold a group's text, or `None` when none
/// does.
///
/// The innermost group `(?:…)?` around the named group splits, whatever
/// groups lie between them:
///
/// - each of its alternatives gives one pattern, inside `(?:…)`;
/// - a last pattern leaves the group out.
///
/// So `1(?:(%)|(px|em)\b)?` gives `1(?:(%))`, `1(?:(px|em)\b)` and `1`.
/// The named group stays whole, and the language's code names its text.
///
/// # Errors
///
/// [`GenerateError::Split`], naming `id` and `regex`, when:
///
/// - the names hold several groups;
/// - no optional group contains the named one;
/// - the innermost one is lazy or possessive, `(?:…)??` or `(?:…)?+`, since the
///   split reads only a plain `?`;
/// - a group between them has several alternatives, or a `?`, `*` or `{` after
///   it, since the named group could then match nothing;
/// - the expression contains a numbered backreference (`\1`..`\9`), because
///   dropping alternatives can shift group numbers.
pub(super) fn optional_alternatives<'n>(
    regex: &str,
    names: impl IntoIterator<Item = &'n str>,
    id: &str,
) -> Result<Option<Vec<Variant>>, GenerateError> {
    let refused = || GenerateError::Split {
        id: id.to_owned(),
        regex: regex.to_owned(),
    };
    let mut numbers = names.into_iter().flat_map(references).collect::<Vec<_>>();
    numbers.sort_unstable();
    numbers.dedup();
    let number = match *numbers {
        [] => return Ok(None),
        [number] => number,
        _ => return Err(refused()),
    };
    (!has_numbered_backref(regex))
        .then_some(())
        .ok_or_else(refused)?;
    let (start, named_close) = group(regex, number).ok_or_else(refused)?;
    (!regex
        .get(named_close + 1..)
        .is_some_and(|rest| rest.starts_with(['?', '*', '{'])))
    .then_some(())
    .ok_or_else(refused)?;
    let (open, close) = spans(regex)
        .into_iter()
        .filter(|&(open, close)| {
            open < start
                && start < close
                && regex
                    .get(open..)
                    .is_some_and(|rest| rest.starts_with("(?:"))
                && regex
                    .get(close + 1..)
                    .is_some_and(|rest| rest.starts_with('?'))
        })
        .max_by_key(|&(open, _)| open)
        .ok_or_else(refused)?;
    (!regex
        .get(close + 2..)
        .is_some_and(|rest| rest.starts_with(['?', '+'])))
    .then_some(())
    .ok_or_else(refused)?;
    let between = spans(regex)
        .into_iter()
        .filter(|&(inner, end)| open < inner && inner < start && start < end);
    for (inner, end) in between {
        let inner_body = regex.get(inner + 1..end).ok_or_else(refused)?;
        let inner_rest = regex.get(inner..).unwrap_or_default();
        if top_level(inner_body).len() > 1
            || regex
                .get(end + 1..)
                .is_some_and(|rest| rest.starts_with(['?', '*', '{']))
            || inner_rest.starts_with("(?!")
            || inner_rest.starts_with("(?<!")
        {
            return Err(refused());
        }
    }
    let before = regex.get(..open).ok_or_else(refused)?;
    let inside = regex.get(open + 3..close).ok_or_else(refused)?;
    let after = regex.get(close + 2..).ok_or_else(refused)?;
    let before_groups = count_captures(before);
    let inside_groups = count_captures(inside);
    let after_groups = count_captures(after);
    let after_start = before_groups + inside_groups + 1;
    let mut next_group = before_groups + 1;
    let mut out = Vec::new();
    for alternative in top_level(inside) {
        let alt_count = count_captures(alternative);
        let remap = build_split_remap(
            before_groups,
            (next_group, alt_count),
            (after_start, after_groups),
            number,
        );
        next_group += alt_count;
        out.push(Variant {
            regex: format!("{before}(?:{alternative}){after}"),
            word: word(alternative),
            scope_sub: None,
            capture_remap: Some(remap),
            shared_end_id: None,
        });
    }
    let omitted_remap =
        build_split_remap(before_groups, (0, 0), (after_start, after_groups), number);
    out.push(Variant {
        regex: format!("{before}{after}"),
        word: "none".to_owned(),
        scope_sub: None,
        capture_remap: Some(omitted_remap),
        shared_end_id: None,
    });
    Ok(Some(out))
}

fn build_split_remap(
    before_groups: usize,
    alt: (usize, usize),
    after: (usize, usize),
    dropped: usize,
) -> Vec<(u8, u8)> {
    let (alt_start, alt_count) = alt;
    let (after_start, after_groups) = after;
    iter::once((0_usize, 0_usize))
        .chain((1..=before_groups).map(|g| (g, g)))
        .chain((0..alt_count).map(|i| (alt_start + i, before_groups + 1 + i)))
        .chain((0..after_groups).map(|i| (after_start + i, before_groups + alt_count + 1 + i)))
        .filter(|&(old, _)| old != dropped)
        .filter_map(|(old, new)| Some((u8::try_from(old).ok()?, u8::try_from(new).ok()?)))
        .collect()
}

/// Counts capturing groups in `regex`, ignoring escaped bytes and character
/// classes.
fn count_captures(regex: &str) -> usize {
    let bytes = regex.as_bytes();
    let mut count = 0_usize;
    let mut index = 0;
    while let Some(&b) = bytes.get(index) {
        match b {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'(' if bytes.get(index + 1..).is_some_and(captures) => count += 1,
            _ => {}
        }
        index += 1;
    }
    count
}

/// Whether `regex` contains a numbered backreference (`\1`..`\9`) outside
/// character classes.
fn has_numbered_backref(regex: &str) -> bool {
    let bytes = regex.as_bytes();
    let mut index = 0;
    while let Some(&b) = bytes.get(index) {
        match b {
            b'\\' => {
                if bytes
                    .get(index + 1)
                    .is_some_and(|b| (b'1'..=b'9').contains(b))
                {
                    return true;
                }
                index += 1;
            }
            b'[' => index = class_end(bytes, index),
            _ => {}
        }
        index += 1;
    }
    false
}

/// Replaces `$group` and `${group:/downcase}` placeholders in `scope` with
/// `text`.
pub(super) fn substitute_scope(scope: &str, group: usize, text: &str) -> String {
    if !scope.contains('$') {
        return scope.to_owned();
    }
    let braced = format!("${{{group}:/downcase}}");
    let after_braced = if scope.contains(&braced) {
        scope.replace(&braced, &text.to_ascii_lowercase())
    } else {
        scope.to_owned()
    };
    let token = format!("${group}");
    if !after_braced.contains(&token) {
        return after_braced;
    }
    let bytes = after_braced.as_bytes();
    let tbytes = token.as_bytes();
    let mut out = String::with_capacity(after_braced.len() + text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes.get(i..).is_some_and(|rest| rest.starts_with(tbytes))
            && !bytes.get(i + tbytes.len()).is_some_and(u8::is_ascii_digit)
        {
            out.push_str(text);
            i += tbytes.len();
        } else {
            let ch = after_braced
                .get(i..)
                .and_then(|rest| rest.chars().next())
                .unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// The byte offsets of each group's `(` and its matching `)`, in the order
/// the groups close.
///
/// Escaped bytes and character classes open and close no group.
fn spans(regex: &str) -> Vec<(usize, usize)> {
    let bytes = regex.as_bytes();
    let mut open = Vec::new();
    let mut out = Vec::new();
    let mut index = 0;
    while let Some(&b) = bytes.get(index) {
        match b {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'(' => open.push(index),
            b')' => {
                if let Some(start) = open.pop() {
                    out.push((start, index));
                }
            }
            _ => {}
        }
        index += 1;
    }
    out
}

/// The alternatives of `body` at its own level, split at each `|` outside
/// a group or a character class.
fn top_level(body: &str) -> Vec<&str> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0_usize;
    let mut from = 0;
    let mut index = 0;
    while let Some(&b) = bytes.get(index) {
        match b {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'|' if depth == 0 => {
                out.push(body.get(from..index).unwrap_or_default());
                from = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    out.push(body.get(from..).unwrap_or_default());
    out
}

/// Whether `body` contains a bare inline-option group such as `(?i)` or
/// `(?-m)` that applies to later alternatives in the same group.
fn has_inline_flags(body: &str) -> bool {
    let bytes = body.as_bytes();
    let mut index = 0;
    while let Some(&b) = bytes.get(index) {
        match b {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'(' if bytes.get(index + 1) == Some(&b'?') => {
                let mut flag = index + 2;
                while bytes
                    .get(flag)
                    .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'-')
                {
                    flag += 1;
                }
                if flag > index + 2 && bytes.get(flag) == Some(&b')') {
                    return true;
                }
            }
            _ => {}
        }
        index += 1;
    }
    false
}

/// The ASCII letters that start `alternative`, skipping any leading `(` or
/// `(?:` group openers.
fn word(alternative: &str) -> String {
    let mut rest = alternative;
    while let Some(next) = rest.strip_prefix("(?:").or_else(|| rest.strip_prefix('(')) {
        rest = next;
    }
    rest.chars().take_while(char::is_ascii_alphabetic).collect()
}

/// Whether the end `end` repeats group `number` of its begin.
///
/// It reads `end` as vscode-textmate's `resolveBackReferences` does: every
/// `\\` before digits repeats the group they number.
fn repeats(end: &str, number: usize) -> bool {
    end.match_indices('\\').any(|(at, _)| {
        let rest = end.get(at + 1..).unwrap_or_default();
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        rest.get(..digits).unwrap_or_default().parse() == Ok(number)
    })
}

/// The number of each group whose text the scope name `name` holds.
///
/// `$2` and `${2:/downcase}` each give 2.
/// A `$` before no digit gives nothing.
/// So does `$0`, the whole match, which no group holds.
pub(super) fn references(name: &str) -> impl Iterator<Item = usize> + '_ {
    name.match_indices('$').filter_map(|(at, _)| {
        let rest = name.get(at + 1..)?;
        let rest = rest.strip_prefix('{').unwrap_or(rest);
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        rest.get(..digits)?
            .parse()
            .ok()
            .filter(|&number| number > 0)
    })
}

/// The byte offsets of group `number`'s `(` and of its matching `)`.
///
/// Groups are numbered as Shiki's Oniguruma numbers them.
/// A `(` not followed by `?` captures, and so does a named group,
/// `(?<name>…)` or `(?'name'…)`.
/// A lookbehind, `(?<=…)` or `(?<!…)`, does not.
///
/// A byte after a `\` is skipped, so an escaped `(`, such as the one in
/// `\(\b(foo|bar)`, opens no group.
/// So is a character class, so a `(` in `[(]` opens none either.
fn group(regex: &str, number: usize) -> Option<(usize, usize)> {
    let bytes = regex.as_bytes();
    let mut count = 0;
    let mut index = 0;
    while let Some(&b) = bytes.get(index) {
        match b {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'(' if bytes.get(index + 1..).is_some_and(captures) => {
                count += 1;
                if count == number {
                    return spans(regex).into_iter().find(|&(open, _)| open == index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// The index of the `]` that closes the character class whose `[` is at
/// `open`, or the length of `bytes` when none does.
///
/// A `]` first in the class, after any `^`, stands for itself.
/// A class inside it, such as `[:alpha:]` in `[_[:alpha:]]`, closes before
/// it.
fn class_end(bytes: &[u8], open: usize) -> usize {
    let mut index = open + 1;
    if bytes.get(index) == Some(&b'^') {
        index += 1;
    }
    if bytes.get(index) == Some(&b']') {
        index += 1;
    }
    let mut depth = 0_usize;
    while let Some(&b) = bytes.get(index) {
        match b {
            b'\\' => index += 1,
            b'[' => depth += 1,
            b']' if depth == 0 => return index,
            b']' => depth -= 1,
            _ => {}
        }
        index += 1;
    }
    bytes.len()
}

/// Whether a `(` before `after` opens a group that captures.
const fn captures(after: &[u8]) -> bool {
    match after {
        [b'?', b'<', b'=' | b'!', ..] => false,
        [b'?', b'<' | b'\'', ..] => true,
        [b'?', ..] => false,
        _ => true,
    }
}
