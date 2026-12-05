//! Language, theme, and built-in streaming scenario catalog for `nishiki-wasm`.

use std::collections::HashMap;

use nishiki::{Color, ColorScheme, Language, Theme, grammars, themes};
use serde::Serialize;

use crate::assets::{HONO_WORKERS_MD, POLYGLOT_MD, RECOLOR_STRESS_RS, RUST_DEEP_RS, UV_DOCKER_MD};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LanguageEntry {
    pub(crate) id: String,
    pub(crate) aliases: Vec<String>,
    pub(crate) tier: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ThemeEntry {
    pub(crate) name: String,
    pub(crate) scheme: &'static str,
    pub(crate) fg: String,
    pub(crate) bg: String,
    pub(crate) swatches: [String; 4],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScenarioEntry {
    pub(crate) id: &'static str,
    pub(crate) group: &'static str,
    pub(crate) label: &'static str,
    pub(crate) language: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MetaResponse {
    pub(crate) languages: Vec<LanguageEntry>,
    pub(crate) themes: Vec<ThemeEntry>,
    pub(crate) scenarios: Vec<ScenarioEntry>,
}

pub(crate) struct BuiltinScenario {
    pub(crate) id: &'static str,
    pub(crate) group: &'static str,
    pub(crate) label: &'static str,
    pub(crate) language: Language,
    pub(crate) text: &'static str,
}

pub(crate) const SCENARIOS: &[BuiltinScenario] = &[
    BuiltinScenario {
        id: "agent-uv-docker",
        group: "corpus",
        label: "uv in Docker · 20 KiB Markdown/Dockerfile/Bash/TOML/Python",
        language: Language::Markdown,
        text: UV_DOCKER_MD,
    },
    BuiltinScenario {
        id: "agent-hono-workers",
        group: "corpus",
        label: "Hono Cloudflare Workers · 9 KiB Markdown/TS/Bash/JSON",
        language: Language::Markdown,
        text: HONO_WORKERS_MD,
    },
    BuiltinScenario {
        id: "polyglot-md",
        group: "probe",
        label: "Polyglot Markdown stream (Fast vs ZeroFlicker)",
        language: Language::Markdown,
        text: POLYGLOT_MD,
    },
    BuiltinScenario {
        id: "recolor-stress",
        group: "probe",
        label: "Recolor stress probe in Rust",
        language: Language::Rust,
        text: RECOLOR_STRESS_RS,
    },
    BuiltinScenario {
        id: "rust-deep",
        group: "probe",
        label: "Deep Rust generics and lifetimes",
        language: Language::Rust,
        text: RUST_DEEP_RS,
    },
];

pub(crate) fn hex_rgb(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

pub(crate) fn scheme_name(scheme: ColorScheme) -> &'static str {
    match scheme {
        ColorScheme::Dark => "dark",
        ColorScheme::Light => "light",
        _ => "dark",
    }
}

pub(crate) fn theme_swatches(theme: &Theme) -> [String; 4] {
    let kw = theme.style(["keyword.control", "source.rust"]).foreground;
    let fn_c = theme
        .style(["entity.name.function", "source.rust"])
        .foreground;
    let str_c = theme
        .style(["string.quoted.double", "source.rust"])
        .foreground;
    let num_c = theme.style(["constant.numeric", "source.rust"]).foreground;
    [hex_rgb(kw), hex_rgb(fn_c), hex_rgb(str_c), hex_rgb(num_c)]
}

pub(crate) fn build_meta(
    custom_themes: &HashMap<String, Theme>,
    custom_grammars: &[String],
) -> MetaResponse {
    let mut languages: Vec<LanguageEntry> = Language::ALL
        .iter()
        .map(|lang| LanguageEntry {
            id: lang.id().to_owned(),
            aliases: lang.names().iter().map(|&n| n.to_owned()).collect(),
            tier: "compiled",
        })
        .collect();

    for &name in grammars::NAMES {
        if Language::from_name(name).is_none() {
            languages.push(LanguageEntry {
                id: name.to_owned(),
                aliases: vec![name.to_owned()],
                tier: "textmate",
            });
        }
    }
    for name in custom_grammars {
        languages.push(LanguageEntry {
            id: name.clone(),
            aliases: vec![name.clone()],
            tier: "custom",
        });
    }
    languages.sort_by(|a, b| a.id.cmp(&b.id));

    let mut theme_list: Vec<ThemeEntry> = themes::NAMES
        .iter()
        .filter_map(|&name| {
            let theme = themes::by_name(name)?;
            let defaults = theme.defaults();
            Some(ThemeEntry {
                name: name.to_owned(),
                scheme: scheme_name(theme.color_scheme()),
                fg: hex_rgb(defaults.foreground),
                bg: hex_rgb(defaults.background),
                swatches: theme_swatches(&theme),
            })
        })
        .collect();

    for (name, theme) in custom_themes {
        let defaults = theme.defaults();
        theme_list.push(ThemeEntry {
            name: name.clone(),
            scheme: scheme_name(theme.color_scheme()),
            fg: hex_rgb(defaults.foreground),
            bg: hex_rgb(defaults.background),
            swatches: theme_swatches(theme),
        });
    }
    theme_list.sort_by(|a, b| a.name.cmp(&b.name));

    let scenarios = SCENARIOS
        .iter()
        .map(|s| ScenarioEntry {
            id: s.id,
            group: s.group,
            label: s.label,
            language: s.language.id(),
        })
        .collect();

    MetaResponse {
        languages,
        themes: theme_list,
        scenarios,
    }
}

pub(crate) fn find_scenario(id: &str) -> &'static BuiltinScenario {
    SCENARIOS
        .iter()
        .find(|s| s.id == id)
        .unwrap_or(&SCENARIOS[0])
}
