//! Blade injection scanners, PHP tag matchers, and embedded PHP halts.

use memchr::{memchr, memchr2};

use super::super::state::Injection;
use super::{Blade, BladeRule, directives};
use crate::arena::Arena;
#[cfg(feature = "lang-blade")]
use crate::blade;
use crate::language::{Context, Halt, Halts, Line, Stopped};
use crate::limits::Finished;
use crate::{classes, space};

/// The first of the injection's patterns that matches at `p` of `s`, with
/// where its match ends.
pub(in crate::html) fn at(s: &[u8], p: usize) -> Option<(Blade, usize)> {
    match s.get(p)? {
        b'{' => echo(s, p),
        b'@' => {
            if s.get(p + 1..p + 3) == Some(b"{{") {
                return Some((Blade::EchoEscaped, p + 3));
            }
            directives::directive(s, p)
        }
        b':' => attribute(s, p),
        _ if p == 0
            && let Some(found) = php_wrap(s) =>
        {
            Some(found)
        }
        b'<' => php(s, p),
        _ => None,
    }
}

/// Patterns 1 to 4 at a `{`.
fn echo(s: &[u8], p: usize) -> Option<(Blade, usize)> {
    let rest = s.get(p..).unwrap_or_default();
    let before = p.checked_sub(1).and_then(|at| s.get(at)).copied();
    if rest.starts_with(b"{{--") {
        return Some((Blade::Comment, p + 4));
    }
    if rest.starts_with(b"{{{") && before != Some(b'@') {
        return Some((Blade::EchoTriple, p + 3));
    }
    if rest.starts_with(b"{{") && !matches!(before, Some(b'@' | b'{')) {
        return Some((Blade::Echo, p + 2));
    }
    if rest.starts_with(b"{!!") && before != Some(b'@') {
        return Some((Blade::EchoRaw, p + 3));
    }
    None
}

/// Pattern 15 at a `:`.
fn attribute(s: &[u8], p: usize) -> Option<(Blade, usize)> {
    let name = p + 1;
    let eq = name
        + s.get(name..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&b| b == b'-' || b.is_ascii_lowercase())
            .count();
    (eq > name && s.get(eq..eq + 2) == Some(br#"=""#)).then_some((Blade::Attribute(eq), eq + 2))
}

/// Patterns 17 and 18 at a `<`.
fn php(s: &[u8], p: usize) -> Option<(Blade, usize)> {
    let end = php_open_end(s, p)?;
    Some(if closes(s, p + 2) { (Blade::PhpLine, end) } else { (Blade::PhpBlock, end) })
}

/// Pattern 16 at the start of the line: blanks, then `<?` that the line does
/// not close.
fn php_wrap(s: &[u8]) -> Option<(Blade, usize)> {
    let q = blanks_end_any(s, 0);
    (s.get(q..q + 2) == Some(b"<?") && !closes(s, q + 2)).then_some((Blade::PhpWrap, q))
}

/// The end of `<\?(?i:php|=)?` at `p`.
pub(super) fn php_open_end(s: &[u8], p: usize) -> Option<usize> {
    if s.get(p..p + 2) != Some(b"<?") {
        return None;
    }
    let q = p + 2;
    if s.get(q..q + 3)
        .is_some_and(|w| w.eq_ignore_ascii_case(b"php"))
    {
        return Some(q + 3);
    }
    Some(q + usize::from(s.get(q) == Some(&b'=')))
}

/// `[^?]*\?>` at `p`: whether the first `?` from `p` is followed by `>`.
fn closes(s: &[u8], p: usize) -> bool {
    let rest = s.get(p..).unwrap_or_default();
    memchr(b'?', rest).is_some_and(|at| rest.get(at + 1) == Some(&b'>'))
}

/// The end of the run of `\s` characters from `p`.
fn blanks_end_any(s: &[u8], mut p: usize) -> usize {
    loop {
        let n = match s.get(p) {
            Some(&b) if b < 0x80 => usize::from(classes::is_ascii_space(b)),
            Some(_) => space::len(s.get(p..).unwrap_or_default()),
            None => 0,
        };
        if n == 0 {
            return p;
        }
        p += n;
    }
}

/// Whether one of the injection's patterns matches at `p` of `s`: the halt of
/// Blade's PHP where the injection applies.
pub(in crate::html) fn begins(s: &[u8], p: usize) -> bool {
    at(s, p).is_some()
}

/// The halts of the PHP of a Blade rule.
pub(in crate::html) struct PhpHalt {
    /// The rule that contains the PHP.
    pub(in crate::html) rule: BladeRule,
    /// How the injection applies to the rule's text.
    pub(in crate::html) injection: Injection,
}

impl Halt for PhpHalt {
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
        (from..=to).find(|&p| self.holds(s, p))
    }

    fn holds(&self, s: &[u8], p: usize) -> bool {
        (self.injection == Injection::Leads && begins(s, p)) || self.rule.php_end(s, p).is_some()
    }

    fn deep(&self) -> Option<&dyn Halt> {
        match self.injection {
            Injection::Applies | Injection::Leads => Some(&begins),
            Injection::ShutOut => None,
        }
    }

    fn deep_loses_ties(&self) -> bool {
        self.injection == Injection::Applies
    }
}

/// The patterns of a Blade comment at `p`: PHP, which the comment marks as
/// illegal.
pub(super) fn comment_php(s: &[u8], p: usize) -> Option<(Blade, usize)> {
    if p == 0
        && let Some((Blade::PhpWrap, end)) = php_wrap(s)
    {
        return Some((Blade::CommentPhpWrap, end));
    }
    match php(s, p)? {
        (Blade::PhpBlock, end) => Some((Blade::CommentPhpBlock, end)),
        (_, end) => Some((Blade::CommentPhpLine, end)),
    }
}

/// `\G(\s*)((\?))(?=>)` at `p`: the empty code of `<? ?>`, with where its `?`
/// stands.
pub(super) fn empty_tag(s: &[u8], p: usize) -> Option<usize> {
    let q = blanks_end_any(s, p);
    (s.get(q..q + 2) == Some(b"?>")).then_some(q)
}

/// `[^()]+` at `p`, inside a directive's comment: where the run ends, up to
/// `end`, the line's last place.
pub(super) fn args_text_end(s: &[u8], p: usize, end: usize) -> Option<usize> {
    let rest = s.get(p..).unwrap_or_default();
    let run = memchr2(b'(', b')', rest).map_or(end, |at| p + at);
    (run > p).then_some(run)
}

/// The first of Blade's own rules that matches at `p` of `s`.
/// The rules are the injection's patterns without the PHP tags, as a Blade
/// heredoc includes them (see [`super::super::state::ROOT_BLADE_HEREDOC`]).
pub(in crate::html) fn rules_at(s: &[u8], p: usize) -> Option<(Blade, usize)> {
    at(s, p)
        .filter(|&(blade, _)| !matches!(blade, Blade::PhpWrap | Blade::PhpBlock | Blade::PhpLine))
}

/// The first place at or after `from` where one of Blade's own rules
/// matches in `s`, as [`rules_at`] gives them.
pub(in crate::html) fn find_rules(s: &[u8], from: usize) -> Option<usize> {
    let mut p = from;
    loop {
        if rules_at(s, p).is_some() {
            return Some(p);
        }
        p += 1;
        p += s
            .get(p..)?
            .iter()
            .position(|b| matches!(b, b'{' | b'@' | b':'))?;
    }
}

/// The first place at or after `from` where one of the injection's patterns
/// matches in `s`.
pub(in crate::html) fn find(s: &[u8], from: usize) -> Option<usize> {
    let mut p = from;
    if p == 0 {
        if at(s, 0).is_some() {
            return Some(0);
        }
        p = 1;
    }
    while let Some(i) = s
        .get(p..)?
        .iter()
        .position(|b| matches!(b, b'{' | b'@' | b':' | b'<'))
    {
        let q = p + i;
        if at(s, q).is_some() {
            return Some(q);
        }
        p = q + 1;
    }
    None
}

/// The state of the PHP of a Blade rule whose text sits on `base`.
#[cfg(feature = "lang-blade")]
pub(in crate::html) fn php_start(arena: &mut Arena, base: u32) -> u32 {
    blade::php_start(arena, base)
}

/// Lexes the PHP of a Blade rule from `state` up to `halts`.
#[cfg(feature = "lang-blade")]
pub(in crate::html) fn lex_php(
    cx: &mut Context<'_>,
    line: Line<'_>,
    state: u32,
    halts: Halts<'_>,
) -> (Finished, Option<Stopped>) {
    blade::lex_php_until(cx, line, state, halts)
}

/// Without the Blade feature no Blade document is lexed, so no PHP is open.
#[cfg(not(feature = "lang-blade"))]
pub(in crate::html) fn php_start(_arena: &mut Arena, _base: u32) -> u32 {
    unreachable!("Blade's PHP opens only in a Blade document")
}

/// Without the Blade feature no Blade document is lexed, so no PHP is open.
#[cfg(not(feature = "lang-blade"))]
pub(in crate::html) fn lex_php(
    _cx: &mut Context<'_>,
    _line: Line<'_>,
    _state: u32,
    _halts: Halts<'_>,
) -> (Finished, Option<Stopped>) {
    unreachable!("Blade's PHP opens only in a Blade document")
}
