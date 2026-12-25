//! User configuration: ~/.config/kisslake/config.toml (+ models.toml registry overrides).

use serde::Deserialize;
use std::path::PathBuf;

pub const SAMPLE: &str = r#"# kisslake configuration
# model = "qwen4-35b-a3b"        # default: registry role "main"
# effort = "medium"              # reasoning effort (default: the model's default_effort; `kisslake models` lists each model's efforts)
# Model servers (OpenAI-compatible). Each registry model names one by `endpoint`.
# slots = requests in flight at once (llama-server --parallel).
# [endpoints.llama]
# url = "http://localhost:8080/v1"
# slots = 3                       # client cap; lianli B70 runs --parallel 4 --kv-unified, advises 2-3
# [endpoints.ollama]
# url = "http://localhost:11434/v1"
# slots = 1
# [endpoints.image]               # image service for `kisslake gen image` (API: docs/image-service.md)
# url = "http://localhost:11445"
# api_key_env = "KISSLAKE_IMAGE_TOKEN"   # bearer token, if the service needs one
# shell = "bash"                 # bash | pwsh (default: bash on Linux, pwsh on Windows)
# sessions_dir = "/path/to/sessions"
# compact_at = 160000            # auto-compact at this many context tokens (capped at 75% of the model window)
# keep_recent_tokens = 20000     # recent context kept verbatim after compaction
# cache_ttl_secs = 1200          # assumed prompt-cache lifetime; pending skill unloads apply after longer pauses
# parallel_tools = true          # several `kisslake gen` calls in one reply run at the same time
# tool_concurrency = 3           # at most this many of them at once
# skill_dirs = ["~/src/my-skills"]         # user skill libraries (default: <config dir>/skills)
# skill_packs = ["https://github.com/petrisi/kisslake-skills"]   # git skill packs (`kisslake skill sync`)
# skill_hints = true             # suggest matching skills to the agent when a turn starts
# skill_hint_min_score = 8.0    # search score needed for a hint
# knowledge_dir = "~/src/kisslake-knowledge"   # digests + learnings (git repo recommended)
# knowledge_sync = true          # git pull at start, commit + push digests/learnings (default: on if it is a repo)
# digests = true                 # write a digest of each session when it ends
# digest_idle_minutes = 0        # also refresh it after this many idle minutes (0 = off)
# digest_catch_up = 0            # earlier sessions without a digest to digest at start (0 = off)
# history_hints = true           # suggest relevant past sessions/learnings on the first message
# history_hint_min_score = 25.0
# embeddings = true              # semantic search with the registry's `embed` model
# skill_hint_min_similarity = 0.58
# history_hint_min_similarity = 0.58
# subagents = true               # enable the agent tool (model: the main one, or registry role "subagent")
# subagent_max_steps = 40        # model calls per subagent before it must report
# safety = "standard"            # command safeguard: standard | strict | off
# safety_allow = ["rm -rf /scratch/*"]   # commands (glob) the safeguard always allows
# safety_confirm = ["terraform destroy*", "kubectl delete namespace*"]   # always ask first
"#;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub endpoints: Option<std::collections::BTreeMap<String, Endpoint>>,
    pub shell: Option<String>,
    pub sessions_dir: Option<PathBuf>,
    pub compact_at: Option<u64>,
    pub keep_recent_tokens: Option<u64>,
    pub cache_ttl_secs: Option<u64>,
    pub parallel_tools: Option<bool>,
    pub tool_concurrency: Option<usize>,
    pub skill_dirs: Option<Vec<String>>,
    /// Git URLs of skill packs (`kisslake skill sync`); default: the kisslake-skills repo.
    pub skill_packs: Option<Vec<String>>,
    pub skill_hints: Option<bool>,
    pub skill_hint_min_score: Option<f32>,
    pub knowledge_dir: Option<String>,
    pub knowledge_sync: Option<bool>,
    pub digests: Option<bool>,
    pub digest_idle_minutes: Option<u64>,
    pub digest_catch_up: Option<usize>,
    pub history_hints: Option<bool>,
    pub history_hint_min_score: Option<f32>,
    pub embeddings: Option<bool>,
    pub skill_hint_min_similarity: Option<f32>,
    pub history_hint_min_similarity: Option<f32>,
    pub subagents: Option<bool>,
    pub subagent_max_steps: Option<usize>,
    pub safety: Option<String>,
    pub safety_allow: Option<Vec<String>>,
    pub safety_confirm: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub url: String,
    /// Requests in flight at once on this server.
    pub slots: Option<usize>,
    /// Environment variable holding a bearer token (none for local servers).
    pub api_key_env: Option<String>,
}

/// Built-in endpoints, overridden entry by entry by config `[endpoints]`.
pub fn endpoints(cfg: &Config) -> std::collections::BTreeMap<String, Endpoint> {
    let mut m = std::collections::BTreeMap::new();
    for (name, url) in [("llama", "http://localhost:8080/v1"), ("ollama", "http://localhost:11434/v1")] {
        m.insert(name.to_string(), Endpoint { url: url.into(), slots: None, api_key_env: None });
    }
    // Image service (POST /generate, docs/image-service.md), not a chat endpoint.
    m.insert("image".into(), Endpoint { url: "http://localhost:11445".into(), slots: None, api_key_env: Some("KISSLAKE_IMAGE_TOKEN".into()) });
    m.extend(cfg.endpoints.clone().unwrap_or_default());
    m
}

pub fn expand_home(p: &str) -> PathBuf {
    match p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        Some(rest) => dirs::home_dir().map(|h| h.join(rest)).unwrap_or_else(|| PathBuf::from(p)),
        None => PathBuf::from(p),
    }
}

pub const DEFAULT_SKILL_PACK: &str = "https://github.com/petrisi/kisslake-skills";

/// Configured skill packs: (git URL, local folder under `<data dir>/kisslake/skill-packs`).
pub fn skill_packs(cfg: &Config) -> Vec<(String, PathBuf)> {
    let base = ql_dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("kisslake").join("skill-packs");
    cfg.skill_packs
        .clone()
        .unwrap_or_else(|| vec![DEFAULT_SKILL_PACK.to_string()])
        .into_iter()
        .map(|url| {
            let name = url.trim_end_matches('/').trim_end_matches(".git").rsplit(['/', ':']).next().unwrap_or("pack").to_string();
            (url, base.join(name))
        })
        .collect()
}

/// Skill library roots, lowest precedence first: synced packs, user libraries, the project's
/// `.kisslake/skills`.
pub fn skill_roots(cfg: &Config, cwd: &std::path::Path) -> Vec<(ql_skills::Layer, PathBuf)> {
    let mut roots = vec![];
    for (_, dir) in skill_packs(cfg) {
        if dir.is_dir() {
            roots.push((ql_skills::Layer::Pack, dir));
        }
    }
    let user: Vec<PathBuf> = match &cfg.skill_dirs {
        Some(v) => v.iter().map(|d| expand_home(d)).collect(),
        None => config_dir().map(|d| d.join("skills")).into_iter().collect(),
    };
    for u in user {
        roots.push((ql_skills::Layer::User, u));
    }
    roots.push((ql_skills::Layer::Project, cwd.join(".kisslake").join("skills")));
    roots
}

pub fn config_dir() -> Option<PathBuf> {
    ql_dirs::config_dir().map(|d| d.join("kisslake"))
}

pub fn load() -> anyhow::Result<(Config, Vec<String>)> {
    let Some(dir) = config_dir() else { return Ok((Config::default(), vec![])) };
    let cfg_path = dir.join("config.toml");
    let cfg = match std::fs::read_to_string(&cfg_path) {
        Ok(s) => toml::from_str(&s).map_err(|e| anyhow::anyhow!("{}: {e}", cfg_path.display()))?,
        Err(_) => Config::default(),
    };
    // Layers: built-in registry < user models.toml.
    let overrides = std::fs::read_to_string(dir.join("models.toml")).ok().into_iter().collect();
    Ok((cfg, overrides))
}

/// Write a commented sample config if none exists. Returns the path when created.
pub fn ensure_sample() -> Option<PathBuf> {
    let dir = config_dir()?;
    let p = dir.join("config.toml");
    if p.exists() {
        return None;
    }
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::write(&p, SAMPLE).ok()?;
    Some(p)
}
