//! Unit tests for compile-time dedent and linear template substitution.

use super::write_template;

#[test]
fn dedent_strips_common_indent_and_preserves_utf8() {
    let text = dedent!(
        r"
            /// Header with `…` and `$base`.
            impl Demo {
                fn run() {}
            }
        "
    );
    let expected = [
        "/// Header with `…` and `$base`.",
        "impl Demo {",
        "    fn run() {}",
        "}",
        "",
    ]
    .join("\n");
    assert_eq!(text, expected);
}

#[test]
fn dedent_reindents_non_blank_lines_and_keeps_blank_lines_empty() {
    let text = dedent!(
        4,
        r"
            /// First line.

            pub(crate) fn f() {
                ok()
            }
        "
    );
    let expected = [
        "    /// First line.",
        "",
        "    pub(crate) fn f() {",
        "        ok()",
        "    }",
        "",
    ]
    .join("\n");
    assert_eq!(text, expected);
}

#[test]
fn write_template_replaces_named_placeholders_and_keeps_single_braces() {
    let template = dedent!(
        r"
            static T: [OnceLock<X<{{engine}}>>; 1] = [const { OnceLock::new() }; 1];
            const K: u16 = tag::{{table}};
        "
    );
    let mut out = String::new();
    write_template(
        &mut out,
        template,
        &[("engine", "Proto"), ("table", "PROTO")],
    );
    let expected = [
        "static T: [OnceLock<X<Proto>>; 1] = [const { OnceLock::new() }; 1];",
        "const K: u16 = tag::PROTO;",
        "",
    ]
    .join("\n");
    assert_eq!(out, expected);
}
