//! Fences of the languages that a feature of their own turns on.

use indoc::{formatdoc, indoc};

use super::{lex, stack_of};

/// The `php` rule includes `text.html.basic` and then `source.php`. HTML
/// takes the tags under the rule's own scope, with or without `lang-php`.
#[test]
fn php_fences_embed_html_under_the_php_scope() {
    for info in ["php", "php3", "php4", "aw", "ctp", "PHTML title=x"] {
        let text = formatdoc! {"
            ```{info}
            <b>x</b>
            ```
        "};
        assert_eq!(
            stack_of(&text, "b"),
            [
                "text.html.markdown",
                "markup.fenced_code.block.markdown",
                "meta.embedded.block.php",
                "meta.tag.inline.b.start.html",
                "entity.name.tag.html",
            ],
            "{info}"
        );
    }
}

/// With `lang-php`, PHP's fence root tries HTML first and PHP where HTML
/// matches nothing, as Shiki does. The text between two tags is PHP.
#[cfg(feature = "lang-php")]
#[test]
fn php_fences_try_php_where_html_matches_nothing() {
    let text = indoc! {r#"
        ```php
        <b>x</b> $y = 1;
        echo "a";
        ```
    "#};
    assert_eq!(
        stack_of(text, "x").last().map(String::as_str),
        Some("constant.other.php")
    );
    assert_eq!(
        stack_of(text, "y").last().map(String::as_str),
        Some("variable.other.php")
    );
    assert_eq!(
        stack_of(text, "echo").last().map(String::as_str),
        Some("support.function.construct.output.php")
    );
    assert!(
        stack_of(text, "echo")
            .iter()
            .any(|scope| scope == "meta.embedded.block.php")
    );
}

/// A `pl` fence embeds Perl under Perl's embedded scope, as Shiki does.
#[cfg(feature = "lang-perl")]
#[test]
fn pl_fences_embed_perl() {
    let text = indoc! {r"
        ```pl
        my $x = 1;
        ```
    "};
    assert_eq!(
        stack_of(text, "my").last().map(String::as_str),
        Some("storage.modifier.perl")
    );
    assert!(
        stack_of(text, "my")
            .iter()
            .any(|scope| scope == "meta.embedded.block.perl")
    );
    assert_eq!(
        stack_of(text, "x").last().map(String::as_str),
        Some("variable.other.readwrite.global.perl")
    );
}

/// An `elixir` fence embeds Elixir under Elixir's embedded scope, as Shiki
/// does.
#[cfg(feature = "lang-elixir")]
#[test]
fn elixir_fences_embed_elixir() {
    let text = indoc! {r"
        ```elixir
        defmodule A do
        end
        ```
    "};
    assert_eq!(
        stack_of(text, "defmodule").last().map(String::as_str),
        Some("keyword.control.module.elixir")
    );
    assert!(
        stack_of(text, "defmodule")
            .iter()
            .any(|scope| scope == "meta.embedded.block.elixir")
    );
}

/// A `latex` fence and a `tex` fence both embed LaTeX under LaTeX's embedded
/// scope, as Shiki does.
#[cfg(feature = "lang-latex")]
#[test]
fn latex_and_tex_fences_embed_latex() {
    for name in ["latex", "tex"] {
        let text = formatdoc! {r"
            ```{name}
            \section{{A}}
            ```
        "};
        let stack = stack_of(&text, "section");
        assert!(
            stack
                .iter()
                .any(|scope| scope == "meta.embedded.block.latex"),
            "{name}: {stack:?}"
        );
        assert_eq!(
            stack.last().and_then(|scope| scope.rsplit('.').next()),
            Some("latex"),
            "{name}: {stack:?}"
        );
    }
}

/// A `vb` fence embeds Visual Basic under the grammar's `vs_net` scope, as
/// Shiki does.
#[cfg(feature = "lang-vb")]
#[test]
fn vb_fences_embed_visual_basic() {
    let text = indoc! {r"
        ```vb
        Dim x As Integer
        ```
    "};
    assert_eq!(
        stack_of(text, "Dim").last().map(String::as_str),
        Some("storage.type.asp")
    );
    assert!(
        stack_of(text, "Dim")
            .iter()
            .any(|scope| scope == "meta.embedded.block.vs_net")
    );
}

/// A Batch fence's `for` line reads `%%` as an escape.
/// Shiki applies the Batch grammar's injection, which reads loop parameters,
/// only where Batch is the document's grammar.
#[cfg(feature = "lang-bat")]
#[test]
fn a_batch_fence_takes_no_loop_parameters() {
    let text = indoc! {"
        ```bat
        for %%i in (a) do echo %%i
        ```
    "};
    assert_eq!(
        stack_of(text, "%%").last().map(String::as_str),
        Some("constant.character.escape.batchfile")
    );
}

/// A Batch fence embeds the Batch lexer, which lexes the fence's body line by
/// line while Markdown finds the closing fence.
#[cfg(feature = "lang-bat")]
#[test]
fn batch_fences_embed_the_batch_lexer_without_its_root() {
    for info in ["batch", "Bat x"] {
        let text = formatdoc! {"
            ```{info}
            rem hi
            ```
        "};
        assert_eq!(
            stack_of(&text, "rem"),
            [
                "text.html.markdown",
                "markup.fenced_code.block.markdown",
                "meta.embedded.block.dosbatch",
                "comment.line.rem.batchfile",
                "keyword.command.rem.batchfile",
            ],
            "{info}"
        );
    }
}

/// A fence named by any of the grammar's three words embeds CoffeeScript.
#[cfg(feature = "lang-coffee")]
#[test]
fn coffee_fences_embed_the_coffee_lexer() {
    for info in ["coffee", "Cakefile", "COFFEE.erb x"] {
        let text = formatdoc! {"
            ```{info}
            x = 1
            ```
        "};
        let stack = stack_of(&text, "1");
        assert!(
            stack
                .iter()
                .any(|scope| scope == "meta.embedded.block.coffee"),
            "{info}: {stack:?}"
        );
        assert!(
            stack.last().is_some_and(|scope| scope.ends_with(".coffee")),
            "{info}: {stack:?}"
        );
    }
}

#[cfg(feature = "lang-scss")]
#[test]
fn scss_fences_embed_the_scss_lexer_without_its_root() {
    for info in ["scss", "SCSS", "scss title=x"] {
        let text = formatdoc! {"
            ```{info}
            $a: 1;
            ```
        "};
        assert_eq!(
            stack_of(&text, "$a"),
            [
                "text.html.markdown",
                "markup.fenced_code.block.markdown",
                "meta.embedded.block.scss",
                "meta.definition.variable.scss",
                "variable.scss",
            ],
            "{info}"
        );
    }
}

#[cfg(feature = "lang-less")]
#[test]
fn less_fences_embed_the_less_lexer_without_its_root() {
    for info in ["less", "LESS", "less title=x"] {
        let text = formatdoc! {"
            ```{info}
            @a: 1;
            ```
        "};
        assert_eq!(
            stack_of(&text, "a"),
            [
                "text.html.markdown",
                "markup.fenced_code.block.markdown",
                "meta.embedded.block.less",
                "meta.property-value.less",
                "variable.other.readwrite.less",
                "support.other.variable.less",
            ],
            "{info}"
        );
    }
}

/// A `}` at Less's root after a closed rule pops the fence's body mid-line.
/// Less's tokens end at that `}`, and the text from it sits on the fence.
#[cfg(feature = "lang-less")]
#[test]
fn a_less_fence_pops_its_body_at_a_root_close_mid_line() {
    let line = "h { i: j; } } k";
    let text = formatdoc! {"
        ```less
        {line}
        ```
    "};
    let lines = lex(&text);
    let tokens = lines
        .iter()
        .find(|tokens| {
            tokens
                .iter()
                .map(|(t, _)| t.as_str())
                .collect::<String>()
                .starts_with(line)
        })
        .expect("the popping line");
    let less: usize = tokens
        .iter()
        .take_while(|(_, scopes)| scopes.iter().any(|s| s == "meta.embedded.block.less"))
        .map(|(t, _)| t.len())
        .sum();
    assert_eq!(less, line.rfind('}').expect("the second close"));
}
