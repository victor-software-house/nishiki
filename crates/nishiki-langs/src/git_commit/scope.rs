//! The scope names the git-commit lexer emits, in Shiki's naming.

use crate::scope::scope_table;

scope_table! {
    GIT_COMMIT;
    Source "text.git-commit"
    EmbeddedDiff "meta.embedded.diff.git-commit"
    Message "meta.scope.message.git-commit"
    Subject "meta.scope.subject.git-commit"
    LineTooLongDeprecated "invalid.deprecated.line-too-long.git-commit"
    LineTooLongIllegal "invalid.illegal.line-too-long.git-commit"
    Metadata "meta.scope.metadata.git-commit"
    Comment "comment.line.number-sign.git-commit"
    Changed "markup.changed.git-commit"
    Inserted "markup.inserted.git-commit"
    Deleted "markup.deleted.git-commit"
    FileType "keyword.other.file-type.git-commit"
    FileName "string.unquoted.filename.git-commit"
}
