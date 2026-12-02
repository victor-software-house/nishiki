//! Parity checks confirming the `nishiki` facade re-exports the exact types
//! defined in its workspace crates and keeps `Language` variants sorted.

use std::any::TypeId;

fn same_type<A: 'static, B: 'static>() {
    assert_eq!(TypeId::of::<A>(), TypeId::of::<B>());
}

fn assert_syntax<T: crate::Syntax>() {}

#[test]
fn facade_reexports_match_underlying_crates() {
    same_type::<crate::Budget, nishiki_core::Budget>();
    same_type::<crate::Changes, nishiki_core::Changes>();
    same_type::<crate::Color, nishiki_core::Color>();
    same_type::<crate::ColorScheme, nishiki_core::ColorScheme>();
    same_type::<crate::DocumentLine<'static>, nishiki_core::DocumentLine<'static>>();
    same_type::<crate::EditError, nishiki_core::EditError>();
    same_type::<crate::FontStyle, nishiki_core::FontStyle>();
    same_type::<crate::Freshness, nishiki_core::Freshness>();
    same_type::<crate::HandOffTarget, nishiki_core::HandOffTarget>();
    same_type::<crate::Limit, nishiki_core::Limit>();
    same_type::<crate::Limits, nishiki_core::Limits>();
    same_type::<crate::LimitsBuilder, nishiki_core::LimitsBuilder>();
    same_type::<crate::LineReport, nishiki_core::LineReport>();
    same_type::<crate::ParseColorError, nishiki_core::ParseColorError>();
    same_type::<crate::ParseLanguageError, nishiki_langs::ParseLanguageError>();
    same_type::<crate::ReachedLimits, nishiki_core::ReachedLimits>();
    same_type::<crate::RuleScope, nishiki_core::RuleScope>();
    same_type::<crate::Scopes<'static>, nishiki_core::Scopes<'static>>();
    same_type::<crate::Stability, nishiki_core::Stability>();
    same_type::<crate::Stack, nishiki_core::Stack>();
    same_type::<crate::State, nishiki_core::State>();
    same_type::<crate::Style, nishiki_core::Style>();
    same_type::<crate::StyleDeltas<'static>, nishiki_core::StyleDeltas<'static>>();
    same_type::<crate::StyledTokens<'static>, nishiki_core::StyledTokens<'static>>();
    same_type::<crate::SyntaxIdentity, nishiki_core::SyntaxIdentity>();
    same_type::<crate::Tail, nishiki_core::Tail>();
    same_type::<crate::Theme, nishiki_core::Theme>();
    same_type::<crate::ThemeRule, nishiki_core::ThemeRule>();
    same_type::<crate::ThemeSource, nishiki_core::ThemeSource>();
    same_type::<crate::Token, nishiki_core::Token>();
    same_type::<crate::Until, nishiki_core::Until>();
    same_type::<crate::Work, nishiki_core::Work>();
    same_type::<crate::Language, nishiki_langs::Language>();
    same_type::<crate::Document, nishiki_core::Document<nishiki_langs::Language>>();
    same_type::<crate::Highlighter, nishiki_core::Highlighter<nishiki_langs::Language>>();
    assert_syntax::<crate::Language>();
    #[cfg(feature = "json")]
    {
        same_type::<crate::ThemeError, nishiki_core::ThemeError>();
        same_type::<crate::ThemeErrorKind, nishiki_core::ThemeErrorKind>();
    }
    #[cfg(feature = "textmate")]
    {
        same_type::<crate::Grammar, nishiki_textmate::Grammar>();
        same_type::<crate::GrammarError, nishiki_textmate::GrammarError>();
        same_type::<crate::GrammarErrorKind, nishiki_textmate::GrammarErrorKind>();
        assert_syntax::<crate::Grammar>();
    }
    #[cfg(feature = "html")]
    {
        same_type::<crate::HtmlRenderer, nishiki_render::HtmlRenderer>();
        same_type::<crate::HtmlOptions, nishiki_render::HtmlOptions>();
        same_type::<crate::HtmlWrapper, nishiki_render::HtmlWrapper>();
        same_type::<crate::HtmlStyleMode, nishiki_render::HtmlStyleMode>();
    }
    #[cfg(feature = "ansi")]
    {
        same_type::<crate::AnsiBackground, nishiki_render::AnsiBackground>();
        same_type::<crate::AnsiRenderer, nishiki_render::AnsiRenderer>();
        same_type::<crate::AnsiOptions, nishiki_render::AnsiOptions>();
        same_type::<crate::ColorDepth, nishiki_render::ColorDepth>();
    }
    #[cfg(feature = "detect")]
    {
        same_type::<crate::Detection, nishiki_detect::Detection>();
        same_type::<crate::DetectionSource, nishiki_detect::DetectionSource>();
        same_type::<crate::Detector, nishiki_detect::Detector>();
        same_type::<crate::FenceDecision, nishiki_detect::FenceDecision>();
        same_type::<crate::FenceLockConfig, nishiki_detect::FenceLockConfig>();
        same_type::<crate::FenceLockConfigBuilder, nishiki_detect::FenceLockConfigBuilder>();
        same_type::<crate::UntaggedFenceTracker, nishiki_detect::UntaggedFenceTracker>();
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
    let names: Vec<String> = crate::Language::ALL
        .iter()
        .map(|language| format!("{language:?}").to_ascii_lowercase())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
}
