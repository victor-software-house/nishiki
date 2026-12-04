//! Vectorized HTML text and attribute escaping backed by `memchr`.

use memchr::{memchr3, memchr3_iter};

#[inline]
const fn html_text_entity(byte: u8) -> &'static str {
    match byte {
        b'<' => "&lt;",
        b'>' => "&gt;",
        _ => "&amp;",
    }
}

/// Appends `text` to `out`, escaping HTML text characters (`&`, `<`, `>`).
///
/// Clean spans append in one copy via [`memchr3`], falling back to
/// [`memchr3_iter`] only when special bytes appear.
#[inline]
pub fn escape_html_text_into(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    let Some(first) = memchr3(b'<', b'>', b'&', bytes) else {
        out.push_str(text);
        return;
    };
    escape_html_text_slow(text, first, out);
}

#[cold]
#[inline(never)]
fn escape_html_text_slow(text: &str, first: usize, out: &mut String) {
    let bytes = text.as_bytes();
    if let Some(prefix) = text.get(..first) {
        out.push_str(prefix);
    }
    out.push_str(html_text_entity(bytes.get(first).copied().unwrap_or(b'&')));
    let mut last = first + 1;
    if let Some(rest) = bytes.get(last..) {
        for offset in memchr3_iter(b'<', b'>', b'&', rest) {
            let pos = first + 1 + offset;
            if let Some(clean) = text.get(last..pos) {
                out.push_str(clean);
            }
            out.push_str(html_text_entity(bytes.get(pos).copied().unwrap_or(b'&')));
            last = pos + 1;
        }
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

        out.clear();
        escape_html_text_into("x<y", &mut out);
        assert_eq!(out, "x&lt;y");

        out.clear();
        escape_html_text_into("<start & end>", &mut out);
        assert_eq!(out, "&lt;start &amp; end&gt;");

        let allocs = nishiki_alloc_count::measure(|| {
            out.clear();
            escape_html_text_into("ident", &mut out);
            escape_html_text_into(" ", &mut out);
            escape_html_text_into("plain ascii without entities", &mut out);
        });
        assert_eq!(out, "ident plain ascii without entities");
        assert_eq!(allocs.allocations, 0);
    }

    #[test]
    fn escapes_html_attribute_quotes_and_delimiters() {
        let mut out = String::new();
        escape_html_attr_into(r#"a"b'c<d>e&f"#, &mut out);
        assert_eq!(out, "a&quot;b&#39;c&lt;d&gt;e&amp;f");
    }
}
