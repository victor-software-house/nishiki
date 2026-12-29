use nishiki::{
    AnsiOptions, AnsiRenderer, ColorDepth, Document, Highlighter,
    Language, Stability, State, SyncFrame, Until, themes,
};

/// Highlights a streamed source buffer with zero intermediate allocations.
pub fn stream_highlight(chunks: &[&str], depth: ColorDepth) -> String {
    let theme = themes::TOKYO_NIGHT.clone();
    let mut doc = Document::new(Language::Rust, theme.clone());
    doc.set_stability(Stability::ZeroFlicker);

    for &delta in chunks {
        doc.push_str(delta);
        doc.lex(Until::End);
    }
    doc.finish();
    doc.lex(Until::End);

    let mut renderer = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(depth)
            .sync_frame(SyncFrame::Dec2026)
            .build(),
    );
    let mut out = String::with_capacity(4096);
    renderer.render_document_into(&doc, &mut out);
    out
}
