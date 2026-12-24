//! Parity checks confirming the `nishiki` facade re-exports the exact types
//! defined in its workspace crates and keeps `Language` variants sorted.

use std::any::TypeId;

fn assert_identical<A: 'static, B: 'static>() {
    assert_eq!(TypeId::of::<A>(), TypeId::of::<B>());
}

fn assert_syntax<T: crate::Syntax>() {}

#[test]
fn facade_reexports_match_underlying_crates() {
    assert_identical::<crate::Budget, nishiki_core::Budget>();
    assert_identical::<crate::Changes, nishiki_core::Changes>();
    assert_identical::<crate::Color, nishiki_core::Color>();
    assert_identical::<crate::ColorScheme, nishiki_core::ColorScheme>();
    assert_identical::<crate::DocumentLine<'static>, nishiki_core::DocumentLine<'static>>();
    assert_identical::<crate::EditError, nishiki_core::EditError>();
    assert_identical::<crate::FontStyle, nishiki_core::FontStyle>();
    assert_identical::<crate::Freshness, nishiki_core::Freshness>();
    assert_identical::<crate::HandOffTarget, nishiki_core::HandOffTarget>();
    assert_identical::<crate::Limit, nishiki_core::Limit>();
    assert_identical::<crate::Limits, nishiki_core::Limits>();
    assert_identical::<crate::LimitsBuilder, nishiki_core::LimitsBuilder>();
    assert_identical::<crate::LineReport, nishiki_core::LineReport>();
    assert_identical::<crate::ParseColorError, nishiki_core::ParseColorError>();
    assert_identical::<crate::ParseLanguageError, nishiki_langs::ParseLanguageError>();
    assert_identical::<crate::ReachedLimits, nishiki_core::ReachedLimits>();
    assert_identical::<crate::RuleScope, nishiki_core::RuleScope>();
    assert_identical::<crate::Scopes<'static>, nishiki_core::Scopes<'static>>();
    assert_identical::<crate::Stability, nishiki_core::Stability>();
    assert_identical::<crate::Stack, nishiki_core::Stack>();
    assert_identical::<crate::State, nishiki_core::State>();
    assert_identical::<crate::Style, nishiki_core::Style>();
    assert_identical::<crate::StyleDeltas<'static>, nishiki_core::StyleDeltas<'static>>();
    assert_identical::<crate::StyledTokens<'static>, nishiki_core::StyledTokens<'static>>();
    assert_identical::<crate::SyntaxIdentity, nishiki_core::SyntaxIdentity>();
    assert_identical::<crate::Tail, nishiki_core::Tail>();
    assert_identical::<crate::Theme, nishiki_core::Theme>();
    assert_identical::<crate::ThemeRule, nishiki_core::ThemeRule>();
    assert_identical::<crate::ThemeSource, nishiki_core::ThemeSource>();
    assert_identical::<crate::Token, nishiki_core::Token>();
    assert_identical::<crate::Until, nishiki_core::Until>();
    assert_identical::<crate::Work, nishiki_core::Work>();
    assert_identical::<crate::Language, nishiki_langs::Language>();
    assert_identical::<crate::Document, nishiki_core::Document<nishiki_langs::Language>>();
    assert_identical::<crate::Highlighter, nishiki_core::Highlighter<nishiki_langs::Language>>();
    assert_syntax::<crate::Language>();
    #[cfg(feature = "json")]
    {
        assert_identical::<crate::ThemeError, nishiki_core::ThemeError>();
        assert_identical::<crate::ThemeErrorReason, nishiki_core::ThemeErrorReason>();
    }
    #[cfg(feature = "textmate")]
    {
        assert_identical::<crate::Grammar, nishiki_textmate::Grammar>();
        assert_identical::<crate::GrammarError, nishiki_textmate::GrammarError>();
        assert_identical::<crate::GrammarErrorReason, nishiki_textmate::GrammarErrorReason>();
        assert_syntax::<crate::Grammar>();
    }
    #[cfg(feature = "html")]
    {
        assert_identical::<crate::HtmlRenderer, nishiki_render::HtmlRenderer>();
        assert_identical::<crate::HtmlOptions, nishiki_render::HtmlOptions>();
        assert_identical::<crate::HtmlWrapper, nishiki_render::HtmlWrapper>();
        assert_identical::<crate::HtmlStyleMode, nishiki_render::HtmlStyleMode>();
    }
    #[cfg(feature = "ansi")]
    {
        assert_identical::<crate::AnsiBackground, nishiki_render::AnsiBackground>();
        assert_identical::<crate::AnsiRenderer, nishiki_render::AnsiRenderer>();
        assert_identical::<crate::AnsiOptions, nishiki_render::AnsiOptions>();
        assert_identical::<crate::ColorDepth, nishiki_render::ColorDepth>();
    }
    #[cfg(feature = "detect")]
    {
        assert_identical::<crate::Detection, nishiki_detect::Detection>();
        assert_identical::<crate::DetectionSource, nishiki_detect::DetectionSource>();
        assert_identical::<crate::Detector, nishiki_detect::Detector>();
        assert_identical::<crate::FenceDecision, nishiki_detect::FenceDecision>();
        assert_identical::<crate::FenceLockConfig, nishiki_detect::FenceLockConfig>();
        assert_identical::<crate::FenceLockConfigBuilder, nishiki_detect::FenceLockConfigBuilder>();
        assert_identical::<crate::UntaggedFenceTracker, nishiki_detect::UntaggedFenceTracker>();
    }
    #[cfg(feature = "themes")]
    {
        use crate::themes;
        assert_eq!(themes::NAMES, nishiki_themes::NAMES);
    }
    #[cfg(feature = "grammars")]
    {
        use crate::grammars;
        assert_eq!(grammars::NAMES, nishiki_grammars::NAMES);
    }
}

#[test]
fn language_variants_are_sorted_alphabetically() {
    use crate::Language;

    let names: Vec<String> = Language::ALL
        .iter()
        .map(|language| format!("{language:?}").to_ascii_lowercase())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}
