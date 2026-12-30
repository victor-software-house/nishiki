//! Unit tests for the Git Rebase lexer.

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

#[test]
fn lexes_comments_and_commit_commands() {
    let comment = lex("  # Rebase 1a2b3c4..deadbeef onto 0123456");
    assert_eq!(
        leaf_in(&comment, "  "),
        "comment.line.number-sign.git-rebase"
    );
    assert_eq!(
        leaf_in(&comment, "#"),
        "punctuation.definition.comment.git-rebase"
    );
    assert_eq!(
        leaf_in(&comment, " Rebase 1a2b3c4..deadbeef onto 0123456"),
        "comment.line.number-sign.git-rebase"
    );

    let pick = lex("pick 1a2b3c4 Add compiled git-rebase lexer");
    assert_eq!(leaf_in(&pick, "pick"), "support.function.git-rebase");
    assert_eq!(leaf_in(&pick, "1a2b3c4"), "constant.sha.git-rebase");
    assert_eq!(
        leaf_in(&pick, "Add compiled git-rebase lexer"),
        "meta.commit-message.git-rebase"
    );

    let short = lex("f deadbeef fixup typo");
    assert_eq!(leaf_in(&short, "f"), "support.function.git-rebase");
    assert_eq!(leaf_in(&short, "deadbeef"), "constant.sha.git-rebase");
    assert_eq!(
        leaf_in(&short, "fixup typo"),
        "meta.commit-message.git-rebase"
    );
}

#[test]
fn lexes_exec_with_embedded_shell_and_break() {
    let exec = lex(r#"exec echo "hi $USER" | grep -E '^[a-z]+$'"#);
    assert_eq!(leaf_in(&exec, "exec"), "support.function.git-rebase");
    assert_eq!(leaf_in(&exec, "|"), "keyword.operator.pipe.shell");
    assert_eq!(leaf_in(&exec, "grep"), "entity.name.command.shell");
    assert_eq!(leaf_in(&exec, "-"), "constant.other.option.dash.shell");
    assert_eq!(leaf_in(&exec, "E"), "constant.other.option");

    let brk = lex("  break  ");
    assert_eq!(leaf_in(&brk, "break"), "support.function.git-rebase");

    let short_brk = lex("b");
    assert_eq!(leaf_in(&short_brk, "b"), "support.function.git-rebase");

    let non_matching = lex("label onto");
    assert_eq!(leaf_in(&non_matching, "label onto"), "text.git-rebase");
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
