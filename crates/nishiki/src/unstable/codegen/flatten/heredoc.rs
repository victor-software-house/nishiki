//! Perl-style heredoc splitting for begins carrying `(<<(~)?)`.

use super::super::error::GenerateError;

/// A rewritten heredoc variant of a begin/end rule.
pub(super) struct HeredocVariant {
    /// Suffix appended to the begin's id (`"Indented"` or `""`).
    pub(super) suffix: &'static str,
    /// Rewritten begin expression.
    pub(super) begin: String,
    /// Rewritten end expression.
    pub(super) end: String,
}

/// Splits a begin carrying `(<<(~)?)` whose end is `^((?!\5)\s+)?((\6))$`
/// into an indented form requiring `~` and a plain form without `~`.
///
/// Returns `Ok(None)` when `begin` does not contain `(<<(~)?)`.
pub(super) fn indented_tilde(
    begin: &str,
    end: Option<&str>,
) -> Result<Option<[HeredocVariant; 2]>, GenerateError> {
    if !begin.contains("(<<(~)?)") {
        return Ok(None);
    }
    let Some(end) = end.filter(|&end| end == r"^((?!\5)\s+)?((\6))$") else {
        return Err(GenerateError::Heredoc {
            begin: begin.to_owned(),
        });
    };
    let label = static_label(begin);
    let make_end = |tilde: &str| {
        end.replace(r"\5", tilde)
            .replace(r"\6", label.unwrap_or(r"\6"))
    };
    Ok(Some([
        HeredocVariant {
            suffix: "Indented",
            begin: begin.replace("(<<(~)?)", "(<<(~))"),
            end: make_end("~"),
        },
        HeredocVariant {
            suffix: "",
            begin: begin.replace("(<<(~)?)", "(<<())"),
            end: make_end(""),
        },
    ]))
}

/// The fixed uppercase label in `((((<<(~)?) *<quote>)(<LABEL>)` when present.
fn static_label(begin: &str) -> Option<&str> {
    let rest = begin.strip_prefix("((((<<(~)?) *")?;
    let close = rest.find(')')?;
    let after = rest[close + 1..].strip_prefix('(')?;
    let label_end = after.find(')')?;
    let label = &after[..label_end];
    (!label.is_empty() && label.bytes().all(|b| b.is_ascii_uppercase())).then_some(label)
}
