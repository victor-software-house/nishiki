//! Integration tests verifying every pre-baked theme in `nishiki::themes`
//! matches `Theme::from_json` color-for-color across all declared rule scopes
//! and representative multi-language scope stacks.

#[cfg(feature = "json")]
use std::collections::BTreeSet;
#[cfg(feature = "json")]
use std::fs;
#[cfg(feature = "json")]
use std::path::Path;

#[cfg(feature = "json")]
use nishiki::Theme;
#[cfg(feature = "json")]
use serde_json::Value;

#[test]
fn bundled_themes_resolve_through_facade() {
    assert_eq!(nishiki::themes::NAMES.len(), 64);
    assert!(nishiki::themes::by_name("github-dark").is_some());
    assert!(nishiki::themes::by_name("aurora-x").is_none());
    assert_eq!(
        nishiki::themes::GITHUB_DARK.style(["string.quoted.double.rust", "source.rust"]),
        nishiki::themes::by_name("github-dark")
            .map(|t| t.style(["string.quoted.double.rust", "source.rust"]))
            .unwrap_or_else(|| nishiki::themes::GITHUB_DARK.defaults()),
    );
}

#[cfg(feature = "json")]
#[test]
fn every_bundled_theme_matches_from_json_color_for_color() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("oracle/facts/shiki-themes.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        assert!(path.exists(), "missing {}", path.display());
        return;
    };
    let doc: Value = match serde_json::from_str(&raw) {
        Ok(doc) => doc,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let Some(rows) = doc.get("themes").and_then(Value::as_array) else {
        assert!(doc.get("themes").is_some(), "missing themes array");
        return;
    };
    assert_eq!(rows.len(), nishiki::themes::NAMES.len());

    let mut probe_stacks = base_probe_stacks();

    let mut parsed_themes: Vec<(String, Theme)> = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = row.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(theme_val) = row.get("theme") else {
            continue;
        };
        let hydrated = hydrate_theme_scopes(theme_val);
        collect_theme_scopes(&hydrated, &mut probe_stacks);
        if let Ok(json) = serde_json::to_string(&hydrated)
            && let Ok(parsed) = Theme::from_json(&json)
        {
            parsed_themes.push((id.to_owned(), parsed));
        }
    }
    assert_eq!(parsed_themes.len(), nishiki::themes::NAMES.len());

    let stacks: Vec<Vec<&str>> = probe_stacks
        .iter()
        .map(|stack| stack.iter().map(String::as_str).collect())
        .collect();

    for (id, expected) in &parsed_themes {
        let Some(baked) = nishiki::themes::by_name(id) else {
            assert!(
                nishiki::themes::by_name(id).is_some(),
                "missing baked theme `{id}`"
            );
            continue;
        };
        assert_eq!(baked.name(), expected.name(), "name mismatch for `{id}`");
        assert_eq!(
            baked.color_scheme(),
            expected.color_scheme(),
            "color_scheme mismatch for `{id}`"
        );
        assert_eq!(
            baked.defaults(),
            expected.defaults(),
            "defaults mismatch for `{id}`"
        );
        for stack in &stacks {
            let want = expected.style(stack.iter().copied());
            let got = baked.style(stack.iter().copied());
            assert_eq!(got, want, "style mismatch for `{id}` on stack {stack:?}");
        }
    }
}

#[cfg(feature = "json")]
fn base_probe_stacks() -> BTreeSet<Vec<String>> {
    let mut out = BTreeSet::new();
    for base in [
        &["source.rust"][..],
        &["keyword.control.rust", "source.rust"][..],
        &["string.quoted.double.rust", "source.rust"][..],
        &["comment.line.double-slash.rust", "source.rust"][..],
        &["entity.name.function.ts", "meta.function.ts", "source.ts"][..],
        &[
            "variable.other.property.js",
            "meta.object-literal.js",
            "source.js",
        ][..],
        &["markup.bold.markdown", "text.html.markdown"][..],
        &[
            "entity.name.tag.html",
            "meta.tag.block.any.html",
            "text.html.basic",
        ][..],
        &[
            "punctuation.definition.string.begin.json",
            "string.quoted.double.json",
            "source.json",
        ][..],
    ] {
        out.insert(base.iter().map(|s| (*s).to_owned()).collect());
    }
    out
}

#[cfg(feature = "json")]
fn hydrate_theme_scopes(raw: &Value) -> Value {
    let mut cloned = raw.clone();
    for key in ["settings", "tokenColors"] {
        let Some(rules) = cloned.get_mut(key).and_then(Value::as_array_mut) else {
            continue;
        };
        for rule in rules {
            let Some(obj) = rule.as_object_mut() else {
                continue;
            };
            if let Some(bytes_val) = obj.remove("scopeBytes")
                && let Some(text) = decode_bytes(&bytes_val)
            {
                obj.insert("scope".to_owned(), Value::String(text));
            } else if let Some(list_val) = obj.remove("scopeListBytes")
                && let Some(items) = list_val.as_array()
            {
                let scopes: Vec<Value> = items
                    .iter()
                    .filter_map(decode_bytes)
                    .map(Value::String)
                    .collect();
                obj.insert("scope".to_owned(), Value::Array(scopes));
            }
        }
    }
    cloned
}

#[cfg(feature = "json")]
fn decode_bytes(val: &Value) -> Option<String> {
    let arr = val.as_array()?;
    let mut bytes = Vec::with_capacity(arr.len());
    for entry in arr {
        bytes.push(u8::try_from(entry.as_u64()?).ok()?);
    }
    String::from_utf8(bytes).ok()
}

#[cfg(feature = "json")]
fn collect_theme_scopes(theme: &Value, out: &mut BTreeSet<Vec<String>>) {
    let rules = theme
        .get("settings")
        .or_else(|| theme.get("tokenColors"))
        .and_then(Value::as_array);
    let Some(rules) = rules else {
        return;
    };
    for rule in rules {
        match rule.get("scope") {
            Some(Value::String(s)) => {
                for part in s.trim_matches(',').split(',') {
                    push_selector(part, out);
                }
            }
            Some(Value::Array(list)) => {
                for item in list {
                    if let Some(part) = item.as_str() {
                        push_selector(part, out);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(feature = "json")]
fn push_selector(selector: &str, out: &mut BTreeSet<Vec<String>>) {
    let mut parts: Vec<String> = selector
        .split_whitespace()
        .filter(|part| *part != ">")
        .map(ToOwned::to_owned)
        .collect();
    if parts.is_empty() {
        return;
    }
    parts.reverse();
    out.insert(parts);
}
