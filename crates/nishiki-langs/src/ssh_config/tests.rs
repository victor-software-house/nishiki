//! Unit tests for the SSH Config lexer.

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex(line: &str) -> LeafRow {
    merge_by_leaf(rows::lex(Language::SshConfig, line)).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("ssh-config"), Some(Language::SshConfig));
}

#[test]
fn lexes_host_sections_keywords_and_values() {
    let host = lex("Host prod *.example.com");
    assert_eq!(leaf_in(&host, "Host"), "storage.type.ssh-config");
    assert_eq!(
        leaf_in(&host, "prod *.example.com"),
        "meta.toc-list.ssh-config"
    );

    let line = lex("    HostName 203.0.113.255 # inline");
    assert_eq!(leaf_in(&line, "HostName"), "keyword.other.ssh-config");
    assert_eq!(
        leaf_in(&line, "203.0.113.255"),
        "constant.numeric.ssh-config"
    );
    assert_eq!(
        leaf_in(&line, "#"),
        "punctuation.definition.comment.ssh-config"
    );
    assert_eq!(
        leaf_in(&line, " inline"),
        "comment.line.number-sign.ssh-config"
    );

    let port = lex("Port 22 // comment");
    assert_eq!(leaf_in(&port, "Port"), "keyword.other.ssh-config");
    assert_eq!(leaf_in(&port, "22"), "constant.numeric.ssh-config");
    assert_eq!(
        leaf_in(&port, "//"),
        "punctuation.definition.comment.ssh-config"
    );
    assert_eq!(
        leaf_in(&port, " comment"),
        "comment.line.double-slash.ssh-config"
    );
}

#[test]
fn lexes_booleans_constants_and_leading_comment_spaces() {
    let yn = lex("ForwardAgent yes");
    assert_eq!(leaf_in(&yn, "ForwardAgent"), "keyword.other.ssh-config");
    assert_eq!(leaf_in(&yn, "yes"), "constant.language.ssh-config");

    let level = lex("LogLevel VERBOSE");
    assert_eq!(leaf_in(&level, "LogLevel"), "keyword.other.ssh-config");
    assert_eq!(leaf_in(&level, "VERBOSE"), "constant.language.ssh-config");

    let comment = lex("  # indented");
    assert_eq!(
        leaf_in(&comment, "  "),
        "punctuation.whitespace.comment.leading.ssh-config"
    );
    assert_eq!(
        leaf_in(&comment, "#"),
        "punctuation.definition.comment.ssh-config"
    );
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        ssh_config::{engine::SshConfig, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with SSH Config's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<SshConfig, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
