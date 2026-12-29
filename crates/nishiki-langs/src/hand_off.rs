//! Hand-off dispatch from `nishiki-textmate` into compiled [`Language`] lexers.

use std::mem;

use nishiki_core::__internal::hand_off::HandOffCall;

#[cfg(all(
    feature = "lang-coffee",
    any(feature = "lang-typescript", feature = "lang-javascript")
))]
use crate::coffee;
#[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
use crate::typescript::{self, Dialect};
use crate::{
    language::{Context, Halt, Language, Line, Stopped},
    limits::Finished,
    scratch::Scratches,
};

/// Lexes one handed-off line segment with `language`.
#[cfg_attr(
    not(feature = "_hand-lexers"),
    expect(
        unused_variables,
        reason = "with no language feature enabled, `Language` is uninhabited"
    )
)]
pub(crate) fn lex_handed(language: Language, call: HandOffCall<'_>) -> (Finished, Option<Stopped>) {
    let HandOffCall {
        host_scope,
        line,
        state,
        before,
        after,
        no_halts,
        core,
        arena,
        limits,
        out,
        report,
        first_token,
        scratch,
    } = call;
    let scratch = scratch.get_or_insert_with(Scratches::default);
    mem::swap(&mut scratch.core, core);
    let mut cx = Context {
        scratch,
        arena,
        limits,
        out,
        report,
        first_token,
    };
    let result = lex_handed_in(
        language,
        &mut cx,
        host_scope,
        line,
        state,
        before,
        after,
        if no_halts { HostHalts::Empty } else { HostHalts::Present },
    );
    mem::swap(&mut cx.scratch.core, core);
    result
}

/// What the host's halts do on a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HostHalts {
    /// It has none on this line.
    Empty,
    /// It may stop the lexer.
    Present,
}

#[cfg_attr(
    not(any(feature = "lang-typescript", feature = "lang-javascript")),
    expect(
        unused_variables,
        reason = "only Svelte's TypeScript, JavaScript and CoffeeScript read `host_scope`"
    )
)]
#[expect(
    clippy::too_many_arguments,
    reason = "unpacks HandOffCall fields without re-borrowing call.core"
)]
fn lex_handed_in(
    language: Language,
    cx: &mut Context<'_>,
    host_scope: &str,
    line: Line<'_>,
    state: u32,
    before: &dyn Halt,
    after: &dyn Halt,
    halts: HostHalts,
) -> (Finished, Option<Stopped>) {
    #[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
    match svelte_script(host_scope, language) {
        Some(SvelteScript::TypeScript(dialect)) => {
            return typescript::lex_until_svelte(cx, dialect, line, state, before, Some(after));
        }
        #[cfg(feature = "lang-coffee")]
        Some(SvelteScript::CoffeeScript) => {
            return coffee::lex_until_svelte(cx, line, state, before, Some(after));
        }
        None => {}
    }
    let halting = if halts == HostHalts::Empty && !language.pops_host() && before.root().is_none() {
        None
    } else {
        language.lex_until(cx, line, state, before, Some(after))
    };
    halting.unwrap_or_else(|| (language.lex_embedded(cx, line, state), None))
}

/// The lexer that takes a region Svelte's grammar hands off, with Svelte's
/// `$` prefixes.
#[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
#[derive(Clone, Copy)]
enum SvelteScript {
    /// The TypeScript lexer, in its dialect for TypeScript or JavaScript.
    TypeScript(Dialect),
    /// The CoffeeScript lexer, in its dialect for Svelte.
    #[cfg(feature = "lang-coffee")]
    CoffeeScript,
}

/// The lexer that takes a region Svelte's grammar hands to `language`, with
/// Svelte's `$` prefixes.
#[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
#[cold]
fn svelte_script(host_scope: &str, language: Language) -> Option<SvelteScript> {
    if host_scope != "source.svelte" {
        return None;
    }
    match language {
        #[cfg(feature = "lang-typescript")]
        Language::TypeScript => Some(SvelteScript::TypeScript(Dialect::TypeScript)),
        #[cfg(feature = "lang-javascript")]
        Language::JavaScript => Some(SvelteScript::TypeScript(Dialect::JavaScript)),
        #[cfg(feature = "lang-coffee")]
        Language::CoffeeScript => Some(SvelteScript::CoffeeScript),
        _ => None,
    }
}
