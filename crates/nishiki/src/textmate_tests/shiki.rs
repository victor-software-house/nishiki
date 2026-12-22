//! The fixtures of each grammar against Shiki's scopes.

use indoc::indoc;

use super::{Embedding, Scanners, check, parse_text, table, unknown_fences};

#[test]
fn rust_grammar_matches_shiki() {
    check(table("rust"), "rust", Scanners::On);
}

/// Elixir has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
/// The table hands its `~H` and `~L` sigils to HTML.
#[cfg(feature = "lang-html")]
#[test]
fn elixir_grammar_matches_shiki() {
    check(table("elixir"), "elixir", Scanners::On);
}

/// HTML has a hand lexer.
/// The engine runs its grammar from a test table, which hands `<script>` to
/// the JavaScript lexer and `<style>` to the CSS lexer.
/// The script's own `//` comment rule applies only where no JavaScript
/// context is open, as `mathjax-tex-mml.txt` checks.
#[cfg(all(feature = "lang-javascript", feature = "lang-css"))]
#[test]
fn html_grammar_matches_shiki() {
    check(table("html"), "html", Scanners::On);
}

/// Assembly has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn asm_grammar_matches_shiki() {
    check(table("asm"), "asm", Scanners::On);
}

/// Common Lisp has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn common_lisp_grammar_matches_shiki() {
    check(table("common-lisp"), "common-lisp", Scanners::On);
}

/// GDScript has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn gdscript_grammar_matches_shiki() {
    check(table("gdscript"), "gdscript", Scanners::On);
}

/// MATLAB has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn matlab_grammar_matches_shiki() {
    check(table("matlab"), "matlab", Scanners::On);
}

/// Visual Basic has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn vb_grammar_matches_shiki() {
    check(table("vb"), "vb", Scanners::On);
}

/// Jinja has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn jinja_grammar_matches_shiki() {
    check(table("jinja"), "jinja", Scanners::On);
}

/// TeX has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
/// The table hands R's regions to R's lexer.
#[cfg(feature = "lang-r")]
#[test]
fn tex_grammar_matches_shiki() {
    check(table("tex"), "tex", Scanners::On);
}

/// HAML has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
/// The table hands its filters and its Ruby to the languages they embed.
#[cfg(feature = "lang-haml")]
#[test]
fn haml_grammar_matches_shiki() {
    check(table("haml"), "haml", Scanners::On);
}

/// Objective-C has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn objective_c_grammar_matches_shiki() {
    check(table("objective-c"), "objective-c", Scanners::On);
}

/// Objective-C++ has a hand lexer.
/// The engine runs its grammar from a test table, as a second oracle.
#[test]
fn objective_cpp_grammar_matches_shiki() {
    check(table("objective-cpp"), "objective-cpp", Scanners::On);
}

#[test]
fn shell_grammar_matches_shiki() {
    check(table("shellscript"), "shellscript", Scanners::On);
}

#[test]
fn typescript_grammar_matches_shiki() {
    check(table("typescript"), "typescript", Scanners::On);
}

#[test]
fn markdown_grammar_matches_shiki() {
    check(table("markdown"), "markdown", Scanners::On);
}

/// Shiki's lines for a `less` fence whose body `)` pops at once.
/// The body contains no `meta.embedded.block.less`.
const POPPED_LESS_FENCE: &str = indoc! {"
    L ```less
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
    T 7 text.html.markdown markup.fenced_code.block.markdown fenced_code.block.language.markdown
    L ) a
    T 3 text.html.markdown markup.fenced_code.block.markdown
    L ```
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
"};

/// Shiki's lines for a `css` fence that closes at once.
const EMPTY_CSS_FENCE: &str = indoc! {"
    L ```css
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
    T 6 text.html.markdown markup.fenced_code.block.markdown fenced_code.block.language.markdown
    L ```
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
"};

/// The Markdown tables drop the `less` fence rule with Less.
/// A popped `less` fence shows it only by its fence line, and is left out.
#[test]
fn a_fence_of_a_dropped_language_is_left_out_without_an_embedded_scope() {
    let lines = parse_text(POPPED_LESS_FENCE, "a popped less fence");
    assert_eq!(
        unknown_fences(table("markdown"), &lines, Embedding::Tables),
        [true, true, true]
    );
}

/// Shiki's lines for a popped `less` fence whose body contains a blank line,
/// then a blank line and an empty `css` fence.
const POPPED_LESS_FENCE_WITH_BLANK: &str = indoc! {"
    L ```less
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
    T 7 text.html.markdown markup.fenced_code.block.markdown fenced_code.block.language.markdown
    L ) a
    T 3 text.html.markdown markup.fenced_code.block.markdown
    L
    L b
    T 1 text.html.markdown markup.fenced_code.block.markdown
    L ```
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
    L
    L ```css
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
    T 6 text.html.markdown markup.fenced_code.block.markdown fenced_code.block.language.markdown
    L ```
    T 3 text.html.markdown markup.fenced_code.block.markdown punctuation.definition.markdown
"};

/// A blank line in a fence's body does not end its block.
/// The block ends at its closing fence, so the next fence is still compared.
#[test]
fn a_dropped_fence_is_left_out_past_a_blank_line() {
    let lines = parse_text(
        POPPED_LESS_FENCE_WITH_BLANK,
        "a popped less fence with a blank line",
    );
    assert_eq!(
        unknown_fences(table("markdown"), &lines, Embedding::Tables),
        [true, true, true, true, true, false, false, false]
    );
}

/// The Markdown tables keep the `css` fence rule.
/// An empty `css` fence contains no embedded scope either, and is still
/// compared.
#[test]
fn an_empty_fence_of_a_kept_language_is_compared() {
    let lines = parse_text(EMPTY_CSS_FENCE, "an empty css fence");
    assert_eq!(
        unknown_fences(table("markdown"), &lines, Embedding::Tables),
        [false, false]
    );
}

#[test]
fn python_grammar_matches_shiki() {
    check(table("python"), "python", Scanners::On);
}

#[test]
fn yaml_grammar_matches_shiki() {
    check(table("yaml"), "yaml", Scanners::On);
}

#[test]
fn make_grammar_matches_shiki() {
    check(table("make"), "make", Scanners::On);
}

#[test]
fn toml_grammar_matches_shiki() {
    check(table("toml"), "toml", Scanners::On);
}

#[test]
fn javascript_grammar_matches_shiki() {
    check(table("javascript"), "javascript", Scanners::On);
}
