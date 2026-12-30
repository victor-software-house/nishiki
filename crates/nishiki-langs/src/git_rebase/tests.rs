//! Unit tests for the Git Rebase lexer.

use rstest::rstest;

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex(line: &str) -> LeafRow {
    merge_by_leaf(rows::lex(Language::GitRebase, line)).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("git-rebase"), Some(Language::GitRebase));
}

#[rstest]
#[case::comment_indent(
    "  # Rebase 1a2b3c4..deadbeef onto 0123456",
    "  ",
    "comment.line.number-sign.git-rebase"
)]
#[case::comment_hash(
    "  # Rebase 1a2b3c4..deadbeef onto 0123456",
    "#",
    "punctuation.definition.comment.git-rebase"
)]
#[case::comment_body(
    "  # Rebase 1a2b3c4..deadbeef onto 0123456",
    " Rebase 1a2b3c4..deadbeef onto 0123456",
    "comment.line.number-sign.git-rebase"
)]
#[case::pick_keyword(
    "pick 1a2b3c4 Add compiled git-rebase lexer",
    "pick",
    "support.function.git-rebase"
)]
#[case::pick_sha(
    "pick 1a2b3c4 Add compiled git-rebase lexer",
    "1a2b3c4",
    "constant.sha.git-rebase"
)]
#[case::pick_message(
    "pick 1a2b3c4 Add compiled git-rebase lexer",
    "Add compiled git-rebase lexer",
    "meta.commit-message.git-rebase"
)]
#[case::short_fixup_keyword("f deadbeef fixup typo", "f", "support.function.git-rebase")]
#[case::short_fixup_sha("f deadbeef fixup typo", "deadbeef", "constant.sha.git-rebase")]
#[case::short_fixup_message(
    "f deadbeef fixup typo",
    "fixup typo",
    "meta.commit-message.git-rebase"
)]
#[case::exec_keyword(
    r#"exec echo "hi $USER" | grep -E '^[a-z]+$'"#,
    "exec",
    "support.function.git-rebase"
)]
#[case::exec_shell_pipe(
    r#"exec echo "hi $USER" | grep -E '^[a-z]+$'"#,
    "|",
    "keyword.operator.pipe.shell"
)]
#[case::exec_shell_command(
    r#"exec echo "hi $USER" | grep -E '^[a-z]+$'"#,
    "grep",
    "entity.name.command.shell"
)]
#[case::exec_shell_dash(
    r#"exec echo "hi $USER" | grep -E '^[a-z]+$'"#,
    "-",
    "constant.other.option.dash.shell"
)]
#[case::exec_shell_flag(
    r#"exec echo "hi $USER" | grep -E '^[a-z]+$'"#,
    "E",
    "constant.other.option"
)]
#[case::break_full("  break  ", "break", "support.function.git-rebase")]
#[case::break_short("b", "b", "support.function.git-rebase")]
#[case::plain_line("label onto", "label onto", "text.git-rebase")]
fn lexes_git_rebase_lines(#[case] line: &str, #[case] token: &str, #[case] scope: &str) {
    assert_eq!(leaf_in(&lex(line), token), scope);
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        git_rebase::{engine::GitRebase, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with Git Rebase's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<GitRebase, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
