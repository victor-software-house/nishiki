use nishiki_core::{Color, FontStyle, RuleScope, Style, Theme, ThemeRule, ThemeSource};

use super::*;

fn sample_theme(fg: &str) -> Theme {
    Theme::new(
        ThemeSource::new()
            .with_editor_foreground(fg)
            .with_editor_background("#1e1e1e")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword".into()))
                    .with_foreground("var(--tok-keyword)"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("string".into()))
                    .with_foreground("var(--tok-string)"),
            ]),
    )
}

#[test]
fn style_key_distinguishes_css_variable_handles() {
    let theme = sample_theme("#cccccc");
    let kw = theme.style(["keyword", "source.rust"]);
    let string = theme.style(["string", "source.rust"]);
    assert_eq!(kw.foreground, string.foreground);
    assert_ne!(StyleKey::from_style(kw), StyleKey::from_style(string));
}

#[test]
fn stack_cache_hits_without_reformatting_and_resets_on_theme_switch() {
    let first = sample_theme("#aaaaaa");
    let second = sample_theme("#bbbbbb");
    let mut cache = StackCache::<StyleKey>::new();
    cache.prepare(1, &first, None);

    let s0 = Stack::from_raw(0);
    let s3 = Stack::from_raw(3);
    let style = Style::new(
        Color::from_hex("#ff00aa").unwrap_or(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        }),
        Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
        FontStyle::BOLD,
    );
    let key = StyleKey::from_style(style);

    let mut builds = 0_usize;
    let (k1, t1) = cache.get_or_insert_with(s3, |_, out| {
        builds += 1;
        out.push_str(r#"<span style="color:#FF00AA">"#);
        key
    });
    assert_eq!(k1, key);
    assert_eq!(t1, r#"<span style="color:#FF00AA">"#);
    assert_eq!(builds, 1);
    assert_eq!(cache.cached_count(), 1);

    let (k2, t2) = cache.get_or_insert_with(s3, |_, _| {
        builds += 1;
        StyleKey::default()
    });
    assert_eq!(k2, key);
    assert_eq!(t2, r#"<span style="color:#FF00AA">"#);
    assert_eq!(builds, 1);

    // Warm lookup performs zero heap allocations.
    let allocs = nishiki_alloc_count::measure(|| {
        let (k3, t3) = cache.get_or_insert_with(s3, |_, _| StyleKey::default());
        assert_eq!(k3, key);
        assert_eq!(t3.len(), 28);
    });
    assert_eq!(allocs.allocations, 0);

    // Switching themes clears entries while retaining capacity.
    let (_, _) = cache.get_or_insert_with(s0, |_, out| {
        out.push_str("<span>");
        key
    });
    assert_eq!(cache.cached_count(), 2);
    cache.prepare(1, &second, None);
    assert_eq!(cache.cached_count(), 0);
    assert_eq!(cache.buffer_len(), 0);

    // Switching highlighters also clears entries while retaining capacity.
    let (_, _) = cache.get_or_insert_with(s0, |_, out| {
        out.push_str("<span>");
        key
    });
    assert_eq!(cache.cached_count(), 1);
    cache.prepare(2, &second, None);
    assert_eq!(cache.cached_count(), 0);
}
