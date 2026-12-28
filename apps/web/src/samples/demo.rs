use nishiki::{AnsiOptions, AnsiRenderer, ColorDepth, SyncFrame};
use nishiki::{Document, Language, Stability, Until, themes};

/// Highlights text as it arrives, one chunk at a time.
pub fn highlight(chunks: &[&str]) -> String {
    let theme = themes::TOKYO_NIGHT.clone();
    let mut doc = Document::new(Language::Rust, theme);
    doc.set_stability(Stability::ZeroFlicker);

    for &chunk in chunks {
        doc.push_str(chunk);
        doc.lex(Until::End);
    }
    doc.finish();
    doc.lex(Until::End);

    let options = AnsiOptions::builder()
        .color_depth(ColorDepth::TrueColor)
        .sync_frame(SyncFrame::Dec2026)
        .build();
    let mut out = String::with_capacity(4096);
    AnsiRenderer::new(options)
        .render_document_into(&doc, &mut out);
    out
}
