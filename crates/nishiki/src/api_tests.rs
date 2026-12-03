//! Public API contract tests: `Send`/`Sync` compile-time pins, `FromStr` and
//! `Display`, `FontStyle` bitflag traits, error kinds, and optional `serde`
//! round-trips.

#[cfg(feature = "serde")]
use std::fmt::Debug;
use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    Budget, Changes, Color, ColorScheme, Document, EditError, FontStyle, Freshness, Highlighter,
    Language, Limit, Limits, LimitsBuilder, LineReport, ParseColorError, ParseLanguageError,
    ReachedLimits, RuleScope, Stability, Stack, State, Style, Tail, Theme, ThemeRule, ThemeSource,
    Token, Until, Work,
};
#[cfg(feature = "textmate")]
use crate::{Grammar, GrammarError, GrammarErrorReason, Grammars};
#[cfg(feature = "json")]
use crate::{ThemeError, ThemeErrorReason};

// Compile-time `Send` and `Sync` pins for every public type (`C-SEND-SYNC`).
const _: () = {
    const fn assert_send<T: Send>() {}
    const fn assert_sync<T: Sync>() {}
    const fn assert_send_sync<T: Send + Sync>() {
        assert_send::<T>();
        assert_sync::<T>();
    }

    assert_send_sync::<Highlighter<Language>>();
    assert_send_sync::<Document<Language>>();
    assert_send_sync::<Theme>();
    assert_send_sync::<Limits>();
    assert_send_sync::<LimitsBuilder>();
    assert_send_sync::<Work>();
    assert_send_sync::<Budget>();
    assert_send_sync::<Token>();
    assert_send_sync::<Stack>();
    assert_send_sync::<State>();
    assert_send_sync::<Style>();
    assert_send_sync::<Color>();
    assert_send_sync::<FontStyle>();
    assert_send_sync::<ColorScheme>();
    assert_send_sync::<RuleScope>();
    assert_send_sync::<ThemeRule>();
    assert_send_sync::<ThemeSource>();
    assert_send_sync::<Changes>();
    assert_send_sync::<Freshness>();
    assert_send_sync::<Stability>();
    assert_send_sync::<Tail>();
    assert_send_sync::<Until>();
    assert_send_sync::<LineReport>();
    assert_send_sync::<ReachedLimits>();
    assert_send_sync::<Limit>();
    assert_send_sync::<Language>();
    assert_send_sync::<EditError>();
    assert_send_sync::<ParseColorError>();
    assert_send_sync::<ParseLanguageError>();

    #[cfg(feature = "json")]
    {
        assert_send_sync::<ThemeError>();
        assert_send_sync::<ThemeErrorReason>();
    }

    #[cfg(feature = "textmate")]
    {
        assert_send_sync::<Grammar>();
        assert_send_sync::<Grammars>();
        assert_send_sync::<GrammarError>();
        assert_send_sync::<GrammarErrorReason>();
        assert_send::<Highlighter<Grammar>>();
        assert_send::<Document<Grammar>>();
    }
};

#[test]
fn color_from_str_and_display_round_trip() {
    let opaque: Color = "#f97583".parse().unwrap();
    assert_eq!(opaque.to_string(), "#F97583");
    assert_eq!(Color::from_str(&opaque.to_string()), Ok(opaque));

    let alpha: Color = "#11223380".parse().unwrap();
    assert_eq!(alpha.to_string(), "#11223380");
    assert_eq!(Color::from_str(&alpha.to_string()), Ok(alpha));

    let err = Color::from_str("not-a-color").unwrap_err();
    assert_eq!(err, ParseColorError);
    assert_ne!(err.to_string(), "");
}

#[test]
fn language_from_str_and_display_round_trip() {
    for &language in Language::ALL {
        let id = language.to_string();
        assert_eq!(id, language.id());
        assert_eq!(Language::from_str(&id), Ok(language));
        assert_eq!(Language::from_str(&id.to_ascii_uppercase()), Ok(language));
    }
    let err = Language::from_str("no-such-language").unwrap_err();
    assert_eq!(err.name(), "no-such-language");
    assert!(err.to_string().contains("no-such-language"));
}

#[test]
fn font_style_flag_ops_and_radix_formatting() {
    let mut style = FontStyle::default();
    assert!(style.is_empty());
    assert_eq!(style, FontStyle::NONE);

    style |= FontStyle::ITALIC;
    style |= FontStyle::BOLD;
    assert!(!style.is_empty());
    assert_eq!(style, FontStyle::ITALIC | FontStyle::BOLD);
    assert_eq!(style & FontStyle::BOLD, FontStyle::BOLD);

    style &= FontStyle::BOLD;
    assert_eq!(style, FontStyle::BOLD);

    let all = FontStyle::ITALIC | FontStyle::BOLD | FontStyle::UNDERLINE | FontStyle::STRIKETHROUGH;
    assert_eq!(format!("{all:x}"), "f");
    assert_eq!(format!("{all:X}"), "F");
    assert_eq!(format!("{all:o}"), "17");
    assert_eq!(format!("{all:b}"), "1111");
}

#[cfg(feature = "json")]
#[test]
fn theme_error_reports_coarse_reason() {
    let invalid = Theme::from_json("{bad").unwrap_err();
    assert_eq!(invalid.reason(), ThemeErrorReason::InvalidJson);
    let not_obj = Theme::from_json("[1, 2, 3]").unwrap_err();
    assert_eq!(not_obj.reason(), ThemeErrorReason::NotAnObject);
}

#[cfg(feature = "textmate")]
#[test]
fn grammar_error_reports_coarse_reason() {
    let bad_json = Grammar::from_json("not json").unwrap_err();
    assert_eq!(bad_json.reason(), GrammarErrorReason::Compile);

    let bad_magic = Grammar::from_bytes(b"NOPE").unwrap_err();
    assert_eq!(bad_magic.reason(), GrammarErrorReason::InvalidFormat);
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trips_passive_public_types() {
    fn round_trip<T>(value: &T)
    where
        T: Serialize + for<'de> Deserialize<'de> + PartialEq + Debug,
    {
        let json = serde_json::to_string(value).unwrap();
        let back: T = serde_json::from_str(&json).unwrap();
        assert_eq!(&back, value);
    }

    let color = Color::from_hex("#aabbcc80").unwrap();
    let style = Style::new(color, Color::from_hex("#112233").unwrap(), FontStyle::BOLD);
    let rule = ThemeRule::new()
        .with_name("kw")
        .with_scope(RuleScope::Selectors("keyword".into()))
        .with_foreground("#ff0000")
        .with_font_style("bold");
    let source = ThemeSource::new()
        .with_name("demo")
        .with_color_scheme(ColorScheme::Light)
        .with_editor_foreground("#111111")
        .with_editor_background("#ffffff")
        .with_rules(vec![rule.clone()]);

    round_trip(&color);
    round_trip(&(FontStyle::ITALIC | FontStyle::UNDERLINE));
    round_trip(&ColorScheme::Dark);
    round_trip(&style);
    round_trip(&RuleScope::List(vec!["string".into(), "comment".into()]));
    round_trip(&rule);
    round_trip(&source);
    round_trip(&Limits::new());
    round_trip(&Work::new(16, 256));
    round_trip(&Limit::RegexCalls);
    round_trip(&Token::from_parts(12, Stack::from_raw(3)));
    round_trip(&State::default());
    round_trip(&Freshness::Provisional { stable: 5 });
    round_trip(&Stability::ZeroFlicker);
    round_trip(&Tail::Amortized {
        short: 512,
        growth: 4,
    });
    round_trip(&Until::Line(7));
    if let Some(&language) = Language::ALL.first() {
        round_trip(&language);
        let serialized = serde_json::to_string(&language).unwrap();
        assert_eq!(serialized, format!(r#""{}""#, language.id()));
    }
}
