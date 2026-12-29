//! Shared JSON walker and typed IR for component-template grammars
//! (`svelte` and `astro`).

use std::collections::HashMap;

use nishiki::unstable::codegen::tables::{Act as TableAct, Pattern as TablePattern, Tables};
use serde_json::Value;

use super::component_patterns::{
    has_dollar_digit, scope_ident, single_backref, split_dollar_digit,
};
use crate::{error::Error, format::pascal_key};

/// A scope reference: either a fixed `S` identifier or a dynamic `Sc::Group`.
#[derive(Clone, Debug)]
pub(super) enum CompScope {
    Fixed(String),
    Group(String, u8, String),
}

/// Dynamic `$N` scope inside a begin/end rule's `name`.
#[derive(Clone, Debug)]
pub(super) struct DynamicName {
    pub before: Vec<CompScope>,
    pub prefix: String,
    pub group: u8,
    pub suffix: String,
    pub after: Vec<CompScope>,
}

/// Embedded language target and optional TypeScript/TSX entry function name.
#[derive(Clone, Copy, Debug)]
pub(super) struct Embed {
    pub lang: &'static str,
    pub feature: &'static str,
    pub entry: Option<&'static str>,
}

/// Pattern act for Svelte and Astro.
#[derive(Clone, Debug)]
pub(super) enum CompAct {
    Match(Vec<CompScope>),
    Begin(String),
    End,
    While,
}

/// One flattened component pattern.
#[derive(Clone, Debug)]
pub(super) struct CompPattern {
    pub id: String,
    pub regex: String,
    pub act: CompAct,
    pub captures: Vec<(u8, Vec<CompScope>)>,
    pub nested: Vec<(u8, String)>,
}

/// One flattened component rule.
#[derive(Clone, Debug)]
pub(super) struct CompRule {
    pub id: String,
    pub name: Vec<CompScope>,
    pub dynamic: Option<DynamicName>,
    pub content: Vec<CompScope>,
    pub raw_names: Vec<String>,
    pub end: Option<String>,
    pub while_pat: Option<String>,
    pub end_backref: Option<u8>,
    pub backref: Option<u8>,
    pub embed: Option<Embed>,
    pub patterns: Vec<String>,
    pub injected: usize,
}

/// Static configuration passed into [`CompWalker`].
pub(super) struct CompConfig<'a> {
    pub language: &'static str,
    pub suffix: &'static str,
    pub allow_match_dynamic: bool,
    pub externals: &'a [(&'static str, Option<Embed>)],
    pub entry_rules: &'a [(&'static str, Embed)],
    pub renames: &'a [(&'static str, &'static str)],
    pub deferred_nested: &'a [(&'static str, &'static str)],
    pub nested_renames: &'a [(&'static str, &'static str)],
}

/// One item yielded by flattening a JSON `patterns` array.
pub(super) enum Member {
    Pattern(String),
    Embed(Embed),
}

/// Stateful walker for a component-template grammar (`svelte` or `astro`).
pub(super) struct CompWalker<'a> {
    pub cfg: CompConfig<'a>,
    pub repository: &'a serde_json::Map<String, Value>,
    pub scopes: HashMap<String, String>,
    pub patterns: Vec<CompPattern>,
    pub pattern_index: HashMap<String, usize>,
    pub rules: Vec<CompRule>,
    pub rule_index: HashMap<String, usize>,
    nested_names: HashMap<String, String>,
}

impl<'a> CompWalker<'a> {
    pub(super) fn new(
        cfg: CompConfig<'a>,
        scope_name: &str,
        repository: &'a serde_json::Map<String, Value>,
    ) -> Self {
        let mut scopes = HashMap::new();
        scopes.insert("Source".to_owned(), scope_name.to_owned());
        Self {
            cfg,
            repository,
            scopes,
            patterns: Vec::new(),
            pattern_index: HashMap::new(),
            rules: Vec::new(),
            rule_index: HashMap::new(),
            nested_names: HashMap::new(),
        }
    }

    pub(super) fn scope(&mut self, name: &str) -> Result<String, Error> {
        let ident = scope_ident(name, self.cfg.suffix);
        if let Some(known) = self.scopes.get(&ident)
            && known != name
        {
            return Err(Error::ScopeClash {
                language: self.cfg.language.to_owned(),
                ident,
                names: Box::new((known.clone(), name.to_owned())),
            });
        }
        self.scopes.insert(ident.clone(), name.to_owned());
        Ok(ident)
    }

    /// Returns the `CompAct::Begin` target rule ids listed in
    /// `self.rules[slot]`.
    pub(super) fn begin_targets(&self, slot: usize) -> Vec<String> {
        let Some(rule) = self.rules.get(slot) else {
            return Vec::new();
        };
        rule.patterns
            .iter()
            .filter_map(|pid| {
                let &pslot = self.pattern_index.get(pid)?;
                match &self.patterns.get(pslot)?.act {
                    CompAct::Begin(target) => Some(target.clone()),
                    CompAct::Match(_) | CompAct::End | CompAct::While => None,
                }
            })
            .collect()
    }

    pub(super) fn static_list(&mut self, name: Option<&str>) -> Result<Vec<CompScope>, Error> {
        let Some(text) = name else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for part in text.split(' ').filter(|p| !p.is_empty()) {
            if has_dollar_digit(part) {
                return Err(Error::GrammarShape {
                    language: self.cfg.language.to_owned(),
                    subject: part.to_owned(),
                    detail: "unexpected dynamic scope",
                });
            }
            out.push(CompScope::Fixed(self.scope(part)?));
        }
        Ok(out)
    }

    pub(super) fn match_scope_list(&mut self, name: Option<&str>) -> Result<Vec<CompScope>, Error> {
        if !self.cfg.allow_match_dynamic {
            return self.static_list(name);
        }
        let Some(text) = name else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for part in text.split(' ').filter(|p| !p.is_empty()) {
            if let Some((prefix, group, suffix)) = split_dollar_digit(part) {
                out.push(CompScope::Group(
                    prefix.to_owned(),
                    group,
                    suffix.to_owned(),
                ));
            } else {
                out.push(CompScope::Fixed(self.scope(part)?));
            }
        }
        Ok(out)
    }

    fn dynamic_name(&mut self, name: &str) -> Result<Option<DynamicName>, Error> {
        let parts: Vec<&str> = name.split(' ').filter(|p| !p.is_empty()).collect();
        let Some(at) = parts.iter().position(|p| has_dollar_digit(p)) else {
            return Ok(None);
        };
        let (before_parts, rest_parts) =
            parts
                .split_at_checked(at)
                .ok_or_else(|| Error::BoundsExceeded {
                    context: self.cfg.language.to_owned(),
                    what: "dynamic scope position out of bounds",
                    actual: at,
                    limit: parts.len(),
                })?;
        let (&at_part, after_parts) =
            rest_parts
                .split_first()
                .ok_or_else(|| Error::GrammarShape {
                    language: self.cfg.language.to_owned(),
                    subject: name.to_owned(),
                    detail: "invalid dynamic name",
                })?;
        let (prefix, group, suffix) =
            split_dollar_digit(at_part).ok_or_else(|| Error::GrammarShape {
                language: self.cfg.language.to_owned(),
                subject: name.to_owned(),
                detail: "invalid dynamic name",
            })?;
        if has_dollar_digit(prefix) || has_dollar_digit(suffix) {
            Err(Error::GrammarShape {
                language: self.cfg.language.to_owned(),
                subject: name.to_owned(),
                detail: "two groups in dynamic name",
            })
        } else if after_parts.iter().any(|p| has_dollar_digit(p)) {
            Err(Error::GrammarShape {
                language: self.cfg.language.to_owned(),
                subject: name.to_owned(),
                detail: "two dynamic scopes in name",
            })
        } else {
            Ok(())
        }?;
        let mut before = Vec::new();
        for &part in before_parts {
            before.push(CompScope::Fixed(self.scope(part)?));
        }
        let mut after = Vec::new();
        for &part in after_parts {
            after.push(CompScope::Fixed(self.scope(part)?));
        }
        Ok(Some(DynamicName {
            before,
            prefix: prefix.to_owned(),
            group,
            suffix: suffix.to_owned(),
            after,
        }))
    }

    fn capture_list(
        &mut self,
        captures: Option<&Value>,
    ) -> Result<Vec<(u8, Vec<CompScope>)>, Error> {
        let Some(obj) = captures.and_then(Value::as_object) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for (group_str, val) in obj {
            let group: u8 = group_str.parse().map_err(|source| Error::ParseInt {
                context: self.cfg.language.to_owned(),
                value: group_str.clone(),
                source,
            })?;
            let list = self.static_list(val.get("name").and_then(Value::as_str))?;
            if !list.is_empty() {
                out.push((group, list));
            }
        }
        out.sort_by_key(|&(g, _)| g);
        Ok(out)
    }

    fn nested_list(
        &mut self,
        captures: Option<&Value>,
        context: &str,
    ) -> Result<Vec<(u8, String)>, Error> {
        let Some(obj) = captures.and_then(Value::as_object) else {
            return Ok(Vec::new());
        };
        let mut entries: Vec<(u8, &str, &Vec<Value>)> = Vec::new();
        for (group_str, val) in obj {
            if let Some(pats) = val.get("patterns").and_then(Value::as_array) {
                let group: u8 = group_str.parse().map_err(|source| Error::ParseInt {
                    context: self.cfg.language.to_owned(),
                    value: group_str.clone(),
                    source,
                })?;
                entries.push((group, group_str.as_str(), pats));
            }
        }
        let mut out = Vec::new();
        for (group, group_str, pats) in entries {
            let name = self.nested_name(group_str, pats, context)?;
            out.push((group, name));
        }
        out.sort_by_key(|&(g, _)| g);
        Ok(out)
    }

    fn nested_name(
        &mut self,
        group: &str,
        patterns: &[Value],
        context: &str,
    ) -> Result<String, Error> {
        let only_inc = match patterns {
            [only] => only.get("include").and_then(Value::as_str),
            _ => None,
        };
        let key = only_inc.map_or_else(
            || {
                patterns
                    .iter()
                    .map(|p| {
                        p.get("match")
                            .or_else(|| p.get("include"))
                            .and_then(Value::as_str)
                            .unwrap_or("?")
                    })
                    .collect::<Vec<_>>()
                    .join(" | ")
            },
            str::to_owned,
        );
        if let Some(known) = self.nested_names.get(&key) {
            return Ok(known.clone());
        }
        let deferred = only_inc.and_then(|inc| {
            self.cfg
                .deferred_nested
                .iter()
                .find_map(|&(k, v)| (k == inc).then_some(v))
        });
        let raw_name = only_inc.and_then(|s| s.strip_prefix('#')).map_or_else(
            || deferred.map_or_else(|| format!("Nested{context}Group{group}"), str::to_owned),
            |inc| format!("Nested{}", pascal_key(inc)),
        );
        let name = self
            .cfg
            .nested_renames
            .iter()
            .find_map(|&(k, v)| (k == raw_name).then_some(v.to_owned()))
            .unwrap_or(raw_name);
        self.nested_names.insert(key, name.clone());
        let rule_slot = self.push_bare_rule(&name);
        if deferred.is_some() {
            return Ok(name);
        }
        let members = self.flatten_list(patterns, &name)?;
        let mut pat_ids = Vec::with_capacity(members.len());
        for member in members {
            match member {
                Member::Pattern(pid) => pat_ids.push(pid),
                Member::Embed(_) => {
                    return Err(Error::GrammarShape {
                        language: self.cfg.language.to_owned(),
                        subject: name,
                        detail: "nested list embeds a grammar",
                    });
                }
            }
        }
        if let Some(rule) = self.rules.get_mut(rule_slot) {
            rule.patterns = pat_ids;
        }
        Ok(name)
    }

    pub(super) fn push_bare_rule(&mut self, id: &str) -> usize {
        let slot = self.rules.len();
        self.rule_index.insert(id.to_owned(), slot);
        self.rules.push(CompRule {
            id: id.to_owned(),
            name: Vec::new(),
            dynamic: None,
            content: Vec::new(),
            raw_names: Vec::new(),
            end: None,
            while_pat: None,
            end_backref: None,
            backref: None,
            embed: None,
            patterns: Vec::new(),
            injected: 0,
        });
        slot
    }

    pub(super) fn push_pattern(&mut self, pat: CompPattern) {
        let slot = self.patterns.len();
        self.pattern_index.insert(pat.id.clone(), slot);
        self.patterns.push(pat);
    }

    pub(super) fn register(&mut self, node: &Value, id: &str) -> Result<String, Error> {
        let regex_opt = node
            .get("match")
            .or_else(|| node.get("begin"))
            .and_then(Value::as_str);
        if let Some(&slot) = self.pattern_index.get(id) {
            if let Some(pat) = self.patterns.get(slot)
                && Some(pat.regex.as_str()) == regex_opt
            {
                Ok(id.to_owned())
            } else {
                Err(Error::GrammarShape {
                    language: self.cfg.language.to_owned(),
                    subject: id.to_owned(),
                    detail: "names two rules",
                })
            }
        } else if let Some(matched) = node.get("match").and_then(Value::as_str) {
            let name = self.match_scope_list(node.get("name").and_then(Value::as_str))?;
            let captures = self.capture_list(node.get("captures"))?;
            let nested = self.nested_list(node.get("captures"), id)?;
            self.push_pattern(CompPattern {
                id: id.to_owned(),
                regex: matched.to_owned(),
                act: CompAct::Match(name),
                captures,
                nested,
            });
            Ok(id.to_owned())
        } else if let Some(begin) = node.get("begin").and_then(Value::as_str) {
            self.register_begin(node, id, begin)
        } else {
            Err(Error::GrammarShape {
                language: self.cfg.language.to_owned(),
                subject: id.to_owned(),
                detail: "neither match nor begin",
            })
        }
    }

    fn register_begin(&mut self, node: &Value, id: &str, begin: &str) -> Result<String, Error> {
        let end_str = node.get("end").and_then(Value::as_str);
        let while_str = node.get("while").and_then(Value::as_str);
        let (closing, close_id, is_end) = match (end_str, while_str) {
            (Some(e), _) => (e, format!("{id}End"), true),
            (None, Some(w)) => (w, format!("{id}While"), false),
            (None, None) => {
                return Err(Error::GrammarShape {
                    language: self.cfg.language.to_owned(),
                    subject: id.to_owned(),
                    detail: "begin without end or while",
                });
            }
        };
        let begin_caps_val = node.get("beginCaptures").or_else(|| node.get("captures"));
        let begin_caps = self.capture_list(begin_caps_val)?;
        let begin_nested = self.nested_list(begin_caps_val, id)?;
        self.push_pattern(CompPattern {
            id: id.to_owned(),
            regex: begin.to_owned(),
            act: CompAct::Begin(id.to_owned()),
            captures: begin_caps,
            nested: begin_nested,
        });
        let close_caps_val = if is_end {
            node.get("endCaptures").or_else(|| node.get("captures"))
        } else {
            node.get("whileCaptures").or_else(|| node.get("captures"))
        };
        let close_caps = self.capture_list(close_caps_val)?;
        let close_nested = self.nested_list(close_caps_val, &close_id)?;
        self.push_pattern(CompPattern {
            id: close_id.clone(),
            regex: closing.to_owned(),
            act: if is_end { CompAct::End } else { CompAct::While },
            captures: close_caps,
            nested: close_nested,
        });
        let name_str = node.get("name").and_then(Value::as_str);
        let content_str = node.get("contentName").and_then(Value::as_str);
        let dynamic = match name_str {
            Some(text) => self.dynamic_name(text)?,
            None => None,
        };
        let end_backref = single_backref(closing, id)?;
        let backref = match (end_backref, dynamic.as_ref().map(|d| d.group)) {
            (Some(a), Some(b)) if a != b => {
                return Err(Error::GrammarShape {
                    language: self.cfg.language.to_owned(),
                    subject: id.to_owned(),
                    detail: "end and name repeat different groups",
                });
            }
            (a, b) => a.or(b),
        };
        let rule_name = match &dynamic {
            Some(d) => d.before.clone(),
            None => self.static_list(name_str)?,
        };
        let content = self.static_list(content_str)?;
        let raw_names: Vec<String> = name_str
            .into_iter()
            .chain(content_str)
            .flat_map(|s| s.split(' '))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        let slot = self.push_bare_rule(id);
        let rules_len = self.rules.len();
        let rule = self
            .rules
            .get_mut(slot)
            .ok_or_else(|| Error::BoundsExceeded {
                context: self.cfg.language.to_owned(),
                what: "rule slot out of bounds",
                actual: slot,
                limit: rules_len,
            })?;
        rule.name = rule_name;
        rule.dynamic = dynamic;
        rule.content = content;
        rule.raw_names = raw_names;
        rule.end = is_end.then_some(close_id.clone());
        rule.while_pat = (!is_end).then_some(close_id);
        rule.end_backref = end_backref;
        rule.backref = backref;

        let inner = node
            .get("patterns")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        self.populate_rule_members(slot, id, inner, backref)?;
        Ok(id.to_owned())
    }

    fn populate_rule_members(
        &mut self,
        slot: usize,
        id: &str,
        inner: &[Value],
        backref: Option<u8>,
    ) -> Result<(), Error> {
        let members = self.flatten_list(inner, id)?;
        let mut embed: Option<Embed> = None;
        let mut pat_ids = Vec::new();
        for member in members {
            match member {
                Member::Pattern(pid) => pat_ids.push(pid),
                Member::Embed(e) => {
                    if embed.is_some() {
                        return Err(Error::GrammarShape {
                            language: self.cfg.language.to_owned(),
                            subject: id.to_owned(),
                            detail: "embeds two grammars",
                        });
                    }
                    if backref.is_some() {
                        return Err(Error::GrammarShape {
                            language: self.cfg.language.to_owned(),
                            subject: id.to_owned(),
                            detail: "embeds and repeats a group",
                        });
                    }
                    embed = Some(e);
                }
            }
        }
        let rules_len = self.rules.len();
        let rule = self
            .rules
            .get_mut(slot)
            .ok_or_else(|| Error::BoundsExceeded {
                context: self.cfg.language.to_owned(),
                what: "rule slot out of bounds",
                actual: slot,
                limit: rules_len,
            })?;
        rule.embed = embed;
        rule.patterns = pat_ids;
        Ok(())
    }

    pub(super) fn flatten_list(
        &mut self,
        list: &[Value],
        context: &str,
    ) -> Result<Vec<Member>, Error> {
        let mut out = Vec::new();
        for (index, node) in list.iter().enumerate() {
            let Some(inc) = node.get("include").and_then(Value::as_str) else {
                out.extend(self.expand_node(node, &format!("{context}At{index}"))?);
                continue;
            };
            if let Some(key) = inc.strip_prefix('#') {
                if let Some(&(_, embed)) = self.cfg.entry_rules.iter().find(|&&(k, _)| k == key) {
                    out.push(Member::Embed(embed));
                    continue;
                }
                let target = self
                    .repository
                    .get(key)
                    .ok_or_else(|| Error::GrammarShape {
                        language: self.cfg.language.to_owned(),
                        subject: key.to_owned(),
                        detail: "unknown repository include",
                    })?;
                out.extend(self.expand_node(target, &pascal_key(key))?);
            } else {
                let &(_, maybe_embed) = self
                    .cfg
                    .externals
                    .iter()
                    .find(|&&(k, _)| k == inc)
                    .ok_or_else(|| Error::GrammarShape {
                        language: self.cfg.language.to_owned(),
                        subject: inc.to_owned(),
                        detail: "unknown external include",
                    })?;
                if let Some(embed) = maybe_embed {
                    out.push(Member::Embed(embed));
                }
            }
        }
        Ok(out)
    }

    fn expand_node(&mut self, node: &Value, id: &str) -> Result<Vec<Member>, Error> {
        if node.get("match").is_some() || node.get("begin").is_some() {
            let renamed = self
                .cfg
                .renames
                .iter()
                .find_map(|&(k, v)| (k == id).then_some(v))
                .unwrap_or(id);
            return Ok(vec![Member::Pattern(self.register(node, renamed)?)]);
        }
        if let Some(pats) = node.get("patterns").and_then(Value::as_array) {
            return self.flatten_list(pats, id);
        }
        Err(Error::GrammarShape {
            language: self.cfg.language.to_owned(),
            subject: id.to_owned(),
            detail: "empty rule",
        })
    }

    /// Converts collected patterns into `Tables` for `blank_runs` and `starts`
    /// checks.
    pub(super) fn to_pattern_tables(&self) -> Tables {
        let patterns = self
            .patterns
            .iter()
            .map(|p| TablePattern {
                id: p.id.clone(),
                regex: p.regex.clone(),
                act: match p.act {
                    CompAct::Match(_) => TableAct::Match,
                    CompAct::Begin(_) => TableAct::Begin,
                    CompAct::End => TableAct::End,
                    CompAct::While => TableAct::While,
                },
                name: Vec::new(),
                captures: Vec::new(),
                nested: Vec::new(),
                hand_nested: Vec::new(),
                from_included: None,
                split_word: None,
                split_source: None,
                begin_rule: None,
            })
            .collect();
        Tables {
            rules: Vec::new(),
            patterns,
        }
    }
}
