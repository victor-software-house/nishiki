//! Vectorized HTML text and attribute escaping backed by `memchr`.

use memchr::memchr3_iter;

/// Appends `text` to `out`, escaping HTML text characters (`&`, `<`, `>`).
///
/// Clean spans between special bytes are copied in bulk using
/// [`memchr::memchr3_iter`].
pub fn escape_html_text_into(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let mut last = 0;
    for pos in memchr3_iter(b'<', b'>', b'&', bytes) {
        if let Some(clean) = text.get(last..pos) {
            out.push_str(clean);
        }
        let replacement = match bytes.get(pos) {
            Some(b'<') => "&lt;",
            Some(b'>') => "&gt;",
            _ => "&amp;",
        };
        out.push_str(replacement);
        last = pos + 1;
    }
    if let Some(tail) = text.get(last..) {
        out.push_str(tail);
    }
}

/// Appends `text` to `out`, escaping HTML attribute characters (`&`, `<`, `>`,
/// `"`, `'`).
pub fn escape_html_attr_into(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let mut last = 0;
    for (pos, &byte) in bytes.iter().enumerate() {
        let replacement = match byte {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            b'\'' => "&#39;",
            _ => continue,
        };
        if let Some(clean) = text.get(last..pos) {
            out.push_str(clean);
        }
        out.push_str(replacement);
        last = pos + 1;
    }
    if let Some(tail) = text.get(last..) {
        out.push_str(tail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_html_text_and_preserves_utf8() {
        let mut out = String::with_capacity(64);
        escape_html_text_into("a < b && c > d — π", &mut out);
        assert_eq!(out, "a &lt; b &amp;&amp; c &gt; d — π");

        let allocs = nishiki_alloc_count::measure(|| {
            out.clear();
            escape_html_text_into("plain ascii without entities", &mut out);
        });
        assert_eq!(out, "plain ascii without entities");
        assert_eq!(allocs.allocations, 0);
    }

    #[test]
    fn escapes_html_attribute_quotes_and_delimiters() {
        let mut out = String::new();
        escape_html_attr_into(r#"a"b'c<d>e&f"#, &mut out);
        assert_eq!(out, "a&quot;b&#39;c&lt;d&gt;e&amp;f");
    }
}
