//! Unit tests for linear template substitution.

use indoc::indoc;

use super::{write_indented, write_template};

#[test]
fn write_indented_prefixes_non_blank_lines_and_keeps_blank_lines_empty() {
    let mut out = String::new();
    write_indented(
        &mut out,
        4,
        indoc!(
            r"

                /// First line.

                pub(crate) fn f() {
                    ok()
                }
            "
        ),
    );
    assert_eq!(
        out.split('\n').collect::<Vec<_>>(),
        [
            "",
            "    /// First line.",
            "",
            "    pub(crate) fn f() {",
            "        ok()",
            "    }",
            "",
        ]
    );
}

#[test]
fn write_template_replaces_named_placeholders_and_keeps_single_braces() {
    let template = indoc!(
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
    let expected = indoc!(
        r"
            static T: [OnceLock<X<Proto>>; 1] = [const { OnceLock::new() }; 1];
            const K: u16 = tag::PROTO;
        "
    );
    assert_eq!(out, expected);
}
