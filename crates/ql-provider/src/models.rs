//! Model registry: built-in TOML snapshot merged with a user override file.

use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const BUILTIN: &str = include_str!("../registry.toml");

#[derive(Debug, Clone, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Thinking {
    #[default]
    Toggle,
    Always,
    None,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ModelInfo {
    pub id: String,
    /// Name of the endpoint (config `[endpoints]`) that serves this model.
    #[serde(default = "default_endpoint")]
    pub endpoint: String,
    #[serde(default)]
    pub vision: bool,
    #[serde(default)]
    pub context: u64,
    #[serde(default)]
    pub thinking: Thinking,
    /// Extra request fields sent when thinking is enabled.
    #[serde(default)]
    pub thinking_params: Map<String, Value>,
    #[serde(default)]
    pub efforts: Vec<String>,
    /// Effort sent when none is configured (main agent, subagents, compaction, digests).
    #[serde(default)]
    pub default_effort: Option<String>,
    #[serde(default = "yes")]
    pub replay_reasoning: bool,
    /// Accepts images inside tool results (role=tool content parts). When false, kisslake sends
    /// them in one labelled notice after the batch of results instead.
    #[serde(default = "yes")]
    pub tool_images: bool,
    #[serde(default)]
    pub notes: String,
}

fn yes() -> bool {
    true
}

fn default_endpoint() -> String {
    "llama".into()
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Meta {
    #[serde(default)]
    pub verified_at: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct RegistryFile {
    #[serde(default)]
    meta: Option<Meta>,
    #[serde(default)]
    model: Vec<toml::Table>,
    #[serde(default)]
    roles: Option<toml::Table>,
}

#[derive(Debug, Clone, Default)]
pub struct Registry {
    pub meta: Meta,
    pub models: Vec<ModelInfo>,
    /// role -> model id
    pub roles: BTreeMap<String, String>,
}

impl Registry {
    /// Parse the built-in snapshot, then merge each override TOML (entries merge field-by-field by id).
    pub fn load(overrides: &[&str]) -> Result<Self, String> {
        let mut meta = Meta::default();
        let mut tables: Vec<toml::Table> = vec![];
        let mut roles = toml::Table::new();
        for (i, src) in std::iter::once(BUILTIN).chain(overrides.iter().copied()).enumerate() {
            let f: RegistryFile = toml::from_str(src).map_err(|e| format!("registry source {i}: {e}"))?;
            if let Some(m) = f.meta {
                meta = m;
            }
            for t in f.model {
                let id = t.get("id").and_then(|v| v.as_str()).ok_or(format!("registry source {i}: model without id"))?.to_string();
                match tables.iter_mut().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(&id)) {
                    Some(existing) => existing.extend(t),
                    None => tables.push(t),
                }
            }
            if let Some(r) = f.roles {
                merge_deep(&mut roles, r);
            }
        }
        let models = tables
            .into_iter()
            .map(|t| toml::Value::Table(t).try_into::<ModelInfo>().map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let roles = roles.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect();
        Ok(Self { meta, models, roles })
    }

    pub fn lookup(&self, id: &str) -> Option<&ModelInfo> {
        self.models.iter().find(|m| m.id == id)
    }

    /// Model for a role. Unset `compact`, `subagent` and `digest` mean the session's main model.
    pub fn role(&self, role: &str) -> Option<&str> {
        self.roles.get(role).map(String::as_str)
    }

    /// Request extras for enabling thinking with optional effort (else the model's `default_effort`).
    pub fn thinking_extra(&self, id: &str, effort: Option<&str>) -> Map<String, Value> {
        let mut m = self.lookup(id).map(|i| i.thinking_params.clone()).unwrap_or_default();
        let effort = effort.or_else(|| self.lookup(id).and_then(|i| i.default_effort.as_deref()));
        if let (Some(e), Some(info)) = (effort, self.lookup(id)) {
            if info.efforts.iter().any(|x| x == e) {
                m.insert("reasoning_effort".into(), Value::String(e.into()));
            }
        }
        m
    }
}

fn merge_deep(dst: &mut toml::Table, src: toml::Table) {
    for (k, v) in src {
        match (dst.get_mut(&k), v) {
            (Some(toml::Value::Table(d)), toml::Value::Table(s)) => merge_deep(d, s),
            (_, v) => {
                dst.insert(k, v);
            }
        }
    }
}

static GLOBAL: OnceLock<Registry> = OnceLock::new();

/// Install the process-wide registry (call once at startup). Falls back to the built-in snapshot.
pub fn init(reg: Registry) {
    let _ = GLOBAL.set(reg);
}

pub fn registry() -> &'static Registry {
    GLOBAL.get_or_init(|| Registry::load(&[]).expect("built-in registry must parse"))
}

pub fn lookup(id: &str) -> Option<&'static ModelInfo> {
    registry().lookup(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_parses_and_roles_resolve() {
        let r = Registry::load(&[]).unwrap();
        let main = r.role("main").unwrap();
        assert_eq!(r.lookup(main).unwrap().endpoint, "llama");
        for helper in ["compact", "subagent", "digest"] {
            assert_eq!(r.role(helper), None, "{helper} follows the main model");
        }
        for m in r.roles.values() {
            assert!(r.lookup(m).is_some(), "role model {m} is in the registry");
        }
    }

    #[test]
    fn overrides_merge_by_id() {
        let user = r#"
            [[model]]
            id = "qwen/qwen3.8-27b"
            context = 131072
            [[model]]
            id = "my-new-model"
            endpoint = "ollama"
            [roles]
            utility = "my-new-model"
        "#;
        let r = Registry::load(&[user]).unwrap();
        let q = r.lookup("qwen/qwen3.8-27b").unwrap();
        assert_eq!(q.context, 131072);
        assert_eq!(q.endpoint, "llama", "unspecified fields keep built-in values");
        assert_eq!(r.lookup("my-new-model").unwrap().endpoint, "ollama");
        assert_eq!(r.role("utility"), Some("my-new-model"));
        assert_eq!(r.role("main"), Some("inkling-2-mini"));
    }

    #[test]
    fn effort_only_when_supported() {
        let r = Registry::load(&[]).unwrap();
        assert!(r.thinking_extra("qwen/qwen3.8-27b", Some("xhigh")).contains_key("reasoning_effort"));
        assert!(!r.thinking_extra("qwen/qwen3.8-27b", Some("max")).contains_key("reasoning_effort"));
        // no effort given: the model's default_effort
        assert_eq!(r.thinking_extra("qwen/qwen3.8-27b", None).get("reasoning_effort").and_then(|v| v.as_str()), Some("low"));
        assert_eq!(r.thinking_extra("qwen/qwen3.8-27b", Some("xhigh")).get("reasoning_effort").and_then(|v| v.as_str()), Some("xhigh"));
    }
}
