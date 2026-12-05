//! Unit tests for template rendering helpers.

use indoc::indoc;

use super::{ScImplTemplate, render_template, write_indented};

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
fn sc_impl_template_omits_group_variant_when_disabled() {
    let mut out = String::new();
    render_template(
        &mut out,
        &ScImplTemplate {
            enum_doc: "A scope of a rule or a capture group.",
            fixed_doc: "A fixed scope.",
            has_group: false,
            group_doc: &[],
            code_doc: &["The code that keys a list of scopes made with `scopes!`."],
            as_reason: "a fieldless `repr(u16)` enum has no `From` impl for its discriminant",
        },
        "test",
    )
    .expect("ScImplTemplate renders cleanly");
    for (needle, expected) in [
        ("Group(", false),
        ("Self::S(scope) => scope as u16,", true),
        ("NO_SCOPES: Scopes<Self>", true),
    ] {
        assert_eq!(
            out.contains(needle),
            expected,
            "unexpected presence of {needle:?} in {out}"
        );
    }
}
