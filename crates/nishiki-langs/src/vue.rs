//! Vue, with the scopes of the `vue` grammar that Shiki bundles, which
//! comes from vuejs/language-tools.
//! It covers single-file components whose blocks hold a template, scripts and
//! styles.
//!
//! The HTML lexer runs it, with Vue's rules at the root.
//! A template is html-derivative with Vue's own tag rules.
//! Scripts and styles run on the lexers of the languages they name.

use crate::arena::Arena;
use crate::html;
use crate::language::{Context, Line};
use crate::limits::Finished;

/// The state at the start of a Vue component whose scopes sit on the stack
/// `base`.
pub(crate) fn start(arena: &mut Arena, base: u32) -> u32 {
    html::start_vue(arena, base)
}

/// The state at the start of Vue when another language embeds it.
/// Its text sits on `base` with no `text.html.vue` of its own.
pub(crate) fn start_embedded(arena: &mut Arena, base: u32) -> u32 {
    html::start_embedded(arena, base)
}

/// Whether `state` is outside every Vue rule.
/// A Markdown `vue` fence closes only there.
#[cfg(feature = "lang-markdown")]
pub(crate) fn at_root(arena: &Arena, state: u32) -> bool {
    html::at_root(arena, state)
}

/// Whether the `while` rule of a Vue `<script>` body in `state` contains at
/// `p` of `s`.
/// Where it fails, a Markdown fence open inside that body closes too.
#[cfg(feature = "lang-markdown")]
pub(crate) fn while_holds(arena: &Arena, state: u32, s: &[u8], p: usize) -> bool {
    html::vue_while_holds(arena, state, s, p)
}

/// The scope stack of the innermost text in `state`, inside the language
/// that a block embeds.
/// A Markdown `vue` fence that opens inside Vue sits on it.
#[cfg(feature = "lang-markdown")]
pub(crate) fn innermost_stack(arena: &Arena, state: u32) -> u32 {
    html::innermost_stack(arena, state)
}

/// Lexes one line under the crate's lexer contract.
#[inline]
pub(crate) fn lex(cx: &mut Context<'_>, line: Line<'_>, state: u32) -> Finished {
    html::lex_vue(cx, line, state)
}

#[cfg(all(test, feature = "lang-markdown"))]
mod tests {
    use indoc::indoc;

    use crate::{Language, test_support};

    #[test]
    fn a_bare_quote_line_closes_a_list_in_a_vue_markdown_template() {
        let rows = test_support::rows::lex(
            Language::Markdown,
            indoc! {r#"
                > ```vue
                > <template lang="md">
                > - item
                >
                > after
                > </template>
                > ```
            "#},
        );
        let after = rows[4]
            .iter()
            .find(|(text, _)| text == "after")
            .expect("after token on line 4");
        assert!(
            !after
                .1
                .iter()
                .any(|scope| scope == "markup.list.unnumbered.markdown"),
            "list stayed open across bare quote line: {:?}",
            after.1
        );
        assert!(
            after
                .1
                .iter()
                .any(|scope| scope == "meta.paragraph.markdown"),
            "after should be a plain paragraph: {:?}",
            after.1
        );
    }

    #[test]
    fn an_empty_remainder_at_root_leaves_embedded_markdown_state_unchanged() {
        use crate::arena::{Arena, ROOT};
        use crate::language::{Context, Line};
        use crate::limits::{Limits, LineReport};
        use crate::markdown;
        use crate::scope::TABLES;
        use crate::scratch::Scratch;

        let mut arena = Arena::new(None, &TABLES);
        let state = markdown::start_embedded(&mut arena, ROOT);
        let mut scratch = Scratch::default();
        scratch.core.start_line();
        let limits = Limits::default();
        let mut out = Vec::new();
        let mut report = LineReport::default();
        let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
        let never = |_: &[u8], _: usize| false;
        let (finished, halt) = markdown::lex_until(&mut cx, Line::new(">", 1), state, &never, None);
        assert_eq!(halt, None);
        assert_eq!(finished.state(), state);
    }
}
